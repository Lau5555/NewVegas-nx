//! La pantalla táctil en los menús: el dedo mueve el cursor del juego, que no se dibuja, y toca con el botón
//! del ratón. Acá se decide qué quiso hacer el dedo; leer la pantalla y avisarle al juego va en otro lado.
//! Idea parecida, sólo como referencia: OpenMW para Android.
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

pub const ANCHO: f32 = 1280.0;
pub const ALTO: f32 = 720.0;

/// Hasta acá el dedo no se movió.
const QUIETO: f32 = 15.0;
/// Lo que hay que arrastrar por cada diente de la rueda.
const DIENTE: f32 = 40.0;
/// Con el dedo quieto todo esto, agarra.
const AGARRAR_MS: f32 = 350.0;
/// El juego necesita este rato para ver el cursor en su lugar antes del clic, y éste para ver el clic.
const ANTES_MS: f32 = 70.0;
const CLIC_MS: f32 = 100.0;
/// Entre apagar el cursor y apretar «volver», para que el juego vuelva a atender al mando.
const SOLTAR_MS: f32 = 100.0;

static ACTIVA: AtomicBool = AtomicBool::new(false);
static LUGAR: AtomicU64 = AtomicU64::new(0);

/// Lo que mira el juego: dónde va el cursor, de 0 a 1, mientras manda el dedo.
pub fn lugar() -> Option<[f32; 2]> {
    ACTIVA.load(Relaxed).then(|| {
        let v = LUGAR.load(Relaxed);
        [f32::from_bits((v >> 32) as u32), f32::from_bits(v as u32)]
    })
}

pub fn publicar(lugar: Option<[f32; 2]>) {
    if let Some([x, y]) = lugar {
        LUGAR.store(u64::from(x.to_bits()) << 32 | u64::from(y.to_bits()), Relaxed);
    }
    ACTIVA.store(lugar.is_some(), Relaxed);
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Gesto {
    #[default]
    Nada,
    /// Apoyado sin moverse.
    Apoyado,
    /// Arrastra la lista; cuánto lleva arrastrado sin llegar a un diente.
    Lista(f32),
    Agarrado,
    /// Dos dedos, o lo que quede apoyado después: no hace nada hasta levantar todo.
    Terminado,
}

/// Lo que hay que hacer en este paso.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Salida {
    /// Dónde va el cursor; `None` si manda el mando.
    pub lugar: Option<[f32; 2]>,
    /// El botón del ratón.
    pub boton: bool,
    /// Dientes de la rueda: para arriba, positivos.
    pub rueda: i32,
    /// Apretar «volver» del mando.
    pub volver: bool,
}

#[derive(Default)]
pub struct Dedos {
    gesto: Gesto,
    activa: bool,
    lugar: [f32; 2],
    inicio: [f32; 2],
    ultimo: [f32; 2],
    ms: f32,
    /// Lo que falta para apretar y para soltar el clic.
    espera: f32,
    clic: f32,
    /// Lo que falta para apretar «volver» y para soltarlo.
    volver: [f32; 2],
}

impl Dedos {
    /// `dedos`: los apoyados, en puntos de la pantalla. `otro`: se usó el mando.
    pub fn paso(&mut self, dedos: &[[f32; 2]], otro: bool, ms: f32) -> Salida {
        if otro && dedos.is_empty() {
            *self = Dedos::default();
            return Salida::default();
        }
        if self.volver[1] > 0.0 {
            return self.volviendo(dedos.is_empty(), ms);
        }
        let mut rueda = 0;
        match (self.gesto, dedos) {
            (Gesto::Terminado, []) => self.gesto = Gesto::Nada,
            (Gesto::Terminado, _) | (Gesto::Nada, []) => {}
            (Gesto::Nada, [uno]) => self.apoyar(*uno),
            (_, [uno]) => {
                self.ms += ms;
                rueda = self.mover(*uno);
            }
            (Gesto::Apoyado, []) => {
                self.espera = (ANTES_MS - self.ms).max(0.0);
                self.clic = CLIC_MS;
                self.gesto = Gesto::Nada;
            }
            (_, []) => self.gesto = Gesto::Nada,
            // Dos dedos: volver, salvo que ya estuviera arrastrando.
            (antes, _) => {
                self.gesto = Gesto::Terminado;
                if matches!(antes, Gesto::Nada | Gesto::Apoyado) {
                    self.clic = 0.0;
                    self.activa = false;
                    self.volver = [SOLTAR_MS, CLIC_MS];
                    return Salida::default();
                }
            }
        }
        let mut boton = self.gesto == Gesto::Agarrado;
        if self.clic > 0.0 {
            if self.espera > 0.0 {
                self.espera -= ms;
            } else {
                boton = true;
                self.clic -= ms;
            }
        }
        let lugar = [self.lugar[0] / ANCHO, self.lugar[1] / ALTO].map(|v| v.clamp(0.0, 1.0));
        Salida { lugar: self.activa.then_some(lugar), boton, rueda, volver: false }
    }

    fn apoyar(&mut self, uno: [f32; 2]) {
        // Un toque nuevo antes de terminar el clic anterior: ése ya se vio o se pierde, pero no cae en otro lado.
        self.clic = 0.0;
        self.activa = true;
        self.gesto = Gesto::Apoyado;
        (self.lugar, self.inicio, self.ultimo, self.ms) = (uno, uno, uno, 0.0);
    }

