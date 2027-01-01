//! b280: cuánto espera cada hilo por cada candado de libnx (`compat::__wrap_mutexLock`), sin pedir memoria ni
//! tomar otro candado. En la partida del 31/12 (b279) el hilo de dibujo pasó segundos sin usar el procesador ni
//! esperar a la placa, y nada decía a quién esperaba. Sólo se anota cuando el candado estaba tomado.
//!
//! El candado de `malloc` no pasa por acá (libnx lo toma por dentro): eso lo mide `bloques::tiempos`.

use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

const CASILLAS: usize = 128;
const INTENTOS: usize = 16;

struct Casilla {
    clave: AtomicU64,
    candado: AtomicU64,
    hilo: AtomicU64,
    veces: AtomicU64,
    ticks: AtomicU64,
    mayor: AtomicU64,
}

pub struct Esperas {
    casillas: [Casilla; CASILLAS],
    /// Lo que no encontró casilla.
    sin_lugar: AtomicU64,
}

/// Un candado y un hilo: cuántas veces esperó, cuánto en total y lo que más, en ticks (19,2 MHz).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Espera {
    pub candado: u64,
    pub hilo: u64,
    pub veces: u64,
    pub ticks: u64,
    pub mayor: u64,
}

impl Esperas {
    pub const fn new() -> Self {
        Esperas {
            casillas: [const {
                Casilla {
                    clave: AtomicU64::new(0),
                    candado: AtomicU64::new(0),
                    hilo: AtomicU64::new(0),
                    veces: AtomicU64::new(0),
                    ticks: AtomicU64::new(0),
                    mayor: AtomicU64::new(0),
                }
            }; CASILLAS],
            sin_lugar: AtomicU64::new(0),
        }
    }

    pub fn anotar(&self, candado: u64, hilo: u64, ticks: u64) {
        let clave = (candado.rotate_left(25) ^ hilo).max(1);
        let desde = (clave.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 57) as usize;
        for k in 0..INTENTOS {
            let c = &self.casillas[(desde + k) % CASILLAS];
            match c.clave.compare_exchange(0, clave, Relaxed, Relaxed) {
                Ok(_) => {
                    c.candado.store(candado, Relaxed);
                    c.hilo.store(hilo, Relaxed);
                }
                Err(otra) if otra != clave => continue,
                Err(_) => {}
            }
            c.veces.fetch_add(1, Relaxed);
            c.ticks.fetch_add(ticks, Relaxed);
            c.mayor.fetch_max(ticks, Relaxed);
            return;
        }
        self.sin_lugar.fetch_add(ticks, Relaxed);
    }

