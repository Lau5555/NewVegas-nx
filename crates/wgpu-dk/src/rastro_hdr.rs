//! `NVSW_RASTRO_HDR=1` (apagado): qué pasadas y copias tocan las texturas HDR, en orden, hasta el primer
//! cuadro con píxeles inválidos (la imagen rota del refugio, b259 a b262).
//!
//! Guarda en memoria los últimos [`CUADROS`] cuadros y sólo escribe al registro cuando el monitor HDR de
//! `d3d9-wgpu` (`bright.rs`) pasa de un cuadro sano a uno inválido: de aquel a este, a lo sumo
//! [`VOLCADOS`] veces por sesión. Con el rastro, el monitor lee todos los cuadros: no sirve para medir
//! FPS. Sin el monitor (`NV_D3D9_HDR_WATCH=off`) no escribe nada.
//!
//! Cómo leerlo: «monitor: lectura N» está en el lugar exacto donde se leyó la textura; la primera lectura
//! mala dice entre qué dos líneas apareció la falla. `B` delante: hubo una barrera justo antes.

use std::collections::{BTreeSet, HashMap, VecDeque};
use std::sync::{Arc, LazyLock, Mutex};

use crate::grabacion::{Comando, CopiaDeTextura, OrdenDeComputo, OrdenDePasada, Pasada};
use crate::memoria::Escritura;
use crate::objetos::{BindGroupDk, Ligado, TextureDk, VistaDk};

/// Cuadros guardados: la lectura del monitor vuelve unos pocos después.
const CUADROS: usize = 24;
/// Líneas por cuadro y cuadros por volcado, a lo sumo.
const LINEAS: usize = 400;
const POR_VOLCADO: usize = 4;
const VOLCADOS: u32 = 3;

pub fn activo() -> bool {
    static ACTIVO: LazyLock<bool> = LazyLock::new(|| std::env::var("NVSW_RASTRO_HDR").is_ok_and(|v| v.trim() == "1"));
    *ACTIVO
}

#[derive(Default)]
pub(crate) struct Rastro {
    /// El número de cada textura por su dirección; una nueva en la misma dirección recibe otro.
    numeros: HashMap<usize, u64>,
    ultimo: u64,
    /// Lo enviado desde la última marca de cuadro, y las líneas que no entraron.
    actual: Vec<String>,
    perdidas: usize,
    cuadros: VecDeque<(u64, Vec<String>, usize)>,
    sano: Option<u64>,
    malo: bool,
    volcados: u32,
}

static RASTRO: LazyLock<Mutex<Rastro>> = LazyLock::new(Default::default);

pub(crate) fn interesa(t: &TextureDk) -> bool {
    t.uso.contains(wgpu::TextureUsages::RENDER_ATTACHMENT)
        && t.dimension == wgpu::TextureDimension::D2
        && crate::objetos::es_flotante(t.formato)
}

/// Una textura recién creada.
pub(crate) fn creada(t: &Arc<TextureDk>) {
    if activo() && interesa(t) {
        RASTRO.lock().unwrap().nueva(t);
    }
}

/// Las escrituras de la cola de un envío, que van antes que sus listas.
#[cfg_attr(not(target_os = "horizon"), allow(dead_code))]
pub(crate) fn escrituras(e: &[Escritura]) {
    if activo() {
        RASTRO.lock().unwrap().escrituras(e);
    }
}

/// Un comando que se graba ahora, y si lleva una barrera antes.
#[cfg_attr(not(target_os = "horizon"), allow(dead_code))]
pub(crate) fn comando(c: &Comando, barrera: bool) {
    if activo() {
        RASTRO.lock().unwrap().comando(c, barrera);
    }
}

/// Terminó de enviarse el cuadro `n`. Se llama en el hilo que envía, después de sus listas.
pub fn cuadro(n: u64) {
    if activo() {
        RASTRO.lock().unwrap().cuadro(n);
    }
}

