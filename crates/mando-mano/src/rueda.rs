//! La rueda de objetos: mantener la cruceta abre la rueda del juego y la palanca derecha elige el lugar.
//! Acá está lo que se cuentan el hilo del mando y el juego.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};

/// Los lugares de la rueda del juego, en una grilla sin centro: 0 1 2 / 3 4 / 5 6 7.
pub const LUGARES: usize = 8;
/// El de arriba es de la munición: no lleva objetos.
pub const MUNICION: u8 = 1;
/// Desde la derecha, en contra de las agujas del reloj, cada 45 grados.
const VUELTA: [u8; LUGARES] = [4, 2, 1, 0, 3, 5, 6, 7];
/// Lo que hay que empujar la palanca, de 32767.
const EMPUJE: f32 = 14000.0;
const NADA: u8 = 0xff;

static ABIERTA: AtomicBool = AtomicBool::new(false);
static ELEGIDO: AtomicU8 = AtomicU8::new(NADA);
static CLIC: AtomicBool = AtomicBool::new(false);
static PAGINA: AtomicBool = AtomicBool::new(false);

/// El juego, en cada cuadro. Al abrirse no hay nada elegido.
pub fn publicar(abierta: bool) {
    if ABIERTA.swap(abierta, Relaxed) != abierta {
        ELEGIDO.store(NADA, Relaxed);
        PAGINA.store(false, Relaxed);
    }
}

pub fn abierta() -> bool {
    ABIERTA.load(Relaxed)
}

/// El lugar al que apunta la palanca (x a la derecha, y para arriba), si se la empuja lo suficiente.
fn lugar([x, y]: [i32; 2]) -> Option<u8> {
    let (x, y) = (x as f32, y as f32);
    if x.hypot(y) < EMPUJE {
        return None;
    }
    let octavo = (y.atan2(x) / std::f32::consts::FRAC_PI_4).round() as i32;
    Some(VUELTA[octavo.rem_euclid(LUGARES as i32) as usize])
}

/// El hilo del mando, en cada lectura: la palanca derecha y su clic. Con la rueda abierta son de ella, y dice que sí
/// para que no lleguen al juego. Al soltar la palanca queda lo último elegido.
pub fn leer(palanca: [i32; 2], clic: bool) -> bool {
    let antes = CLIC.swap(clic, Relaxed);
    if !abierta() {
        return false;
    }
    if let Some(n) = lugar(palanca).filter(|&n| n != MUNICION) {
        ELEGIDO.store(n, Relaxed);
    }
    if clic && !antes {
        PAGINA.store(true, Relaxed);
    }
    true
}

/// El juego: el lugar elegido desde que se abrió.
pub fn elegido() -> Option<u8> {
    Some(ELEGIDO.load(Relaxed)).filter(|&n| n != NADA)
}

/// El juego: si se pidió la página siguiente, una sola vez. Lo elegido era de la anterior.
pub fn tomar_pagina() -> bool {
    let si = PAGINA.swap(false, Relaxed);
    if si {
        ELEGIDO.store(NADA, Relaxed);
    }
    si
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Una sola prueba: el estado es de todo el proceso.
    #[test]
    fn la_palanca_elige_y_el_clic_pasa_la_pagina() {
        const L: i32 = 30000;
        let hacia = [[-L, L], [0, L], [L, L], [-L, 0], [L, 0], [-L, -L], [0, -L], [L, -L]];
        for (n, palanca) in (0u8..).zip(hacia) {
            assert_eq!(lugar(palanca), Some(n));
        }
        assert_eq!(lugar([5000, -5000]), None);

        assert!(!leer([L, 0], false), "cerrada, la palanca es del juego");
        publicar(true);
        assert_eq!(elegido(), None);
        assert!(leer([L, 0], false) && elegido() == Some(4));
        assert!(leer([0, 0], false) && elegido() == Some(4), "soltarla no lo pierde");
        assert!(leer([0, L], true) && elegido() == Some(4), "arriba no hay objetos");
        leer([0, 0], true);
        assert!(tomar_pagina() && !tomar_pagina() && elegido().is_none());
        leer([0, -L], true);
        publicar(true);
        assert_eq!(elegido(), Some(6));
        publicar(false);
        assert_eq!(elegido(), None);
    }
}
