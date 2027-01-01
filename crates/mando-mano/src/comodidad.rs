//! Las opciones de comodidad del port: cada una se prende y se apaga sola desde su página del menú.
use std::sync::atomic::{AtomicU32, AtomicU8, Ordering::Relaxed};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Opcion {
    Tactil,
    PausaReposo,
    PausaMando,
    Bateria,
    SdLlena,
    Sobrepeso,
    Zurdos,
    Latidos,
    Geiger,
    Sacudida,
    Repetir,
}

/// Cómo se llama en el archivo, cuántos valores tiene y cuál trae de fábrica.
const TABLA: [(&str, u8, u8); 11] = [
    ("tactil", 2, 1),
    ("pausa_reposo", 2, 1),
    ("pausa_mando", 2, 1),
    ("aviso_bateria", 4, 2),
    ("aviso_sd", 2, 1),
    ("aviso_peso", 2, 0),
    ("zurdos", 2, 0),
    ("latidos", 2, 0),
    ("geiger", 2, 0),
    ("sacudida", 3, 0),
    ("repetir", 2, 0),
];
pub const CUANTAS: usize = TABLA.len();

/// Con cuánta batería avisa cada valor de [`Opcion::Bateria`]; el 0 es «no».
pub const BATERIAS: [u32; 4] = [0, 10, 15, 25];
/// Cuánto queda de la sacudida de la cámara con cada valor de [`Opcion::Sacudida`].
const SACUDIDAS: [f32; 3] = [1.0, 0.5, 0.0];

static VALORES: [AtomicU8; CUANTAS] = {
    let mut v = [const { AtomicU8::new(0) }; CUANTAS];
    let mut i = 0;
    while i < CUANTAS {
        v[i] = AtomicU8::new(TABLA[i].2);
        i += 1;
    }
    v
};

pub fn cuantos(i: usize) -> u8 {
    TABLA.get(i).map_or(0, |t| t.1)
}

pub fn valor(i: usize) -> u8 {
    VALORES.get(i).map_or(0, |v| v.load(Relaxed))
}

/// Un valor que no existe no cambia nada.
pub fn elegir(i: usize, n: u8) {
    if n < cuantos(i) {
        VALORES[i].store(n, Relaxed);
    }
}

pub fn puesta(o: Opcion) -> bool {
    valor(o as usize) != 0
}

pub fn sacudida() -> f32 {
    SACUDIDAS[usize::from(valor(Opcion::Sacudida as usize)).min(2)]
}

pub(crate) fn escribir() -> String {
    TABLA.iter().enumerate().map(|(i, t)| format!("{}={}\n", t.0, valor(i))).collect()
}

pub fn de_fabrica() {
    for (v, t) in VALORES.iter().zip(TABLA) {
        v.store(t.2, Relaxed);
    }
}

/// `true` si la clave era de éstas.
pub(crate) fn poner(clave: &str, n: u8) -> bool {
    let cual = TABLA.iter().position(|t| t.0 == clave);
    if let Some(i) = cual {
        elegir(i, n);
    }
    cual.is_some()
}

/// Un aviso que sale una vez al pasar el límite y se rearma al alejarse de él.
#[derive(Default)]
pub struct Umbral {
    dicho: bool,
}

impl Umbral {
    pub fn pasa(&mut self, pasado: bool, lejos: bool) -> bool {
        let avisar = pasado && !self.dicho;
        self.dicho = (self.dicho && !lejos) || pasado;
        avisar
    }
}

/// Los latidos con poca vida: más seguidos cuanto menos queda. Devuelve la fuerza del que toca ahora.
#[derive(Default)]
pub struct Latidos {
    falta: f32,
}

const VIDA_BAJA: f32 = 0.25;

impl Latidos {
    pub fn paso(&mut self, vida: f32, ms: f32) -> Option<f32> {
        if !(vida > 0.0 && vida < VIDA_BAJA) {
            self.falta = 0.0;
            return None;
        }
        self.falta -= ms;
        if self.falta > 0.0 {
            return None;
        }
        let grave = 1.0 - vida / VIDA_BAJA;
        self.falta = 1100.0 - 550.0 * grave;
        Some(0.5 + 0.5 * grave)
    }
}

/// La radiación que recibe el jugador por segundo, la que calcula el juego en cada paso.
static RADIACION: AtomicU32 = AtomicU32::new(0);

pub fn publicar_radiacion(por_segundo: f32) {
    RADIACION.store(por_segundo.to_bits(), Relaxed);
}

pub fn radiacion() -> f32 {
    f32::from_bits(RADIACION.load(Relaxed))
}

/// Los golpecitos del contador: irregulares, y más seguidos con más radiación.
pub struct Geiger {
    falta: f32,
    azar: u32,
}

