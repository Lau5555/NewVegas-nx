//! Lo que las manos hacen solas: los dedos que se cierran al agarrar y el brazo que va al golpe sin saltos.
//! La idea de cerrar los dedos girando cada hueso sobre su eje es de Fallout-New-Vegas-VR (LIME99902,
//! GPL-3.0); los largos y los ángulos en reposo salen del esqueleto del juego.
use super::{Mat3, GRADO};
use std::time::Instant;

/// Los huesos de los dedos de la mano izquierda y cuánto dobla cada uno con el puño cerrado. La base del
/// pulgar no se toca: gira sobre otro eje.
pub const IZQUIERDOS: [(&[u8], f32); 14] = [
    (b"Bip01 L Finger1\0", NUDILLO),
    (b"Bip01 L Finger11\0", MEDIO),
    (b"Bip01 L Finger12\0", PUNTA),
    (b"Bip01 L Finger2\0", NUDILLO),
    (b"Bip01 L Finger21\0", MEDIO),
    (b"Bip01 L Finger22\0", PUNTA),
    (b"Bip01 L Finger3\0", NUDILLO),
    (b"Bip01 L Finger31\0", MEDIO),
    (b"Bip01 L Finger32\0", PUNTA),
    (b"Bip01 L Finger4\0", NUDILLO),
    (b"Bip01 L Finger41\0", MEDIO),
    (b"Bip01 L Finger42\0", PUNTA),
    (b"Bip01 L Thumb11\0", MEDIO * PULGAR),
    (b"Bip01 L Thumb12\0", PUNTA * PULGAR),
];
const NUDILLO: f32 = 70.0 * GRADO;
const MEDIO: f32 = 90.0 * GRADO;
const PUNTA: f32 = 60.0 * GRADO;
const PULGAR: f32 = 0.6;
/// Con algo en la mano los dedos no llegan a cerrarse del todo.
const CON_ALGO: f32 = 0.75;
/// De abierta a cerrada, en milisegundos.
const CERRAR_MS: f32 = 150.0;

/// Lo que hay que agregarle al hueso de un dedo, en sus ejes. Uno que la animación ya dobló más no se abre.
pub fn doblar(local: Mat3, cerrado: f32, cierre: f32) -> Mat3 {
    let ahora = (local[1][0] - local[0][1]).atan2(local[0][0] + local[1][1]);
    let falta = (cerrado - ahora).max(0.0) * cierre;
    let (s, c) = falta.sin_cos();
    [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]]
}

/// Cuánto está cerrada la mano, de 0 a 1.
#[derive(Clone, Copy, Debug, Default)]
pub struct Cierre {
    vale: f32,
    antes: Option<Instant>,
}

impl Cierre {
    pub const ABIERTA: Cierre = Cierre { vale: 0.0, antes: None };

    /// `cerrada`: el jugador la cierra. `lleva`: tiene algo adentro.
    pub fn paso(&mut self, cerrada: bool, lleva: bool, ahora: Instant) -> f32 {
        let ms = self.antes.replace(ahora).map_or(0.0, |antes| milis(antes, ahora));
        let meta = match (cerrada, lleva) {
            (false, _) => 0.0,
            (true, true) => CON_ALGO,
            (true, false) => 1.0,
        };
        let parte = ms / CERRAR_MS;
        self.vale += (meta - self.vale).clamp(-parte, parte);
        self.vale
    }
}

/// Un brazo suelto en un cuadro.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    /// Hacia dónde apunta la mano, giro y cabeceo.
    pub hacia: [f32; 2],
    pub avance: f32,
    pub ladeo: f32,
}

/// Lo que tarda en alcanzar a la mano: menos de dos cuadros a 30, para que no se note atraso.
const ALCANZAR_MS: f32 = 25.0;
/// Después de esto sin cuadros, el brazo aparece donde está la mano.
const HUECO_MS: f32 = 250.0;
/// La ida y la vuelta de un puñetazo. El de verdad dura lo que dos o tres cuadros y no se llega a ver.
const IDA_MS: f32 = 70.0;
const VUELTA_MS: f32 = 200.0;

/// El brazo que sigue a la mano. El sensor da el golpe en pocas lecturas: sin esto pasa de un lugar a
/// otro sin nada en el medio.
#[derive(Clone, Copy, Debug)]
pub struct Seguido {
    pose: Pose,
    antes: Option<Instant>,
    golpe: Option<(Instant, f32)>,
}

impl Seguido {
    pub const QUIETO: Seguido =
        Seguido { pose: Pose { hacia: [0.0; 2], avance: 0.0, ladeo: 0.0 }, antes: None, golpe: None };

    /// Un golpe que hasta `lejos` se tiene que ver.
    pub fn golpear(&mut self, lejos: f32, ahora: Instant) {
        self.golpe = Some((ahora, lejos));
    }

