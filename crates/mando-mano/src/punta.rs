//! Cuándo un arma de una mano va de punta en lugar de parada: al bajar el mando, de a poco, y al empujarlo
//! hacia adelante. Moviéndolo de costado sigue parada, y corta.
use super::{aplicar_a, arco, punto, traspuesta, Mat3, Vec3, DESCANSO_ABAJO, GRADO};

/// Desde cuánto hay que bajar la mano, y dónde la hoja ya va entera de punta.
const BAJAR: [f32; 2] = [10.0 * GRADO, 40.0 * GRADO];
/// Lo que empuja una estocada, en gravedades, y qué parte de la sacudida tiene que ir hacia adelante.
const EMPUJE: f32 = 1.2;
const DERECHA: f32 = 0.7;
/// Girando más rápido que esto (radianes por segundo) es un corte.
const CORTANDO: f32 = 5.0;
/// Cuánto sigue de punta después de empujar, y cuánto no cuenta el freno de haber llevado la mano atrás.
const DURA_MS: f32 = 350.0;
const ATRAS_MS: f32 = 250.0;
/// Cuánto tarda en ponerse de punta y en volver.
const IDA_MS: f32 = 70.0;
const VUELTA_MS: f32 = 200.0;
/// Lo más que gira la muñeca.
const TOPE: f32 = 80.0 * GRADO;

#[derive(Default)]
pub struct Punta {
    puesta: f32,
    queda: f32,
    atras: f32,
}

impl Punta {
    /// Una lectura: 0 es parada y 1 de punta. `cabeceo` positivo hacia abajo; `empuje` y `sacudida` en gravedades.
    pub fn paso(&mut self, cabeceo: f32, empuje: f32, sacudida: f32, rapidez: f32, ms: f32) -> f32 {
        self.queda -= ms;
        self.atras -= ms;
        if self.queda <= 0.0 && empuje < -EMPUJE * 0.6 {
            self.atras = ATRAS_MS;
        }
        let derecha = empuje > EMPUJE && empuje >= sacudida * DERECHA && rapidez < CORTANDO;
        if derecha && self.atras <= 0.0 {
            self.queda = DURA_MS;
        }
        let baja = if cabeceo > DESCANSO_ABAJO {
            0.0
        } else {
            ((cabeceo - BAJAR[0]) / (BAJAR[1] - BAJAR[0])).clamp(0.0, 1.0)
        };
        let meta = if self.queda > 0.0 { 1.0 } else { baja };
        let falta = meta - self.puesta;
        self.puesta += falta.clamp(-ms / VUELTA_MS, ms / IDA_MS);
        self.puesta
    }
}

/// El giro propio de la mano que lleva la hoja hacia `adelante`. `mano`: cómo está la mano sin ese giro;
/// `hoja`: hacia dónde sale la hoja, en los ejes de la mano; `parte`: lo que dice [`Punta`].
pub fn giro(mano: Mat3, hoja: Vec3, adelante: Vec3, parte: f32) -> Option<Mat3> {
    let meta = aplicar_a(traspuesta(mano), adelante);
    let [a, b] = [hoja, meta].map(|v| punto(v, v).sqrt());
    if !(a.is_finite() && b.is_finite()) || a < 1e-3 || b < 1e-3 {
        return None;
    }
    let (de, a) = (hoja.map(|v| v / a), meta.map(|v| v / b));
    let entero = punto(de, a).clamp(-1.0, 1.0).acos();
    let cuanto = (entero * parte.clamp(0.0, 1.0)).min(TOPE);
    // Casi al revés no se sabe por qué lado.
    if cuanto < 0.1 * GRADO || entero > 175.0 * GRADO {
        return None;
    }
    let [x, y] = [(entero - cuanto).sin(), cuanto.sin()];
    arco(de, std::array::from_fn(|i| de[i] * x + a[i] * y))
}

#[cfg(test)]
mod pruebas {
    use super::super::rotacion;
    use super::*;

    fn seguido(p: &mut Punta, cabeceo: f32, empuje: f32, rapidez: f32, n: usize) -> f32 {
        (0..n).map(|_| p.paso(cabeceo, empuje, empuje.abs(), rapidez, 10.0)).last().unwrap()
    }

    #[test]
    fn bajar_la_mano_la_pone_de_punta_de_a_poco() {
        let mut p = Punta::default();
        assert_eq!(seguido(&mut p, 5.0 * GRADO, 0.0, 0.0, 50), 0.0);
        let medio = seguido(&mut p, 25.0 * GRADO, 0.0, 0.0, 50);
        assert!((medio - 0.5).abs() < 0.01);
        assert!(seguido(&mut p, 45.0 * GRADO, 0.0, 0.0, 50) > 0.99);
        assert_eq!(seguido(&mut p, 60.0 * GRADO, 0.0, 0.0, 50), 0.0, "descansando no");
    }

    #[test]
    fn una_estocada_la_pone_de_punta_y_despues_vuelve() {
        let mut p = Punta::default();
        assert!(seguido(&mut p, 0.0, 2.0, 1.0, 8) > 0.99);
        assert!(seguido(&mut p, 0.0, -2.0, 1.0, 10) > 0.99, "el freno no la saca");
        assert_eq!(seguido(&mut p, 0.0, 0.0, 0.0, 60), 0.0);
    }

    #[test]
    fn ni_un_corte_ni_llevar_la_mano_atras_son_estocadas() {
        assert_eq!(seguido(&mut Punta::default(), 0.0, 2.0, 9.0, 8), 0.0);
        let mut de_lado = Punta::default();
        assert_eq!(de_lado.paso(0.0, 1.5, 4.0, 1.0, 10.0), 0.0);
        let mut atras = Punta::default();
        seguido(&mut atras, 0.0, -2.0, 1.0, 8);
        assert_eq!(seguido(&mut atras, 0.0, 2.0, 1.0, 8), 0.0);
    }

    #[test]
    fn el_giro_lleva_la_hoja_hacia_adelante() {
        let mano = rotacion([30.0 * GRADO, -20.0 * GRADO]);
        let (hoja, adelante) = ([0.0, 0.5, 2.0], [0.3, 0.9, -0.2]);
        let hacia = |parte: f32| {
            let g = giro(mano, hoja, adelante, parte).unwrap();
            let v = aplicar_a(mano, aplicar_a(g, hoja));
            punto(v, adelante) / (punto(v, v) * punto(adelante, adelante)).sqrt()
        };
        let quieta = aplicar_a(mano, hoja);
        let antes = (punto(quieta, adelante) / (punto(hoja, hoja) * punto(adelante, adelante)).sqrt()).acos();
        assert!((hacia(0.5).acos() - antes / 2.0).abs() < 0.01);
        assert!((hacia(1.0).acos() - (antes - TOPE).max(0.0)).abs() < 0.01);
        assert!(giro(mano, hoja, adelante, 0.0).is_none());
        assert!(giro(mano, [0.0; 3], adelante, 1.0).is_none());
    }
}
