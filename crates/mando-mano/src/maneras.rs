//! Maneras de usar el arma con las manos, cada una con su opción: que pese, cruzarla para cubrirse, pegar un
//! culatazo, recargar con la izquierda y sacarla de una funda. Lo corre el hilo del mando; el juego toma lo suyo una
//! sola vez. Como en [`posturas`](crate::posturas), dónde está la mano lo dice la gravedad en los ejes del mando.

use super::{punto, Angulos, Vec3, GRADO, HUECO_MS};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering::Relaxed};

/// Lo que se alisa la gravedad, girando la mano y sacudiéndola.
const ALISAR_MS: [f32; 2] = [80.0, 400.0];
/// Menos que esto, en gravedades, es la mano quieta.
pub(crate) const QUIETA: f32 = 0.25;

/// Hacia dónde cae la gravedad en los ejes del mando.
#[derive(Default)]
pub(crate) struct Gravedad(Option<Vec3>);

impl Gravedad {
    /// Hacia abajo, de largo uno, y cuánto se aparta de eso la lectura, en gravedades. `None` si no sirve.
    pub(crate) fn paso(&mut self, aceleracion: Vec3, ms: f32) -> Option<(Vec3, f32)> {
        if !aceleracion.iter().all(|v| v.is_finite()) || ms > HUECO_MS {
            self.0 = None;
            return None;
        }
        let antes = *self.0.get_or_insert(aceleracion);
        let aparta: Vec3 = std::array::from_fn(|i| aceleracion[i] - antes[i]);
        // Girando, la fuerza total sigue siendo la gravedad; sacudiéndose, no.
        let gira = (punto(aceleracion, aceleracion).sqrt() - 1.0).abs() < QUIETA;
        let parte = 1.0 - (-ms.max(0.0) / ALISAR_MS[usize::from(!gira)]).exp();
        let abajo: Vec3 = std::array::from_fn(|i| antes[i] + aparta[i] * parte);
        self.0 = Some(abajo);
        let largo = punto(abajo, abajo).sqrt().max(1e-3);
        Some((abajo.map(|v| v / largo), punto(aparta, aparta).sqrt()))
    }
}

/// El peso del arma, en libras, desde el que se nota; lo que se retrasa la mano por cada libra y como mucho.
const LIVIANA: f32 = 4.0;
const RETRASO_MS: f32 = 7.0;
const RETRASO_MAXIMO_MS: f32 = 120.0;

static PESO: AtomicU32 = AtomicU32::new(0);

/// El juego, en cada cuadro: lo que pesa el arma en la mano.
pub fn publicar_peso(libras: f32) {
    PESO.store(libras.to_bits(), Relaxed);
}

pub(crate) fn peso() -> f32 {
    f32::from_bits(PESO.load(Relaxed))
}

/// El arma que sigue a la mano con retraso.
#[derive(Default)]
pub(crate) struct Pesada(Option<Angulos>);

impl Pesada {
    /// `libras`: `None` si ahora no tiene que pesar. Con las dos manos en el arma pesa la mitad.
    pub(crate) fn paso(&mut self, mano: Angulos, libras: Option<f32>, acopladas: bool, ms: f32) -> Angulos {
        let de_mas = libras.filter(|l| l.is_finite()).map_or(0.0, |l| (l - LIVIANA).max(0.0));
        let tarda = (de_mas * RETRASO_MS).min(RETRASO_MAXIMO_MS) * if acopladas { 0.5 } else { 1.0 };
        let antes = self.0.unwrap_or(mano);
        let parte = if tarda > 0.0 { 1.0 - (-ms.max(0.0) / tarda).exp() } else { 1.0 };
        let ahora = std::array::from_fn(|i| antes[i] + (mano[i] - antes[i]) * parte);
        self.0 = Some(ahora);
        ahora
    }
}

