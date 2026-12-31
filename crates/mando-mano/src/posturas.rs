//! Los gestos que se hacen con la mano izquierda quieta en una postura: mirarse la muñeca abre el Pip-Boy
//! y golpearse el pecho con el mando parado usa un estimulante. Sólo miran hacia dónde cae la gravedad en
//! los ejes del mando, así no dependen de dónde se centró la mano.

use super::{punto, Vec3, HUECO_MS};
use crate::opciones::Ajustes;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// Hacia dónde queda "abajo" en cada postura. Muñeca: el lado del riel, con el dorso de la mano hacia
/// arriba. Pecho: el mando parado, con la punta hacia arriba.
const ABAJO: [Vec3; 2] = [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0]];
const MUNECA: usize = 0;
const PECHO: usize = 1;
/// El coseno para entrar en la postura (unos 30 grados) y para salir de ella (unos 55).
const ENTRA: f32 = 0.86;
const SALE: f32 = 0.57;
/// Menos que esto, en gravedades, es la mano quieta.
const QUIETA: f32 = 0.25;
/// El golpe en el pecho, en gravedades.
const TOQUE: f32 = 1.2;
/// Quieta esto se está mirando la muñeca; esto antes del golpe en el pecho, y esto después.
const MIRAR_MS: f32 = 450.0;
const ANTES_MS: f32 = 250.0;
const DESPUES_MS: f32 = 150.0;
/// Pasado esto, el golpe ya no cuenta.
const PLAZO_MS: f32 = 900.0;
/// Lo que se alisa la gravedad, girando la mano y sacudiéndola.
const ALISAR_MS: [f32; 2] = [80.0, 400.0];

static PIPBOY: AtomicBool = AtomicBool::new(false);
static ESTIMULANTE: AtomicBool = AtomicBool::new(false);

/// El juego: si hay que abrir el Pip-Boy. Una sola vez.
pub fn tomar_pipboy() -> bool {
    PIPBOY.swap(false, Relaxed)
}

/// El juego: si hay que usar un estimulante. Una sola vez.
pub fn tomar_estimulante() -> bool {
    ESTIMULANTE.swap(false, Relaxed)
}

/// Lo que se reconoció en una lectura.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesto {
    Pipboy,
    Estimulante,
}

impl Gesto {
    /// El hilo del mando: se lo cuenta al juego.
    pub fn publicar(self) {
        match self {
            Gesto::Pipboy => &PIPBOY,
            Gesto::Estimulante => &ESTIMULANTE,
        }
        .store(true, Relaxed);
    }
}

#[derive(Default)]
pub struct Posturas {
    abajo: Option<Vec3>,
    /// Se la vio fuera de las dos posturas: sin esto, volver del Pip-Boy lo abriría otra vez.
    lista: bool,
    postura: Option<usize>,
    /// Cuánto lleva quieta, y cuánto pasó desde el golpe en el pecho.
    quieta: f32,
    golpe: Option<f32>,
}

impl Posturas {
    /// Sin jugar: olvida todo, también lo que el juego no llegó a tomar.
    pub fn soltar(&mut self) {
        *self = Posturas::default();
        PIPBOY.store(false, Relaxed);
        ESTIMULANTE.store(false, Relaxed);
    }

