//! Paso 6: las barreras donde hacen falta, no entre cada comando.
//!
//! Sin wgpu-core nadie lleva el estado de uso de cada recurso; acá se lleva lo mínimo para decidir
//! la barrera, dentro de un envío: qué se escribió y qué se leyó desde la última. Un comando pide
//! barrera si
//! - lee algo escrito (lectura después de escritura),
//! - escribe algo leído (escritura después de lectura), o
//! - escribe algo escrito, salvo que las dos escrituras sean de adjuntos de pasadas: el motor 3D
//!   las mantiene en orden (pasadas seguidas sobre la misma imagen, como hace wgpu-core).
//!
//! Al principio de cada envío va siempre una (lo del envío anterior puede seguir en la GPU y la CPU
//! pudo escribir buffers mapeados). La granularidad es el recurso entero. `NV_B_BARRERAS=todas`
//! vuelve a la barrera entre cada comando del paso 3.
//!
//! b254, `NVSW_BARRERA_LIGERA=1`: entre comandos de los motores 3D y de cómputo alcanza con esperar a que
//! terminen y soltar las cachés de texturas y shaders (los dos escriben y leen por la L2). La completa
//! (frenar la cola entera y soltar la L2) queda para las copias, que no pasan por ella, y para el principio del envío.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::grabacion::{Comando, OrdenDeComputo, OrdenDePasada};
use crate::memoria::Escritura;
use crate::objetos::{BindGroupDk, BufferDk, Ligado, TextureDk};

/// Un recurso: la dirección de su `Arc` (textura o buffer).
pub(crate) type Id = usize;

pub(crate) fn de_textura(t: &Arc<TextureDk>) -> Id {
    Arc::as_ptr(t) as Id
}

pub(crate) fn de_buffer(b: &Arc<BufferDk>) -> Id {
    Arc::as_ptr(b) as Id
}

/// Lo que un comando lee y escribe (`true`: escritura de adjunto de pasada).
#[derive(Debug, Default)]
pub(crate) struct Accesos {
    pub lee: Vec<Id>,
    pub escribe: Vec<(Id, bool)>,
    /// Usa el motor de copias (o algo que no pasa por la L2): su barrera es la completa.
    pub copia: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Riesgos {
    escritos: HashMap<Id, bool>,
    leidos: HashSet<Id>,
    /// Hubo una copia desde la última barrera.
    copiado: bool,
    // None conserva el recorrido original. Sólo guarda listas vacías.
    reserva: Option<Accesos>,
}

thread_local! {
    // Se retira durante todo el envío. Si hay reentrada, comienza con tablas independientes.
    static LIBRE: std::cell::Cell<Option<Riesgos>> = const { std::cell::Cell::new(None) };
}

pub(crate) fn reutilizar() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("NVSW_RIESGOS_LOCAL").is_ok_and(|v| v.trim() == "1"))
}

impl Riesgos {
    pub fn inicio(local: bool) -> Self {
        if !local {
            return Self::default();
        }
        if let Some(previo) = LIBRE.with(|celda| celda.take()) {
            if previo.leidos.capacity() != 0 || previo.escritos.capacity() != 0 {
                static MARCA: std::sync::Once = std::sync::Once::new();
                MARCA.call_once(|| crate::marca("[riesgos] tablas reutilizadas"));
            }
            return previo;
        }
        Self { reserva: Some(Accesos::default()), ..Self::default() }
    }

    pub fn fin(mut self) {
        let Some(a) = &self.reserva else { return };
        // No retener las capacidades de un envío excepcional durante el resto de la partida.
        if self.escritos.capacity() > 4096 || self.leidos.capacity() > 4096
            || a.lee.capacity() > 8192 || a.escribe.capacity() > 4096
        {
            return;
        }
        self.barrera();
        LIBRE.with(|celda| celda.set(Some(self)));
    }

    fn listas(&mut self) -> Accesos {
        self.reserva.as_mut().map(std::mem::take).unwrap_or_default()
    }

    pub fn comando(&mut self, c: &Comando) -> Accesos {
        de(c, self.listas())
    }

    pub fn cola(&mut self, escrituras: &[Escritura]) {
        let a = de_la_cola(escrituras, self.listas());
        self.anotar(a);
    }

    /// Si la barrera antes de `a` puede ser la ligera: ni lo grabado desde la última ni `a` copian.
    pub fn alcanza_ligera(&self, a: &Accesos) -> bool {
        !self.copiado && !a.copia
    }

    /// Si `a` necesita una barrera antes.
    pub fn choca(&self, a: &Accesos) -> bool {
        a.lee.iter().any(|r| self.escritos.contains_key(r))
            || a.escribe.iter().any(|(w, adjunto)| {
                self.leidos.contains(w) || self.escritos.get(w).is_some_and(|antes| !(*adjunto && *antes))
            })
    }

