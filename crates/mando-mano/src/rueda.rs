//! La rueda de objetos: mantener el botón de la cámara abre la rueda del juego y la palanca derecha elige el lugar.
//! Acá está lo que se cuentan el hilo del mando y el juego.

use std::sync::atomic::{AtomicBool, AtomicI8, AtomicU8, Ordering::Relaxed};

/// Los lugares de la rueda del juego, en una grilla sin centro: 0 1 2 / 3 4 / 5 6 7.
pub const LUGARES: usize = 8;
/// Este es de la munición: no lleva objetos.
pub const MUNICION: u8 = 1;
/// Los gajos, a favor de las agujas del reloj desde arriba: cuatro a la derecha y cuatro a la izquierda, de 30 grados.
/// Arriba y abajo queda el lugar de los textos.
pub const GAJOS: [u8; LUGARES] = [2, 4, 7, 6, 5, 3, 0, MUNICION];
/// Los grados, a cada lado de arriba y de abajo, en los que no se elige nada.
const ENTRE: f32 = 15.0;
/// Lo que hay que empujar la palanca, de 32767.
const EMPUJE: f32 = 14000.0;
const NADA: u8 = 0xff;

static ABIERTA: AtomicBool = AtomicBool::new(false);
static ELEGIDO: AtomicU8 = AtomicU8::new(NADA);
static CLIC: AtomicBool = AtomicBool::new(false);
static PAGINA: AtomicBool = AtomicBool::new(false);
static PEDIDA: AtomicBool = AtomicBool::new(false);
static CATEGORIA: AtomicI8 = AtomicI8::new(0);
static CAMBIAR_MUNICION: AtomicBool = AtomicBool::new(false);
static ACCESO: AtomicU8 = AtomicU8::new(NADA);

/// El juego, en cada cuadro. Al abrirse no hay nada elegido.
pub fn publicar(abierta: bool) {
    if ABIERTA.swap(abierta, Relaxed) != abierta {
        ELEGIDO.store(NADA, Relaxed);
        PAGINA.store(false, Relaxed);
        CATEGORIA.store(0, Relaxed);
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
    let desde_arriba = x.atan2(y).to_degrees();
    let (lado, grados) = if x >= 0.0 { (0, desde_arriba) } else { (4, desde_arriba + 180.0) };
    if !(ENTRE..=180.0 - ENTRE).contains(&grados) {
        return None;
    }
    // Los de las puntas son más anchos: llegan hasta donde deja de elegirse.
    let gajo = ((grados - 30.0) / 30.0).floor().clamp(0.0, 3.0) as usize;
    Some(GAJOS[lado + gajo])
}

/// El hilo del mando, en cada lectura: la palanca derecha y su clic. Con la rueda abierta son de ella, y dice que sí
/// para que no lleguen al juego. Al soltar la palanca queda lo último elegido.
pub fn leer(palanca: [i32; 2], clic: bool) -> bool {
    let antes = CLIC.swap(clic, Relaxed);
    if !abierta() {
        return false;
    }
    if let Some(n) = lugar(palanca) {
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

/// El jugador, en cada cuadro: si se mantiene el botón de la rueda, para dónde se cambia de categoría y si se pide la
/// página que sigue.
pub fn pedir(rueda: bool, categoria: i32, pagina: bool) {
    PEDIDA.store(rueda, Relaxed);
    if categoria != 0 {
        CATEGORIA.store(categoria.signum() as i8, Relaxed);
    }
    if pagina {
        PAGINA.store(true, Relaxed);
    }
}

pub fn pedida() -> bool {
    PEDIDA.load(Relaxed)
}

/// El juego: si se pidió la página siguiente, una sola vez. Lo elegido era de la anterior.
pub fn tomar_pagina() -> bool {
    let pidio = PAGINA.swap(false, Relaxed);
    if pidio {
        ELEGIDO.store(NADA, Relaxed);
    }
    pidio
}

/// El juego: para dónde se cambia de categoría, una sola vez; 0, no se cambia.
pub fn tomar_categoria() -> i32 {
    let pidio = CATEGORIA.swap(0, Relaxed);
    if pidio != 0 {
        ELEGIDO.store(NADA, Relaxed);
    }
    pidio.into()
}

/// El juego, al soltar el botón con la munición elegida.
pub fn pedir_municion() {
    CAMBIAR_MUNICION.store(true, Relaxed);
}

pub fn tomar_municion() -> bool {
    CAMBIAR_MUNICION.swap(false, Relaxed)
}

/// Una flecha que usa el acceso directo del juego: el lugar.
pub fn pedir_acceso(lugar: u8) {
    ACCESO.store(lugar, Relaxed);
}

pub fn tomar_acceso() -> Option<u8> {
    Some(ACCESO.swap(NADA, Relaxed)).filter(|&n| n != NADA)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Una sola prueba: el estado es de todo el proceso.
    #[test]
    fn la_palanca_elige_y_el_clic_pasa_la_pagina() {
        const L: i32 = 30000;
        for (n, &gajo) in GAJOS.iter().enumerate() {
            let centro = if n < 4 { 45.0 } else { 105.0 } + 30.0 * n as f32;
            for corrido in [-12.0, 0.0, 12.0] {
                let (x, y) = (centro + corrido).to_radians().sin_cos();
                let palanca = [(x * L as f32) as i32, (y * L as f32) as i32];
                assert_eq!(lugar(palanca), Some(gajo), "gajo {n}, {corrido}");
            }
        }
        let mut vistos = GAJOS;
        vistos.sort_unstable();
        assert_eq!(vistos, [0, 1, 2, 3, 4, 5, 6, 7]);
        assert_eq!([lugar([0, L]), lugar([0, -L])], [None; 2], "arriba y abajo van los textos");
        assert_eq!([lugar([L / 2, L]), lugar([-L / 2, L])], [Some(2), Some(MUNICION)], "las puntas llegan más lejos");
        assert_eq!(lugar([5000, -5000]), None);

        assert!(!leer([L, 0], false), "cerrada, la palanca es del juego");
        publicar(true);
        assert_eq!(elegido(), None);
        assert!(leer([L, 0], false) && elegido() == Some(7));
        assert!(leer([0, 0], false) && elegido() == Some(7), "soltarla no lo pierde");
        assert!(leer([0, L], true) && elegido() == Some(7), "arriba no se elige");
        leer([0, 0], true);
        assert!(tomar_pagina() && !tomar_pagina() && elegido().is_none());
        pedir(true, -1, true);
        assert!(pedida() && tomar_pagina() && tomar_categoria() == -1 && tomar_categoria() == 0);
        pedir_acceso(3);
        assert_eq!((tomar_acceso(), tomar_acceso()), (Some(3), None));
        pedir_municion();
        assert!(tomar_municion() && !tomar_municion());
        leer([-L, -L], true);
        publicar(true);
        assert_eq!(elegido(), Some(5));
        publicar(false);
        assert_eq!(elegido(), None);
    }
}
