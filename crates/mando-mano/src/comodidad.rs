//! Las opciones de comodidad del port: cada una se prende y se apaga sola desde su página del menú.
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering::Relaxed};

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
    /// El autoguardado usa tres partidas por turno.
    Rotar,
    /// Además de los del juego, uno cada tantos minutos.
    CadaTanto,
    /// La hora y la batería de la consola mientras hay un menú.
    Esquina,
    BrilloPortatil,
    ContrastePortatil,
    BrilloTele,
    ContrasteTele,
    /// El saqueo rápido ([`crate::botin`]).
    Botin,
    /// De acá en adelante, órdenes: se hacen al elegirlas y no se guardan.
    Buscar,
    Restaurar,
    RestaurarTweaks,
}

/// Las que se guardan; detrás van las órdenes.
const GUARDADAS: usize = Opcion::Buscar as usize;

/// Cómo se llama en el archivo, cuántos valores tiene y cuál trae de fábrica.
const TABLA: [(&str, u8, u8); 22] = [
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
    ("guardado_rotando", 2, 0),
    ("guardado_cada", 5, 0),
    ("hora_y_bateria", 2, 0),
    ("brillo_portatil", 5, 2),
    ("contraste_portatil", 5, 2),
    ("brillo_tele", 5, 2),
    ("contraste_tele", 5, 2),
    ("botin_rapido", 2, 0),
    ("buscar_mando", 4, 0),
    ("restaurar", 2, 0),
    ("restaurar_tweaks", 2, 0),
];
pub const CUANTAS: usize = TABLA.len();

/// Con cuánta batería avisa cada valor de [`Opcion::Bateria`]; el 0 es «no».
pub const BATERIAS: [u32; 4] = [0, 10, 15, 25];
/// Cada cuántos minutos guarda cada valor de [`Opcion::CadaTanto`]; el 0 es «no».
pub const MINUTOS: [u32; 5] = [0, 5, 10, 15, 30];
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
    TABLA[..GUARDADAS].iter().enumerate().map(|(i, t)| format!("{}={}\n", t.0, valor(i))).collect()
}

pub fn de_fabrica() {
    for (v, t) in VALORES.iter().zip(TABLA) {
        v.store(t.2, Relaxed);
    }
}

/// Las órdenes vuelven a «no»: se llama al abrir la página.
pub fn soltar_ordenes() {
    VALORES[GUARDADAS..].iter().for_each(|v| v.store(0, Relaxed));
}

/// Brillo y contraste de la imagen, de -2 a 2, según dónde se ve.
pub fn imagen(en_la_tele: bool) -> [i8; 2] {
    let [brillo, contraste] = if en_la_tele {
        [Opcion::BrilloTele, Opcion::ContrasteTele]
    } else {
        [Opcion::BrilloPortatil, Opcion::ContrastePortatil]
    };
    [brillo, contraste].map(|o| valor(o as usize) as i8 - 2)
}

/// Se prende al empezar un autoguardado, también los del juego: la cuenta de los minutos vuelve a cero.
static GUARDO: AtomicBool = AtomicBool::new(false);

pub fn avisar_autoguardado() {
    GUARDO.store(true, Relaxed);
}

pub fn hubo_autoguardado() -> bool {
    GUARDO.swap(false, Relaxed)
}

/// Cuándo pedir el guardado por tiempo. Espera a que se cierre un menú, donde la pausa no molesta; si en
/// [`Reloj::PACIENCIA`] no se cerró ninguno, lo pide igual. Nunca en combate.
#[derive(Default)]
pub struct Reloj {
    ms: f32,
}

impl Reloj {
    const PACIENCIA: f32 = 3.0 * 60_000.0;

    pub fn paso(&mut self, ms: f32, minutos: u32, sale_de_un_menu: bool, combate: bool) -> bool {
        if minutos == 0 {
            self.ms = 0.0;
            return false;
        }
        self.ms += ms;
        let pasado = self.ms - minutos as f32 * 60_000.0;
        let toca = pasado >= 0.0 && !combate && (sale_de_un_menu || pasado >= Self::PACIENCIA);
        if toca {
            self.ms = 0.0;
        }
        toca
    }

    pub fn reiniciar(&mut self) {
        self.ms = 0.0;
    }
}

/// Qué autoguardado toca: el que falta o el más viejo, y desde ahí por turno. `horas`: la del archivo de cada
/// uno, `None` si no existe.
pub fn turno(horas: [Option<u64>; 3]) -> usize {
    (0..3).min_by_key(|&i| horas[i]).unwrap_or(0)
}

/// A cuál de los tres corresponde una partida, por su nombre con o sin extensión.
pub fn cual_autoguardado(nombre: &[u8]) -> Option<usize> {
    let corte = nombre.iter().position(|&c| c == b'.').unwrap_or(nombre.len());
    AUTOGUARDADOS.iter().position(|a| a.as_bytes().eq_ignore_ascii_case(&nombre[..corte]))
}

/// El juego trata como automática toda partida que empieza con «autosave».
pub const AUTOGUARDADOS: [&str; 3] = ["autosave", "autosave2", "autosave3"];

/// `true` si la clave era de éstas.
pub(crate) fn poner(clave: &str, n: u8) -> bool {
    let cual = TABLA[..GUARDADAS].iter().position(|t| t.0 == clave);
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
        assert_eq!(Opcion::RestaurarTweaks as usize, CUANTAS - 1);
        elegir(Opcion::Buscar as usize, 2);
        assert!(!escribir().contains("buscar") && !poner("restaurar", 1), "las órdenes no se guardan");
        soltar_ordenes();
        assert!(!puesta(Opcion::Buscar) && puesta(Opcion::Tactil));
        assert_eq!((imagen(false), imagen(true)), ([0; 2], [0; 2]));
        poner("brillo_tele", 4);
        poner("contraste_tele", 0);
        assert_eq!((imagen(false), imagen(true)), ([0; 2], [2, -2]));
        de_fabrica();
    }

    #[test]
    fn el_aviso_sale_una_vez_hasta_alejarse() {
        let mut u = Umbral::default();
        assert!(!u.pasa(false, true) && u.pasa(true, false) && !u.pasa(true, false));
        assert!(!u.pasa(false, false) && !u.pasa(true, false), "cerca del límite no repite");
        assert!(!u.pasa(false, true) && u.pasa(true, false));
    }

    #[test]
    fn el_guardado_por_tiempo_espera_un_menu_y_no_el_combate() {
        let mut r = Reloj::default();
        let minuto = 60_000.0;
        assert!(!r.paso(100.0 * minuto, 0, true, false), "apagado");
        assert!(!r.paso(4.0 * minuto, 5, true, false), "falta un minuto");
        assert!(!r.paso(1.5 * minuto, 5, false, false), "espera un menú");
        assert!(!r.paso(0.0, 5, true, true), "en combate no");
        assert!(r.paso(0.0, 5, true, false));
        assert!(!r.paso(7.9 * minuto, 5, false, false) && r.paso(0.2 * minuto, 5, false, false));
    }

    #[test]
    fn el_autoguardado_pisa_el_mas_viejo() {
        assert_eq!(turno([None; 3]), 0);
        assert_eq!(turno([Some(9), None, None]), 1);
        assert_eq!(turno([Some(9), Some(7), Some(8)]), 1);
        assert_eq!(cual_autoguardado(b"AutoSave.fos"), Some(0));
        assert_eq!(cual_autoguardado(b"autosave3"), Some(2));
        assert_eq!(cual_autoguardado(b"autosave2 copia.fos"), None);
        assert_eq!(cual_autoguardado(b"Save 12"), None);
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
