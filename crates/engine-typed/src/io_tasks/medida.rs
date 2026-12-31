//! b286: qué retiene a los hilos de carga cuando un guardado los pausa. En la b284, 13 guardados sumaron 5,9 s
//! esperando el semáforo de esos hilos, y no se sabía si era una tarea larga o varias seguidas.
//!
//! Cada hilo anota cuántas tareas terminó y la más larga; la pausa lo lee por diferencia. Sin candados ni memoria.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};
use std::time::Duration;

/// Los hilos que se siguen; de los demás no se anota nada.
pub const HILOS: usize = 8;

struct Puesto {
    /// La dirección del hilo en el juego; 0, libre.
    hilo: AtomicU32,
    hechas: AtomicU32,
    /// La más larga desde la última lectura: microsegundos arriba, su tabla virtual (su clase) abajo.
    mayor: AtomicU64,
}

static PUESTOS: [Puesto; HILOS] = [const {
    Puesto {
        hilo: AtomicU32::new(0),
        hechas: AtomicU32::new(0),
        mayor: AtomicU64::new(0),
    }
}; HILOS];

fn puesto(hilo: u32) -> Option<&'static Puesto> {
    PUESTOS.iter().find(|p| {
        let h = p.hilo.load(Relaxed);
        h == hilo
            || (h == 0
                && p.hilo
                    .compare_exchange(0, hilo, Relaxed, Relaxed)
                    .map_or_else(|h| h == hilo, |_| true))
    })
}

/// `hilo` terminó una tarea de la clase `clase` (antes de soltar el semáforo que espera la pausa).
pub fn termino(hilo: u32, clase: u32, tardo: Duration) {
    if let Some(p) = puesto(hilo) {
        let us = u64::from(u32::try_from(tardo.as_micros()).unwrap_or(u32::MAX));
        p.mayor.fetch_max((us << 32) | u64::from(clase), Relaxed);
        p.hechas.fetch_add(1, Relaxed);
    }
}

/// Lo que hizo un hilo mientras la pausa lo esperaba.
#[derive(Clone, Copy, Default)]
pub struct Espera {
    pub ms: u64,
    pub tareas: u32,
    pub mayor_ms: u64,
    pub clase: u32,
}

/// Espera a `hilo` con `esperar` y dice cuánto tardó y qué hizo mientras.
pub fn esperando(hilo: u32, esperar: impl FnOnce()) -> Espera {
    let p = puesto(hilo);
    let antes = p.map_or(0, |p| {
        p.mayor.store(0, Relaxed);
        p.hechas.load(Relaxed)
    });
    let empezo = std::time::Instant::now();
    esperar();
    let ms = u64::try_from(empezo.elapsed().as_millis()).unwrap_or(u64::MAX);
    let (tareas, mayor) = p.map_or((0, 0), |p| {
        (
            p.hechas.load(Relaxed).wrapping_sub(antes),
            p.mayor.load(Relaxed),
        )
    });
    #[allow(clippy::cast_possible_truncation)]
    let clase = mayor as u32;
    Espera {
        ms,
        tareas,
        mayor_ms: (mayor >> 32) / 1000,
        clase,
    }
}

/// La línea del registro, o nada si la pausa fue corta. `previa` es lo esperado antes de llegar a los hilos.
pub fn linea(total: u64, previa: u64, hilos: &[Espera]) -> Option<String> {
    use std::fmt::Write as _;
    if total < 20 {
        return None;
    }
    let mut s = format!("loading threads: paused in {total} ms ({previa} ms for an earlier pause)");
    for (i, h) in hilos.iter().enumerate() {
        let _ = write!(s, "; {i}: {} ms", h.ms);
        if h.tareas != 0 {
            let _ = write!(
                s,
                ", {} tasks, longest {} ms ({:08x})",
                h.tareas, h.mayor_ms, h.clase
            );
        }
    }
    Some(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dice_que_hizo_el_hilo_mientras_lo_esperaban() {
        let ms = Duration::from_millis;
        // Lo anterior a la espera no cuenta.
        termino(0x100, 0x0101_0000, ms(900));
        let e = esperando(0x100, || {
            termino(0x100, 0x0102_0000, ms(30));
            termino(0x100, 0x0103_0000, ms(250));
            termino(0x100, 0x0104_0000, ms(1));
            termino(0x200, 0x0105_0000, ms(800));
        });
        assert_eq!((e.tareas, e.mayor_ms, e.clase), (3, 250, 0x0103_0000));
        let quieto = esperando(0x200, || {});
        assert_eq!((quieto.tareas, quieto.clase), (0, 0));
        assert!(linea(19, 0, &[e]).is_none());
        let hilos = [Espera { ms: 281, ..e }, quieto];
        assert_eq!(
            linea(281, 0, &hilos).unwrap(),
            "loading threads: paused in 281 ms (0 ms for an earlier pause); 0: 281 ms, 3 tasks, longest 250 ms (01030000); 1: 0 ms"
        );
        // Sin lugar para más hilos no se anota ni se pisa a otro.
        for h in 0..20 {
            termino(0x1000 + h, 1, ms(1));
        }
        assert_eq!(esperando(0x1013, || termino(0x1013, 1, ms(5))).tareas, 0);
        assert_eq!(esperando(0x100, || termino(0x100, 7, ms(5))).clase, 7);
    }
}