/// Con el arma cruzada la punta mira a la izquierda: desde dónde, hasta dónde, y dónde deja de estarlo.
const CRUZADA: [f32; 2] = [-110.0 * GRADO, -45.0 * GRADO];
const DESCRUZADA: [f32; 2] = [-125.0 * GRADO, -35.0 * GRADO];
/// Lo que puede subir o bajar la punta.
const CRUZADA_ALTO: f32 = 50.0 * GRADO;
/// Más rápido que esto, en radianes por segundo, es un golpe que pasa por ahí.
const PASA: f32 = 2.5;
const CRUZAR_MS: f32 = 120.0;

/// Cubrirse con el arma cruzada adelante del cuerpo.
#[derive(Default)]
pub(crate) struct Cruce {
    lleva: f32,
    cubre: bool,
}

impl Cruce {
    /// `cruda`: cuánto giró la mano desde el centro. `permitido`: con un arma de golpe en la mano, sin atacar.
    pub(crate) fn paso(&mut self, cruda: Angulos, rapidez: f32, permitido: bool, ms: f32) -> bool {
        let [desde, hasta] = if self.cubre { DESCRUZADA } else { CRUZADA };
        if !permitido || !(desde..=hasta).contains(&cruda[0]) || cruda[1].abs() > CRUZADA_ALTO {
            *self = Self::default();
            return false;
        }
        self.lleva = if rapidez < PASA { self.lleva + ms } else { 0.0 };
        self.cubre |= self.lleva >= CRUZAR_MS;
        self.cubre
    }
}

/// Un empujón hacia adelante, en gravedades, y el tirón para atrás que lo descarta: frenarlo también empuja.
const CULATAZO: f32 = 1.5;
const PARA_ATRAS: f32 = -0.7;
const DESPUES_DEL_TIRON_MS: f32 = 300.0;
const ENTRE_CULATAZOS_MS: f32 = 700.0;

static CULATAZOS: AtomicBool = AtomicBool::new(false);

/// El juego: si hay que pegar un culatazo. Una sola vez.
pub fn tomar_culatazo() -> bool {
    CULATAZOS.swap(false, Relaxed)
}

pub fn publicar_culatazo() {
    CULATAZOS.store(true, Relaxed);
}

#[derive(Default)]
pub(crate) struct Culata {
    espera: f32,
}

impl Culata {
    /// `empuje`: la aceleración hacia adelante, en gravedades.
    pub(crate) fn paso(&mut self, empuje: f32, permitido: bool, dureza: f32, ms: f32) -> bool {
        self.espera = (self.espera - ms).max(0.0);
        if empuje < PARA_ATRAS {
            self.espera = self.espera.max(DESPUES_DEL_TIRON_MS);
        }
        let pega = permitido && self.espera <= 0.0 && empuje > CULATAZO * dureza;
        if pega {
            self.espera = ENTRE_CULATAZOS_MS;
        }
        pega
    }
}

/// La punta del mando hacia el suelo: la mano baja, al costado.
const PUNTA_ABAJO: Vec3 = [0.0, 1.0, 0.0];
/// El mando parado e inclinado hacia atrás: la mano sobre el hombro.
const AL_HOMBRO: Vec3 = [0.0, -0.77, 0.64];
/// El coseno para entrar en la postura y para salir de ella.
const ENTRA: f32 = 0.88;
const SALE: f32 = 0.57;

/// Lo que la izquierda está abajo buscando el cargador: menos es de paso y más es que descansa.
const BUSCAR_MS: f32 = 120.0;
const DESCANSA_MS: f32 = 2500.0;
/// Lo que puede tardar en subir, hasta dónde, y con qué envión.
const SUBIR_MS: f32 = 700.0;
const ARRIBA: f32 = 0.34;
const ENVION: f32 = 0.8;
/// Lo que se aprieta el botón: un toque, que mantenerlo guarda el arma.
const TOQUE_MS: f32 = 80.0;

