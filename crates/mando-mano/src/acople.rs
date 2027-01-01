//! Las dos manos en un arma larga: mientras apuntan juntas, el arma va hacia el promedio de las dos.
//!
//! Los dos mandos no comparten hacia dónde queda el frente, así que no se comparan sus direcciones
//! sino cuánto giró cada uno desde que se acoplaron: enganchar no mueve el arma.

use super::{Angulos, Centro, GRADO, Mat3, aplicar_a, centrar, media_vuelta};

/// Hasta dónde pueden diferir para acoplarse (en altura) y para seguir acopladas.
const PARECIDAS: f32 = 35.0 * GRADO;
/// Lo que tarda en irse lo que puso la otra mano, en milisegundos.
const VUELTA_MS: f32 = 150.0;

#[derive(Default)]
pub(crate) struct Acople {
    /// Cómo estaban la derecha y la izquierda al acoplarse.
    centros: Option<[Centro; 2]>,
    /// Se separaron: hasta que no se suelte y se vuelva a pedir, no se acoplan.
    separadas: bool,
    propia: Angulos,
    resto: Angulos,
}

impl Acople {
    /// Las dos vuelven a contar desde donde están.
    pub fn recentrar(&mut self) {
        *self = Self { separadas: self.separadas, ..Self::default() };
    }

    /// Haberse separado no impide volver a unirse.
    pub fn perdonar(&mut self) {
        self.separadas = false;
    }

    pub fn acopladas(&self) -> bool {
        self.centros.is_some()
    }

    /// Lo que hay que sumarle a la derecha.
    pub fn suma(&self) -> Angulos {
        [self.propia[0] + self.resto[0], self.propia[1] + self.resto[1]]
    }

    /// `manos`: la derecha y la izquierda, del mando al mundo; `None` si no se pide acoplarlas.
    /// Da lo que la izquierda corrió el apuntado en esta lectura.
    pub fn paso(&mut self, manos: Option<[Mat3; 2]>, ms: f32) -> Angulos {
        let queda = (-ms.max(0.0) / VUELTA_MS).exp();
        self.resto = self.resto.map(|v| v * queda);
        let Some(manos) = manos else {
            self.separadas = false;
            self.dejar();
            return [0.0; 2];
        };
        let Some(centros) = self.centros else {
            let [d, i] = manos.map(altura);
            if !self.separadas && (d - i).abs() < PARECIDAS {
                self.centros = centrar(manos[0]).zip(centrar(manos[1])).map(|(d, i)| [d, i]);
            }
            return [0.0; 2];
        };
        let [d, i]: [Angulos; 2] = std::array::from_fn(|m| centros[m].angulos(manos[m]));
        let aparte = [media_vuelta(i[0] - d[0]), i[1] - d[1]];
        if aparte[0].hypot(aparte[1]) > PARECIDAS {
            self.separadas = true;
            self.dejar();
            return [0.0; 2];
        }
        let antes = std::mem::replace(&mut self.propia, aparte.map(|v| v / 2.0));
        [self.propia[0] - antes[0], self.propia[1] - antes[1]]
    }

    fn dejar(&mut self) {
        self.resto = self.suma();
        self.propia = [0.0; 2];
        self.centros = None;
    }
}

/// Cuánto levanta la punta del mando.
fn altura(al_mundo: Mat3) -> f32 {
    aplicar_a(al_mundo, [0.0, 1.0, 0.0])[2].clamp(-1.0, 1.0).asin()
}
