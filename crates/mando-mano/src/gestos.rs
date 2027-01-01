//! Lo que se hace moviendo las manos, además de apuntar: acercar y alejar el arma, mirar por la mira
//! telescópica al acercarla, golpear y agarrar. Lo corre el hilo del mando en cada lectura; el juego
//! dice qué lleva el jugador con [`publicar_arma`].

use super::acople::Acople;
use super::punta::Punta;
use super::{Angulos, Mano, Muestra, GRADO, HUECO_MS};
use crate::maneras::{self, Cruce, Culata, Pesada};
use crate::opciones::Ajustes;
use crate::sujetar::hay_persona;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, AtomicU8, Ordering::Relaxed};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Lo que se puede alejar o acercar la mano, en metros, y a cuántas unidades del juego equivale uno.
const ALCANCE: f32 = 0.25;
/// Hacia adelante se nota más; hacia atrás el arma no se tiene que meter en la cámara.
const UNIDADES: [f32; 2] = [48.0, 32.0];
const GRAVEDAD: f32 = 9.81;
/// Menos que esto es el pulso y el error del sensor, en gravedades.
const QUIETA: f32 = 0.08;
/// Quieta este tiempo, la mano se detuvo de verdad: sin esto la velocidad se acumula sola.
const DETENIDA_MS: f32 = 80.0;
/// Girando más rápido que esto (radianes por segundo) la aceleración es del giro, no de un empujón.
const GIRO_RAPIDO: f32 = 200.0 * GRADO;
/// En segundos: lo que se alisa la aceleración, lo que tarda en aprender el error del sensor (con la
/// mano casi quieta y en pleno gesto) y lo que dura la velocidad sin que nada la empuje.
const ALISAR: f32 = 0.02;
const APRENDER: [f32; 2] = [0.5, 3.0];
const DURA: f32 = 1.2;
/// Más aceleración que esto es un gesto.
const GESTO: f32 = 0.15;
/// Al frenar, la velocidad que sobra para el otro lado no cuenta hasta ser esta parte de la ida.
const REBOTE: f32 = 0.5;
/// Cerca del centro vuelve de a poco a él.
const CERCA: f32 = 0.05;

/// El arma acercada así pone la mira telescópica; la suelta más lejos, para que no parpadee.
const ACERCADA: f32 = -0.45 * ALCANCE;
const SOLTADA: f32 = -0.25 * ALCANCE;
/// Con la mira puesta la vista se mueve esta parte de lo que se mueve la mano.
const EN_LA_MIRA: f32 = 0.5;
/// Un salto así entre dos lecturas no es la mano.
const SALTO: f32 = 20.0 * GRADO;

/// Un golpe, en gravedades; lo que dura el gatillo apretado y lo que hay que esperar al siguiente.
const GOLPE: f32 = 1.8;
const APRETADO_MS: f32 = 100.0;
const ESPERA_MS: f32 = 350.0;
/// Un corte, en radianes por segundo de la punta: girar la muñeca sin moverla no cuenta.
const CORTE: f32 = 9.0;
/// Cuántas veces [`GOLPE`] o [`CORTE`] es un golpe fuerte, y cuánto se sigue midiendo para saberlo.
const FUERTE: f32 = 2.0;
const MIDIENDO_MS: f32 = 50.0;
/// Lo que hay que esperar después de uno suave y de uno fuerte.
const ESPERAS_MS: [f32; 2] = [300.0, 600.0];
/// Cuánto más con un arma de dos manos, que pesa y pega más.
const PESADA: f32 = 1.6;
/// Un tirón de la izquierda, en gravedades: con ZL, a quien está de pie lo tira al suelo.
const TIRON: f32 = 1.5;
/// Lo que hay para agarrar a quien se acaba de tirar al suelo.
const VIGENCIA_DEL_DERRIBO: Duration = Duration::from_secs(1);
/// Moviendo el arma así de rápido se está pegando: la vista no gira con la mano.
const PEGANDO: f32 = 2.0;
/// Cuánto sigue llegando lejos un arma de una mano después de eso.
const PEGANDO_MS: f32 = 250.0;

/// Lo que hay que mover la mano para tirar con toda la fuerza: gravedades y radianes por segundo.
const TIRO_FUERTE: [f32; 2] = [4.0, 14.0];
/// Con menos que esta parte no hubo gesto y la fuerza la pone el juego.
const TIRO_MINIMO: f32 = 0.12;
/// Un envión mediano también tiene que llegar lejos.
const TIRO_CURVA: f32 = 0.7;
/// Lo que tarda en olvidarse el envión, y lo que vale un tiro hasta que el arma sale de la mano.
const ENVION_MS: f32 = 150.0;
/// El dedo suelta antes que el brazo termine: lo más fuerte del envión puede venir después.
const DESPUES_MS: f32 = 220.0;
/// La mano apunta mientras está calma; echarla para atrás y tirar no cambian a dónde va.
const CALMA: f32 = 1.0;
const CALMA_MS: f32 = 200.0;
const VIGENCIA_DEL_TIRO: Duration = Duration::from_secs(3);

/// Qué lleva el jugador.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Arma {
    /// Tiene mira telescópica.
    pub con_mira: bool,
    /// Se está mirando por ella.
    pub en_la_mira: bool,
    /// Puños o cuerpo a cuerpo.
    pub de_golpe: bool,
    /// De golpe y de una sola mano (espada, cuchillo): la izquierda no pega.
    pub una_mano: bool,
    /// De golpe y de dos manos (superalmádena): la lleva la derecha y pega una sola vez.
    pub dos_manos: bool,
    /// Se lleva con una sola mano (también pistolas y arrojadizas): la izquierda puede agarrar.
    pub otra_libre: bool,
    pub arrojadiza: bool,
    /// Puños o un arma de golpe, en primera persona: pega el movimiento, sin animación.
    pub suelta: bool,
    pub guardada: bool,
    /// «Invert Y» del juego.
    pub invertida: bool,
    /// La mano no apunta con lo que lleva, o ahora no: el arma va al medio y sigue a la palanca.
    pub quieta: bool,
}

impl Arma {
    /// De fuego y de las que se sostienen con las dos manos.
    fn larga(&self) -> bool {
        !(self.guardada || self.de_golpe || self.otra_libre || self.arrojadiza)
    }
}

static ARMA: AtomicU16 = AtomicU16::new(0);
static ACOPLADAS: AtomicBool = AtomicBool::new(false);
/// Lo que queda de la dispersión con las dos manos en el arma.
const DISPERSION_ACOPLADAS: f32 = 0.6;

/// El hilo del mando, en cada lectura.
pub fn publicar_acopladas(si: bool) {
    ACOPLADAS.store(si, Relaxed);
}

/// Por cuánto se multiplica la dispersión del arma del jugador: 1 salvo con las dos manos y su opción.
pub fn dispersion() -> f32 {
    let menos = ACOPLADAS.load(Relaxed) && super::activa() && super::opciones::vigentes().dos_manos_precisa;
    if menos { DISPERSION_ACOPLADAS } else { 1.0 }
}
static AVANCE: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
/// Hay delante algo que la mano izquierda puede agarrar; el mando la quiere cerrada; el juego la cerró.
static AGARRABLE: AtomicBool = AtomicBool::new(false);
static CERRADA: AtomicBool = AtomicBool::new(false);
static AGARRANDO: AtomicBool = AtomicBool::new(false);
/// La izquierda tiró con ZL apretado; y el juego derribó a alguien con eso.
static TIRO_DE_ALGUIEN: AtomicBool = AtomicBool::new(false);
static DERRIBO: Mutex<Option<Instant>> = Mutex::new(None);
static LADEO: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
static PUNTA: AtomicU32 = AtomicU32::new(0);
static VISTA: Mutex<Angulos> = Mutex::new([0.0; 2]);

/// El juego, en cada cuadro.
pub fn publicar_arma(a: Arma) {
    let todas = [
        a.con_mira, a.en_la_mira, a.de_golpe, a.arrojadiza, a.guardada, a.invertida, a.una_mano, a.otra_libre,
        a.suelta, a.dos_manos, a.quieta,
    ];
    ARMA.store(todas.iter().rev().fold(0, |n, &si| n << 1 | u16::from(si)), Relaxed);
}

