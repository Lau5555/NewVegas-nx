//! La luz del Pip-Boy sale del brazo que lo lleva: cuánto se corre en cada cuadro, y cómo vuelve a su
//! lugar.
use crate::Vec3;

/// Qué parte de lo que falta se acerca por segundo.
const POR_SEGUNDO: f32 = 12.0;
/// Con menos que esto la luz queda quieta: el pulso de la mano no la hace temblar.
const QUIETA: f32 = 0.75;
/// Una mano más lejos del ojo que esto no es la que se ve.
pub const ALCANCE: f32 = 90.0;
/// Cuánto se acerca la luz de la mano hacia el ojo, para no quedar adentro del brazo.
const HACIA_EL_OJO: f32 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Corrida {
    quien: u32,
    original: Vec3,
    puesta: Vec3,
}

/// La luz que se está corriendo, si hay una.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Luz(Option<Corrida>);

fn resta(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn largo(v: Vec3) -> f32 {
    v.iter().map(|x| x * x).sum::<f32>().sqrt()
}

/// Dónde va la luz con la mano en `mano` y el ojo en `ojo`.
pub fn lugar(ojo: Vec3, mano: Vec3) -> Option<Vec3> {
    let hasta = resta(ojo, mano);
    let lejos = largo(hasta);
    (lejos <= ALCANCE).then(|| [0, 1, 2].map(|i| mano[i] + hasta[i] * HACIA_EL_OJO))
}

impl Luz {
    pub const fn ninguna() -> Luz {
        Luz(None)
    }

    /// Hay una luz corrida que todavía no volvió.
    pub fn corrida(&self) -> bool {
        self.0.is_some()
    }

    /// Dónde poner la luz `quien`, que está en `local`. Sin `destino` vuelve adonde la puso el juego.
    /// `None`: no se toca.
    pub fn paso(&mut self, quien: u32, local: Vec3, destino: Option<Vec3>, segundos: f32) -> Option<Vec3> {
        if quien == 0 || !local.iter().all(|x| x.is_finite()) {
            self.0 = None;
            return None;
        }
        let destino = destino.filter(|d| d.iter().all(|x| x.is_finite()));
        // Otra luz, o el juego la movió: su lugar es éste.
        let era = self.0.filter(|c| c.quien == quien && c.puesta == local);
        if era.is_none() && destino.is_none() {
            self.0 = None;
            return None;
        }
        let c = era.unwrap_or(Corrida { quien, original: local, puesta: local });
        let hasta = destino.unwrap_or(c.original);
        let falta = resta(hasta, local);
        if largo(falta) < QUIETA {
            if destino.is_some() {
                self.0 = Some(c);
                return None;
            }
            self.0 = None;
            return Some(c.original);
        }
        let parte = (segundos * POR_SEGUNDO).clamp(0.0, 1.0);
        let puesta = [0, 1, 2].map(|i| local[i] + falta[i] * parte);
        self.0 = Some(Corrida { puesta, ..c });
        Some(puesta)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const S: f32 = 1.0 / 30.0;

    fn andar(luz: &mut Luz, mut en: Vec3, destino: Option<Vec3>, cuadros: usize) -> Vec3 {
        for _ in 0..cuadros {
            en = luz.paso(7, en, destino, S).unwrap_or(en);
        }
        en
    }

    #[test]
    fn va_a_la_mano_y_vuelve_exacta() {
        let (mut luz, casa) = (Luz::ninguna(), [0.0, 0.0, 100.0]);
        let mano = Some([10.0, 30.0, 80.0]);
        let primero = luz.paso(7, casa, mano, S).unwrap();
        assert!(primero[1] > 0.0 && primero[1] < 30.0, "de a poco");
        let en = andar(&mut luz, primero, mano, 60);
        assert!(largo(resta(en, [10.0, 30.0, 80.0])) < QUIETA);
        // El pulso no la mueve.
        assert_eq!(luz.paso(7, en, Some([10.1, 30.1, 80.0]), S), None);
        assert!(luz.corrida());
        assert_eq!(andar(&mut luz, en, None, 90), casa);
        assert!(!luz.corrida());
        assert_eq!(luz.paso(7, casa, None, S), None);
    }

    #[test]
    fn si_el_juego_la_mueve_o_la_cambia_ese_es_su_lugar() {
        let mut luz = Luz::ninguna();
        andar(&mut luz, [0.0; 3], Some([0.0, 30.0, 0.0]), 10);
        let otra = [5.0, 5.0, 5.0];
        let en = luz.paso(7, otra, Some([0.0, 30.0, 0.0]), S).unwrap();
        assert_eq!(andar(&mut luz, en, None, 90), otra);
        andar(&mut luz, otra, Some([0.0, 30.0, 0.0]), 5);
        // Una luz nueva sin mano no se toca; apagada se olvida.
        assert_eq!(luz.paso(8, otra, None, S), None);
        assert!(!luz.corrida());
        andar(&mut luz, otra, Some([0.0, 30.0, 0.0]), 5);
        assert_eq!(luz.paso(0, otra, None, S), None);
        assert!(!luz.corrida());
    }

    #[test]
    fn una_mano_lejana_no_cuenta() {
        assert_eq!(lugar([0.0; 3], [0.0, 40.0, 0.0]), Some([0.0, 30.0, 0.0]));
        assert_eq!(lugar([0.0; 3], [0.0, 400.0, 0.0]), None);
        let mut luz = Luz::ninguna();
        assert_eq!(luz.paso(7, [0.0; 3], Some([f32::NAN, 0.0, 0.0]), S), None);
    }
}
