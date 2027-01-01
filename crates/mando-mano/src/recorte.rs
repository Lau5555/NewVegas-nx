//! Los brazos de primera persona cortados pasando el codo, o en la muñeca, como en los juegos de realidad
//! virtual: el hombro y el pecho no tapan la pantalla cuando el brazo se mueve. El dibujo junta en un punto
//! los huesos de más arriba; la malla entre ellos queda sin superficie.
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering::Relaxed};

/// Qué parte del cuerpo mueve un hueso que no se dibuja.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Parte {
    Torso,
    /// Del hombro al codo: 0 el derecho, 1 el izquierdo.
    Brazo(usize),
    /// Del codo a la muñeca: no se dibuja sólo con [`MANOS`].
    Antebrazo(usize),
}

/// Los huesos que se juntan, por nombre en el esqueleto. El que falte no cuenta.
pub const HUESOS: [(&[u8], Parte); 27] = [
    (b"Bip01 R Forearm\0", Parte::Antebrazo(0)),
    (b"Bip01 L Forearm\0", Parte::Antebrazo(1)),
    (b"Bip01 R ForeTwist\0", Parte::Antebrazo(0)),
    (b"Bip01 L ForeTwist\0", Parte::Antebrazo(1)),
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
/// Cuánto antes del codo termina el brazo. El antebrazo mide 18.
pub const PASANDO_EL_CODO: f32 = 5.0;
/// Cuánto antes de la mano termina, con [`MANOS`].
pub const MUNIECA: f32 = 2.0;
/// Lo que queda de cada hueso juntado. No es cero para que no haya direcciones de largo cero.
pub const NADA: f32 = 1e-6;

/// Para [`prender`]: enteros, hasta el codo o sólo las manos.
pub const ENTEROS: u8 = 0;
pub const CODO: u8 = 1;
pub const MANOS: u8 = 2;

static MODO: AtomicU8 = AtomicU8::new(ENTEROS);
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
    ANOTADO.store(false, Relaxed);
    FILTRO.iter().chain(&NODOS).chain(&PALMAS).for_each(|lugar| lugar.store(0, Relaxed));
}

pub fn anotado() -> bool {
    ANOTADO.load(Relaxed)
}

pub fn prender(modo: u8) {
    MODO.store(modo, Relaxed);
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
    solo_manos: bool,
}

impl Anclas {
    /// `huesos`: los de la malla. `None` si no hay nada que juntar, que es lo de casi todas. Sólo se usan
    /// huesos de la misma malla: son los únicos que el hilo del dibujo tiene copiados.
    pub fn de(huesos: impl Iterator<Item = u32>) -> Option<Anclas> {
        let modo = MODO.load(Relaxed);
        if modo == ENTEROS {
            return None;
        }
        let palmas = [0, 1].map(|i| PALMAS[i].load(Relaxed));
        let mut anclas = Anclas { solo_manos: modo == MANOS, ..Anclas::default() };
        let mut hay = false;
        for hueso in huesos.filter(|&hueso| hueso != 0) {
            if let Some(i) = palmas.iter().position(|&palma| palma == hueso) {
                anclas.manos[i] = hueso;
                continue;
            }
            match parte(hueso) {
                None => {}
                Some(Parte::Antebrazo(i)) => {
                    hay |= anclas.solo_manos;
                    if anclas.codos[i] == 0 {
                        anclas.codos[i] = hueso;
                    }
                }
                Some(parte) => {
                    hay = true;
                    if parte == Parte::Torso && anclas.torso == 0 {
                        anclas.torso = hueso;
                    }
                }
            }
        }
        hay.then_some(anclas)
    }

    /// El hueso donde se junta `hueso` y cuánto para atrás sobre su largo. `None` si se dibuja como siempre.
    pub fn para(&self, hueso: u32) -> Option<(u32, f32)> {
        let (ancla, atras) = match parte(hueso)? {
            Parte::Torso => (self.torso, 0.0),
            Parte::Antebrazo(_) if !self.solo_manos => return None,
            Parte::Brazo(i) | Parte::Antebrazo(i) => match (self.solo_manos, self.manos[i]) {
                (false, _) => (self.codos[i], PASANDO_EL_CODO),
                // Una malla sin la mano: lo que tenga del brazo, en un punto.
                (true, 0) => (self.codos[i], 0.0),
                (true, mano) => (mano, MUNIECA),
            },
        };
        Some(if ancla == 0 { (hueso, 0.0) } else { (ancla, atras) })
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
        prender(CODO);
        let a = Anclas::de(malla.into_iter()).unwrap();
        assert_eq!(a.para(brazo), Some((codo, PASANDO_EL_CODO)));
        assert_eq!(a.para(brazo_izq), Some((codo_izq, PASANDO_EL_CODO)));
        assert_eq!(a.para(otro), Some((torso, 0.0)), "el torso va a un solo punto");
        for entero in [0, 0x5000, codo, codo_izq, manos[0]] {
            assert_eq!(a.para(entero), None);
        }
        // Una malla sin el antebrazo junta el brazo donde está; una de sólo manos no se toca.
        let sola = Anclas::de([brazo].into_iter()).unwrap();
        assert_eq!(sola.para(brazo), Some((brazo, 0.0)));
        assert_eq!(Anclas::de([0x5000, codo, manos[0]].into_iter()), None);
        prender(MANOS);
        let a = Anclas::de(malla.into_iter()).unwrap();
        assert_eq!((a.para(brazo), a.para(codo)), (Some((manos[0], MUNIECA)), Some((manos[0], MUNIECA))));
        assert_eq!(a.para(codo_izq), Some((codo_izq, 0.0)), "esta malla no tiene la mano izquierda");
        assert_eq!((a.para(brazo_izq), a.para(manos[0])), (Some((codo_izq, 0.0)), None));
        borrar();
        prender(CODO);
        assert_eq!(Anclas::de(malla.into_iter()), None, "esqueleto viejo olvidado");
        prender(ENTEROS);
    }
}