pub fn arma() -> Arma {
    let n = ARMA.load(Relaxed);
    let si = |i: u8| n >> i & 1 != 0;
    Arma {
        con_mira: si(0),
        en_la_mira: si(1),
        de_golpe: si(2),
        arrojadiza: si(3),
        guardada: si(4),
        invertida: si(5),
        una_mano: si(6),
        otra_libre: si(7),
        suelta: si(8),
        dos_manos: si(9),
        quieta: si(10),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Fuerza {
    Suave = 1,
    Fuerte,
}

static GOLPES: [AtomicU8; 2] = [const { AtomicU8::new(0) }; 2];

/// El hilo del mando: lo que pegó cada mano, la derecha primero.
pub fn publicar_golpes(manos: [Option<Fuerza>; 2]) {
    for (lugar, golpe) in GOLPES.iter().zip(manos) {
        if let Some(golpe) = golpe {
            lugar.fetch_max(golpe as u8, Relaxed);
        }
    }
}

/// El juego: los golpes que todavía no dio. Una sola vez.
pub fn tomar_golpes() -> [Option<Fuerza>; 2] {
    [0, 1].map(|i| match GOLPES[i].swap(0, Relaxed) {
        0 => None,
        1 => Some(Fuerza::Suave),
        _ => Some(Fuerza::Fuerte),
    })
}

/// Cómo se soltó una arrojadiza.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tiro {
    /// Hacia dónde, respecto de la vista.
    pub hacia: Angulos,
    /// De 0 a 1.
    pub fuerza: f32,
}

static TIRO: Mutex<Option<(Instant, Tiro)>> = Mutex::new(None);

/// El hilo del mando, al soltar el gatillo; `None` al apretarlo.
pub fn publicar_tiro(t: Option<Tiro>) {
    *TIRO.lock().unwrap_or_else(PoisonError::into_inner) = t.map(|t| (Instant::now(), t));
}

/// El juego, al salir el arma de la mano.
pub fn tiro() -> Option<Tiro> {
    let (cuando, t) = (*TIRO.lock().unwrap_or_else(PoisonError::into_inner))?;
    (cuando.elapsed() < VIGENCIA_DEL_TIRO).then_some(t)
}

/// Lo mismo, una sola vez.
pub fn tomar_tiro() -> Option<Tiro> {
    let t = tiro();
    publicar_tiro(None);
    t
}

/// El hilo del mando: cuánto adelantó cada mano, en metros, la derecha primero.
pub fn publicar_avance(manos: [f32; 2]) {
    for (lugar, v) in AVANCE.iter().zip(manos) {
        lugar.store(v.to_bits(), Relaxed);
    }
}

/// El juego: lo mismo en sus unidades, positivo hacia adelante.
pub fn avance() -> [f32; 2] {
    [0, 1].map(|i| {
        let metros = f32::from_bits(AVANCE[i].load(Relaxed));
        metros * UNIDADES[usize::from(metros < 0.0)]
    })
}

/// El juego, en cada cuadro: si con el arma en la mano hay delante algo para agarrar.
pub fn publicar_agarrable(si: bool) {
    AGARRABLE.store(si, Relaxed);
}

/// El hilo del mando: la mano izquierda cerrada (ZL) o abierta.
pub fn cerrar_izquierda(si: bool) {
    CERRADA.store(si, Relaxed);
}

/// El juego, una vez por cuadro: si hay que tocar su botón de agarrar, que agarra con un toque y
/// suelta con otro. `lleva`: ya tiene algo agarrado.
pub fn tocar_agarre(lleva: bool) -> bool {
    let cerrada = CERRADA.load(Relaxed);
    let antes = AGARRANDO.swap(cerrada, Relaxed);
    cerrada != antes && lleva == antes
}

/// El juego: si la izquierda pegó un tirón con ZL apretado. Una sola vez.
pub fn tomar_tiron() -> bool {
    TIRO_DE_ALGUIEN.swap(false, Relaxed)
}

/// El juego: `true` al derribar a alguien de un tirón, `false` cuando ya lo agarró.
pub fn publicar_derribo(si: bool) {
    *DERRIBO.lock().unwrap_or_else(PoisonError::into_inner) = si.then(Instant::now);
}

/// Si hay alguien recién derribado que la mano todavía no agarró.
pub fn derribo() -> bool {
    DERRIBO.lock().unwrap_or_else(PoisonError::into_inner).is_some_and(|t| t.elapsed() < VIGENCIA_DEL_DERRIBO)
}

/// Si lo agarrado va en la mano izquierda.
pub fn agarrando() -> bool {
    AGARRANDO.load(Relaxed)
}

/// Qué hace ZL desde que se aprieta hasta que se suelta: agarrar, o lo suyo (apuntar, cubrirse).
#[derive(Clone, Copy, Default, PartialEq)]
enum Zl {
    #[default]
    Suelto,
    Agarra,
    DelJuego,
    /// Alternando: el toque que soltó sigue apretado, y no es del juego.
    Soltando,
}

/// El hilo del mando: cuánto se ladeó cada mano, la derecha primero.
pub fn publicar_ladeo(manos: [f32; 2]) {
    for (lugar, v) in LADEO.iter().zip(manos) {
        lugar.store(v.to_bits(), Relaxed);
    }
}

pub fn ladeo() -> [f32; 2] {
    [0, 1].map(|i| f32::from_bits(LADEO[i].load(Relaxed)))
}

/// El hilo del mando: cuánto va de punta el arma de una mano ([`Punta`]).
pub fn publicar_punta(parte: f32) {
    PUNTA.store(parte.to_bits(), Relaxed);
}

pub fn punta() -> f32 {
    f32::from_bits(PUNTA.load(Relaxed))
}

/// El hilo del mando: lo que hay que girar la vista, sumado a lo que el juego todavía no tomó.
pub fn girar_vista(cuanto: Angulos) {
    if cuanto != [0.0; 2] {
        let mut v = VISTA.lock().unwrap_or_else(PoisonError::into_inner);
        *v = [v[0] + cuanto[0], v[1] + cuanto[1]];
    }
}

/// El juego: lo que falta girar. Una sola vez.
pub fn tomar_vista() -> Option<Angulos> {
    let v = std::mem::take(&mut *VISTA.lock().unwrap_or_else(PoisonError::into_inner));
    (v != [0.0; 2]).then_some(v)
}

/// La distancia, sacada de la aceleración: sirve para un gesto corto, no para medir dónde está la mano.
#[derive(Default)]
struct Avance {
    suave: f32,
    /// Lo que el sensor marca con la mano quieta.
    error: f32,
    velocidad: f32,
    /// La mayor velocidad del gesto, con su sentido.
    ida: f32,
    lugar: f32,
    quieta_ms: f32,
    /// Hubo un giro brusco: hasta que la mano se calme no se sabe cuánto fue empujón.
    girando: bool,
}

impl Avance {
    fn paso(&mut self, empuje: f32, vuelta: f32, ms: f32) -> f32 {
        let s = ms.clamp(0.0, 50.0) / 1000.0;
        if s <= 0.0 || !empuje.is_finite() {
            return self.lugar;
        }
        let parte = |tarda: f32| 1.0 - (-s / tarda).exp();
        self.suave += (empuje - self.suave) * parte(ALISAR);
        let neto = self.suave - self.error;
        self.error += neto * parte(APRENDER[usize::from(neto.abs() > GESTO)]);
        let quieta = neto.abs() < QUIETA;
        self.quieta_ms = if quieta { self.quieta_ms + ms } else { 0.0 };
        let detenida = self.quieta_ms > DETENIDA_MS;
        self.girando = vuelta > GIRO_RAPIDO * s || (self.girando && !detenida);
        if self.girando || detenida {
            self.velocidad = 0.0;
            self.ida = 0.0;
        } else {
            if !quieta {
                self.velocidad += neto * GRAVEDAD * s;
            }
            self.velocidad *= (-s / DURA).exp();
        }
        let vuelve = self.velocidad * self.ida < 0.0;
        if vuelve && self.velocidad.abs() > REBOTE * self.ida.abs() || !vuelve && self.velocidad.abs() > self.ida.abs() {
            self.ida = self.velocidad;
        }
        if self.velocidad * self.ida > 0.0 {
            self.lugar += self.velocidad * s;
        }
        if self.lugar.abs() > ALCANCE {
            self.lugar = self.lugar.clamp(-ALCANCE, ALCANCE);
            self.velocidad = 0.0;
        }
        if detenida && self.lugar.abs() < CERCA {
            self.lugar *= (-s).exp();
        }
        self.lugar
    }
}

#[derive(Default)]
struct Golpe {
    apretado: f32,
    espera: f32,
}

impl Golpe {
    /// `envion`: 1 es lo mínimo para pegar.
    fn paso(&mut self, envion: f32, permitido: bool, ms: f32) -> bool {
        self.apretado -= ms;
        self.espera -= ms;
        if permitido && self.espera <= 0.0 && envion > 1.0 {
            self.apretado = APRETADO_MS;
            self.espera = ESPERA_MS;
        }
        self.apretado > 0.0
    }
}

/// El golpe de un arma suelta: se mide un momento más para saber si es fuerte.
#[derive(Default)]
struct Pegada {
    pico: f32,
    midiendo: f32,
    espera: f32,
}

impl Pegada {
    /// `envion`: 1 es lo mínimo para pegar. `peso`: cuántas veces más hay que esperar al siguiente.
    fn paso(&mut self, envion: f32, permitido: bool, peso: f32, ms: f32) -> Option<Fuerza> {
        self.espera -= ms;
        if !permitido {
            self.midiendo = 0.0;
            return None;
        }
        if self.midiendo <= 0.0 {
            if self.espera <= 0.0 && envion > 1.0 {
                (self.pico, self.midiendo) = (envion, MIDIENDO_MS);
            }
            return None;
        }
        self.pico = self.pico.max(envion);
        self.midiendo -= ms;
        if self.midiendo > 0.0 {
            return None;
        }
        let fuerza = if self.pico >= FUERTE { Fuerza::Fuerte } else { Fuerza::Suave };
        self.espera = ESPERAS_MS[fuerza as usize - 1] * peso;
        Some(fuerza)
    }
}

/// Lo que se movió la punta entre dos lecturas, en radianes por segundo.
fn rapidez(antes: Angulos, ahora: Angulos, ms: f32) -> f32 {
    let [giro, cabeceo] = [ahora[0] - antes[0], ahora[1] - antes[1]];
    let d = (giro * ahora[1].cos()).hypot(cabeceo);
    // Mirando para atrás el giro salta de un lado al otro.
    if ms <= 0.0 || d > 1.0 { 0.0 } else { d * 1000.0 / ms }
}

/// Lo que sale de una lectura de una mano.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pasada {
    /// Hacia dónde va el arma; `None` con la mira puesta: ahí la mano mueve la vista.
    pub mano: Option<Angulos>,
    pub ladeo: f32,
    pub avance: f32,
    pub camara: Angulos,
    /// Para [`girar_vista`].
    pub vista: Angulos,
    /// Los botones que la mano aprieta sola.
    pub mirar: bool,
    pub golpear: bool,
    /// Para [`publicar_golpes`] y [`publicar_tiro`].
    pub golpe: Option<Fuerza>,
    pub tiro: Option<Tiro>,
    pub centrada: bool,
    /// Las dos manos sostienen el arma. Para [`publicar_acopladas`].
    pub acopladas: bool,
    /// Para [`maneras::publicar_culatazo`].
    pub culatazo: bool,
    /// Para [`publicar_punta`].
    pub punta: f32,
}

