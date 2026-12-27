//! Detector de choques en la lista de islas pendientes del mundo (`+0x40`).
//! Se activa con `NVSW_ISLAS_CHOQUES=1`. No cambia el orden ni toma candados del juego.
//!
//! Distingue las limpiezas simultáneas de las operaciones sobre la lista:
//! - **Cruces**: dos hilos dentro de operaciones de la lista del mismo mundo a la vez. Es la condición, no el daño.
//! - **Casillas ajenas**: una isla cuyo índice (`+0x22`) no apunta a ella misma. Es el daño que, al borrar una isla,
//!   puede dejar otra ya liberada en la lista.
//!
//! Que no aparezca ningún cruce no prueba que no los haya: marcar dura muy poco y el registro puede cambiar los tiempos.

use engine_core::{Engine, thread_host::current_id};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed, Ordering::SeqCst};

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

// This wider scope includes callbacks. Keep it separate from the short
// accesses so reentrant cleanup does not suppress the list checks.
static LIMPIEZAS: Registro = Registro::new();
static SIMULTANEAS: AtomicU32 = AtomicU32::new(0);

pub(super) struct Limpieza(usize);

impl Drop for Limpieza {
    fn drop(&mut self) {
        LIMPIEZAS.salir(self.0);
    }
}

pub(super) fn limpieza(e: &Engine, world: u32) -> Option<Limpieza> {
    if !encendido() {
        return None;
    }
    let hilo = current_id(e);
    let (puesto, otra) = LIMPIEZAS.entrar(hilo, world, Op::Limpiar);
    if otra.is_some() {
        let n = SIMULTANEAS.fetch_add(1, Relaxed).wrapping_add(1);
        if n.is_power_of_two() {
            engine_core::avisos::dejar(format!(
                "[islas] limpiezas simultaneas {n} hilo {hilo:08x} mundo {world:08x}"
            ));
        }
    }
    puesto.map(Limpieza)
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
pub(super) struct Dentro(Option<usize>, u64);

// Mitad alta: generación. Mitad baja: operaciones vivas, incluso las que
// no consiguieron puesto. Sólo diagnosticar daño con una lectura estable.
// Conservador: una entrada en otro mundo también invalida la observación.
const ENTRADA: u64 = (1 << 32) + 1;
static ACTIVIDAD: AtomicU64 = AtomicU64::new(0);

fn estable(inicio: u64, ahora: u64) -> bool {
    inicio as u32 == 1 && inicio == ahora
}

impl Dentro {
    fn solo(&self) -> bool {
        estable(self.1, ACTIVIDAD.load(SeqCst))
    }
}

impl Drop for Dentro {
    fn drop(&mut self) {
        if let Some(puesto) = self.0 {
            REGISTRO.salir(puesto);
        }
        ACTIVIDAD.fetch_sub(1, SeqCst);
    }
}

/// Anota que este hilo entra a la lista de `world`. `None` con el detector apagado.
pub(super) fn entrar(e: &mut Engine, world: u32, op: Op) -> Option<Dentro> {
    if !encendido() {
        return None;
    }
    let hilo = current_id(e);
    let inicio = ACTIVIDAD.fetch_add(ENTRADA, SeqCst).wrapping_add(ENTRADA);
    let (puesto, otra) = REGISTRO.entrar(hilo, world, op);
    if puesto.is_none() {
        SIN_PUESTO.fetch_add(1, Relaxed);
    }
    if let Some(otra) = otra {
        let total = CRUCES.fetch_add(1, Relaxed).wrapping_add(1);
        if total.is_power_of_two() {
            engine_core::avisos::dejar(format!(
                "[islas] cruce {total}: {} (hilo {hilo:08x}) con {} de otro hilo, mundo {world:08x}, sin_puesto={}",
                nombre(op as u32),
                nombre(otra),
                SIN_PUESTO.load(Relaxed)
            ));
        }
    }
    Some(Dentro(puesto, inicio))
}

fn ajena(op: Op, world: u32, island: u32, index: u32, found: u32, count: u32) {
    let total = AJENAS.fetch_add(1, Relaxed).wrapping_add(1);
    if total <= CON_DETALLE || total.is_power_of_two() {
        engine_core::avisos::dejar(format!(
            "[islas] casilla ajena {total} al {}: isla {island:08x} indice {index} hallada {found:08x} largo {count} mundo {world:08x} cruces={}",
            nombre(op as u32),
            CRUCES.load(Relaxed)
        ));
    }
}

// No recorrer memoria ajena al bloque al diagnosticar una lista dañada.
fn cabecera(e: &Engine, world: u32) -> Option<(u32, u32)> {
    let header = world + WORLD_DIRTY_ISLANDS;
    let count = e.mem.u32(header + 4);
    let data = e.mem.u32(header);
    let capacity = e.mem.u32(header + 8) & 0x3fff_ffff;
    (count <= capacity
        && count <= u32::from(NOT_IN_DIRTY_LIST)
        && (count == 0 || (data != 0 && data & 3 == 0)))
        .then_some((data, count))
}

fn casilla(e: &Engine, data: u32, count: u32, index: u32) -> Option<u32> {
    if index >= count {
        return Some(0);
    }
    let at = data.checked_add(index * 4)?;
    e.mem.is_mapped(at).then(|| e.mem.u32(at))
}

pub(super) fn comprobar_isla(e: &Engine, world: u32, island: u32, op: Op, dentro: &Dentro) {
    if !dentro.solo() {
        return;
    }
    let index = e.mem.u16(island + ISLAND_DIRTY_INDEX);
    if index == NOT_IN_DIRTY_LIST {
        return;
    }
    let index = u32::from(index);
    let Some((data, count)) = cabecera(e, world) else {
        return;
    };
    let Some(found) = casilla(e, data, count, index) else {
        return;
    };
    if found != island && dentro.solo() {
        ajena(op, world, island, index, found, count);
    }
}

pub(super) fn comprobar_lista(e: &Engine, world: u32, dentro: &Dentro) {
    if !dentro.solo() {
        return;
    }
    let Some((data, count)) = cabecera(e, world) else {
        return;
    };
    for slot in 0..count {
        if !dentro.solo() {
            return;
        }
        let Some(island) = casilla(e, data, count, slot) else {
            return;
        };
        if island == 0 {
            continue;
        }
        let Some(at) = island.checked_add(ISLAND_DIRTY_INDEX) else {
            return;
        };
        if at & 1 != 0 || !e.mem.is_mapped(at) {
            continue;
        }
        let index = u32::from(e.mem.u16(at));
        if index != slot {
            let Some(found) = casilla(e, data, count, index) else {
                return;
            };
            if dentro.solo() {
                ajena(Op::Limpiar, world, island, index, found, count);
            }
        }
    }
}

// Sólo para el diagnóstico. Guardamos copias de eventos, nunca volvemos
// a seguir una dirección que pudo quedar libre. Un hueco no prueba nada.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::havok) enum Vida {
    Creada,
    Destruyendo,
    ListaAnulada,
}