    /// Las `N` esperas más largas desde la última vez, el total de todas y lo que no entró. Vacía la tabla: lo que
    /// otro hilo anote justo en ese momento se puede perder.
    pub fn sacar<const N: usize>(&self) -> ([Option<Espera>; N], u64, u64) {
        let mut mejores = [None::<Espera>; N];
        let mut total = 0;
        for c in &self.casillas {
            if c.clave.load(Relaxed) == 0 {
                continue;
            }
            let mut e = Espera {
                candado: c.candado.load(Relaxed),
                hilo: c.hilo.load(Relaxed),
                veces: c.veces.swap(0, Relaxed),
                ticks: c.ticks.swap(0, Relaxed),
                mayor: c.mayor.swap(0, Relaxed),
            };
            c.clave.store(0, Relaxed);
            total += e.ticks;
            for m in &mut mejores {
                match m {
                    Some(x) if x.ticks >= e.ticks => {}
                    Some(x) => core::mem::swap(x, &mut e),
                    None => {
                        *m = Some(e);
                        break;
                    }
                }
            }
        }
        (mejores, total, self.sin_lugar.swap(0, Relaxed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suma_por_candado_y_por_hilo() {
        let t = Esperas::new();
        t.anotar(0x1000, 0x200, 5);
        t.anotar(0x1000, 0x200, 7);
        t.anotar(0x1000, 0x400, 100);
        t.anotar(0x2000, 0x200, 1);
        let (m, total, fuera) = t.sacar::<2>();
        assert_eq!((total, fuera), (113, 0));
        let e = |candado, hilo, veces, ticks, mayor| {
            Some(Espera {
                candado,
                hilo,
                veces,
                ticks,
                mayor,
            })
        };
        assert_eq!(
            m,
            [e(0x1000, 0x400, 1, 100, 100), e(0x1000, 0x200, 2, 12, 7)]
        );
        assert_eq!(t.sacar::<2>(), ([None, None], 0, 0));
    }

    /// Con más pares que casillas no se cuelga ni pierde la cuenta.
    #[test]
    fn llena_y_con_varios_hilos_no_pierde_nada() {
        let t = Esperas::new();
        std::thread::scope(|s| {
            for h in 1..=8u64 {
                let t = &t;
                s.spawn(move || {
                    for k in 0..10_000 {
                        t.anotar(0x7100_0000 + (k % 40) * 8, h * 0x200, 1);
                    }
                });
            }
        });
        let (_, total, fuera) = t.sacar::<4>();
        assert_eq!(total + fuera, 80_000);
        assert!(fuera > 0);
    }
}

/// Tabla propia del hilo de juego. Sólo éste marca la toma de Shared y
/// escribe la tabla. El host la recoge cuando el juego devolvió el turno.
pub struct Juego {
    principal: AtomicU64,
    en_memoria: core::sync::atomic::AtomicBool,
    tabla: Esperas,
}

impl Juego {
    pub const fn new() -> Self {
        Self {
            principal: AtomicU64::new(0),
            en_memoria: core::sync::atomic::AtomicBool::new(false),
            tabla: Esperas::new(),
        }
    }

    pub fn principal(&self, hilo: u64) {
        self.en_memoria.store(false, Relaxed);
        self.principal.store(hilo, Relaxed);
    }

    pub fn memoria(&self, hilo: u64, tomada: bool) {
        if self.principal.load(Relaxed) == hilo {
            self.en_memoria.store(tomada, Relaxed);
        }
    }

    pub fn anotar(&self, hilo: u64, candado: u64, ticks: u64) {
        if hilo != 0 && hilo == self.principal.load(Relaxed) {
            // En esta tabla privada el campo hilo distingue Shared del resto.
            let marca = if self.en_memoria.load(Relaxed) { 2 } else { 1 };
            self.tabla.anotar(candado, marca, ticks);
        }
    }

    pub fn linea(&self, frame: u64) -> String {
        use std::fmt::Write;
        let ms = |t: u64| t as f64 / (19_200.0 * 120.0);
        let (filas, total, fuera) = self.tabla.sacar::<CASILLAS>();
        let mut s = format!(
            "[candados] f={frame} ms/cuadro={:.4} sin_separar={:.4}",
            ms(total + fuera),
            ms(fuera)
        );
        for e in filas.iter().flatten() {
            let nombre = if e.hilo == 2 { "Mem" } else { "mutex" };
            let _ = write!(
                s,
                " {nombre}@{:#x}={:.4}/{}",
                e.candado,
                ms(e.ticks),
                e.veces
            );
        }
        s
    }
}

#[test]
fn solo_juego_y_ventanas_independientes() {
    let j = Juego::new();
    j.anotar(6, 4, 9999);
    j.principal(6);
    j.memoria(6, true);
    j.memoria(7, false);
    j.anotar(7, 5, 9999);
    j.anotar(6, 4, 19200 * 60);
    j.anotar(6, 4, 19200 * 60);
    j.memoria(6, false);
    j.anotar(6, 8, 19200 * 30);
    assert_eq!(
        j.linea(120),
        "[candados] f=120 ms/cuadro=1.2500 sin_separar=0.0000 Mem@0x4=1.0000/2 mutex@0x8=0.2500/1"
    );
    j.principal(0);
    j.anotar(6, 4, 9999);
    assert_eq!(
        j.linea(240),
        "[candados] f=240 ms/cuadro=0.0000 sin_separar=0.0000"
    );
}