/// La mano derecha entera.
#[derive(Default)]
pub struct Derecha {
    mano: Mano,
    avance: Avance,
    golpe: Golpe,
    pegada: Pegada,
    gatillo: bool,
    apretado: bool,
    envion: f32,
    /// Lo que queda para seguir midiendo después de soltar, y lo más fuerte que ya se avisó.
    midiendo: f32,
    avisado: f32,
    /// A dónde apuntaba la mano antes del envión, y cuánto lleva calma.
    blanco: Angulos,
    calma: f32,
    acercada: bool,
    en_la_mira: bool,
    puesta: Angulos,
    cruda: Angulos,
    por_girar: Angulos,
    /// La izquierda, si pide sostener el arma, y cómo van juntas.
    otra: Option<Muestra>,
    acople: Acople,
    pesada: Pesada,
    cruce: Cruce,
    culata: Culata,
    punta: Punta,
    /// Lo que queda del golpe de un arma de una mano.
    pegando: f32,
    ajustes: Ajustes,
}

impl Derecha {
    pub fn soltar(&mut self) {
        *self = Self {
            mano: std::mem::take(&mut self.mano),
            gatillo: self.gatillo,
            ajustes: self.ajustes,
            ..Self::default()
        };
        self.mano.soltar();
    }

    pub fn traspuesta(&self) -> bool {
        self.mano.traspuesta()
    }

    pub fn poner_sensibilidad(&mut self, por_grado: f32) {
        self.mano.poner_sensibilidad(por_grado);
    }

    /// Duran hasta que se cambien.
    pub fn poner_ajustes(&mut self, ajustes: Ajustes) {
        self.ajustes = ajustes;
        self.mano.poner_ajustes(ajustes);
    }

    /// Si ZR está apretado de verdad, antes de cada [`paso`](Self::paso).
    pub fn poner_gatillo(&mut self, apretado: bool) {
        self.gatillo = apretado;
    }

    /// La mano izquierda mientras se mantiene ZL para el juego, antes de cada [`paso`](Self::paso).
    pub fn poner_otra(&mut self, otra: Option<Muestra>) {
        self.otra = otra;
    }

    /// Un arma de golpe de dos manos que llevan los dos mandos.
    fn de_dos(&self, arma: Arma) -> bool {
        self.ajustes.mazo && arma.dos_manos && arma.suelta && !arma.guardada
    }

    /// Lo que la izquierda corrió el apuntado en esta lectura.
    fn acoplar(&mut self, muestra: &Muestra, ms: f32, arma: Arma) -> Angulos {
        // Sin centro todavía no se sabe cómo vienen los ejes.
        let otra = self
            .otra
            .filter(|o| {
                let pedida = self.ajustes.dos_manos && arma.larga() || self.de_dos(arma);
                pedida && self.mano.centro.is_some() && o.sirve()
            });
        if self.de_dos(arma) {
            // Nada que soltar y volver a pedir: se unen solas en cuanto vuelven a estar a la par.
            self.acople.perdonar();
        }
        let manos = otra.map(|o| [self.mano.al_mundo(muestra), self.mano.al_mundo(&o)]);
        let corrio = self.acople.paso(manos, ms);
        self.mano.poner_otra(self.acople.suma(), self.acople.acopladas());
        corrio
    }

    /// El envión con que se suelta una arrojadiza, de 0 a 1. Sale al soltar el gatillo y otra vez cada vez
    /// que en lo que sigue del movimiento resulta más fuerte.
    fn soltada(&mut self, sacudida: f32, rapidez: f32, permitido: bool, ms: f32) -> Option<f32> {
        let antes = std::mem::replace(&mut self.apretado, self.gatillo && permitido);
        if self.apretado {
            (self.midiendo, self.avisado) = (DESPUES_MS, TIRO_MINIMO);
        } else if !antes {
            self.midiendo = (self.midiendo - ms).max(0.0);
        }
        if !permitido || !self.apretado && self.midiendo <= 0.0 {
            (self.envion, self.midiendo) = (0.0, 0.0);
            return None;
        }
        let ahora = (sacudida / TIRO_FUERTE[0]).max(rapidez / TIRO_FUERTE[1]).min(1.0);
        self.envion = ahora.max(self.envion * (-ms / ENVION_MS).exp());
        if self.apretado || self.envion <= self.avisado {
            return None;
        }
        self.avisado = self.envion;
        Some((self.envion.powf(TIRO_CURVA) * self.ajustes.alcance_del_tiro()).min(1.0))
    }

    /// A dónde va lo que se lanza: a donde la mano apuntaba al apretar el gatillo o, después, la última vez
    /// que se quedó calma.
    fn apuntar_el_tiro(&mut self, mano: Angulos, rapidez: f32, ms: f32) {
        self.calma = if rapidez < CALMA { self.calma + ms } else { 0.0 };
        if self.gatillo && (!self.apretado || self.calma >= CALMA_MS) {
            self.blanco = mano;
        }
    }