    /// `ocupada`: la mano está en otra cosa (golpear, agarrar, disparar).
    pub fn paso(&mut self, aceleracion: Vec3, ms: f32, ocupada: bool, ajustes: Ajustes) -> Option<Gesto> {
        if !aceleracion.iter().all(|v| v.is_finite()) || ms > HUECO_MS {
            *self = Posturas::default();
            return None;
        }
        let antes = *self.abajo.get_or_insert(aceleracion);
        let aparta: Vec3 = std::array::from_fn(|i| aceleracion[i] - antes[i]);
        let sacudida = punto(aparta, aparta).sqrt();
        let quieta = sacudida < QUIETA;
        // Girando, la fuerza total sigue siendo la gravedad; sacudiéndose, no.
        let gira = (punto(aceleracion, aceleracion).sqrt() - 1.0).abs() < QUIETA;
        let parte = 1.0 - (-ms.max(0.0) / ALISAR_MS[usize::from(!gira)]).exp();
        let abajo: Vec3 = std::array::from_fn(|i| antes[i] + aparta[i] * parte);
        self.abajo = Some(abajo);

        let largo = punto(abajo, abajo).sqrt().max(1e-3);
        let hacia = |i: usize| punto(abajo, ABAJO[i]) / largo;
        let postura = match self.postura {
            Some(i) if hacia(i) > SALE => Some(i),
            _ => [MUNECA, PECHO].into_iter().find(|&i| hacia(i) > ENTRA),
        };
        if postura != self.postura {
            self.postura = postura;
            self.quieta = 0.0;
            self.golpe = None;
        }
        self.lista |= [MUNECA, PECHO].iter().all(|&i| hacia(i) < SALE);
        if ocupada || !self.lista {
            self.quieta = 0.0;
            self.golpe = None;
            return None;
        }
        self.golpe = self.golpe.map(|t| t + ms).filter(|&t| t < PLAZO_MS);
        let gesto = match postura? {
            MUNECA if ajustes.pipboy && quieta && self.quieta + ms >= MIRAR_MS => Some(Gesto::Pipboy),
            PECHO if ajustes.estimulante => {
                if self.golpe.is_none() && self.quieta >= ANTES_MS && sacudida > TOQUE * ajustes.dureza() {
                    self.golpe = Some(0.0);
                }
                (self.golpe.is_some() && quieta && self.quieta + ms >= DESPUES_MS).then_some(Gesto::Estimulante)
            }
            _ => None,
        };
        self.quieta = if quieta { self.quieta + ms } else { 0.0 };
        if gesto.is_some() {
            self.lista = false;
        }
        gesto
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const ADELANTE: Vec3 = [0.0, 0.0, -1.0];
    const RELOJ: Vec3 = [1.0, 0.0, 0.0];
    const PARADO: Vec3 = [0.0, -1.0, 0.0];
    const COLGANDO: Vec3 = [0.0, 1.0, 0.0];
    const MS: f32 = 15.0;

    fn con(cambio: fn(&mut Ajustes)) -> Ajustes {
        let mut a = Ajustes { pipboy: true, estimulante: true, ..Ajustes::DE_FABRICA };
        cambio(&mut a);
        a
    }

    /// Va de una postura a otra en `ms` y dice qué gestos salieron.
    fn ir(p: &mut Posturas, de: Vec3, a: Vec3, ms: f32, ocupada: bool, ajustes: Ajustes) -> Vec<Gesto> {
        let pasos = (ms / MS) as usize;
        (1..=pasos)
            .filter_map(|n| {
                let t = n as f32 / pasos as f32;
                // El temblor de la mano.
                let v = std::array::from_fn(|i| de[i] + (a[i] - de[i]) * t + 0.05 * ((n * (i + 3)) as f32).sin());
                p.paso(v, MS, ocupada, ajustes)
            })
            .collect()
    }

    /// Un golpe corto de `g` gravedades: va y frena.
    fn sacudir(p: &mut Posturas, en: Vec3, g: f32, ajustes: Ajustes) -> Vec<Gesto> {
        [g, g, g, -g, -g]
            .into_iter()
            .filter_map(|g| p.paso([en[0], en[1], en[2] + g], MS, false, ajustes))
            .collect()
    }

    fn apuntando(ajustes: Ajustes) -> Posturas {
        let mut p = Posturas::default();
        assert!(ir(&mut p, ADELANTE, ADELANTE, 300.0, false, ajustes).is_empty());
        p
    }

    #[test]
    fn mirarse_la_muneca_abre_el_pipboy_una_vez() {
        let a = con(|_| {});
        let mut p = apuntando(a);
        assert!(ir(&mut p, ADELANTE, RELOJ, 300.0, false, a).is_empty(), "todavía está llegando");
        assert_eq!(ir(&mut p, RELOJ, RELOJ, 3000.0, false, a), [Gesto::Pipboy]);
        // Al cerrar el menú sigue ahí: hay que bajar la mano para que cuente otra vez.
        p = Posturas::default();
        assert!(ir(&mut p, RELOJ, RELOJ, 2000.0, false, a).is_empty());
        ir(&mut p, RELOJ, ADELANTE, 300.0, false, a);
        ir(&mut p, ADELANTE, RELOJ, 300.0, false, a);
        assert_eq!(ir(&mut p, RELOJ, RELOJ, 1000.0, false, a), [Gesto::Pipboy]);
    }

    #[test]
    fn golpearse_el_pecho_usa_un_estimulante_solo() {
        for g in [2.0, 3.0, 5.0] {
            let a = con(|_| {});
            let mut p = apuntando(a);
            ir(&mut p, ADELANTE, PARADO, 300.0, false, a);
            assert!(ir(&mut p, PARADO, PARADO, 1500.0, false, a).is_empty(), "levantarla no alcanza");
            let mut salen = sacudir(&mut p, PARADO, g, a);
            salen.extend(ir(&mut p, PARADO, PARADO, 1500.0, false, a));
            assert_eq!(salen, [Gesto::Estimulante], "{g}");
            let mut salen = sacudir(&mut p, PARADO, g, a);
            salen.extend(ir(&mut p, PARADO, PARADO, 1500.0, false, a));
            assert!(salen.is_empty(), "sin bajar la mano no se gasta otro");
        }
    }

    #[test]
    fn lo_demas_que_hace_la_mano_no_cuenta() {
        let a = con(|_| {});
        for en in [ADELANTE, COLGANDO, [0.0, -0.6, -0.8], [0.0, 0.7, -0.7], [-1.0, 0.0, 0.0]] {
            let mut p = apuntando(a);
            let mut salen = ir(&mut p, ADELANTE, en, 300.0, false, a);
            for _ in 0..5 {
                salen.extend(sacudir(&mut p, en, 3.0, a));
                salen.extend(ir(&mut p, en, en, 600.0, false, a));
            }
            assert!(salen.is_empty(), "{en:?}");
        }
        // Pasar por la postura sin quedarse, y tenerla mientras se agarra o se dispara.
        let mut p = apuntando(a);
        assert!(ir(&mut p, ADELANTE, RELOJ, 200.0, false, a).is_empty());
        assert!(ir(&mut p, RELOJ, ADELANTE, 200.0, false, a).is_empty());
        ir(&mut p, ADELANTE, RELOJ, 200.0, true, a);
        assert!(ir(&mut p, RELOJ, RELOJ, 2000.0, true, a).is_empty());
    }

    #[test]
    fn cada_uno_se_apaga_por_separado() {
        for (ajustes, esperados) in [
            (con(|a| a.pipboy = false), vec![Gesto::Estimulante]),
            (con(|a| a.estimulante = false), vec![Gesto::Pipboy]),
            (Ajustes::DE_FABRICA, vec![]),
        ] {
            let mut p = apuntando(ajustes);
            ir(&mut p, ADELANTE, RELOJ, 300.0, false, ajustes);
            let mut salen = ir(&mut p, RELOJ, RELOJ, 1000.0, false, ajustes);
            ir(&mut p, RELOJ, ADELANTE, 300.0, false, ajustes);
            ir(&mut p, ADELANTE, PARADO, 300.0, false, ajustes);
            ir(&mut p, PARADO, PARADO, 600.0, false, ajustes);
            salen.extend(sacudir(&mut p, PARADO, 3.0, ajustes));
            salen.extend(ir(&mut p, PARADO, PARADO, 1000.0, false, ajustes));
            assert_eq!(salen, esperados);
        }
    }

    #[test]
    fn el_juego_lo_toma_una_vez_y_en_los_menus_se_olvida() {
        Gesto::Pipboy.publicar();
        assert!(tomar_pipboy() && !tomar_pipboy() && !tomar_estimulante());
        Gesto::Estimulante.publicar();
        assert!(tomar_estimulante() && !tomar_estimulante());
        Gesto::Pipboy.publicar();
        Posturas::default().soltar();
        assert!(!tomar_pipboy());
    }
}