/// El monitor juzgó el cuadro `n`: cada lectura en su orden (ancho, alto, píxeles inválidos).
pub fn juzgado(n: u64, lecturas: &[(u32, u32, u32)]) {
    if !activo() {
        return;
    }
    // Se escribe sin el candado: la tarjeta es lenta y el hilo que envía lo necesita.
    let lineas = RASTRO.lock().unwrap().juzgado(n, lecturas);
    for l in lineas {
        crate::marca(&format!("[rastro-hdr] {l}"));
    }
}

impl Rastro {
    pub(crate) fn nueva(&mut self, t: &Arc<TextureDk>) {
        self.ultimo += 1;
        self.numeros.insert(Arc::as_ptr(t) as usize, self.ultimo);
        let linea = format!("nueva {}", self.nombre(t));
        self.linea(linea);
    }

    fn linea(&mut self, l: String) {
        if self.actual.len() < LINEAS {
            self.actual.push(l);
        } else {
            self.perdidas += 1;
        }
    }

    /// `T12:1280x720:Rgba16Float`, con `:x4` si es multimuestra y `:comp` si va comprimida.
    fn nombre(&mut self, t: &Arc<TextureDk>) -> String {
        let ultimo = &mut self.ultimo;
        let n = *self.numeros.entry(Arc::as_ptr(t) as usize).or_insert_with(|| {
            *ultimo += 1;
            *ultimo
        });
        let mut s = format!("T{n}:{}x{}:{:?}", t.tam.width, t.tam.height, t.formato);
        if t.muestras > 1 {
            s += &format!(":x{}", t.muestras);
        }
        // La misma condición que `objetos::textura_nativa`.
        if !t.uso.contains(wgpu::TextureUsages::STORAGE_BINDING)
            && crate::objetos::compresion().abarca(t.uso, t.dimension, t.formato)
        {
            s += ":comp";
        }
        s
    }

    fn vista(&mut self, v: &VistaDk) -> String {
        let mut s = self.nombre(&v.textura);
        if v.desc.base_mip_level != 0 || v.desc.base_array_layer != 0 {
            s += &format!(":nivel{}/capa{}", v.desc.base_mip_level, v.desc.base_array_layer);
        }
        if let Some(f) = v.desc.format.filter(|f| *f != v.textura.formato) {
            s += &format!(":como-{f:?}");
        }
        s
    }

    pub(crate) fn escrituras(&mut self, e: &[Escritura]) {
        for e in e {
            if let Escritura::Textura { destino, .. } | Escritura::TexturaEnTrozo { destino, .. } = e {
                if interesa(&destino.textura) {
                    let l = format!("escritura de la CPU -> {}", self.nombre(&destino.textura));
                    self.linea(l);
                }
            }
        }
    }

    pub(crate) fn comando(&mut self, c: &Comando, barrera: bool) {
        if let Some(l) = self.describir(c) {
            self.linea(format!("{} {l}", if barrera { "B" } else { "-" }));
        }
    }

    /// `None` si el comando no toca ninguna textura HDR.
    fn describir(&mut self, c: &Comando) -> Option<String> {
        match c {
            Comando::Pasada(p) => self.pasada(p),
            Comando::CopiarTexturaATextura { origen, destino, tam } => {
                if !interesa(&origen.textura) && !interesa(&destino.textura) {
                    return None;
                }
                let (o, d) = (self.lado(origen), self.lado(destino));
                Some(format!("copia {}x{}: {o} -> {d}", tam.width, tam.height))
            }
            Comando::CopiarBufferATextura { destino, .. } if interesa(&destino.textura) => {
                Some(format!("copia de un buffer -> {}", self.lado(destino)))
            }
            Comando::CopiarTexturaABuffer { origen, .. } if interesa(&origen.textura) => {
                Some(format!("copia a un buffer: {}", self.lado(origen)))
            }
            Comando::LimpiarTextura { textura, .. } if interesa(textura) => Some(format!("limpiar {}", self.nombre(textura))),
            Comando::Computo(ordenes) => self.computo(ordenes),
            _ => None,
        }
    }

