//! Los brazos de primera persona cortados pasando el codo, o en la muñeca, como en los juegos de realidad
//! virtual: el hombro y el pecho no tapan la pantalla cuando el brazo se mueve. El dibujo junta los huesos de
//! más arriba en el centro del corte: la malla entre ellos queda sin superficie y lo que los une al brazo, como
//! una tapa. El corte que va debajo del Pip-Boy además aplasta el antebrazo contra un plano, así el borde sale
//! derecho.
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering::Relaxed};

/// Qué parte del cuerpo mueve un hueso que no se dibuja.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Parte {
    Torso,
    /// Del hombro al codo: 0 el derecho, 1 el izquierdo.
    Brazo(usize),
    /// El codo y lo que le sigue.
    Antebrazo(usize),
    /// El hueso que gira con la muñeca, de la mitad del antebrazo a la mano. Empieza donde el antebrazo y tiene
    /// su mismo eje.
    Giro(usize),
}

/// Los huesos que se juntan, por nombre en el esqueleto. El que falte no cuenta.
pub const HUESOS: [(&[u8], Parte); 27] = [
    (b"Bip01 R Forearm\0", Parte::Antebrazo(0)),
    (b"Bip01 L Forearm\0", Parte::Antebrazo(1)),
    (b"Bip01 R ForeTwist\0", Parte::Giro(0)),
    (b"Bip01 L ForeTwist\0", Parte::Giro(1)),
    (b"Bip01 R UpperArm\0", Parte::Brazo(0)),
    (b"Bip01 RUpArmTwistBone\0", Parte::Brazo(0)),
    (b"Bip01 L UpperArm\0", Parte::Brazo(1)),
    (b"Bip01 LUpArmTwistBone\0", Parte::Brazo(1)),
    (b"Bip01 Pelvis\0", Parte::Torso),
    (b"Bip01 Spine\0", Parte::Torso),
    (b"Bip01 Spine1\0", Parte::Torso),
    (b"Bip01 Spine2\0", Parte::Torso),
    (b"Bip01 Neck\0", Parte::Torso),
    (b"Bip01 Neck1\0", Parte::Torso),
    (b"Bip01 Head\0", Parte::Torso),
    (b"Bip01 L Clavicle\0", Parte::Torso),
    (b"Bip01 R Clavicle\0", Parte::Torso),
    (b"Bip01 LPauldron\0", Parte::Torso),
    (b"Bip01 RPauldron\0", Parte::Torso),
    (b"Bip01 L Thigh\0", Parte::Torso),
    (b"Bip01 L Calf\0", Parte::Torso),
    (b"Bip01 L Foot\0", Parte::Torso),
    (b"Bip01 R Thigh\0", Parte::Torso),
    (b"Bip01 R Calf\0", Parte::Torso),
    (b"Bip01 R Foot\0", Parte::Torso),
    (b"Bip01 L Toe0\0", Parte::Torso),
    (b"Bip01 R Toe0\0", Parte::Torso),
];
/// El hombro izquierdo, en [`HUESOS`].
const HOMBRO_IZQUIERDO: usize = 6;
/// Dónde está la tapa del corte en el codo, sobre el antebrazo, que mide 18. El último anillo de la malla que
/// mueve el antebrazo queda entre 0 y 2: con la tapa a su altura no hay punta.
pub const EN_EL_CODO: f32 = 1.5;
/// El plano del corte del antebrazo. El Pip-Boy va de 4,4 a 17,1: queda debajo de su borde.
pub const EN_EL_PIPBOY: f32 = 5.0;
/// Lo que queda del largo del antebrazo aplastado. No es cero: las normales siguen teniendo dirección.
pub const APLASTADO: f32 = 0.05;
/// Dónde termina la mano, con [`MANOS`].
pub const MUNIECA: f32 = -2.0;
/// Lo que queda de cada hueso juntado. No es cero para que no haya direcciones de largo cero.
pub const NADA: f32 = 1e-6;

/// Para [`prender`]: enteros, hasta el codo, sólo las manos o hasta el Pip-Boy.
pub const ENTEROS: u8 = 0;
pub const CODO: u8 = 1;
pub const MANOS: u8 = 2;
pub const PIPBOY: u8 = 3;

/// Cómo se dibuja un hueso que no va como siempre. Los largos son sobre el eje X del hueso.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Corte {
    /// Entero en un punto de `ancla`.
    Punto { ancla: u32, largo: f32 },
    /// En su lugar, con el largo aplastado contra un plano.
    Plano { largo: f32 },
}

static MODO: AtomicU8 = AtomicU8::new(ENTEROS);
/// El brazo izquierdo va estirado hasta lo agarrado: se ve entero, sin una tapa en el medio de la pantalla.
static ESTIRADO: AtomicBool = AtomicBool::new(false);
static ANOTADO: AtomicBool = AtomicBool::new(false);
static NODOS: [AtomicU32; HUESOS.len()] = [const { AtomicU32::new(0) }; HUESOS.len()];
/// Las manos, la derecha primero.
static PALMAS: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
/// Un bit por hueso anotado: los de las demás personas casi nunca pasan de acá.
static FILTRO: [AtomicU32; 8] = [const { AtomicU32::new(0) }; 8];

