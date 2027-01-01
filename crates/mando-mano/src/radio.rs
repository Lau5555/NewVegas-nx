//! La radio del Pip-Boy como un pulso suave en el mando. El hilo del sonido dice en qué buffer suena; el
//! cuadro lo mide.
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

const NADIE: u32 = u32::MAX;
static SIGUE: AtomicU32 = AtomicU32::new(NADIE);
static BUFFER: AtomicU32 = AtomicU32::new(0);

/// Qué sonido es la radio; `None` con la opción apagada o sin radio, y entonces el hilo del sonido no hace nada.
pub fn seguir(sonido: Option<u32>) {
    SIGUE.store(sonido.unwrap_or(NADIE), Relaxed);
    if sonido.is_none() {
        BUFFER.store(0, Relaxed);
    }
}

pub fn es(sonido: u32) -> bool {
    sonido != NADIE && SIGUE.load(Relaxed) == sonido
}

pub fn publicar(buffer: u32) {
    BUFFER.store(buffer, Relaxed);
}

/// El de la radio, 0 si no se sabe. Puede haberse ido: quien lo usa lo busca entre los que existen.
pub fn buffer() -> u32 {
    BUFFER.load(Relaxed)
}

/// El pico de un tramo de sonido de 8 o 16 bits, de 0 a 1.
pub fn pico(muestras: &[u8], bits: u16) -> f32 {
    match bits {
        8 => muestras.iter().map(|&b| (f32::from(b) - 128.0).abs() / 128.0).fold(0.0, f32::max),
        16 => muestras
            .chunks_exact(2)
            .map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])).abs() / 32768.0)
            .fold(0.0, f32::max),
        _ => 0.0,
    }
}

/// Encuentra los golpes de la música: cuando suena bastante más que lo que venía sonando.
#[derive(Default)]
pub struct Pulso {
    medio: f32,
    desde: f32,
}

const ENTRE_MS: f32 = 220.0;
const MEMORIA_MS: f32 = 600.0;
const MINIMO: f32 = 0.06;

impl Pulso {
    /// `ms` desde la vez anterior. Devuelve la fuerza del golpe que toca ahora, de 0 a 1.
    pub fn paso(&mut self, nivel: f32, ms: f32) -> Option<f32> {
        let nivel = if nivel.is_finite() { nivel.clamp(0.0, 1.0) } else { 0.0 };
        self.desde = (self.desde + ms).min(ENTRE_MS);
        let golpe = nivel > MINIMO && nivel > self.medio * 1.25 && self.desde >= ENTRE_MS;
        self.medio += (nivel - self.medio) * (ms / MEMORIA_MS).clamp(0.0, 1.0);
        if !golpe {
            return None;
        }
        self.desde = 0.0;
        Some(nivel)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_pico_de_cada_formato() {
        assert_eq!(pico(&[128, 128], 8), 0.0);
        assert_eq!(pico(&[128, 0], 8), 1.0);
        assert_eq!(pico(&[0, 0, 0, 0x40, 9], 16), 0.5);
        assert_eq!(pico(&[0, 0x80], 16), 1.0);
        assert_eq!((pico(&[], 16), pico(&[255; 4], 24)), (0.0, 0.0));
    }

    #[test]
    fn late_con_la_musica_y_no_con_un_ruido_parejo() {
        let cuenta = |f: &dyn Fn(u32) -> f32| {
            let mut p = Pulso::default();
            (0..600u32).filter(|&n| p.paso(f(n), 16.0).is_some()).count()
        };
        assert_eq!((cuenta(&|_| 0.0), cuenta(&|_| f32::NAN)), (0, 0));
        assert!(cuenta(&|_| 0.5) <= 5, "parejo");
        // Un golpe cada medio segundo, diez segundos.
        let golpes = cuenta(&|n| if n % 31 < 4 { 0.8 } else { 0.2 });
        assert!((15..=25).contains(&golpes), "{golpes}");
    }

    #[test]
    fn solo_se_mide_la_que_se_sigue() {
        assert!(!es(5) && !es(NADIE));
        seguir(Some(5));
        publicar(0x1234);
        assert!(es(5) && !es(6) && buffer() == 0x1234);
        seguir(None);
        assert!(!es(5) && buffer() == 0);
    }
}
