//! Detector de choques en la lista de islas pendientes del mundo (`+0x40`), para medir: apagado salvo con
//! `NVSW_ISLAS_CHOQUES=1`, y entonces no cuesta más que una lectura. No cambia el orden ni toma candados del juego.
//!
//! Cuenta dos cosas distintas:
//! - **Cruces**: dos hilos dentro de operaciones de la lista del mismo mundo a la vez. Es la condición, no el daño.
//! - **Casillas ajenas**: una isla cuyo índice (`+0x22`) no apunta a ella misma. Es el daño que, al borrar una isla,
//!   puede dejar otra ya liberada en la lista.
//!
//! Que no aparezca ningún cruce no prueba que no los haya: marcar dura muy poco y el registro puede cambiar los tiempos.

use engine_core::prelude::*;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed, Ordering::SeqCst};
use std::sync::OnceLock;

const ISLAND_DIRTY_INDEX: u32 = 0x22;
const WORLD_DIRTY_ISLANDS: u32 = 0x40;
const NOT_IN_DIRTY_LIST: u16 = 0xffff;
/// Operaciones a la vez que se pueden anotar, contando las anidadas de un mismo hilo.
const PUESTOS: usize = 32;
/// Casillas ajenas que se escriben con detalle; después, sólo cuando el total es potencia de dos.
const CON_DETALLE: u32 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub(super) enum Op {
    Marcar = 1,
    Borrar = 2,
    Limpiar = 3,
}

fn nombre(op: u32) -> &'static str {
    match op {
        1 => "marcar",
        2 => "borrar",
        3 => "limpiar",
        _ => "?",
    }
}

/// Quién está adentro. Cada puesto guarda hilo, mundo y operación (en los cuatro bits bajos del mundo, que está
/// alineado a 16) en una sola palabra; 0 es libre.
struct Registro {
    puestos: [AtomicU64; PUESTOS],
}

impl Registro {
    const fn new() -> Self {
        Self {
            puestos: [const { AtomicU64::new(0) }; PUESTOS],
        }
    }

    /// Anota la entrada; devuelve su puesto (ninguno si están todos tomados) y la operación de otro hilo que ya esté
    /// en el mismo mundo. Primero se anota y después mira: de dos que entran a la vez, al menos uno ve al otro.
    fn entrar(&self, hilo: u32, mundo: u32, op: Op) -> (Option<usize>, Option<u32>) {
        let mia = (u64::from(hilo) << 32) | u64::from((mundo & !0xf) | op as u32);
        let puesto = self
            .puestos
            .iter()
            .position(|p| p.compare_exchange(0, mia, SeqCst, SeqCst).is_ok());
        let otra = self
            .puestos
            .iter()
            .map(|p| p.load(SeqCst))
            .find(|&p| p != 0 && (p >> 32) as u32 != hilo && (p as u32) & !0xf == mundo & !0xf);
        (puesto, otra.map(|p| (p as u32) & 0xf))
    }

    fn salir(&self, puesto: usize) {
        self.puestos[puesto].store(0, SeqCst);
    }
}

static REGISTRO: Registro = Registro::new();
static CRUCES: AtomicU32 = AtomicU32::new(0);
static AJENAS: AtomicU32 = AtomicU32::new(0);
static SIN_PUESTO: AtomicU32 = AtomicU32::new(0);

fn encendido() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = std::env::var("NVSW_ISLAS_CHOQUES").is_ok_and(|v| v.trim() == "1");
        if on {
            engine_core::avisos::dejar("[islas] detector de choques encendido".to_string());
        }
        on
    })
}

/// Mientras vive, este hilo figura adentro de la lista.
pub(super) struct Dentro(Option<usize>);

impl Drop for Dentro {
    fn drop(&mut self) {
        if let Some(puesto) = self.0 {
            REGISTRO.salir(puesto);
        }
    }
}