    pub fn paso(&mut self, muestra: &Muestra, ms: f32, recentrar: bool, arma: Arma) -> Option<Pasada> {
        if recentrar || ms > HUECO_MS {
            self.soltar();
        }
        // Quieta es como en la mira, pero la mano tampoco mueve la vista.
        let en_la_mira = arma.en_la_mira || arma.quieta;
        let cambio = en_la_mira != self.en_la_mira;
        if cambio {
            self.en_la_mira = en_la_mira;
            // La vista toma el lugar del arma, y al salir el arma vuelve al medio: en los dos casos
            // se sigue apuntando a lo mismo.
            if self.en_la_mira {
                self.por_girar = self.puesta;
            }
            self.mano.soltar_apuntado();
            self.acople.recentrar();
        }
        let antes = self.mano.alcance_de_mas;
        self.mano.poner_amplio(arma.suelta || arma.arrojadiza);
        self.pegando = (self.pegando - ms).max(0.0);
        if arma.suelta && arma.una_mano {
            self.mano.poner_amplio_al_pegar(antes, self.pegando > 0.0, ms);
        }
        let corrio = self.acoplar(muestra, ms, arma);
        let s = self.mano.paso(muestra, ms, false)?;
        let avance = self.avance.paso(s.empuje, s.vuelta, ms);
        let avance = if self.ajustes.avance { avance } else { 0.0 };
        let dureza = self.ajustes.dureza();
        self.acercada =
            !arma.guardada && arma.con_mira && avance < if self.acercada { SOLTADA } else { ACERCADA };
        let golpear = self.golpe.paso(
            s.sacudida / GOLPE / dureza,
            self.ajustes.golpes && !arma.guardada && arma.de_golpe && !arma.suelta,
            ms,
        );
        let antes = std::mem::replace(&mut self.cruda, s.cruda);
        let rapidez = if s.centrada { 0.0 } else { rapidez(antes, s.cruda, ms) };
        // Con los puños cuenta el empujón; con un arma, también la punta.
        let corte = if arma.una_mano || arma.dos_manos { rapidez / CORTE } else { 0.0 };
        // A dos manos vale la que más empuja: una suele hacer de eje.
        let otra = self.otra.filter(|_| self.acople.acopladas() && self.de_dos(arma));
        let sacudida = otra.map_or(s.sacudida, |o| s.sacudida.max(o.sacudida()));
        let golpe = self.pegada.paso(
            (sacudida / GOLPE).max(corte) / dureza,
            self.ajustes.golpes && arma.suelta && !arma.guardada && !self.gatillo,
            if arma.dos_manos { PESADA } else { 1.0 },
            ms,
        );
        self.apuntar_el_tiro(s.mano, rapidez, ms);
        let tiro = self.soltada(s.sacudida, rapidez, arma.arrojadiza && !arma.guardada, ms).map(|fuerza| {
            // Para arriba vale; para abajo no, que caería a los pies.
            Tiro { hacia: [self.blanco[0], self.blanco[1].min(0.0)], fuerza }
        });
        let pegando = (arma.suelta || arma.arrojadiza) && rapidez > PEGANDO;
        if pegando || golpe.is_some() {
            self.pegando = PEGANDO_MS;
        }
        let punta = if self.ajustes.apunialar && arma.suelta && arma.una_mano && !(arma.guardada || s.centrada) {
            self.punta.paso(s.cruda[1], s.empuje, s.sacudida, rapidez, ms)
        } else {
            self.punta = Punta::default();
            0.0
        };
        let cubre = self.cruce.paso(
            s.cruda,
            rapidez,
            self.ajustes.bloquear
                && arma.suelta
                && (arma.una_mano || arma.dos_manos)
                && !(arma.guardada || arma.quieta || self.gatillo),
            ms,
        );
        let de_fuego = !(arma.guardada || arma.de_golpe || arma.arrojadiza || arma.quieta);
        let culatazo = self.culata.paso(
            s.empuje,
            self.ajustes.culatazo && de_fuego && !(self.en_la_mira || self.gatillo || s.centrada),
            dureza,
            ms,
        );
        let pesa = self.ajustes.peso && !(arma.guardada || arma.arrojadiza || self.en_la_mira);
        let mano = self.pesada.paso(s.mano, pesa.then(maneras::peso), self.acople.acopladas(), ms);
        let mut pasada = Pasada {
            mano: Some(mano),
            ladeo: s.ladeo,
            avance,
            camara: if pegando || cubre { [0.0; 2] } else { s.camara },
            mirar: self.acercada || cubre,
            golpear,
            golpe,
            tiro: tiro.map(|t| if self.en_la_mira { Tiro { hacia: [0.0; 2], ..t } } else { t }),
            centrada: s.centrada,
            acopladas: self.acople.acopladas(),
            vista: [0.0; 2],
            culatazo,
            punta,
        };
        if self.en_la_mira {
            if !cambio && !arma.quieta {
                let vertical = self.ajustes.vertical();
                for (i, por) in [1.0, vertical].into_iter().enumerate() {
                    let d = s.cruda[i] - antes[i];
                    if d.abs() < SALTO {
                        self.por_girar[i] += (d + corrio[i]) * por * EN_LA_MIRA * self.mano.por_grado();
                    }
                }
            }
            // De a poco: es el filtro del pulso.
            let calma = if self.acople.acopladas() { super::FIRMEZA } else { 1.0 };
            let parte = 1.0 - 0.8f32.powf((ms / (super::PASO_MS * calma)).max(0.0));
            pasada.vista = self.por_girar.map(|v| v * parte);
            self.por_girar = self.por_girar.map(|v| v * (1.0 - parte));
            pasada.mano = None;
            pasada.camara = [0.0; 2];
        }
        self.puesta = mano;
        Some(pasada)
    }
}

/// La mano izquierda: pega con los puños y los guantes, va con la derecha en un arma de dos manos y, si
/// está libre, se mueve sola y agarra.
#[derive(Default)]
pub struct Izquierda {
    mano: Mano,
    avance: Avance,
    golpe: Golpe,
    pegada: Pegada,
    zl: Zl,
    agarraba: bool,
    /// ZL en la lectura anterior.
    apretado: bool,
    /// Lo que falta para que cuente otro tirón.
    descanso: f32,
    ajustes: Ajustes,
}

impl Izquierda {
    pub fn soltar(&mut self) {
        self.mano.soltar();
        self.avance = Avance::default();
        self.golpe = Golpe::default();
        self.pegada = Pegada::default();
    }

    pub fn poner_sensibilidad(&mut self, por_grado: f32) {
        self.mano.poner_sensibilidad(por_grado);
    }

    /// Duran hasta que se cambien.
    pub fn poner_ajustes(&mut self, ajustes: Ajustes) {
        self.ajustes = ajustes;
        self.mano.poner_ajustes(ajustes);
    }

    /// Si ZL agarra. Se decide al apretarlo, para que no cambie en el medio; el arma guardada no usa ZL.
    pub fn agarra(&mut self, zl: bool, arma: Arma) -> bool {
        let toque = !std::mem::replace(&mut self.apretado, zl) && zl;
        let sigue = self.zl == Zl::Agarra && self.ajustes.alternar && (arma.guardada || arma.otra_libre);
        self.zl = match self.zl {
            Zl::Agarra if sigue && !toque => Zl::Agarra,
            Zl::Agarra if sigue => Zl::Soltando,
            Zl::Soltando if zl => Zl::Soltando,
            _ if !zl => Zl::Suelto,
            Zl::Agarra => Zl::Agarra,
            _ if arma.guardada => Zl::Agarra,
            // Apuntaba o se cubría, y con el tirón derribó a alguien: ahora lo lleva.
            Zl::DelJuego if arma.otra_libre && derribo() => Zl::Agarra,
            Zl::Suelto if arma.otra_libre && (AGARRABLE.load(Relaxed) || hay_persona()) => Zl::Agarra,
            _ => Zl::DelJuego,
        };
        self.zl == Zl::Agarra
    }

    /// Si lo que se aprieta en ZL es para agarrar o soltar, y no para el juego.
    pub fn usa_zl(&self) -> bool {
        matches!(self.zl, Zl::Agarra | Zl::Soltando)
    }

    /// Un solo tirón por vez, aunque la mano siga sacudiéndose.
    fn tironear(&mut self, muestra: &Muestra, ms: f32, arma: Arma) {
        self.descanso -= ms;
        if !self.apretado || !(arma.guardada || arma.otra_libre) {
            TIRO_DE_ALGUIEN.store(false, Relaxed);
        } else if self.descanso <= 0.0 && muestra.sacudida() > TIRON * self.ajustes.dureza() {
            self.descanso = ESPERA_MS;
            TIRO_DE_ALGUIEN.store(true, Relaxed);
        }
    }