/// Recargar: bajar la mano izquierda y subirla de golpe.
#[derive(Default)]
pub struct Recarga {
    gravedad: Gravedad,
    /// Cuánto lleva abajo, y cuánto desde que empezó a subir.
    abajo: f32,
    subiendo: Option<f32>,
    envion: f32,
    toque: f32,
}

impl Recarga {
    pub fn soltar(&mut self) {
        *self = Self::default();
    }

    /// Si hay que apretar el botón de recargar. `permitido`: con un arma de fuego en la mano y la izquierda libre.
    pub fn paso(&mut self, aceleracion: Vec3, ms: f32, permitido: bool, dureza: f32) -> bool {
        let leida = self.gravedad.paso(aceleracion, ms);
        let Some((abajo, sacudida)) = leida.filter(|_| permitido) else {
            let gravedad = std::mem::take(&mut self.gravedad);
            *self = Self { gravedad, ..Self::default() };
            return false;
        };
        self.toque = (self.toque - ms).max(0.0);
        let punta = punto(abajo, PUNTA_ABAJO);
        if punta > ENTRA {
            self.abajo = if self.subiendo.take().is_some() { ms } else { self.abajo + ms };
            self.envion = 0.0;
        } else if self.abajo > 0.0 {
            let lleva = self.subiendo.unwrap_or(0.0) + ms;
            self.subiendo = Some(lleva);
            self.envion = self.envion.max(sacudida);
            let llego = punta < ARRIBA;
            if llego
                && (BUSCAR_MS..=DESCANSA_MS).contains(&self.abajo)
                && lleva <= SUBIR_MS
                && self.envion > ENVION * dureza
            {
                self.toque = TOQUE_MS;
            }
            if llego || lleva > SUBIR_MS {
                (self.abajo, self.subiendo) = (0.0, None);
            }
        }
        self.toque > 0.0
    }
}

/// Dónde se busca el arma: en la cadera la corta, en el hombro la larga.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Funda {
    Cadera = 1,
    Hombro,
}

static FUNDA: AtomicU8 = AtomicU8::new(0);

impl Funda {
    pub fn publicar(self) {
        FUNDA.store(self as u8, Relaxed);
    }
}

/// El juego: a qué funda fue la mano. Una sola vez.
pub fn tomar_funda() -> Option<Funda> {
    match FUNDA.swap(0, Relaxed) {
        0 => None,
        1 => Some(Funda::Cadera),
        _ => Some(Funda::Hombro),
    }
}

/// Lo que la mano se queda quieta en la funda; con un arma de golpe, más: también se la levanta para pegar.
const EN_LA_FUNDA_MS: [f32; 2] = [350.0, 800.0];

/// Llevar la mano derecha a la cadera o al hombro.
#[derive(Default)]
pub struct Fundas {
    gravedad: Gravedad,
    /// Se la vio fuera de las dos: sin esto sacaría y guardaría sin parar.
    lista: bool,
    en: Option<Funda>,
    quieta: f32,
}

impl Fundas {
    /// Sin jugar: olvida todo, también lo que el juego no llegó a tomar.
    pub fn soltar(&mut self) {
        *self = Self::default();
        FUNDA.store(0, Relaxed);
    }