/// Anota que este hilo entra a la lista de `world`. `None` con el detector apagado.
pub(super) fn entrar(e: &mut Engine, world: u32, op: Op) -> Option<Dentro> {
    if !encendido() {
        return None;
    }
    let hilo = e.tls();
    let (puesto, otra) = REGISTRO.entrar(hilo, world, op);
    if puesto.is_none() {
        SIN_PUESTO.fetch_add(1, Relaxed);
    }
    if let Some(otra) = otra {
        let total = CRUCES.fetch_add(1, Relaxed) + 1;
        if total.is_power_of_two() {
            engine_core::avisos::dejar(format!(
                "[islas] cruce {total}: {} (hilo {hilo:08x}) con {} de otro hilo, mundo {world:08x}, sin_puesto={}",
                nombre(op as u32),
                nombre(otra),
                SIN_PUESTO.load(Relaxed)
            ));
        }
    }
    Some(Dentro(puesto))
}

fn ajena(op: Op, world: u32, island: u32, index: u32, found: u32, count: u32) {
    let total = AJENAS.fetch_add(1, Relaxed) + 1;
    if total <= CON_DETALLE || total.is_power_of_two() {
        engine_core::avisos::dejar(format!(
            "[islas] casilla ajena {total} al {}: isla {island:08x} indice {index} hallada {found:08x} largo {count} mundo {world:08x} cruces={}",
            nombre(op as u32),
            CRUCES.load(Relaxed)
        ));
    }
}

/// La casilla que dice el índice de `island` tiene que ser la suya. Sólo se llama con el detector encendido.
pub(super) fn comprobar_isla(e: &Engine, world: u32, island: u32, op: Op) {
    let index = e.mem.u16(island + ISLAND_DIRTY_INDEX);
    if index == NOT_IN_DIRTY_LIST {
        return;
    }
    let index = u32::from(index);
    let count = e.mem.u32(world + WORLD_DIRTY_ISLANDS + 4);
    let found = if index < count {
        e.mem
            .u32(e.mem.u32(world + WORLD_DIRTY_ISLANDS) + 4 * index)
    } else {
        0
    };
    if found != island {
        ajena(op, world, island, index, found, count);
    }
}

/// Lo mismo desde la lista, antes de que la limpieza la ordene y renumere: cada isla tiene que decir su casilla.
pub(super) fn comprobar_lista(e: &Engine, world: u32) {
    let count = e.mem.u32(world + WORLD_DIRTY_ISLANDS + 4);
    let array = e.mem.u32(world + WORLD_DIRTY_ISLANDS);
    for slot in 0..count {
        let island = e.mem.u32(array + 4 * slot);
        if island == 0 {
            continue;
        }
        let index = u32::from(e.mem.u16(island + ISLAND_DIRTY_INDEX));
        if index != slot {
            let found = if index < count {
                e.mem.u32(array + 4 * index)
            } else {
                0
            };
            ajena(Op::Limpiar, world, island, index, found, count);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Op, Registro, PUESTOS};

    #[test]
    fn solo_cuenta_otro_hilo_en_el_mismo_mundo() {
        let r = Registro::new();
        let (a, visto) = r.entrar(1, 0x1000, Op::Limpiar);
        assert_eq!(visto, None);
        // Anidada del mismo hilo, y otro hilo en otro mundo.
        let (b, visto) = r.entrar(1, 0x1000, Op::Borrar);
        assert_eq!(visto, None);
        let (_, visto) = r.entrar(2, 0x2000, Op::Marcar);
        assert_eq!(visto, None);
        let (_, visto) = r.entrar(3, 0x1000, Op::Marcar);
        assert_eq!(visto, Some(Op::Limpiar as u32));
        r.salir(a.unwrap());
        r.salir(b.unwrap());
        let (_, visto) = r.entrar(3, 0x1000, Op::Marcar);
        assert_eq!(visto, None);
    }

    #[test]
    fn sin_puesto_igual_ve_a_los_demas() {
        let r = Registro::new();
        for _ in 0..PUESTOS {
            assert!(r.entrar(1, 0x1000, Op::Marcar).0.is_some());
        }
        assert_eq!(
            r.entrar(2, 0x1000, Op::Borrar),
            (None, Some(Op::Marcar as u32))
        );
    }
}