    /// Mientras [`agarra`](Self::agarra) cuenta con cualquier arma, y el centro es donde se cerró.
    pub fn paso(&mut self, muestra: &Muestra, ms: f32, recentrar: bool, arma: Arma) -> Option<Pasada> {
        let agarra = self.zl == Zl::Agarra;
        self.tironear(muestra, ms, arma);
        if std::mem::replace(&mut self.agarraba, agarra) != agarra || ms > HUECO_MS {
            self.soltar();
        }
        let libre = arma.una_mano && arma.suelta;
        // Con un arma de dos manos pega la derecha: las dos se mueven juntas y contaría doble.
        let acompana = arma.una_mano && !libre || arma.dos_manos && arma.suelta;
        if !agarra && (arma.guardada || !arma.de_golpe || acompana) {
            self.soltar();
            return None;
        }
        self.mano.poner_amplio(arma.suelta && !agarra);
        let s = self.mano.paso(muestra, ms, recentrar)?;
        let Ajustes { avance, golpes, .. } = self.ajustes;
        let envion = s.sacudida / GOLPE / self.ajustes.dureza();
        Some(Pasada {
            mano: Some(s.mano),
            ladeo: s.ladeo,
            avance: if avance && (agarra || arma.suelta) {
                self.avance.paso(s.empuje, s.vuelta, ms)
            } else {
                0.0
            },
            golpear: self.golpe.paso(envion, golpes && !agarra && !arma.suelta, ms),
            golpe: self.pegada.paso(envion, golpes && arma.suelta && !libre && !agarra, 1.0, ms),
            ..Pasada::default()
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const UNO: super::super::Mat3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

    /// Los avisos al juego son de todo el proceso: las pruebas que usan la mano izquierda van de a una.
    fn de_a_una() -> std::sync::MutexGuard<'static, ()> {
        static TURNO: Mutex<()> = Mutex::new(());
        TURNO.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// El mando derecho, empujado con `g` gravedades.
    fn empujada(g: f32) -> Muestra {
        Muestra { direccion: UNO, aceleracion: [0.0, -g, -1.0] }
    }

    fn girada(giro: f32) -> Muestra {
        let (s, c) = giro.sin_cos();
        Muestra { direccion: [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]], aceleracion: [0.0, 0.0, -1.0] }
    }

    /// Un gesto: arranca, frena y se queda quieto.
    fn gesto(d: &mut Derecha, g: f32, arma: Arma) -> Pasada {
        for g in [g, -g] {
            for _ in 0..20 {
                d.paso(&empujada(g), 10.0, false, arma);
            }
        }
        let mut p = Pasada::default();
        for _ in 0..30 {
            p = d.paso(&empujada(0.0), 10.0, false, arma).unwrap();
        }
        p
    }

    /// Los dos Joy-Con, cada uno con su giro y su cabeceo en grados.
    fn apuntada(giro: f32, abajo: f32) -> Muestra {
        let al_mundo = super::super::rotacion([giro * GRADO, abajo * GRADO]);
        let direccion = super::super::traspuesta(al_mundo);
        Muestra { direccion, aceleracion: super::super::aplicar_a(direccion, [0.0, 0.0, -1.0]) }
    }

    fn con_dos_manos() -> Derecha {
        let mut d = Derecha::default();
        d.poner_ajustes(Ajustes { dos_manos: true, girar: false, ..Ajustes::DE_FABRICA });
        d
    }

    /// `n` lecturas iguales; da la última.
    fn quietas(d: &mut Derecha, derecha: Muestra, otra: Option<Muestra>, arma: Arma, n: usize) -> Pasada {
        let mut p = Pasada::default();
        for _ in 0..n {
            d.poner_otra(otra);
            p = d.paso(&derecha, 10.0, false, arma).unwrap();
        }
        p
    }

    #[test]
    fn las_dos_manos_se_acoplan_sin_salto_y_el_arma_va_al_medio() {
        let larga = Arma::default();
        let mut d = con_dos_manos();
        quietas(&mut d, apuntada(0.0, 0.0), None, larga, 5);
        let antes = quietas(&mut d, apuntada(8.0, 2.0), None, larga, 200).mano.unwrap();
        // El frente del izquierdo no es el del derecho.
        let p = quietas(&mut d, apuntada(8.0, 2.0), Some(apuntada(120.0, 10.0)), larga, 200);
        let junta = p.mano.unwrap();
        assert!(p.acopladas);
        assert!((0..2).all(|i| (junta[i] - antes[i]).abs() < 0.01 * GRADO), "{antes:?} {junta:?}");
        // La izquierda sola lleva el arma la mitad de lo que gira.
        let p = quietas(&mut d, apuntada(8.0, 2.0), Some(apuntada(128.0, 10.0)), larga, 300).mano.unwrap();
        assert!((p[0] - antes[0] - 4.0 * GRADO).abs() < 0.1 * GRADO, "{p:?}");
        // Las dos juntas, lo mismo que una sola.
        let p = quietas(&mut d, apuntada(12.0, 2.0), Some(apuntada(124.0, 10.0)), larga, 300).mano.unwrap();
        assert!((p[0] - antes[0] - 4.0 * GRADO).abs() < 0.1 * GRADO, "{p:?}");
        // Al soltar vuelve sola, de a poco.
        quietas(&mut d, apuntada(8.0, 2.0), Some(apuntada(128.0, 10.0)), larga, 300);
        let p = quietas(&mut d, apuntada(8.0, 2.0), None, larga, 1);
        assert!(!p.acopladas && p.mano.unwrap()[0] - antes[0] > 3.0 * GRADO, "{p:?}");
        let p = quietas(&mut d, apuntada(8.0, 2.0), None, larga, 300).mano.unwrap();
        assert!((p[0] - antes[0]).abs() < 0.1 * GRADO, "{p:?}");
    }

    #[test]
    fn separadas_se_desacoplan_hasta_volver_a_pedirlo() {
        let larga = Arma::default();
        let mut d = con_dos_manos();
        let quieta = apuntada(0.0, 0.0);
        // Con la izquierda colgando no se acoplan, y al levantarla sí.
        assert!(!quietas(&mut d, quieta, Some(apuntada(0.0, 60.0)), larga, 20).acopladas);
        assert!(quietas(&mut d, quieta, Some(quieta), larga, 5).acopladas);
        assert!(quietas(&mut d, quieta, Some(apuntada(30.0, 0.0)), larga, 5).acopladas);
        assert!(!quietas(&mut d, quieta, Some(apuntada(40.0, 0.0)), larga, 5).acopladas);
        assert!(!quietas(&mut d, quieta, Some(quieta), larga, 50).acopladas);
        quietas(&mut d, quieta, None, larga, 1);
        assert!(quietas(&mut d, quieta, Some(quieta), larga, 5).acopladas);
        // Con la mira cambia quién se mueve, y siguen juntas.
        let mira = Arma { en_la_mira: true, ..larga };
        assert!(quietas(&mut d, quieta, Some(quieta), mira, 5).acopladas);
    }

    #[test]
    fn solo_un_arma_larga_y_con_la_opcion_se_sostiene_con_las_dos() {
        let otra = Some(apuntada(6.0, 0.0));
        for arma in [
            Arma { guardada: true, ..Arma::default() },
            Arma { de_golpe: true, ..Arma::default() },
            Arma { otra_libre: true, ..Arma::default() },
            Arma { arrojadiza: true, ..Arma::default() },
        ] {
            assert!(!quietas(&mut con_dos_manos(), apuntada(0.0, 0.0), otra, arma, 20).acopladas, "{arma:?}");
        }
        // Apagada, la izquierda no cambia nada.
        let (mut sola, mut con_otra) = (Derecha::default(), Derecha::default());
        for i in 0..200 {
            let derecha = apuntada((i as f32 * 0.07).sin() * 15.0, (i as f32 * 0.05).cos() * 9.0);
            let a = quietas(&mut sola, derecha, None, Arma::default(), 1);
            assert_eq!(a, quietas(&mut con_otra, derecha, otra, Arma::default(), 1));
        }
    }

    #[test]
    fn con_la_mira_las_dos_mueven_la_vista_y_soltar_no_la_corre() {
        let mira = Arma { en_la_mira: true, ..Arma::default() };
        let mut d = con_dos_manos();
        let quieta = apuntada(0.0, 0.0);
        quietas(&mut d, quieta, Some(quieta), mira, 10);
        let mut girada = |izquierda: Option<Muestra>| -> f32 {
            (0..200).map(|_| quietas(&mut d, quieta, izquierda, mira, 1).vista[0]).sum()
        };
        let va = girada(Some(apuntada(4.0, 0.0)));
        assert!((va - 2.0 * GRADO * EN_LA_MIRA).abs() < 0.01 * GRADO, "{va}");
        assert!(girada(None).abs() < 0.01 * GRADO);
    }

    #[test]
    fn con_las_dos_manos_tiembla_menos() {
        let tiembla = |juntas: bool| {
            let mut d = con_dos_manos();
            let (mut hasta, mut desde) = (f32::MIN, f32::MAX);
            for i in 0..600 {
                let t = i as f32 * 0.01 * std::f32::consts::TAU;
                let derecha = apuntada(6.0 + 0.6 * (t * 9.0).sin(), 0.0);
                let otra = juntas.then(|| apuntada(0.6 * (t * 7.0).sin(), 0.0));
                let derecha = if i == 0 { apuntada(0.0, 0.0) } else { derecha };
                let mano = quietas(&mut d, derecha, otra, Arma::default(), 1).mano.unwrap()[0];
                if i > 300 {
                    (hasta, desde) = (hasta.max(mano), desde.min(mano));
                }
            }
            hasta - desde
        };
        let (una, dos) = (tiembla(false), tiembla(true));
        assert!(dos < una * 0.6, "{una} {dos}");
    }

    #[test]
    fn acercar_y_alejar_se_queda_donde_se_dejo() {
        let mut d = Derecha::default();
        let lejos = gesto(&mut d, 0.4, Arma::default()).avance;
        assert!((0.12..=0.2).contains(&lejos), "{lejos}");
        for _ in 0..500 {
            d.paso(&empujada(0.02), 10.0, false, Arma::default());
        }
        let despues = d.paso(&empujada(0.0), 10.0, false, Arma::default()).unwrap().avance;
        assert!((despues - lejos).abs() < 1e-3, "el ruido no la mueve");
        assert!(gesto(&mut d, -0.4, Arma::default()).avance.abs() < 0.05);
        gesto(&mut d, -2.0, Arma::default());
        assert!(d.avance.lugar >= -ALCANCE, "tiene tope");
        assert_eq!(d.paso(&empujada(0.0), 10.0, true, Arma::default()).unwrap().avance, 0.0);
    }

    /// El pulso de una mano real y el error del sensor, en gravedades.
    fn pulso(i: usize) -> f32 {
        let t = i as f32 * 0.01;
        0.05 + 0.03 * (t * 9.0 * std::f32::consts::TAU).sin() + 0.015 * (t * 3.1 * std::f32::consts::TAU).sin()
    }

    #[test]
    fn con_el_pulso_de_la_mano_no_se_corre_sola_y_el_empujon_se_nota() {
        for error in [1.0, -1.0, 2.0] {
            let mut a = Avance::default();
            for i in 0..3000 {
                let v = a.paso(error * pulso(i), 0.0, 10.0);
                assert!(v.abs() < 0.03, "quieta {error} {i}: {v}");
            }
            let antes = a.lugar;
            // Un empujón de 15 cm en medio segundo, y después quieta.
            for i in 0..150 {
                let g = if i < 50 { 0.385 * (i as f32 * 0.02 * std::f32::consts::TAU).sin() } else { 0.0 };
                a.paso(error * pulso(i) + g, 0.0, 10.0);
            }
            let fue = a.lugar - antes;
            assert!((0.07..=0.2).contains(&fue), "empujón {error}: {fue}");
            for i in 0..1000 {
                a.paso(error * pulso(i), 0.0, 10.0);
            }
            assert!((a.lugar - antes - fue).abs() < 0.03, "se queda {error}: {}", a.lugar - antes);
        }
    }

    #[test]
    fn un_giro_brusco_en_medio_del_empujon_no_la_manda_al_reves() {
        let mut a = Avance::default();
        for i in 0..100 {
            let g = if i < 20 { 0.4 } else if i < 40 { -0.4 } else { 0.0 };
            let vuelta = if (12..18).contains(&i) { 4.0 * GRADO } else { 0.0 };
            a.paso(g, vuelta, 10.0);
        }
        assert!(a.lugar > 0.0, "{}", a.lugar);
    }

    #[test]
    fn solo_un_arma_con_mira_la_pone_al_acercarla() {
        let con_mira = Arma { con_mira: true, ..Arma::default() };
        for (arma, espera) in [
            (con_mira, true),
            (Arma::default(), false),
            (Arma { guardada: true, ..con_mira }, false),
        ] {
            let mut d = Derecha::default();
            assert_eq!(gesto(&mut d, -0.4, arma).mirar, espera);
        }
    }

    /// Quieta a un costado se queda donde se ve; al pegar llega más lejos y después vuelve.
    #[test]
    fn el_arma_de_una_mano_llega_lejos_solo_al_pegar() {
        use crate::LIMITE;
        let cuchillo = Arma { de_golpe: true, una_mano: true, suelta: true, ..Arma::default() };
        let mut d = Derecha::default();
        d.paso(&girada(0.0), 10.0, false, cuchillo);
        let mut quieta = |n: usize| {
            (0..n).map(|_| d.paso(&girada(50.0 * GRADO), 10.0, false, cuchillo).unwrap().mano.unwrap()[0])
                .fold([0.0f32, 0.0], |[mas, _], v| [mas.max(v), v])
        };
        let [mas, al_final] = quieta(150);
        assert!(mas > LIMITE[0] * 1.3, "{mas}");
        assert!((al_final - LIMITE[0]).abs() < 0.01, "{al_final}");
    }

    #[test]
    fn con_la_mira_puesta_la_mano_mueve_la_vista() {
        let mut d = Derecha::default();
        for _ in 0..200 {
            d.paso(&girada(0.0), 10.0, false, Arma::default());
        }
        d.puesta = [0.2, 0.0];
        let en_mira = Arma { con_mira: true, en_la_mira: true, ..Arma::default() };
        let mut suma = 0.0;
        for _ in 0..200 {
            let p = d.paso(&girada(0.0), 10.0, false, en_mira).unwrap();
            assert_eq!((p.mano, p.camara), (None, [0.0; 2]));
            suma += p.vista[0];
        }
        assert!((suma - 0.2).abs() < 1e-3, "la vista va adonde apuntaba el arma: {suma}");
        for i in 0..200 {
            suma += d.paso(&girada(0.001 * i.min(100) as f32), 10.0, false, en_mira).unwrap().vista[0];
        }
        assert!((suma - 0.25).abs() < 2e-3, "y sigue a la mano a la mitad: {suma}");
        let fuera = d.paso(&girada(0.1), 10.0, false, Arma::default()).unwrap();
        assert_eq!((fuera.mano, fuera.vista), (Some([0.0; 2]), [0.0; 2]));
    }

    #[test]
    fn un_arma_de_dos_manos_pega_con_la_derecha_y_tarda_mas() {
        let _turno = de_a_una();
        let una = Arma { de_golpe: true, una_mano: true, suelta: true, ..Arma::default() };
        let dos = Arma { de_golpe: true, dos_manos: true, suelta: true, ..Arma::default() };
        // Sacudiendo sin parar.
        let golpes = |arma| {
            let mut d = Derecha::default();
            (0..300).filter_map(|_| d.paso(&empujada(2.5), 10.0, false, arma).unwrap().golpe).count()
        };
        assert!(golpes(dos) > 1 && golpes(dos) < golpes(una), "{} {}", golpes(dos), golpes(una));
        let mut d = Derecha::default();
        assert!((0..30).all(|_| !d.paso(&empujada(2.5), 10.0, false, dos).unwrap().golpear), "sin gatillo");
        // Un corte sin empujón también cuenta.
        let mut d = Derecha::default();
        d.paso(&girada(0.0), 16.0, false, dos);
        assert!((1..20).any(|i| d.paso(&girada(i as f32 * 0.25), 16.0, false, dos).unwrap().golpe.is_some()));
        let mut i = Izquierda::default();
        assert!((0..30).all(|_| i.paso(&empujada(2.5), 10.0, false, dos).is_none()), "no cuenta doble");
        // En tercera persona, como antes: aprieta el gatillo.
        let lejos = Arma { suelta: false, ..dos };
        assert!((0..30).any(|_| i.paso(&empujada(2.5), 10.0, false, lejos).is_some_and(|p| p.golpear)));
    }

    #[test]
    fn un_golpe_es_un_solo_toque_y_solo_con_armas_de_golpe() {
        let _turno = de_a_una();
        let punos = Arma { de_golpe: true, ..Arma::default() };
        let mut d = Derecha::default();
        let apretados = (0..30).filter(|_| d.paso(&empujada(2.5), 10.0, false, punos).unwrap().golpear).count();
        assert_eq!(apretados, 10);
        assert!(!Derecha::default().paso(&empujada(2.5), 10.0, false, Arma::default()).unwrap().golpear);
        let mut i = Izquierda::default();
        assert!(i.paso(&empujada(2.5), 10.0, false, punos).unwrap().golpear);
        assert!(i.paso(&empujada(2.5), 10.0, false, Arma { arrojadiza: true, ..Arma::default() }).is_none());
    }

    #[test]
    fn con_una_espada_solo_pega_la_derecha() {
        let _turno = de_a_una();
        let espada = Arma { de_golpe: true, una_mano: true, ..Arma::default() };
        assert!(Derecha::default().paso(&empujada(2.5), 10.0, false, espada).unwrap().golpear);
        assert!(Izquierda::default().paso(&empujada(2.5), 10.0, false, espada).is_none());
    }

    #[test]
    fn con_una_espada_la_mano_libre_se_mueve_y_no_pega() {
        let _turno = de_a_una();
        let espada = Arma { de_golpe: true, una_mano: true, suelta: true, ..Arma::default() };
        let mut i = Izquierda::default();
        i.paso(&girada(0.0), 10.0, false, espada);
        for _ in 0..200 {
            i.paso(&girada(0.3), 10.0, false, espada);
        }
        assert!(i.paso(&girada(0.3), 10.0, false, espada).unwrap().mano.unwrap()[0].abs() > 0.1);
        for _ in 0..40 {
            let p = i.paso(&empujada(4.0), 10.0, false, espada).unwrap();
            assert!(!p.golpear && p.golpe.is_none());
        }
    }

    #[test]
    fn con_el_arma_guardada_zl_agarra_y_la_izquierda_lo_lleva() {
        let _turno = de_a_una();
        let (guardada, espada) = (
            Arma { guardada: true, ..Arma::default() },
            Arma { de_golpe: true, una_mano: true, ..Arma::default() },
        );
        let mut i = Izquierda::default();
        assert!(!i.agarra(false, guardada) && i.paso(&girada(0.5), 10.0, false, guardada).is_none());
        assert!(i.agarra(true, guardada));
        assert_eq!(i.paso(&girada(0.5), 10.0, false, guardada).unwrap().mano, Some([0.0; 2]), "el centro es donde se cerró");
        for _ in 0..200 {
            i.paso(&girada(0.7), 10.0, false, guardada);
        }
        assert!(i.agarra(true, espada), "sacar un arma no lo suelta");
        let p = i.paso(&girada(0.7), 10.0, false, espada).unwrap();
        assert!(p.mano.unwrap()[0].abs() > 0.1, "{p:?}");
        assert!(!i.paso(&empujada(2.5), 10.0, false, espada).unwrap().golpear, "llevando algo no pega");
        assert!(!i.agarra(false, espada) && i.paso(&girada(0.7), 10.0, false, espada).is_none());
    }

    /// La única que toca el estado compartido.
    #[test]
    fn lo_compartido_llega_entero() {
        let _turno = de_a_una();
        let pistola = Arma { otra_libre: true, ..Arma::default() };
        let mut i = Izquierda::default();
        assert!(!i.agarra(true, pistola), "sin nada delante ZL apunta");
        publicar_agarrable(true);
        assert!(!i.agarra(true, pistola), "y sigue apuntando aunque pase algo por delante");
        i.agarra(false, pistola);
        assert!(!i.agarra(true, Arma::default()), "un rifle ocupa las dos manos");
        i.agarra(false, pistola);
        assert!(i.agarra(true, pistola));
        publicar_agarrable(false);
        assert!(i.agarra(true, pistola), "agarrado, sigue hasta soltar ZL");

        assert!(!tocar_agarre(false) && !agarrando());
        cerrar_izquierda(true);
        assert!(tocar_agarre(false) && agarrando(), "al cerrar la mano, un toque");
        assert!(!tocar_agarre(true));
        cerrar_izquierda(false);
        assert!(tocar_agarre(true) && !agarrando(), "al abrirla, otro");
        assert!(!tocar_agarre(false));
        cerrar_izquierda(true);
        assert!(!tocar_agarre(true), "lo que ya llevaba no se suelta al cerrarla");
        cerrar_izquierda(false);
        assert!(!tocar_agarre(false), "si se cayó solo, abrirla no agarra otra cosa");

        let a = Arma { en_la_mira: true, arrojadiza: true, invertida: true, una_mano: true, otra_libre: true, suelta: true, dos_manos: true, quieta: true, ..Arma::default() };
        publicar_arma(a);
        assert_eq!(arma(), a);
        publicar_arma(Arma::default());
        assert_eq!(tomar_vista(), None);
        girar_vista([0.5, 0.0]);
        girar_vista([0.25, -1.0]);
        assert_eq!((tomar_vista(), tomar_vista()), (Some([0.75, -1.0]), None));
        publicar_avance([-0.25, 0.125]);
        assert_eq!(avance(), [-8.0, 6.0]);
        publicar_avance([0.0; 2]);
        publicar_ladeo([0.5, -0.25]);
        assert_eq!(ladeo(), [0.5, -0.25]);
        publicar_ladeo([0.0; 2]);

        publicar_golpes([Some(Fuerza::Fuerte), None]);
        publicar_golpes([Some(Fuerza::Suave), None]);
        assert_eq!(tomar_golpes(), [Some(Fuerza::Fuerte), None], "gana el fuerte, y cada mano lo suyo");
        assert_eq!(tomar_golpes(), [None; 2]);
        let t = Tiro { hacia: [0.1, -0.2], fuerza: 0.5 };
        publicar_tiro(Some(t));
        assert_eq!((tiro(), tomar_tiro(), tomar_tiro()), (Some(t), Some(t), None));
    }

    const PUNOS: Arma = Arma {
        con_mira: false, en_la_mira: false, de_golpe: true, una_mano: false, dos_manos: false,
        otra_libre: false,
        arrojadiza: false, suelta: true, guardada: false, invertida: false, quieta: false,
    };

    #[test]
    fn quieta_no_mueve_ni_el_arma_ni_la_vista() {
        let _turno = de_a_una();
        let quieta = Arma { quieta: true, ..Arma::default() };
        let mut d = Derecha::default();
        for _ in 0..100 {
            let p = quietas(&mut d, apuntada(6.0, 3.0), None, quieta, 1);
            assert_eq!(p.vista, [0.0; 2]);
            assert!(p.mano.is_none_or(|m| m[0].abs() < 1e-4 && m[1].abs() < 1e-4));
        }
    }

    #[test]
    fn cada_puno_pega_por_su_lado_y_segun_la_fuerza() {
        let _turno = de_a_una();
        for (g, espera) in [(1.0, None), (2.5, Some(Fuerza::Suave)), (5.0, Some(Fuerza::Fuerte))] {
            let (mut d, mut i) = (Derecha::default(), Izquierda::default());
            let (mut derecha, mut izquierda) = (vec![], vec![]);
            for n in 0..25 {
                let p = d.paso(&empujada(if n < 10 { g } else { 0.0 }), 10.0, false, PUNOS).unwrap();
                derecha.extend(p.golpe);
                assert!(!p.golpear, "no aprieta el gatillo: sin animación");
                let p = i.paso(&empujada(0.0), 10.0, false, PUNOS).unwrap();
                assert!(!p.golpear);
                izquierda.extend(p.golpe);
            }
            assert_eq!(derecha, Vec::from_iter(espera), "{g}");
            assert!(izquierda.is_empty());
            izquierda.extend((0..10).filter_map(|_| i.paso(&empujada(g), 10.0, false, PUNOS).unwrap().golpe));
            assert_eq!(izquierda, Vec::from_iter(espera), "{g}");
        }
    }

    #[test]
    fn el_corte_depende_de_la_rapidez() {
        let cuchillo = Arma { una_mano: true, ..PUNOS };
        // Radianes por cada lectura de 10 ms.
        for (paso, espera) in [(0.04, None), (0.12, Some(Fuerza::Suave)), (0.2, Some(Fuerza::Fuerte))] {
            let mut d = Derecha::default();
            let mut golpes = vec![];
            for n in 0..30 {
                let p = d.paso(&girada(paso * n.min(8) as f32 - 0.4), 10.0, false, cuchillo).unwrap();
                golpes.extend(p.golpe);
            }
            assert_eq!(golpes, Vec::from_iter(espera), "{paso}");
        }
        let mut d = Derecha::default();
        d.poner_gatillo(true);
        assert!((0..30).all(|_| d.paso(&empujada(5.0), 10.0, false, cuchillo).unwrap().golpe.is_none()), "con ZR pega el juego");
    }

    #[test]
    fn la_granada_sale_al_soltar_con_la_fuerza_del_envion() {
        let granada = Arma { arrojadiza: true, otra_libre: true, ..Arma::default() };
        let tirar = |g: f32, arma: Arma| {
            let mut d = Derecha::default();
            let mut tiros = vec![];
            for n in 0..60 {
                d.poner_gatillo((10..40).contains(&n));
                let p = d.paso(&empujada(if (30..40).contains(&n) { g } else { 0.0 }), 10.0, false, arma).unwrap();
                assert!(!p.golpear && p.golpe.is_none(), "moverla no la tira");
                if let Some(t) = p.tiro {
                    assert_eq!(n, 40);
                    tiros.push(t.fuerza);
                }
            }
            assert!(tiros.len() <= 1);
            tiros.first().copied()
        };
        let (suave, fuerte) = (tirar(1.0, granada).unwrap(), tirar(3.0, granada).unwrap());
        assert!(suave > 0.1 && fuerte > suave * 2.0 && tirar(9.0, granada).unwrap() <= 1.0, "{suave} {fuerte}");
        assert_eq!((tirar(0.0, granada), tirar(3.0, Arma::default())), (None, None));
    }

    #[test]
    fn el_envion_que_sigue_despues_de_soltar_tambien_cuenta() {
        let granada = Arma { arrojadiza: true, otra_libre: true, ..Arma::default() };
        let tiros = |hasta: usize, ajustes: Ajustes| {
            let mut d = Derecha::default();
            d.poner_ajustes(ajustes);
            (0..120)
                .filter_map(|n| {
                    d.poner_gatillo((10..40).contains(&n));
                    // Suelta en la lectura 40; el brazo sigue hasta `hasta`, cada vez más fuerte.
                    let g = if (36..hasta).contains(&n) { 0.5 * (n - 35) as f32 } else { 0.0 };
                    let p = d.paso(&empujada(g), 10.0, false, granada).unwrap();
                    p.tiro.map(|t| (n, t.fuerza))
                })
                .collect::<Vec<_>>()
        };
        let normal = Ajustes::DE_FABRICA;
        let (corto, largo) = (tiros(40, normal), tiros(48, normal));
        assert_eq!((corto.len(), corto[0].0, largo[0].0), (1, 40, 40));
        assert!(largo.windows(2).all(|p| p[1].1 >= p[0].1), "{largo:?}");
        assert!(largo.last().unwrap().1 > corto[0].1 * 1.3, "{corto:?} {largo:?}");
        assert!(largo.last().unwrap().0 < 40 + 24, "después ya no se mide: {largo:?}");
        let (poca, mucha) =
            (tiros(40, Ajustes { tiro: 0, ..normal }), tiros(40, Ajustes { tiro: 2, ..normal }));
        assert!(poca[0].1 < corto[0].1 && corto[0].1 < mucha[0].1);
    }

    #[test]
    fn lo_lanzado_va_a_donde_se_apuntaba_antes_del_envion() {
        let mut d = Derecha { gatillo: true, ..Derecha::default() };
        d.apuntar_el_tiro([0.2, -0.1], 0.0, 10.0);
        assert_eq!(d.blanco, [0.2, -0.1]);
        d.apretado = true;
        // Para atrás, un instante quieta y adelante.
        for (mano, rapidez, veces) in [([0.2, -0.9], 5.0, 10), ([0.2, -1.2], 0.2, 8), ([-0.4, 0.8], 12.0, 8)] {
            (0..veces).for_each(|_| d.apuntar_el_tiro(mano, rapidez, 10.0));
        }
        assert_eq!(d.blanco, [0.2, -0.1]);
        (0..25).for_each(|_| d.apuntar_el_tiro([0.5, 0.0], 0.3, 10.0));
        assert_eq!(d.blanco, [0.5, 0.0]);
    }

    #[test]
    fn la_mira_telescopica_no_cambia_cual_es_la_mano_derecha() {
        let ladeada = |l: f32| {
            let (s, c) = l.sin_cos();
            // Las filas son los ejes del mando.
            let direccion = [[c, 0.0, -s], [0.0, 1.0, 0.0], [s, 0.0, c]];
            Muestra { direccion, aceleracion: [s, 0.0, -c] }
        };
        let mut d = Derecha::default();
        let hasta = |d: &mut Derecha, l: f32, en_la_mira: bool| {
            let arma = Arma { con_mira: true, en_la_mira, ..Arma::default() };
            (0..200).map(|_| d.paso(&ladeada(l), 10.0, false, arma).unwrap().ladeo).last().unwrap()
        };
        assert_eq!(hasta(&mut d, 0.0, false), 0.0);
        let antes = hasta(&mut d, 0.5, false);
        assert!(antes > 0.4, "{antes}");
        hasta(&mut d, 0.5, true);
        assert!((hasta(&mut d, 0.5, false) - antes).abs() < 1e-3);
        assert_eq!(hasta(&mut d, 0.0, false), 0.0);
    }

    #[test]
    fn cada_gesto_se_apaga_por_separado() {
        let con = |cambio: fn(&mut Ajustes)| {
            let mut a = Ajustes::DE_FABRICA;
            cambio(&mut a);
            a
        };
        let espada = Arma { de_golpe: true, una_mano: true, suelta: true, ..Arma::default() };
        let pega = |ajustes, g: f32| {
            let mut d = Derecha::default();
            d.poner_ajustes(ajustes);
            d.paso(&empujada(0.0), 16.0, true, espada);
            (0..12).filter_map(|_| d.paso(&empujada(g), 16.0, false, espada).unwrap().golpe).count()
        };
        assert_eq!(pega(con(|_| {}), 2.0), 1);
        assert_eq!(pega(con(|a| a.golpes = false), 9.0), 0);
        assert_eq!(pega(con(|a| a.esfuerzo = 2), 2.0), 0, "hay que mover más");
        assert_eq!((pega(con(|_| {}), 1.4), pega(con(|a| a.esfuerzo = 0), 1.4)), (0, 1), "alcanza con menos");

        let borde = |ajustes| {
            let mut d = Derecha::default();
            d.poner_ajustes(ajustes);
            d.paso(&girada(0.0), 16.0, true, Arma::default());
            // Recentrar no olvida lo elegido.
            d.soltar();
            d.paso(&girada(0.0), 16.0, false, Arma::default());
            let mut p = Pasada::default();
            for _ in 0..60 {
                p = d.paso(&girada(1.0), 16.0, false, Arma::default()).unwrap();
            }
            p
        };
        let (girando, quieto) = (borde(con(|_| {})), borde(con(|a| a.girar = false)));
        assert!(girando.camara[0] != 0.0 && quieto.camara == [0.0; 2]);
        assert_eq!(girando.mano, quieto.mano, "el arma sigue a la mano igual");

        let primer = |ajustes| {
            let mut d = Derecha::default();
            d.poner_ajustes(ajustes);
            d.paso(&girada(0.0), 16.0, true, Arma::default());
            d.paso(&girada(0.02), 16.0, false, Arma::default()).unwrap().mano.unwrap()[0].abs()
        };
        assert!(primer(con(|a| a.suavizado = 2)) < primer(con(|_| {})) * 0.5);
    }

    #[test]
    fn con_zl_y_un_tiron_se_derriba_una_sola_vez() {
        let _turno = de_a_una();
        let guardada = Arma { guardada: true, ..Arma::default() };
        let tira = |i: &mut Izquierda, g, zl, arma| {
            i.agarra(zl, arma);
            i.paso(&empujada(g), 15.0, false, arma);
            tomar_tiron()
        };
        let mut i = Izquierda::default();
        assert!(!tira(&mut i, 4.0, false, guardada), "sin ZL no cuenta");
        assert!(!tira(&mut i, 0.5, true, guardada), "ni un movimiento flojo");
        assert!(tira(&mut i, 4.0, true, guardada));
        assert!(!tira(&mut i, 4.0, true, guardada), "la misma sacudida no cuenta dos veces");
        let mut i = Izquierda::default();
        assert!(!tira(&mut i, 4.0, true, Arma::default()), "un rifle ocupa las dos manos");
    }

    #[test]
    fn con_una_persona_enfrente_zl_la_sujeta_y_sin_nadie_apunta() {
        let _turno = de_a_una();
        let pistola = Arma { otra_libre: true, ..Arma::default() };
        let mut i = Izquierda::default();
        crate::sujetar::publicar_persona(true);
        assert!(i.agarra(true, pistola) && i.usa_zl());
        crate::sujetar::publicar_persona(false);
        assert!(i.agarra(true, pistola), "ya decidido, no cambia en el medio");
        assert!(!i.agarra(false, pistola) && !i.agarra(true, pistola), "sin nadie, ZL es del juego");
        crate::sujetar::publicar_persona(true);
        assert!(!Izquierda::default().agarra(true, Arma::default()), "un rifle ocupa las dos manos");
        crate::sujetar::publicar_persona(false);
    }

    #[test]
    fn alternando_zl_agarra_con_un_toque_y_suelta_con_otro() {
        let _turno = de_a_una();
        let guardada = Arma { guardada: true, ..Arma::default() };
        let fusil = Arma::default();
        let mut i = Izquierda::default();
        i.poner_ajustes(Ajustes { alternar: true, ..Ajustes::DE_FABRICA });
        let mut toca = |zl, arma| (i.agarra(zl, arma), i.usa_zl());
        assert_eq!(toca(true, guardada), (true, true));
        assert_eq!(toca(false, guardada), (true, true), "sigue agarrando sin apretar");
        assert_eq!(toca(true, guardada), (false, true), "suelta, y ese toque no es del juego");
        assert_eq!(toca(true, guardada), (false, true), "mantenido no vuelve a agarrar");
        assert_eq!(toca(false, guardada), (false, false));
        assert!(toca(true, guardada).0);
        assert!(toca(false, guardada).0);
        assert_eq!(toca(false, fusil), (false, false), "un arma de dos manos necesita la izquierda");
        assert_eq!(toca(true, fusil), (false, false), "y ZL apunta");
    }
}
