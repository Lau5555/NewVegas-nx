//! Lo que se hace moviendo las manos, además de apuntar: acercar y alejar el arma, mirar por la mira
//! telescópica al acercarla, golpear y agarrar. Lo corre el hilo del mando en cada lectura; el juego
//! dice qué lleva el jugador con [`publicar_arma`].

use super::{Angulos, Mano, Muestra, GRADO, HUECO_MS};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering::Relaxed};
use std::sync::{Mutex, PoisonError};

/// Lo que se puede alejar o acercar la mano, en metros, y a cuántas unidades del juego equivale uno.
const ALCANCE: f32 = 0.25;
const UNIDADES: f32 = 32.0;
const GRAVEDAD: f32 = 9.81;
/// Menos que esto es ruido del sensor, en gravedades.
const QUIETA: f32 = 0.04;
/// Quieta este tiempo, la mano se detuvo de verdad: sin esto la velocidad se acumula sola.
const DETENIDA_MS: f32 = 80.0;
/// Girando más rápido que esto (radianes por segundo) la aceleración es del giro, no de un empujón.
const GIRO_RAPIDO: f32 = 120.0 * GRADO;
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
    /// Se lleva con una sola mano (también pistolas y arrojadizas): la izquierda puede agarrar.
    pub otra_libre: bool,
    pub arrojadiza: bool,
    pub guardada: bool,
    /// «Invert Y» del juego.
    pub invertida: bool,
}

static ARMA: AtomicU8 = AtomicU8::new(0);
static AVANCE: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
/// Hay delante algo que la mano izquierda puede agarrar; el mando la quiere cerrada; el juego la cerró.
static AGARRABLE: AtomicBool = AtomicBool::new(false);
static CERRADA: AtomicBool = AtomicBool::new(false);
static AGARRANDO: AtomicBool = AtomicBool::new(false);
static LADEO: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
static VISTA: Mutex<Angulos> = Mutex::new([0.0; 2]);

/// El juego, en cada cuadro.
pub fn publicar_arma(a: Arma) {
    let todas = [
        a.con_mira, a.en_la_mira, a.de_golpe, a.arrojadiza, a.guardada, a.invertida, a.una_mano, a.otra_libre,
    ];
    ARMA.store(todas.iter().rev().fold(0, |n, &si| n << 1 | u8::from(si)), Relaxed);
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
    }
}

/// El hilo del mando: cuánto adelantó cada mano, en metros, la derecha primero.
pub fn publicar_avance(manos: [f32; 2]) {
    for (lugar, v) in AVANCE.iter().zip(manos) {
        lugar.store(v.to_bits(), Relaxed);
    }
}

/// El juego: lo mismo en sus unidades, positivo hacia adelante.
pub fn avance() -> [f32; 2] {
    [0, 1].map(|i| f32::from_bits(AVANCE[i].load(Relaxed)) * UNIDADES)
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
    velocidad: f32,
    lugar: f32,
    quieta_ms: f32,
}

