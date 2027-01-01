//! Los brazos de primera persona cortados pasando el codo, como en los juegos de realidad virtual: el hombro y
//! el pecho no tapan la pantalla cuando el brazo se mueve. El dibujo junta en un punto los huesos de más
//! arriba; la malla entre ellos queda sin superficie.
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

/// Qué parte del cuerpo mueve un hueso que no se dibuja.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Parte {
    Torso,
    /// Del hombro al codo: 0 el derecho, 1 el izquierdo.
    Brazo(usize),
}

/// Los huesos que se juntan, por nombre en el esqueleto. El que falte no cuenta.
pub const HUESOS: [(&[u8], Parte); 23] = [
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
/// Lo que queda de cada hueso juntado. No es cero para que no haya direcciones de largo cero.
pub const NADA: f32 = 1e-6;

static PRENDIDO: AtomicBool = AtomicBool::new(false);
static ANOTADO: AtomicBool = AtomicBool::new(false);
static NODOS: [AtomicU32; HUESOS.len()] = [const { AtomicU32::new(0) }; HUESOS.len()];
/// Los antebrazos, el derecho primero.
static CODOS: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
/// Un bit por hueso anotado: los de las demás personas casi nunca pasan de acá.
static FILTRO: [AtomicU32; 8] = [const { AtomicU32::new(0) }; 8];

fn bit(nodo: u32) -> (usize, u32) {
    let b = (nodo >> 4).wrapping_mul(0x9e37_79b9) >> 24;
    ((b >> 5) as usize, 1 << (b & 31))
}

/// El juego: los huesos del esqueleto de ahora, en el orden de [`HUESOS`] (0 el que falta), y los antebrazos.
pub fn publicar(nodos: [u32; HUESOS.len()], codos: [u32; 2]) {
    borrar();
    for (lugar, nodo) in NODOS.iter().zip(nodos) {
        lugar.store(nodo, Relaxed);
        if nodo != 0 {
            let (palabra, b) = bit(nodo);
            FILTRO[palabra].fetch_or(b, Relaxed);
        }
    }
    for (lugar, codo) in CODOS.iter().zip(codos) {
        lugar.store(codo, Relaxed);
    }
    ANOTADO.store(true, Relaxed);
}

/// El esqueleto anotado ya no es el de ahora.
pub fn borrar() {
    PRENDIDO.store(false, Relaxed);
    ANOTADO.store(false, Relaxed);
    FILTRO.iter().chain(&NODOS).chain(&CODOS).for_each(|lugar| lugar.store(0, Relaxed));
}

pub fn anotado() -> bool {
    ANOTADO.load(Relaxed)
}

pub fn prender(si: bool) {
    PRENDIDO.store(si, Relaxed);
}

/// El dibujo: qué parte es `nodo`, si no se dibuja.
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
    /// Los antebrazos, si la malla los tiene.
    codos: [u32; 2],
}

impl Anclas {
    /// `huesos`: los de la malla. `None` si no hay nada que juntar, que es lo de casi todas. Sólo se usan
    /// huesos de la misma malla: son los únicos que el hilo del dibujo tiene copiados.
    pub fn de(huesos: impl Iterator<Item = u32>) -> Option<Anclas> {
        if !PRENDIDO.load(Relaxed) {
            return None;
        }
        let codos = [0, 1].map(|i| CODOS[i].load(Relaxed));
        let mut anclas = Anclas::default();
        let mut hay = false;
        for hueso in huesos.filter(|&hueso| hueso != 0) {
            if let Some(i) = codos.iter().position(|&codo| codo == hueso) {
                anclas.codos[i] = hueso;
            } else if let Some(parte) = parte(hueso) {
                hay = true;
                if parte == Parte::Torso && anclas.torso == 0 {
                    anclas.torso = hueso;
                }
            }
        }
        hay.then_some(anclas)
    }

    /// El hueso donde se junta `hueso` y cuánto para atrás sobre su largo. `None` si se dibuja como siempre.
    pub fn para(&self, hueso: u32) -> Option<(u32, f32)> {
        let (ancla, atras) = match parte(hueso)? {
            Parte::Torso => (self.torso, 0.0),
            Parte::Brazo(cual) => (self.codos[cual], PASANDO_EL_CODO),
        };
        Some(if ancla == 0 { (hueso, 0.0) } else { (ancla, atras) })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn junta_solo_los_huesos_de_arriba_del_codo() {
        let nodos = std::array::from_fn(|i| if i == 19 { 0 } else { 0x1000 + 0x100 * i as u32 });
        let codos = [0x9000, 0x9100];
        publicar(nodos, codos);
        let malla = [0x5000, codos[1], nodos[2], nodos[7], nodos[11], codos[0], nodos[0]];
        assert_eq!(Anclas::de(malla.into_iter()), None, "apagado no corta");
        prender(true);
        let a = Anclas::de(malla.into_iter()).unwrap();
        assert_eq!(a.para(nodos[0]), Some((codos[0], PASANDO_EL_CODO)));
        assert_eq!(a.para(nodos[2]), Some((codos[1], PASANDO_EL_CODO)));
        assert_eq!(a.para(nodos[11]), Some((nodos[7], 0.0)), "el torso va a un solo punto");
        for entero in [0, 0x5000, codos[0], codos[1]] {
            assert_eq!(a.para(entero), None);
        }
        // Una malla sin el antebrazo junta el brazo donde está; una de sólo manos no se toca.
        let sola = Anclas::de([nodos[0]].into_iter()).unwrap();
        assert_eq!(sola.para(nodos[0]), Some((nodos[0], 0.0)));
        assert_eq!(Anclas::de([0x5000, codos[0]].into_iter()), None);
        borrar();
        prender(true);
        assert_eq!(Anclas::de(malla.into_iter()), None, "esqueleto viejo olvidado");
        prender(false);
    }
}