    fn lado(&mut self, c: &CopiaDeTextura) -> String {
        format!("{}@{},{}/nivel{}", self.nombre(&c.textura), c.origen.x, c.origen.y, c.mip)
    }

    fn pasada(&mut self, p: &Pasada) -> Option<String> {
        let leidas = leidas(p.ordenes.iter().filter_map(|o| match o {
            OrdenDePasada::BindGroup { grupo: Some(g), .. } => Some(g),
            _ => None,
        }));
        let escribe = |v: &Arc<VistaDk>| interesa(&v.textura);
        let toca = p.colores.iter().flatten().any(|c| escribe(&c.vista) || c.resolver_en.as_ref().is_some_and(escribe));
        if !toca && leidas.is_empty() {
            return None;
        }
        let mut s = format!("pasada «{}»", p.etiqueta.as_deref().unwrap_or(""));
        let mut destinos = Vec::new();
        for c in p.colores.iter().flatten() {
            destinos.push(Arc::as_ptr(&c.vista.textura));
            s += &format!(" -> {}", self.vista(&c.vista));
            match c.ops.load {
                wgpu::LoadOp::Clear(v) => s += &format!(" (limpia a {:.3},{:.3},{:.3},{:.3}", v.r, v.g, v.b, v.a),
                wgpu::LoadOp::Load => s += " (carga",
                _ => s += " (sin cargar",
            }
            s += if c.ops.store == wgpu::StoreOp::Store { ")" } else { ", descarta)" };
            if let Some(r) = &c.resolver_en {
                destinos.push(Arc::as_ptr(&r.textura));
                s += &format!(" resuelve en {}", self.vista(r));
            }
        }
        // Los programas de fragmentos, por etiqueta y huella; y las zonas de dibujo.
        let mut programas = BTreeSet::new();
        let (mut mezcla, mut zonas, mut recortes) = (false, Vec::new(), Vec::new());
        for o in &p.ordenes {
            match o {
                OrdenDePasada::Pipeline(pl) => {
                    mezcla |= pl.destinos.iter().flatten().any(|d| d.blend.is_some());
                    if let Some(f) = &pl.fragmento {
                        programas.insert(format!("{}#{:08x}", f.modulo.etiqueta().unwrap_or("?"), f.modulo.huella as u32));
                    }
                }
                OrdenDePasada::Viewport { x, y, ancho, alto, .. } => {
                    let z = format!("{x},{y} {ancho}x{alto}");
                    if !zonas.contains(&z) {
                        zonas.push(z);
                    }
                }
                OrdenDePasada::Recorte { x, y, ancho, alto } => {
                    let z = format!("{x},{y} {ancho}x{alto}");
                    if !recortes.contains(&z) {
                        recortes.push(z);
                    }
                }
                _ => {}
            }
        }
        let dibujos = p
            .ordenes
            .iter()
            .filter(|o| matches!(o, OrdenDePasada::Dibujar { .. } | OrdenDePasada::DibujarIndexado { .. }))
            .count();
        s += &format!("; {dibujos} dibujos{}", if mezcla { ", con mezcla" } else { "" });
        for (que, lista) in
            [("zonas", zonas), ("recortes", recortes), ("programas", programas.into_iter().collect::<Vec<_>>())]
        {
            if !lista.is_empty() {
                let resto = lista.len().saturating_sub(4);
                s += &format!("; {que} {}", lista[..lista.len() - resto].join(" | "));
                if resto > 0 {
                    s += &format!(" y {resto} más");
                }
            }
        }
        for v in leidas {
            s += &format!("; ata {}", self.vista(&v));
            if destinos.contains(&Arc::as_ptr(&v.textura)) {
                s += " (¡ES SU DESTINO!)";
            }
        }
        Some(s)
    }