impl Avance {
    fn paso(&mut self, empuje: f32, vuelta: f32, ms: f32) -> f32 {
        let s = ms.clamp(0.0, 50.0) / 1000.0;
        if s <= 0.0 || !empuje.is_finite() {
            return self.lugar;
        }
        let quieta = empuje.abs() < QUIETA;
        self.quieta_ms = if quieta { self.quieta_ms + ms } else { 0.0 };
        if vuelta > GIRO_RAPIDO * s || self.quieta_ms > DETENIDA_MS {
            self.velocidad = 0.0;
        } else if !quieta {
            self.velocidad += empuje * GRAVEDAD * s;
        }
        self.lugar += self.velocidad * s;
        if self.lugar.abs() > ALCANCE {
            self.lugar = self.lugar.clamp(-ALCANCE, ALCANCE);
            self.velocidad = 0.0;
        }
        if self.quieta_ms > DETENIDA_MS && self.lugar.abs() < CERCA {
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
    fn paso(&mut self, sacudida: f32, permitido: bool, ms: f32) -> bool {
        self.apretado -= ms;
        self.espera -= ms;
        if permitido && self.espera <= 0.0 && sacudida > GOLPE {
            self.apretado = APRETADO_MS;
            self.espera = ESPERA_MS;
        }
        self.apretado > 0.0
    }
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
    pub centrada: bool,
}

/// La mano derecha entera.
#[derive(Default)]
pub struct Derecha {
    mano: Mano,
    avance: Avance,
    golpe: Golpe,
    acercada: bool,
    en_la_mira: bool,
    puesta: Angulos,
    cruda: Angulos,
    por_girar: Angulos,
}

impl Derecha {
    pub fn soltar(&mut self) {
        *self = Self { mano: std::mem::take(&mut self.mano), ..Self::default() };
        self.mano.soltar();
    }

    pub fn traspuesta(&self) -> bool {
        self.mano.traspuesta()
    }

    pub fn poner_sensibilidad(&mut self, por_grado: f32) {
        self.mano.poner_sensibilidad(por_grado);
    }

    pub fn paso(&mut self, muestra: &Muestra, ms: f32, recentrar: bool, arma: Arma) -> Option<Pasada> {
        if recentrar || ms > HUECO_MS {
            self.soltar();
        }
        let cambio = arma.en_la_mira != self.en_la_mira;
        if cambio {
            self.en_la_mira = arma.en_la_mira;
            // La vista toma el lugar del arma, y al salir el arma vuelve al medio: en los dos casos
            // se sigue apuntando a lo mismo.
            if self.en_la_mira {
                self.por_girar = self.puesta;
            }
            self.mano.soltar_apuntado();
        }
        let s = self.mano.paso(muestra, ms, false)?;
        let avance = self.avance.paso(s.empuje, s.vuelta, ms);
        self.acercada = !arma.guardada
            && arma.con_mira
            && avance < if self.acercada { SOLTADA } else { ACERCADA };
        let golpear = self.golpe.paso(
            s.sacudida,
            !arma.guardada && (arma.de_golpe || arma.arrojadiza),
            ms,
        );
        let antes = std::mem::replace(&mut self.cruda, s.cruda);
        let mut pasada = Pasada {
            mano: Some(s.mano),
            ladeo: s.ladeo,
            avance,
            camara: s.camara,
            mirar: self.acercada,
            golpear,
            centrada: s.centrada,
            vista: [0.0; 2],
        };
        if self.en_la_mira {
            if !cambio {
                for i in 0..2 {
                    let d = s.cruda[i] - antes[i];
                    if d.abs() < SALTO {
                        self.por_girar[i] += d * EN_LA_MIRA * self.mano.por_grado();
                    }
                }
            }
            // De a poco: es el filtro del pulso.
            let parte = 1.0 - 0.8f32.powf((ms / super::PASO_MS).max(0.0));
            pasada.vista = self.por_girar.map(|v| v * parte);
            self.por_girar = self.por_girar.map(|v| v * (1.0 - parte));
            pasada.mano = None;
            pasada.camara = [0.0; 2];
        }
        self.puesta = s.mano;
        Some(pasada)
    }
}

/// La mano izquierda: pega con los puños y los guantes, acompaña un arma de golpe de dos manos y, si
/// está libre, agarra.
#[derive(Default)]
pub struct Izquierda {
    mano: Mano,
    avance: Avance,
    golpe: Golpe,
    zl: Zl,
    agarraba: bool,
}

impl Izquierda {
    pub fn soltar(&mut self) {
        self.mano.soltar();
        self.avance = Avance::default();
        self.golpe = Golpe::default();
    }

    pub fn poner_sensibilidad(&mut self, por_grado: f32) {
        self.mano.poner_sensibilidad(por_grado);
    }

    /// Si ZL agarra. Se decide al apretarlo, para que no cambie en el medio; el arma guardada no usa ZL.
    pub fn agarra(&mut self, zl: bool, arma: Arma) -> bool {
        self.zl = match self.zl {
            _ if !zl => Zl::Suelto,
            Zl::Agarra => Zl::Agarra,
            _ if arma.guardada => Zl::Agarra,
            Zl::Suelto if arma.otra_libre && AGARRABLE.load(Relaxed) => Zl::Agarra,
            _ => Zl::DelJuego,
        };
        self.zl == Zl::Agarra
    }

    /// Mientras [`agarra`](Self::agarra) cuenta con cualquier arma, y el centro es donde se cerró.
    pub fn paso(&mut self, muestra: &Muestra, ms: f32, recentrar: bool, arma: Arma) -> Option<Pasada> {
        let agarra = self.zl == Zl::Agarra;
        if std::mem::replace(&mut self.agarraba, agarra) != agarra || ms > HUECO_MS {
            self.soltar();
        }
        if !agarra && (arma.guardada || !arma.de_golpe || arma.una_mano) {
            self.soltar();
            return None;
        }
        let s = self.mano.paso(muestra, ms, recentrar)?;
        Some(Pasada {
            mano: Some(s.mano),
            ladeo: s.ladeo,
            avance: if agarra { self.avance.paso(s.empuje, s.vuelta, ms) } else { 0.0 },
            golpear: self.golpe.paso(s.sacudida, !agarra, ms),
            ..Pasada::default()
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const UNO: super::super::Mat3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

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
    fn un_golpe_es_un_solo_toque_y_solo_con_armas_de_golpe() {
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
        let espada = Arma { de_golpe: true, una_mano: true, ..Arma::default() };
        assert!(Derecha::default().paso(&empujada(2.5), 10.0, false, espada).unwrap().golpear);
        assert!(Izquierda::default().paso(&empujada(2.5), 10.0, false, espada).is_none());
    }

    #[test]
    fn con_el_arma_guardada_zl_agarra_y_la_izquierda_lo_lleva() {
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

        let a = Arma { en_la_mira: true, arrojadiza: true, invertida: true, una_mano: true, otra_libre: true, ..Arma::default() };
        publicar_arma(a);
        assert_eq!(arma(), a);
        publicar_arma(Arma::default());
        assert_eq!(tomar_vista(), None);
        girar_vista([0.5, 0.0]);
        girar_vista([0.25, -1.0]);
        assert_eq!((tomar_vista(), tomar_vista()), (Some([0.75, -1.0]), None));
        publicar_avance([-0.25, 0.125]);
        assert_eq!(avance(), [-8.0, 4.0]);
        publicar_avance([0.0; 2]);
        publicar_ladeo([0.5, -0.25]);
        assert_eq!(ladeo(), [0.5, -0.25]);
        publicar_ladeo([0.0; 2]);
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
}