    fn mover(&mut self, uno: [f32; 2]) -> i32 {
        let [x, y] = [uno[0] - self.inicio[0], uno[1] - self.inicio[1]];
        let baja = uno[1] - self.ultimo[1];
        self.ultimo = uno;
        match &mut self.gesto {
            Gesto::Apoyado if x * x + y * y > QUIETO * QUIETO => {
                // De costado no hay lista que correr: agarra, para las barras.
                self.gesto = if x.abs() > y.abs() { Gesto::Agarrado } else { Gesto::Lista(0.0) };
                0
            }
            Gesto::Apoyado => {
                if self.ms >= AGARRAR_MS {
                    self.gesto = Gesto::Agarrado;
                }
                0
            }
            Gesto::Lista(lleva) => {
                *lleva += baja;
                let dientes = (*lleva / DIENTE).trunc();
                *lleva -= dientes * DIENTE;
                dientes as i32
            }
            Gesto::Agarrado => {
                self.lugar = uno;
                0
            }
            _ => 0,
        }
    }

    fn volviendo(&mut self, sin_dedos: bool, ms: f32) -> Salida {
        if sin_dedos {
            self.gesto = Gesto::Nada;
        }
        if self.volver[0] > 0.0 {
            self.volver[0] -= ms;
            return Salida::default();
        }
        self.volver[1] -= ms;
        Salida { volver: true, ..Salida::default() }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const P: [f32; 2] = [640.0, 360.0];

    /// Los pasos de 10 ms con esos dedos.
    fn pasos(d: &mut Dedos, dedos: &[[f32; 2]], n: usize) -> Vec<Salida> {
        (0..n).map(|_| d.paso(dedos, false, 10.0)).collect()
    }

    #[test]
    fn un_toque_corto_es_un_clic_con_el_cursor_ya_puesto() {
        let mut d = Dedos::default();
        let apoyado = pasos(&mut d, &[P], 3);
        assert!(apoyado.iter().all(|s| !s.boton && s.lugar == Some([0.5, 0.5])));
        let suelto = pasos(&mut d, &[], 40);
        let primero = suelto.iter().position(|s| s.boton).unwrap();
        assert!((3..=6).contains(&primero), "{primero}");
        assert_eq!(suelto.iter().filter(|s| s.boton).count(), 10);
        assert!(!suelto[39].boton && suelto[39].lugar.is_some(), "el cursor queda");
        assert!(suelto.windows(2).filter(|w| w[0].boton != w[1].boton).count() == 2, "un solo clic");
    }

    #[test]
    fn arrastrar_para_arriba_baja_la_lista_sin_clic() {
        let mut d = Dedos::default();
        let mut todo = Vec::new();
        for i in 0..30 {
            todo.extend(pasos(&mut d, &[[640.0, 500.0 - 10.0 * i as f32]], 1));
        }
        todo.extend(pasos(&mut d, &[], 30));
        assert!(todo.iter().all(|s| !s.boton));
        let dientes: i32 = todo.iter().map(|s| s.rueda).sum();
        assert!((-7..=-5).contains(&dientes), "{dientes}");
        assert_eq!(todo[29].lugar, Some([0.5, 500.0 / 720.0]), "el cursor no se va de la lista");
    }

    #[test]
    fn mantener_o_ir_de_costado_agarra() {
        let mut d = Dedos::default();
        assert!(pasos(&mut d, &[P], 40)[39].boton);
        let s = pasos(&mut d, &[[1280.0, 360.0]], 1)[0];
        assert!(s.boton && s.lugar == Some([1.0, 0.5]));
        assert!(pasos(&mut d, &[], 30).iter().all(|s| !s.boton));
        pasos(&mut d, &[P], 1);
        assert!(pasos(&mut d, &[[680.0, 362.0]], 2)[1].boton);
    }

    #[test]
    fn dos_dedos_vuelven_una_vez_y_no_hacen_clic() {
        let mut d = Dedos::default();
        pasos(&mut d, &[P], 3);
        let mut s = pasos(&mut d, &[P, [700.0, 300.0]], 60);
        s.extend(pasos(&mut d, &[P], 20));
        s.extend(pasos(&mut d, &[], 30));
        assert!(s.iter().all(|s| !s.boton && s.lugar.is_none()));
        assert_eq!(s.iter().filter(|s| s.volver).count(), 10);
        assert!(!s[9].volver, "primero deja de mandar el dedo");
        assert!(s.windows(2).filter(|w| w[0].volver != w[1].volver).count() == 2);
        assert!(pasos(&mut d, &[P], 1)[0].lugar.is_some());
    }

    #[test]
    fn el_mando_le_saca_el_cursor() {
        let mut d = Dedos::default();
        pasos(&mut d, &[P], 1);
        assert!(d.paso(&[P], true, 10.0).lugar.is_some(), "con el dedo apoyado manda el dedo");
        pasos(&mut d, &[], 1);
        assert_eq!(d.paso(&[], true, 10.0), Salida::default());
        assert_eq!(pasos(&mut d, &[], 20), vec![Salida::default(); 20]);
    }

    #[test]
    fn lo_publicado_es_lo_que_se_lee() {
        publicar(Some([0.25, 0.75]));
        assert_eq!(lugar(), Some([0.25, 0.75]));
        publicar(None);
        assert_eq!(lugar(), None);
    }
}