    pub fn barrera(&mut self) {
        self.escritos.clear();
        self.leidos.clear();
        self.copiado = false;
    }

    pub fn anotar(&mut self, mut a: Accesos) {
        if self.reserva.is_some() {
            self.copiado |= a.copia;
            self.leidos.extend(a.lee.drain(..));
            for (w, adjunto) in a.escribe.drain(..) {
                let e = self.escritos.entry(w).or_insert(adjunto);
                *e = *e && adjunto;
            }
            a.copia = false;
            self.reserva = Some(a);
            return;
        }
        self.copiado |= a.copia;
        self.leidos.extend(a.lee);
        for (w, adjunto) in a.escribe {
            let e = self.escritos.entry(w).or_insert(adjunto);
            *e = *e && adjunto;
        }
    }
}

/// `NV_B_BARRERAS=todas`: la barrera entre cada comando (leído una vez).
pub(crate) fn todas() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("NV_B_BARRERAS").is_ok_and(|v| v.trim() == "todas"))
}

/// `NVSW_BARRERA_LIGERA=1` (leído una vez; por omisión, siempre la completa).
pub(crate) fn ligeras() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("NVSW_BARRERA_LIGERA").is_ok_and(|v| v.trim() == "1"))
}

/// Lo que escriben las escrituras de la cola (con el motor de copias).
fn de_la_cola(esc: &[Escritura], mut a: Accesos) -> Accesos {
    a.copia = !esc.is_empty();
    for e in esc {
        match e {
            Escritura::Cero { buffer } | Escritura::Buffer { buffer, .. } | Escritura::BufferEnTrozo { buffer, .. } => a.escribe.push((de_buffer(buffer), false)),
            Escritura::Textura { destino, .. } | Escritura::TexturaEnTrozo { destino, .. } => a.escribe.push((de_textura(&destino.textura), false)),
        }
    }
    a
}

fn escribe(ty: wgpu::BindingType) -> bool {
    matches!(
        ty,
        wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: false }, .. }
            | wgpu::BindingType::StorageTexture { .. }
    )
}

// La disposición compartida por Arc no cambia después de crearla. Si una sola
// entrada puede escribir, se conserva la búsqueda por binding para todo el grupo.
pub(crate) fn solo_lectura(entradas: &[wgpu::BindGroupLayoutEntry]) -> bool {
    entradas.iter().all(|e| !escribe(e.ty))
}

/// Los recursos de un grupo: todo se lee; los buffers de almacenamiento que no son de sólo lectura
/// y las imágenes de almacenamiento también se escriben.
fn del_grupo(g: &BindGroupDk, a: &mut Accesos) {
    let lectura = g.disposicion.solo_lectura;
    if lectura && !g.entradas.is_empty() {
        static MARCA: std::sync::Once = std::sync::Once::new();
        MARCA.call_once(|| crate::marca("[riesgos] grupo de lectura"));
    }
    for (binding, l) in &g.entradas {
        let id = match l {
            Ligado::Buffer { buffer, .. } => de_buffer(buffer),
            Ligado::Vista(v) => de_textura(&v.textura),
            Ligado::Sampler(_) => continue,
        };
        a.lee.push(id);
        if !lectura && g.disposicion.entradas.iter().find(|e| e.binding == *binding).is_some_and(|e| escribe(e.ty)) {
            a.escribe.push((id, false));
        }
    }
}

fn de(c: &Comando, mut a: Accesos) -> Accesos {
    a.copia = !matches!(c, Comando::Pasada(_) | Comando::Computo(_) | Comando::Timestamp { .. });
    match c {
        Comando::CopiarBuffer { origen, destino, .. } => {
            a.lee.push(de_buffer(origen));
            a.escribe.push((de_buffer(destino), false));
        }
        Comando::CopiarBufferATextura { origen, destino, .. } => {
            a.lee.push(de_buffer(origen));
            a.escribe.push((de_textura(&destino.textura), false));
        }
        Comando::CopiarTexturaABuffer { origen, destino, .. } => {
            a.lee.push(de_textura(&origen.textura));
            a.escribe.push((de_buffer(destino), false));
        }
        Comando::CopiarTexturaATextura { origen, destino, .. } => {
            a.lee.push(de_textura(&origen.textura));
            a.escribe.push((de_textura(&destino.textura), false));
        }
        Comando::LimpiarBuffer { buffer, .. } => a.escribe.push((de_buffer(buffer), false)),
        Comando::LimpiarTextura { textura, .. } => a.escribe.push((de_textura(textura), false)),
        Comando::Pasada(p) => {
            for c in p.colores.iter().flatten() {
                a.escribe.push((de_textura(&c.vista.textura), true));
                if let Some(r) = &c.resolver_en {
                    a.escribe.push((de_textura(&r.textura), true));
                }
            }
            if let Some(ds) = &p.profundidad {
                a.escribe.push((de_textura(&ds.vista.textura), true));
            }
            for o in &p.ordenes {
                match o {
                    OrdenDePasada::BindGroup { grupo: Some(g), .. } => del_grupo(g, &mut a),
                    OrdenDePasada::Indices { buffer, .. } | OrdenDePasada::Vertices { buffer: Some(buffer), .. } => {
                        a.lee.push(de_buffer(buffer))
                    }
                    _ => {}
                }
            }
        }
        Comando::Computo(ordenes) => {
            for o in ordenes {
                if let OrdenDeComputo::BindGroup { grupo: Some(g), .. } = o {
                    del_grupo(g, &mut a);
                }
            }
        }
        Comando::Timestamp { .. } => {}
        Comando::ResolverConsultas { destino, .. } => a.escribe.push((de_buffer(destino), false)),
    }
    a
}