impl Default for Geiger {
    fn default() -> Self {
        Geiger { falta: 0.0, azar: 0x9e37_79b9 }
    }
}

impl Geiger {
    pub fn paso(&mut self, rads: f32, ms: f32) -> bool {
        if rads.is_nan() || rads <= 0.0 {
            self.falta = 0.0;
            return false;
        }
        self.falta -= ms;
        if self.falta > 0.0 {
            return false;
        }
        self.azar ^= self.azar << 13;
        self.azar ^= self.azar >> 17;
        self.azar ^= self.azar << 5;
        let suerte = 0.4 + 1.2 * (self.azar >> 16) as f32 / 65535.0;
        self.falta = (700.0 / (1.0 + rads)).clamp(60.0, 700.0) * suerte;
        true
    }
}

/// Mantener una dirección en un menú la repite. Corta el botón un rato para que el juego vea otra pulsación.
#[derive(Default)]
pub struct Repetidor {
    bits: u64,
    ms: f32,
}

impl Repetidor {
    const ESPERA: f32 = 400.0;
    const APRETADO: f32 = 30.0;

    /// `suelto`: cuánto hay que soltarlo para que cuente como otra pulsación. Devuelve los botones que
    /// quedan.
    pub fn paso(&mut self, bits: u64, cuales: u64, ms: f32, suelto: f32) -> u64 {
        let ahora = bits & cuales;
        if ahora != self.bits || ahora == 0 {
            self.bits = ahora;
            self.ms = 0.0;
            return bits;
        }
        self.ms += ms;
        let pasado = self.ms - Self::ESPERA;
        if pasado >= 0.0 && pasado % (suelto + Self::APRETADO) < suelto {
            bits & !cuales
        } else {
            bits
        }
    }
}

/// Las opciones son de todo el proceso: las pruebas que las cambian van de a una.
#[cfg(test)]
pub(crate) fn una_sola() -> std::sync::MutexGuard<'static, ()> {
    static SOLA: std::sync::Mutex<()> = std::sync::Mutex::new(());
    SOLA.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_guardan_y_se_leen() {
        let _solo = una_sola();
        de_fabrica();
        let antes = escribir();
        assert!(poner("aviso_bateria", 3) && poner("zurdos", 1) && !poner("otra", 1));
        poner("zurdos", 9);
        assert_eq!((valor(Opcion::Bateria as usize), puesta(Opcion::Zurdos)), (3, true));
        poner("sacudida", 2);
        assert_eq!(sacudida(), 0.0);
        de_fabrica();
        assert_eq!(escribir(), antes);
        assert!(puesta(Opcion::Tactil) && !puesta(Opcion::Geiger) && sacudida() == 1.0);
        assert!(TABLA.iter().all(|t| t.2 < t.1));
        assert_eq!(Opcion::Repetir as usize, CUANTAS - 1);
    }

    #[test]
    fn el_aviso_sale_una_vez_hasta_alejarse() {
        let mut u = Umbral::default();
        assert!(!u.pasa(false, true) && u.pasa(true, false) && !u.pasa(true, false));
        assert!(!u.pasa(false, false) && !u.pasa(true, false), "cerca del límite no repite");
        assert!(!u.pasa(false, true) && u.pasa(true, false));
    }

    #[test]
    fn los_latidos_se_apuran_con_menos_vida() {
        let cuenta = |vida: f32| {
            let mut l = Latidos::default();
            (0..600).filter(|_| l.paso(vida, 16.0).is_some()).count()
        };
        assert_eq!((cuenta(0.5), cuenta(0.0)), (0, 0));
        assert!(cuenta(0.02) > cuenta(0.2) && cuenta(0.2) > 5);
    }

    #[test]
    fn el_contador_suena_mas_con_mas_radiacion() {
        let cuenta = |rads: f32| {
            let mut g = Geiger::default();
            (0..1000).filter(|_| g.paso(rads, 16.0)).count()
        };
        assert_eq!((cuenta(0.0), cuenta(f32::NAN)), (0, 0));
        assert!(cuenta(20.0) > cuenta(1.0) && cuenta(1.0) > 10);
    }

    #[test]
    fn repite_lo_mantenido_y_solo_eso() {
        let mut r = Repetidor::default();
        let mut veces = 0;
        let mut antes = 0;
        for _ in 0..150 {
            let b = r.paso(0b101, 1, 10.0, 90.0);
            assert_eq!(b & 0b100, 0b100);
            veces += u32::from(b & 1 != 0 && antes == 0);
            antes = b & 1;
        }
        assert!((8..=11).contains(&veces), "{veces}");
        assert_eq!(r.paso(0b100, 1, 10.0, 90.0), 0b100);
        assert_eq!(r.paso(0b101, 1, 10.0, 90.0), 0b101, "una pulsación nueva pasa enseguida");
    }
}