#[derive(Clone, Copy, Debug)]
struct Evento {
    isla: u32,
    hilo: u32,
    indice: u16,
    fase: Vida,
}

const HISTORIA: usize = 256;
static VIDA: std::sync::Mutex<std::collections::VecDeque<Evento>> =
    std::sync::Mutex::new(std::collections::VecDeque::new());

pub(in crate::havok) fn vida(e: &Engine, isla: u32, fase: Vida) {
    if !encendido() {
        return;
    }
    let evento = Evento {
        isla,
        hilo: current_id(e),
        indice: e.mem.u16(isla + ISLAND_DIRTY_INDEX),
        fase,
    };
    let mut eventos = VIDA.lock().unwrap_or_else(|p| p.into_inner());
    if eventos.len() == HISTORIA {
        eventos.pop_front();
    }
    eventos.push_back(evento);
}

// Sólo ante el mismo fallo que en b266. El latido podría no volver
// a ejecutarse. Soltar VIDA antes de formatear o escribir el informe.
#[cold]
pub(super) fn sin_lista(e: &Engine, isla: u32, otra: u32, lado: char) {
    if !encendido() {
        return;
    }
    let ultimos: Vec<_> = VIDA
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .iter()
        .rev()
        .filter(|ev| ev.isla == isla)
        .take(5)
        .copied()
        .collect();
    let historial: Vec<_> = ultimos
        .iter()
        .rev()
        .map(|ev| (ev.fase, ev.hilo, ev.indice))
        .collect();
    let linea = format!(
        "[islas] lista nula en 00cb3f90 lado={lado} isla={isla:08x} otra={otra:08x} hilo={} cruces={} ajenas={} simultaneas={} historial(fase,hilo,indice)={historial:?}",
        current_id(e),
        CRUCES.load(Relaxed),
        AJENAS.load(Relaxed),
        SIMULTANEAS.load(Relaxed)
    );
    #[cfg(target_os = "horizon")]
    engine_core::real_threads::aviso_espera(&linea);
    #[cfg(not(target_os = "horizon"))]
    engine_core::avisos::dejar(linea);
}

#[cfg(test)]
mod tests {
    use super::{Op, PUESTOS, Registro};

    #[test]
    fn descarta_otra_entrada_incluso_si_ya_salio() {
        let inicio = super::ENTRADA;
        assert!(super::estable(inicio, inicio));
        assert!(!super::estable(inicio, inicio + super::ENTRADA - 1));
        assert!(!super::estable(inicio + 1, inicio + 1));
    }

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