    fn computo(&mut self, ordenes: &[OrdenDeComputo]) -> Option<String> {
        let vistas = leidas(ordenes.iter().filter_map(|o| match o {
            OrdenDeComputo::BindGroup { grupo: Some(g), .. } => Some(g),
            _ => None,
        }));
        if vistas.is_empty() {
            return None;
        }
        let etiqueta = ordenes.iter().find_map(|o| match o {
            OrdenDeComputo::Pipeline(p) => p.computo.as_ref()?.modulo.etiqueta(),
            _ => None,
        });
        let nombres: Vec<String> = vistas.iter().map(|v| self.vista(v)).collect();
        let quien = if etiqueta == Some(MONITOR) {
            // Cada lectura del monitor va a su lugar del buffer, de a 256 bytes (`bright::SLOT`).
            let n = ordenes.iter().find_map(|o| match o {
                OrdenDeComputo::BindGroup { desplazamientos, .. } => desplazamientos.first().map(|d| d / 256),
                _ => None,
            });
            format!("monitor: lectura {}", n.unwrap_or(0))
        } else {
            format!("cómputo «{}»", etiqueta.unwrap_or(""))
        };
        Some(format!("{quien} de {}", nombres.join(", ")))
    }

    pub(crate) fn cuadro(&mut self, n: u64) {
        if self.cuadros.len() == CUADROS {
            self.cuadros.pop_front();
        }
        self.cuadros.push_back((n, std::mem::take(&mut self.actual), std::mem::take(&mut self.perdidas)));
    }

    /// Las líneas para el registro: ninguna, salvo al pasar de sano a inválido.
    pub(crate) fn juzgado(&mut self, n: u64, lecturas: &[(u32, u32, u32)]) -> Vec<String> {
        let malo = lecturas.iter().any(|l| l.2 > 0);
        let empieza = malo && !self.malo;
        // Un cuadro sin lecturas (una pantalla de carga) no dice nada.
        if !lecturas.is_empty() {
            self.malo = malo;
        }
        if !malo && !lecturas.is_empty() {
            self.sano = Some(n);
        }
        if !empieza || self.volcados >= VOLCADOS {
            return Vec::new();
        }
        self.volcados += 1;
        let mut s = vec![format!(
            "volcado {} de {VOLCADOS}: el cuadro {n} es el primero inválido; el último leído sano, {}",
            self.volcados,
            self.sano.map_or("ninguno".into(), |s| s.to_string())
        )];
        for (i, (ancho, alto, malos)) in lecturas.iter().enumerate() {
            s.push(format!("cuadro {n}, lectura {i}: {ancho}x{alto}, {malos} píxeles inválidos"));
        }
        let desde = self.sano.unwrap_or(n).max(n.saturating_sub(POR_VOLCADO as u64 - 1));
        let mut hay = false;
        for (c, lineas, perdidas) in self.cuadros.iter().filter(|c| (desde..=n).contains(&c.0)) {
            hay |= *c == n;
            s.push(format!("== cuadro {c}: {} líneas, {perdidas} sin guardar", lineas.len()));
            s.extend(lineas.iter().cloned());
        }
        if !hay {
            s.push(format!("el cuadro {n} ya no estaba guardado"));
        }
        s.push("== fin del volcado".into());
        s
    }
}

/// La etiqueta del programa del monitor (`d3d9-wgpu/src/bright.rs`).
const MONITOR: &str = "HDR watch";

/// Las vistas HDR de los grupos, sin repetir y en orden. Atada no asegura que el programa la lea.
fn leidas<'a>(grupos: impl Iterator<Item = &'a Arc<BindGroupDk>>) -> Vec<Arc<VistaDk>> {
    let mut v: Vec<Arc<VistaDk>> = Vec::new();
    let mut vistos = std::collections::HashSet::new();
    for g in grupos {
        if !vistos.insert(Arc::as_ptr(g)) {
            continue;
        }
        for (_, l) in &g.entradas {
            if let Ligado::Vista(x) = l {
                if interesa(&x.textura) && !v.iter().any(|y| Arc::ptr_eq(x, y)) {
                    v.push(x.clone());
                }
            }
        }
    }
    v
}