    /// Una vez por cuadro. Otra en el mismo cuadro no lo mueve.
    pub fn paso(&mut self, mano: Pose, ahora: Instant) -> Pose {
        let ms = self.antes.replace(ahora).map_or(f32::INFINITY, |antes| milis(antes, ahora));
        if ms > HUECO_MS {
            self.pose = mano;
        } else {
            let parte = 1.0 - (-ms / ALCANZAR_MS).exp();
            let p = &mut self.pose;
            for (va, a) in p.hacia.iter_mut().zip(mano.hacia) {
                *va += (a - *va) * parte;
            }
            p.avance += (mano.avance - p.avance) * parte;
            if mano.avance == 0.0 && p.avance.abs() < 0.05 {
                p.avance = 0.0;
            }
            // El ladeo da la vuelta entera: por el lado más corto.
            let vuelta = std::f32::consts::TAU;
            let falta = (mano.ladeo - p.ladeo + vuelta / 2.0).rem_euclid(vuelta) - vuelta / 2.0;
            p.ladeo = if mano.ladeo == 0.0 && falta.abs() < 0.01 { 0.0 } else { p.ladeo + falta * parte };
        }
        let golpe = self.golpe.map_or(0.0, |(cuando, lejos)| lejos * curva(milis(cuando, ahora)));
        if golpe == 0.0 && self.golpe.is_some_and(|(cuando, _)| milis(cuando, ahora) > IDA_MS) {
            self.golpe = None;
        }
        Pose { avance: self.pose.avance.max(golpe), ..self.pose }
    }
}

/// De 0 a 1 en la ida, y de vuelta a 0.
fn curva(ms: f32) -> f32 {
    let parte = if ms < IDA_MS { ms / IDA_MS } else { 1.0 - (ms - IDA_MS) / VUELTA_MS };
    let parte = parte.clamp(0.0, 1.0);
    parte * parte * (3.0 - 2.0 * parte)
}

fn milis(antes: Instant, ahora: Instant) -> f32 {
    ahora.saturating_duration_since(antes).as_secs_f32() * 1000.0
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::time::Duration;

    fn en(base: Instant, ms: u64) -> Instant {
        base + Duration::from_millis(ms)
    }

    fn angulo(m: Mat3) -> f32 {
        m[1][0].atan2(m[0][0])
    }

    #[test]
    fn el_dedo_llega_al_punio_desde_donde_lo_dejo_la_animacion() {
        // El reposo de `Bip01 L Finger11` en el esqueleto del juego: 14 grados.
        let (s, c) = (14.0 * GRADO).sin_cos();
        let reposo = [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]];
        let puesto = |cierre| angulo(super::super::producto(reposo, doblar(reposo, MEDIO, cierre)));
        assert!((puesto(0.0) - 14.0 * GRADO).abs() < 1e-4);
        assert!((puesto(1.0) - MEDIO).abs() < 1e-3);
        assert!(puesto(0.5) > puesto(0.0) && puesto(0.5) < puesto(1.0));
        // Ya más doblado que el puño: queda como está.
        let (s, c) = (80.0 * GRADO).sin_cos();
        let doblado = [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]];
        assert_eq!(angulo(doblar(doblado, NUDILLO, 1.0)), 0.0);
    }

    #[test]
    fn la_mano_se_cierra_y_se_abre_de_a_poco() {
        let base = Instant::now();
        let mut c = Cierre::ABIERTA;
        assert_eq!(c.paso(true, false, base), 0.0);
        let medio = c.paso(true, false, en(base, 75));
        assert!((medio - 0.5).abs() < 0.01);
        assert_eq!(c.paso(true, false, en(base, 200)), 1.0);
        assert_eq!(c.paso(true, true, en(base, 400)), CON_ALGO);
        assert_eq!(c.paso(false, false, en(base, 800)), 0.0);
    }

    #[test]
    fn un_golpe_de_un_cuadro_se_ve_ir_y_volver() {
        let base = Instant::now();
        let mut s = Seguido::QUIETO;
        s.paso(Pose::default(), base);
        s.golpear(16.0, base);
        let avances: Vec<f32> =
            (1..12).map(|n| s.paso(Pose::default(), en(base, n * 33)).avance).collect();
        let tope = avances.iter().copied().fold(0.0, f32::max);
        assert!(tope > 12.0, "{avances:?}");
        assert!(avances.iter().filter(|a| **a > 1.0).count() >= 5, "{avances:?}");
        assert_eq!(*avances.last().unwrap(), 0.0);
        // Ni la ida ni la vuelta se hacen en un solo cuadro.
        assert!(avances.windows(2).all(|p| (p[1] - p[0]).abs() < 12.0), "{avances:?}");
    }

    #[test]
    fn sigue_a_la_mano_sin_saltar_y_ladea_por_el_lado_corto() {
        let base = Instant::now();
        let mut s = Seguido::QUIETO;
        let desde = Pose { ladeo: 3.0, ..Pose::default() };
        assert_eq!(s.paso(desde, base), desde, "la primera vez aparece en su lugar");
        let hasta = Pose { hacia: [0.6, -0.2], avance: 12.0, ladeo: -3.0 };
        let p = s.paso(hasta, en(base, 16));
        assert!(p.hacia[0] > 0.1 && p.hacia[0] < 0.5 && p.avance > 2.0 && p.avance < 10.0, "{p:?}");
        assert!(p.ladeo > 3.0, "cruza por atrás: {p:?}");
        // Otra vez en el mismo cuadro no cambia nada.
        assert_eq!(s.paso(hasta, en(base, 16)), p);
        let p = s.paso(hasta, en(base, 216));
        assert!((p.avance - 12.0).abs() < 0.1 && (p.hacia[0] - 0.6).abs() < 0.01);
        // Después de un hueco no viaja desde el lugar viejo.
        assert_eq!(s.paso(desde, en(base, 900)), desde);
    }
}