#[cfg(test)]
mod pruebas_locales {
    use super::*;

    #[test]
    fn mismas_barreras_y_destinos_en_cada_comando() {
        let mut semilla = 471u32;
        let mut azar = || {
            semilla = semilla.wrapping_mul(1664525).wrapping_add(1013904223);
            semilla >> 12
        };
        for _ in 0..64 {
            let mut base = Riesgos::inicio(false);
            let mut local = Riesgos::inicio(true);
            base.cola(&[]);
            local.cola(&[]);
            for _ in 0..256 {
                let mut a = Accesos { copia: azar() % 7 == 0, ..Accesos::default() };
                for _ in 0..azar() % 12 {
                    a.lee.push((azar() % 64) as usize);
                }
                for _ in 0..azar() % 6 {
                    a.escribe.push(((azar() % 64) as usize, azar() % 2 == 1));
                }
                let mut b = local.listas();
                assert!(b.lee.is_empty() && b.escribe.is_empty() && !b.copia);
                b.lee.extend_from_slice(&a.lee);
                b.escribe.extend_from_slice(&a.escribe);
                b.copia = a.copia;
                assert_eq!(base.choca(&a), local.choca(&b));
                assert_eq!(base.alcanza_ligera(&a), local.alcanza_ligera(&b));
                if base.choca(&a) || azar() % 13 == 0 {
                    base.barrera();
                    local.barrera();
                }
                base.anotar(a);
                local.anotar(b);
                assert_eq!(base.leidos, local.leidos);
                assert_eq!(base.escritos, local.escritos);
                assert_eq!(base.copiado, local.copiado);
            }
            local.fin();
        }
    }

    #[test]
    fn listas_de_accesos_con_carga_repetida() {
        fn crecimientos(local: bool) -> usize {
            LIBRE.with(|c| c.set(None));
            let mut veces = 0;
            for _ in 0..32 {
                let mut r = Riesgos::inicio(local);
                r.cola(&[]);
                for _ in 0..64 {
                    let mut a = r.listas();
                    let antes = (a.lee.capacity(), a.escribe.capacity());
                    a.lee.extend(0..64);
                    a.escribe.push((100, true));
                    veces += usize::from(a.lee.capacity() > antes.0);
                    veces += usize::from(a.escribe.capacity() > antes.1);
                    assert!(!r.choca(&a));
                    r.anotar(a);
                }
                r.fin();
            }
            veces
        }
        assert_eq!(crecimientos(false), 4096);
        assert_eq!(crecimientos(true), 2);
    }

    #[test]
    fn reentrada_y_reutilizacion_sin_arrastrar_recursos() {
        LIBRE.with(|c| c.set(None));
        let mut exterior = Riesgos::inicio(true);
        let mut a = exterior.listas();
        a.lee.extend(0..128);
        a.escribe.push((99, false));
        a.copia = true;
        let dir = a.lee.as_ptr();
        exterior.anotar(a);
        let mut interior = Riesgos::inicio(true);
        let vacio = interior.comando(&Comando::Computo(vec![]));
        assert!(!interior.choca(&vacio) && !vacio.copia);
        interior.anotar(vacio);
        interior.fin();
        assert!(exterior.leidos.contains(&99));
        exterior.fin();
        let mut siguiente = Riesgos::inicio(true);
        assert!(siguiente.escritos.is_empty() && siguiente.leidos.is_empty() && !siguiente.copiado);
        assert!(siguiente.leidos.capacity() >= 128);
        let mut a = siguiente.listas();
        assert_eq!(a.lee.as_ptr(), dir);
        a.lee.reserve(8193);
        siguiente.anotar(a);
        siguiente.fin();
        LIBRE.with(|c| assert!(c.take().is_none()));
    }
}
