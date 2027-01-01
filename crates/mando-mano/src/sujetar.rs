//! Sujetar a una persona de pie con la mano izquierda: a quién, a qué distancia y con qué velocidad se la
//! trae para que siga a la mano. El juego la mueve por su propia física, así las paredes la frenan.
use crate::Vec3;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// Lo más cerca y lo más lejos que queda del jugador.
const CERCA: f32 = 55.0;
const LEJOS: f32 = 150.0;
/// Si queda a esto de donde la llevaría la mano (una pared, un salto), se suelta.
const SE_ZAFA: f32 = 170.0;
/// Qué parte de lo que falta se corrige por segundo, y hasta qué velocidad. Corriendo, el jugador anda por 400.
const POR_SEGUNDO: f32 = 8.0;
const TOPE: f32 = 550.0;

/// Si delante de la mano hay una persona para sujetar.
static HAY: AtomicBool = AtomicBool::new(false);

pub fn publicar_persona(si: bool) {
    HAY.store(si, Relaxed);
}

pub fn hay_persona() -> bool {
    HAY.load(Relaxed)
}

/// Lo que hace la mano.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Mano {
    #[default]
    Abierta,
    /// Cerrada y todavía sin nadie.
    Busca,
    /// La ficha de la persona y a qué distancia se la tomó, sin contar lo que adelantaba la mano.
    Sujeta { quien: u32, lejos: f32 },
    /// Se le fue: hay que abrirla para volver a sujetar.
    Vacia,
}

impl Mano {
    /// Cada cuadro. `ocupada`: lleva un objeto o un cuerpo.
    pub fn paso(self, cerrada: bool, ocupada: bool) -> Mano {
        match self {
            _ if !cerrada => Mano::Abierta,
            _ if ocupada => Mano::Vacia,
            Mano::Abierta => Mano::Busca,
            igual => igual,
        }
    }

    pub fn tomar(quien: u32, distancia: f32, avance: f32) -> Mano {
        Mano::Sujeta { quien, lejos: distancia.clamp(CERCA, LEJOS) - avance }
    }
}

/// La velocidad, en unidades del juego por segundo, que la lleva adonde apunta la mano; `None` si se zafó.
/// `rumbo`: hacia dónde mira el jugador, en radianes desde el norte y hacia la derecha.
pub fn velocidad(jugador: Vec3, persona: Vec3, rumbo: f32, lejos: f32) -> Option<Vec3> {
    let lejos = lejos.clamp(CERCA, LEJOS);
    let (s, c) = rumbo.sin_cos();
    let falta = [jugador[0] + s * lejos - persona[0], jugador[1] + c * lejos - persona[1]];
    let cuanto = falta[0].hypot(falta[1]);
    // Otro piso también la suelta. Con algo que no es un número, no se mueve a nadie.
    if !(cuanto <= SE_ZAFA && (jugador[2] - persona[2]).abs() <= SE_ZAFA) {
        return None;
    }
    let por = POR_SEGUNDO.min(TOPE / cuanto.max(1.0));
    Some([falta[0] * por, falta[1] * por, 0.0])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    #[test]
    fn la_persona_sigue_a_la_mano_y_queda_a_la_distancia_en_que_se_la_tomo() {
        let mut ella = [100.0, 0.0, 0.0];
        for _ in 0..60 {
            let v = velocidad([0.0; 3], ella, 0.0, 100.0).unwrap();
            assert!(v[0].hypot(v[1]) <= TOPE + 0.1);
            ella = [ella[0] + v[0] / 30.0, ella[1] + v[1] / 30.0, 0.0];
        }
        assert!(ella[0].abs() < 1.0 && (ella[1] - 100.0).abs() < 1.0, "{ella:?}");
        // En su lugar no se la empuja, y girar a la derecha la lleva al este.
        let v = velocidad([0.0; 3], [100.0, 0.0, 0.0], FRAC_PI_2, 100.0).unwrap();
        assert!(v[0].abs() < 0.1 && v[1].abs() < 0.1);
    }

    #[test]
    fn corriendo_la_lleva_y_lejos_se_zafa() {
        let (mut yo, mut ella) = (0.0, 100.0);
        for _ in 0..90 {
            yo += 400.0 / 30.0;
            let v = velocidad([0.0, yo, 0.0], [0.0, ella, 0.0], 0.0, 100.0).expect("no se suelta corriendo");
            ella += v[1] / 30.0;
        }
        assert!(velocidad([0.0; 3], [0.0, 400.0, 0.0], 0.0, 100.0).is_none());
        assert!(velocidad([0.0; 3], [0.0, 100.0, 300.0], 0.0, 100.0).is_none());
        assert!(velocidad([0.0; 3], [f32::NAN, 0.0, 0.0], 0.0, 100.0).is_none());
    }

    #[test]
    fn se_suelta_al_abrir_la_mano_y_no_se_vuelve_a_tomar_sola() {
        let tomada = Mano::tomar(7, 20.0, 5.0);
        assert_eq!(tomada, Mano::Sujeta { quien: 7, lejos: CERCA - 5.0 });
        assert_eq!(Mano::Abierta.paso(true, false), Mano::Busca);
        assert_eq!(tomada.paso(true, false), tomada);
        assert_eq!(tomada.paso(false, false), Mano::Abierta);
        assert_eq!(Mano::Busca.paso(true, true), Mano::Vacia, "ya lleva un objeto");
        assert_eq!(Mano::Vacia.paso(true, false), Mano::Vacia);
        assert_eq!(Mano::Vacia.paso(false, false), Mano::Abierta);
    }
}