fn bit(nodo: u32) -> (usize, u32) {
    let b = (nodo >> 4).wrapping_mul(0x9e37_79b9) >> 24;
    ((b >> 5) as usize, 1 << (b & 31))
}

/// El juego: los huesos del esqueleto de ahora, en el orden de [`HUESOS`] (0 el que falta), y las manos.
pub fn publicar(nodos: [u32; HUESOS.len()], manos: [u32; 2]) {
    borrar();
    for (lugar, nodo) in NODOS.iter().zip(nodos) {
        lugar.store(nodo, Relaxed);
        if nodo != 0 {
            let (palabra, b) = bit(nodo);
            FILTRO[palabra].fetch_or(b, Relaxed);
        }
    }
    for (lugar, mano) in PALMAS.iter().zip(manos) {
        lugar.store(mano, Relaxed);
    }
    ANOTADO.store(true, Relaxed);
}

/// El esqueleto anotado ya no es el de ahora.
pub fn borrar() {
    MODO.store(ENTEROS, Relaxed);
    ESTIRADO.store(false, Relaxed);
    ANOTADO.store(false, Relaxed);
    FILTRO.iter().chain(&NODOS).chain(&PALMAS).for_each(|lugar| lugar.store(0, Relaxed));
}

pub fn anotado() -> bool {
    ANOTADO.load(Relaxed)
}

/// `estirado`: la izquierda llega hasta lo agarrado. Con [`MANOS`] no cambia nada.
pub fn prender(modo: u8, estirado: bool) {
    MODO.store(modo, Relaxed);
    ESTIRADO.store(estirado, Relaxed);
}

/// El dibujo: qué parte es `nodo`, si puede no dibujarse.
pub fn parte(nodo: u32) -> Option<Parte> {
    let (palabra, b) = bit(nodo);
    if nodo == 0 || FILTRO[palabra].load(Relaxed) & b == 0 {
        return None;
    }
    let cual = NODOS.iter().position(|n| n.load(Relaxed) == nodo)?;
    Some(HUESOS[cual].1)
}

/// Dónde se junta cada parte en una malla.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Anclas {
    /// El primer hueso del torso que tiene la malla.
    torso: u32,
    /// Los antebrazos y las manos, si la malla los tiene.
    codos: [u32; 2],
    manos: [u32; 2],
    modo: u8,
    /// El brazo izquierdo va entero, y su hombro si la malla lo tiene.
    estirado: bool,
    hombro: u32,
}

impl Anclas {
    /// `huesos`: los de la malla. `None` si no hay nada que cortar, que es lo de casi todas. Sólo se usan
    /// huesos de la misma malla: son los únicos que el hilo del dibujo tiene copiados.
    pub fn de(huesos: impl Iterator<Item = u32>) -> Option<Anclas> {
        let modo = MODO.load(Relaxed);
        if modo == ENTEROS {
            return None;
        }
        let palmas = [0, 1].map(|i| PALMAS[i].load(Relaxed));
        let mut anclas = Anclas { modo, estirado: modo != MANOS && ESTIRADO.load(Relaxed), ..Anclas::default() };
        let mut hay = false;
        for hueso in huesos.filter(|&hueso| hueso != 0) {
            if let Some(i) = palmas.iter().position(|&palma| palma == hueso) {
                anclas.manos[i] = hueso;
                continue;
            }
            let Some(parte) = parte(hueso) else { continue };
            match parte {
                // El primero de la lista es el que empieza en el hombro.
                Parte::Brazo(1) if anclas.estirado => {
                    if anclas.hombro == 0 || hueso == NODOS[HOMBRO_IZQUIERDO].load(Relaxed) {
                        anclas.hombro = hueso;
                    }
                }
                Parte::Antebrazo(1) | Parte::Giro(1) if anclas.estirado => {}
                Parte::Antebrazo(i) | Parte::Giro(i) => {
                    hay |= modo == MANOS || (modo == PIPBOY && matches!(parte, Parte::Antebrazo(_)));
                    if anclas.codos[i] == 0 {
                        anclas.codos[i] = hueso;
                    }
                }
                Parte::Brazo(_) => hay = true,
                Parte::Torso => {
                    hay = true;
                    if anclas.torso == 0 {
                        anclas.torso = hueso;
                    }
                }
            }
        }
        hay.then_some(anclas)
    }

