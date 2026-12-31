//! La retícula propia: el juego publica dónde va y cuánto se abre, `d3d9-wgpu` la dibuja.

use super::opciones::{self, AlApuntar};
use super::{aplicar_a, rotacion, Angulos};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Lo que abre cada disparo, su tope (radianes) y lo que tarda en cerrarse.
const POR_DISPARO: f32 = 0.012;
const TOPE_DISPARO: f32 = 0.05;
const CIERRE: f32 = 0.18;
/// Una publicación más vieja es de una partida que ya no se dibuja (menú, carga).
const VIGENCIA: Duration = Duration::from_millis(300);

/// Lo más lejos del centro que se dibuja.
const BORDE: f32 = 0.92;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reticula {
    /// De -1 a 1, con y hacia arriba.
    pub centro: [f32; 2],
    /// Del centro a cada rayita, en mitades del alto de la pantalla.
    pub abertura: f32,
    pub color: [f32; 3],
}

static ACTUAL: Mutex<Option<(Instant, Reticula)>> = Mutex::new(None);
static DISPARO: Mutex<Option<(Instant, f32)>> = Mutex::new(None);

pub fn publicar(r: Option<Reticula>) {
    *ACTUAL.lock().unwrap_or_else(PoisonError::into_inner) = r.map(|r| (Instant::now(), r));
}

pub fn actual() -> Option<Reticula> {
    let (cuando, r) = (*ACTUAL.lock().unwrap_or_else(PoisonError::into_inner))?;
    (cuando.elapsed() < VIGENCIA).then_some(r)
}

fn queda((cuando, cuanto): (Instant, f32), ahora: Instant) -> f32 {
    cuanto * (-ahora.saturating_duration_since(cuando).as_secs_f32() / CIERRE).exp()
}

/// El jugador disparó.
pub fn disparo() {
    let ahora = Instant::now();
    let mut d = DISPARO.lock().unwrap_or_else(PoisonError::into_inner);
    let antes = d.map_or(0.0, |d| queda(d, ahora));
    *d = Some((ahora, (antes + POR_DISPARO).min(TOPE_DISPARO)));
}

/// Lo que los últimos disparos todavía abren la retícula, en radianes.
pub fn retroceso() -> f32 {
    let d = *DISPARO.lock().unwrap_or_else(PoisonError::into_inner);
    d.map_or(0.0, |d| queda(d, Instant::now()))
}

/// Si se tiene que ver también con la mira de hierro: el juego ahí la esconde porque el arma está en el
/// medio, y con la mano no lo está.
pub fn con_la_mira() -> bool {
    super::activa() && opciones::al_apuntar() == AlApuntar::Sigue
}

/// Dónde cae en la pantalla lo que apunta la mano. `tangentes`: las de medio campo de visión, a lo
/// ancho y a lo alto.
pub fn en_pantalla(mano: Angulos, tangentes: [f32; 2]) -> [f32; 2] {
    let d = aplicar_a(rotacion(mano), [0.0, 1.0, 0.0]);
    if d[1] < 0.1 || tangentes.iter().any(|t| !t.is_finite() || *t < 0.01) {
        return [0.0; 2];
    }
    // Sin salirse: en el borde se sigue viendo para qué lado apunta.
    [d[0] / d[1] / tangentes[0], d[2] / d[1] / tangentes[1]].map(|v| v.clamp(-BORDE, BORDE))
}

/// La abertura para un cono de `angulo` radianes.
pub fn abertura(angulo: f32, tangente_alto: f32) -> f32 {
    if !angulo.is_finite() || !(tangente_alto > 0.01) {
        return 0.0;
    }
    (angulo.clamp(0.0, 0.5).tan() / tangente_alto).min(0.4)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cae_donde_apunta_la_mano() {
        let t = [1.0, 0.5];
        assert_eq!(en_pantalla([0.0; 2], t), [0.0; 2]);
        let [x, y] = en_pantalla([0.3, 0.2], t);
        assert!(x > 0.29 && y < -0.39, "derecha y abajo: {x} {y}");
        assert_eq!(en_pantalla([0.6, -0.5], [0.4, 0.3]), [BORDE; 2], "no se va de la pantalla");
        assert_eq!(en_pantalla([0.3, 0.2], [f32::NAN, 1.0]), [0.0; 2]);
    }

    #[test]
    fn se_abre_con_el_cono_y_con_los_disparos() {
        assert_eq!(abertura(0.0, 0.5), 0.0);
        assert!(abertura(0.05, 0.5) > abertura(0.02, 0.5) && abertura(3.0, 0.5) <= 0.4);
        assert_eq!(retroceso(), 0.0);
        for _ in 0..50 {
            disparo();
        }
        assert!((0.04..=TOPE_DISPARO).contains(&retroceso()));
        let ahora = Instant::now();
        assert!(queda((ahora, 0.05), ahora + Duration::from_secs(1)) < 0.001);
    }

    #[test]
    fn se_ve_solo_lo_recien_publicado() {
        let r = Reticula { centro: [0.1, 0.2], abertura: 0.05, color: [1.0; 3] };
        publicar(Some(r));
        assert_eq!(actual(), Some(r));
        *ACTUAL.lock().unwrap() = Instant::now().checked_sub(Duration::from_secs(1)).map(|t| (t, r));
        assert_eq!(actual(), None);
        publicar(None);
    }
}