    pub fn paso(&mut self, aceleracion: Vec3, ms: f32, permitido: bool, de_golpe: bool) -> Option<Funda> {
        let (abajo, sacudida) = self.gravedad.paso(aceleracion, ms)?;
        let [cadera, hombro] = [PUNTA_ABAJO, AL_HOMBRO].map(|p| punto(abajo, p));
        let en = match self.en {
            Some(Funda::Cadera) if cadera > SALE => self.en,
            Some(Funda::Hombro) if hombro > SALE => self.en,
            _ if cadera > ENTRA => Some(Funda::Cadera),
            _ if hombro > ENTRA => Some(Funda::Hombro),
            _ => None,
        };
        if en != self.en {
            (self.en, self.quieta) = (en, 0.0);
        }
        self.lista |= cadera < SALE && hombro < SALE;
        if !permitido || !self.lista || sacudida >= QUIETA {
            self.quieta = 0.0;
            return None;
        }
        self.quieta += ms;
        let salida = en.filter(|_| self.quieta >= EN_LA_FUNDA_MS[usize::from(de_golpe)]);
        self.lista &= salida.is_none();
        salida
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const PLANO: Vec3 = [0.0, 0.0, -1.0];
    const PASO: f32 = 10.0;

    /// La gravedad yendo de una postura a otra en `ms`, con un empujón de `g` en el medio.
    fn ir(de: Vec3, a: Vec3, ms: f32, g: f32) -> Vec<Vec3> {
        let pasos = (ms / PASO) as usize;
        (1..=pasos)
            .map(|i| {
                let t = i as f32 / pasos as f32;
                let v: Vec3 = std::array::from_fn(|j| de[j] + (a[j] - de[j]) * t);
                let largo = punto(v, v).sqrt().max(0.1);
                let golpe = if t < 0.6 { g } else { 0.0 };
                [v[0] / largo + golpe, v[1] / largo, v[2] / largo]
            })
            .collect()
    }

    fn quieto(en: Vec3, ms: f32) -> Vec<Vec3> {
        vec![en; (ms / PASO) as usize]
    }

    fn recargas(partes: &[Vec<Vec3>]) -> usize {
        let (mut r, mut antes, mut veces) = (Recarga::default(), false, 0);
        for a in partes.iter().flatten() {
            let ahora = r.paso(*a, PASO, true, 1.0);
            veces += usize::from(ahora && !antes);
            antes = ahora;
        }
        assert!(!antes, "el botón quedó apretado");
        veces
    }

    #[test]
    fn bajar_la_izquierda_y_subirla_de_golpe_recarga_una_vez() {
        let sube = |ms, g| ir(PUNTA_ABAJO, PLANO, ms, g);
        let baja = || ir(PLANO, PUNTA_ABAJO, 250.0, 0.0);
        let (antes, despues) = (quieto(PLANO, 500.0), quieto(PLANO, 900.0));
        let con = |abajo, sube: Vec<Vec3>| {
            recargas(&[antes.clone(), baja(), quieto(PUNTA_ABAJO, abajo), sube, despues.clone()])
        };
        assert_eq!(con(500.0, sube(200.0, 1.2)), 1);
        assert_eq!(con(500.0, sube(1500.0, 0.0)), 0, "subió despacio");
        assert_eq!(con(4000.0, sube(200.0, 1.2)), 0, "descansaba");
        assert_eq!(recargas(&[antes.clone(), despues.clone()]), 0);
        // Dos seguidas son dos.
        let una = [baja(), quieto(PUNTA_ABAJO, 400.0), sube(200.0, 1.2), quieto(PLANO, 400.0)].concat();
        assert_eq!(recargas(&[antes, una.clone(), una]), 2);
    }

    #[test]
    fn sin_permiso_no_recarga_ni_deja_el_boton_apretado() {
        let mut r = Recarga::default();
        for a in [quieto(PUNTA_ABAJO, 400.0), ir(PUNTA_ABAJO, PLANO, 200.0, 1.2)].concat() {
            assert!(!r.paso(a, PASO, false, 1.0));
        }
        assert!(!r.paso([f32::NAN; 3], PASO, true, 1.0));
    }

    fn fundas(partes: &[Vec<Vec3>], de_golpe: bool) -> Vec<Funda> {
        let mut f = Fundas::default();
        partes.iter().flatten().filter_map(|a| f.paso(*a, PASO, true, de_golpe)).collect()
    }

    #[test]
    fn cada_funda_cuenta_una_vez_hasta_salir_de_ella() {
        let plano = || quieto(PLANO, 500.0);
        let en = |p, ms| [ir(PLANO, p, 300.0, 0.0), quieto(p, ms), ir(p, PLANO, 300.0, 0.0)].concat();
        assert_eq!(fundas(&[plano(), en(PUNTA_ABAJO, 3000.0), plano()], false), [Funda::Cadera]);
        assert_eq!(
            fundas(&[plano(), en(AL_HOMBRO, 1500.0), plano(), en(PUNTA_ABAJO, 1500.0)], false),
            [Funda::Hombro, Funda::Cadera]
        );
        assert!(fundas(&[plano(), en(PUNTA_ABAJO, 150.0), plano()], false).is_empty());
        // Levantar un mazo para pegar no lo guarda.
        assert!(fundas(&[plano(), en(AL_HOMBRO, 500.0), plano()], true).is_empty());
        // Empezar con la mano baja no saca nada.
        assert!(fundas(&[quieto(PUNTA_ABAJO, 3000.0)], false).is_empty());
        // Apuntar para arriba tampoco.
        assert!(fundas(&[plano(), en([0.0, -0.94, -0.34], 2000.0), plano()], false).is_empty());
    }

    #[test]
    fn el_arma_liviana_no_se_retrasa_y_la_pesada_llega() {
        let meta = [0.3, -0.1];
        let en = |libras, acopladas, ms: f32| {
            let mut p = Pesada::default();
            p.paso([0.0; 2], libras, acopladas, PASO);
            (0..(ms / PASO) as usize).fold([0.0; 2], |_, _| p.paso(meta, libras, acopladas, PASO))
        };
        assert_eq!(en(None, false, 10.0), meta);
        assert_eq!(en(Some(2.0), false, 10.0), meta);
        assert_eq!(en(Some(f32::NAN), false, 10.0), meta);
        let (rifle, mazo) = (en(Some(8.0), false, 50.0), en(Some(25.0), false, 50.0));
        assert!(mazo[0] < rifle[0] && rifle[0] < meta[0]);
        assert!(en(Some(25.0), true, 50.0)[0] > mazo[0]);
        assert!((en(Some(500.0), false, 1000.0)[0] - meta[0]).abs() < 0.001);
    }

    #[test]
    fn cruzar_el_arma_cubre_y_un_golpe_que_pasa_no() {
        let cruzada = [-70.0 * GRADO, 0.0];
        let mut c = Cruce::default();
        assert!(!c.paso(cruzada, 0.1, true, 50.0));
        assert!(!c.paso(cruzada, 9.0, true, 100.0));
        assert!(!c.paso(cruzada, 0.1, true, 100.0));
        assert!(c.paso(cruzada, 0.1, true, 50.0));
        // Un poco de vuelta sigue cubriendo; volver al frente, no.
        assert!(c.paso([-40.0 * GRADO, 0.0], 0.1, true, 10.0));
        assert!(!c.paso([-20.0 * GRADO, 0.0], 0.1, true, 10.0));
        assert!(!c.paso(cruzada, 0.1, false, 500.0));
        assert!(!c.paso([70.0 * GRADO, 0.0], 0.1, true, 500.0));
    }

    #[test]
    fn el_culatazo_sale_al_empujar_y_no_al_tirar_para_atras() {
        let veces = |empujes: &[f32]| {
            let mut c = Culata::default();
            empujes.iter().filter(|&&g| c.paso(g, true, 1.0, PASO)).count()
        };
        assert_eq!(veces(&[0.5, 1.8, 2.5, 1.9, -1.0, -2.0, -0.5]), 1);
        assert_eq!(veces(&[-0.5, -1.5, -2.0, 0.5, 2.0, 1.8]), 0);
        assert_eq!(veces(&[0.3; 50]), 0);
        assert!(!Culata::default().paso(5.0, false, 1.0, PASO));
    }

    #[test]
    fn el_juego_toma_cada_pedido_una_vez() {
        Funda::Hombro.publicar();
        assert_eq!([tomar_funda(), tomar_funda()], [Some(Funda::Hombro), None]);
        publicar_culatazo();
        assert_eq!([tomar_culatazo(), tomar_culatazo()], [true, false]);
    }
}