    /// Cómo se dibuja `hueso`. `None` si va como siempre.
    pub fn para(&self, hueso: u32) -> Option<Corte> {
        let (ancla, largo) = match (parte(hueso)?, self.modo) {
            (Parte::Brazo(1) | Parte::Antebrazo(1) | Parte::Giro(1), _) if self.estirado => return None,
            // Junto al brazo entero: desde otro lado quedaría una punta hasta el hombro.
            (Parte::Torso, _) if self.hombro != 0 => (self.hombro, 0.0),
            (Parte::Torso, _) => (self.torso, 0.0),
            (Parte::Brazo(i) | Parte::Antebrazo(i) | Parte::Giro(i), MANOS) => match self.manos[i] {
                // Una malla sin la mano: lo que tenga del brazo, en un punto.
                0 => (self.codos[i], 0.0),
                mano => (mano, MUNIECA),
            },
            (Parte::Antebrazo(_), PIPBOY) => return Some(Corte::Plano { largo: EN_EL_PIPBOY }),
            (Parte::Antebrazo(_) | Parte::Giro(_), _) => return None,
            (Parte::Brazo(i), PIPBOY) => (self.codos[i], EN_EL_PIPBOY),
            (Parte::Brazo(i), _) => (self.codos[i], EN_EL_CODO),
        };
        Some(match ancla {
            0 => Corte::Punto { ancla: hueso, largo: 0.0 },
            ancla => Corte::Punto { ancla, largo },
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn junta_solo_los_huesos_que_no_van() {
        let nodos = std::array::from_fn(|i| if i == 20 { 0 } else { 0x1000 + 0x100 * i as u32 });
        let manos = [0x9000, 0x9100];
        publicar(nodos, manos);
        let [codo, codo_izq, brazo] = [nodos[0], nodos[1], nodos[4]];
        let (brazo_izq, torso, otro) = (nodos[6], nodos[11], nodos[15]);
        let malla = [0x5000, codo_izq, brazo_izq, torso, otro, codo, brazo, manos[0]];
        assert_eq!(Anclas::de(malla.into_iter()), None, "apagado no corta");
        prender(CODO, false);
        let punto = |ancla, largo| Some(Corte::Punto { ancla, largo });
        let a = Anclas::de(malla.into_iter()).unwrap();
        assert_eq!(a.para(brazo), punto(codo, EN_EL_CODO));
        assert_eq!(a.para(brazo_izq), punto(codo_izq, EN_EL_CODO));
        assert_eq!(a.para(otro), punto(torso, 0.0), "el torso va a un solo punto");
        for entero in [0, 0x5000, codo, codo_izq, manos[0]] {
            assert_eq!(a.para(entero), None);
        }
        // Una malla sin el antebrazo junta el brazo donde está; una de sólo manos no se toca.
        let sola = Anclas::de([brazo].into_iter()).unwrap();
        assert_eq!(sola.para(brazo), punto(brazo, 0.0));
        assert_eq!(Anclas::de([0x5000, codo, manos[0]].into_iter()), None);
        prender(PIPBOY, false);
        let a = Anclas::de(malla.into_iter()).unwrap();
        assert_eq!(a.para(brazo_izq), punto(codo_izq, EN_EL_PIPBOY));
        assert_eq!(a.para(codo_izq), Some(Corte::Plano { largo: EN_EL_PIPBOY }));
        assert_eq!((a.para(nodos[3]), a.para(manos[0])), (None, None), "la muñeca gira como siempre");
        assert!(Anclas::de([codo].into_iter()).is_some());
        // El guante del Pip-Boy empieza después del corte.
        assert_eq!(Anclas::de([nodos[3], manos[1]].into_iter()), None);
        // Estirado, el brazo izquierdo va entero con el torso en su hombro; el derecho se corta igual.
        for modo in [CODO, PIPBOY] {
            prender(modo, true);
            let a = Anclas::de(malla.into_iter()).unwrap();
            assert_eq!((a.para(codo_izq), a.para(brazo_izq), a.para(nodos[3])), (None, None, None));
            assert_eq!((a.para(torso), a.para(otro)), (punto(brazo_izq, 0.0), punto(brazo_izq, 0.0)));
            assert!(matches!(a.para(brazo), Some(Corte::Punto { ancla, .. }) if ancla == codo));
            assert_eq!(Anclas::de([nodos[7], codo_izq].into_iter()), None, "sólo ese brazo: no hay corte");
        }
        assert_eq!(HUESOS[HOMBRO_IZQUIERDO].0, b"Bip01 L UpperArm\0");
        prender(MANOS, true);
        assert_eq!(Anclas::de(malla.into_iter()).unwrap().para(brazo_izq), punto(codo_izq, 0.0));
        prender(MANOS, false);
        let a = Anclas::de(malla.into_iter()).unwrap();
        assert_eq!((a.para(brazo), a.para(codo)), (punto(manos[0], MUNIECA), punto(manos[0], MUNIECA)));
        assert_eq!(a.para(codo_izq), punto(codo_izq, 0.0), "esta malla no tiene la mano izquierda");
        assert_eq!((a.para(brazo_izq), a.para(manos[0])), (punto(codo_izq, 0.0), None));
        borrar();
        prender(CODO, false);
        assert_eq!(Anclas::de(malla.into_iter()), None, "esqueleto viejo olvidado");
        prender(ENTEROS, false);
    }
}
