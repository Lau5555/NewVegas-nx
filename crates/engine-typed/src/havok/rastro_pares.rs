//! b264. NVSW_RASTRO_PARES=1. Guardar datos propios, nunca retener punteros
//! para volver a leer un bloque que el juego pudo realojar.
use engine_core::{Engine, thread_host::current_id};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::fmt::Write;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{LazyLock, Mutex};

const MAX: usize = 4096;
static ON: LazyLock<bool> =
    LazyLock::new(|| std::env::var("NVSW_RASTRO_PARES").is_ok_and(|s| s.trim() == "1"));
static SENT: AtomicBool = AtomicBool::new(false);
static SENT_MOVER: AtomicBool = AtomicBool::new(false);
static SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug)]
struct List {
    data: u32,
    count: i32,
    flags: u32,
    pairs: Vec<[u32; 2]>,
}

fn copy(e: &Engine, header: u32) -> List {
    let data = e.mem.u32(header);
    let count = e.mem.i32(header + 4);
    let flags = e.mem.u32(header + 8);
    let n = (count.max(0) as usize)
        .min((flags & 0x3fff_ffff) as usize)
        .min(MAX);
    let mut pairs = Vec::with_capacity(n);
    if data != 0 && data & 3 == 0 {
        for i in 0..n {
            let Some(at) = data.checked_add(i as u32 * 8) else {
                break;
            };
            if at > u32::MAX - 7 || !e.mem.is_mapped(at) || !e.mem.is_mapped(at + 7) {
                break;
            }
            pairs.push([e.mem.u32(at), e.mem.u32(at + 4)]);
        }
    }
    List {
        data,
        count,
        flags,
        pairs,
    }
}

fn counters(e: &Engine, world: u32) -> [u32; 4] {
    [
        e.mem.u32(world + 0x8c),
        e.mem.u32(world + 0x94),
        u32::from(e.mem.u8(world + 0x9c)),
        e.mem.u32(world + 0xa4),
    ]
}

// Todas las hebras. El número de secuencia ordena las observaciones, no
// sincroniza la memoria del juego. No sostener el mutex al llamar a Havok.
type Event = (u64, u32, u32, &'static str, u32, u32);
static EVENTS: Mutex<VecDeque<Event>> = Mutex::new(VecDeque::new());

pub(super) fn event(e: &Engine, world: u32, kind: &'static str, a: u32, b: u32) {
    if !*ON {
        return;
    }
    let id = current_id(e);
    let mut events = EVENTS.lock().unwrap_or_else(|p| p.into_inner());
    if events.len() == 32 {
        events.pop_front();
    }
    events.push_back((SEQ.fetch_add(1, Relaxed), id, world, kind, a, b));
}

struct Snapshot {
    seq: u64,
    stage: &'static str,
    top: u32,
    state: [u32; 4],
    added: List,
    removed: List,
}

struct Trace {
    world: u32,
    router: u32,
    added: u32,
    removed: u32,
    moving: [u32; 2],
    dispatch: Option<(u32, u32)>,
    writes: Vec<[u32; 8]>,
    added_writes: Vec<[u32; 8]>,
    movers: Vec<[u32; 4]>,
    steps: Vec<Snapshot>,
}

thread_local! {
    static ACTIVE: RefCell<Vec<Trace>> = const { RefCell::new(Vec::new()) };
}

pub(super) struct Scope;

pub(super) fn begin(
    e: &Engine,
    world: u32,
    router: u32,
    added: u32,
    removed: u32,
) -> Option<Scope> {
    if !*ON {
        return None;
    }
    event(
        e,
        world,
        "reservas +/-",
        e.mem.u32(added),
        e.mem.u32(removed),
    );
    ACTIVE.with(|a| {
        a.borrow_mut().push(Trace {
            world,
            router,
            added,
            removed,
            moving: [0; 2],
            dispatch: None,
            writes: Vec::new(),
            added_writes: Vec::new(),
            movers: Vec::new(),
            steps: Vec::new(),
        })
    });
    Some(Scope)
}

impl Drop for Scope {
    fn drop(&mut self) {
        ACTIVE.with(|a| {
            a.borrow_mut().pop();
        });
    }
}

impl Scope {
    // Usar los argumentos de 00cf70f0 y 00cf7080 aun si cambió la cabecera tras la última foto.
    pub(super) fn dispatch(&self, data: u32, count: u32) {
        ACTIVE.with(|a| {
            if let Some(t) = a.borrow_mut().last_mut() {
                t.dispatch = Some((data, count));
            }
        });
    }

    pub(super) fn capture(&self, e: &Engine, stage: &'static str) {
        ACTIVE.with(|a| {
            let mut stack = a.borrow_mut();
            let Some(t) = stack.last_mut() else { return };
            t.steps.push(Snapshot {
                seq: SEQ.fetch_add(1, Relaxed),
                stage,
                top: e.mem.u32(t.router),
                state: counters(e, t.world),
                added: copy(e, t.added),
                removed: copy(e, t.removed),
            });
        });
    }
}

// `nodes` da base y cantidad de nodos, y sólo se consulta con el rastro encendido.
// Un índice 0 es el centinela y uno fuera de rango no es de nadie: se avisa aunque no haya cierre.
pub(super) fn moving(
    e: &Engine,
    header: u32,
    handle: u32,
    id: u32,
    nodes: impl FnOnce() -> (u32, u32),
) {
    if !*ON {
        return;
    }
    let (base, count) = nodes();
    ACTIVE.with(|a| {
        if let Some(t) = a.borrow_mut().last_mut() {
            if t.removed == header {
                t.moving = [handle, id];
                if t.movers.len() < MAX {
                    t.movers.push([handle, id, base, count]);
                }
            }
        }
    });
    if (id == 0 || id >= count) && !SENT_MOVER.swap(true, Relaxed) {
        let mut s = format!(
            "[pares264] MOVIL INVALIDO hilo={} handle={handle:08x} id={id:x} nodos={base:08x} cantidad={count:x}\n",
            current_id(e)
        );
        // El handle está en +24 del cuerpo.
        let body = handle.wrapping_sub(0x24);
        let words: Vec<u32> = (0..16)
            .map(|i| body.wrapping_add(4 * i))
            .map(|at| {
                if e.mem.is_mapped(at) {
                    e.mem.u32(at)
                } else {
                    0
                }
            })
            .collect();
        let _ = writeln!(s, "cuerpo={body:08x} {words:x?}");
        print_events(&mut s);
        emit(&s);
    }
}

// Exactamente los valores escritos por 00d11c10 y 00d11d00, aun si el
// arreglo crece o se pisa antes de que vuelva la llamada virtual.
pub(super) fn written(header: u32, index: u32, slot: u32, nodes: [u32; 2], pair: [u32; 2]) {
    if !*ON {
        return;
    }
    ACTIVE.with(|a| {
        let mut stack = a.borrow_mut();
        let Some(t) = stack.last_mut() else { return };
        if t.removed == header && t.writes.len() < MAX {
            t.writes.push([
                index,
                slot,
                t.moving[0],
                t.moving[1],
                nodes[0],
                nodes[1],
                pair[0],
                pair[1],
            ]);
        } else if t.added == header && t.added_writes.len() < MAX {
            t.added_writes.push([
                index,
                slot,
                t.moving[0],
                t.moving[1],
                nodes[0],
                nodes[1],
                pair[0],
                pair[1],
            ]);
        }
    });
}

fn print_events(s: &mut String) {
    let events = EVENTS.lock().unwrap_or_else(|p| p.into_inner()).clone();
    for &(seq, id, world, kind, x, y) in events.iter() {
        let _ = writeln!(
            s,
            "#{seq} hilo={id} mundo={world:08x} {kind} {x:08x} {y:08x}"
        );
    }
}

fn emit(s: &str) {
    #[cfg(target_os = "horizon")]
    engine_core::real_threads::aviso_espera(s);
    #[cfg(not(target_os = "horizon"))]
    eprintln!("{s}");
}

fn print_list(s: &mut String, sign: char, l: &List) {
    let _ = writeln!(
        s,
        "{sign} base={:08x} n={} flags={:08x} copiados={} {:x?}",
        l.data,
        l.count,
        l.flags,
        l.pairs.len(),
        l.pairs
    );
}

#[cold]
pub(super) fn null(e: &Engine, addr: u32, pair: [u32; 2]) {
    if !*ON {
        return;
    }
    let report = ACTIVE.with(|a| {
        let stack = a.borrow();
        let t = stack.last()?;
        let (base, count) = t.dispatch?;
        let offset = addr.checked_sub(base)?;
        let i = offset / 8;
        if offset % 8 != 0 || i >= count || SENT.swap(true, Relaxed) {
            return None;
        }
        let mut s = format!("[pares264] hilo={} mundo={:08x} router={:08x} cursor={:08x} base={base:08x} par={addr:08x} i={i} n={} objetos={pair:x?} 8c/94/9c/a4={:x?}\n",
            current_id(e), t.world, t.router, e.mem.u32(t.router), count, counters(e, t.world));
        for step in &t.steps {
            let _ = writeln!(s, "#{} {} cursor={:08x} 8c/94/9c/a4={:x?}", step.seq, step.stage, step.top, step.state);
            print_list(&mut s, '+', &step.added);
            print_list(&mut s, '-', &step.removed);
        }
        let _ = writeln!(s, "escrituras - [i,slot,handle,id,nodoA,nodoB,A,B] {:x?}", t.writes);
        let _ = writeln!(
            s,
            "escrituras + [i,slot,handle,id,nodoA,nodoB,A,B] {:x?}",
            t.added_writes
        );
        let _ = writeln!(s, "moviles [handle,id,nodos,cantidad] {:x?}", t.movers);
        print_events(&mut s);
        Some(s)
    });
    if let Some(s) = report {
        emit(&s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_survives_overwrite_and_respects_capacity() {
        let mut e = Engine::new();
        let header = e.mem.alloc(12);
        let data = e.mem.alloc(8);
        e.mem.set_u32(header, data);
        e.mem.set_u32(header + 4, 2);
        e.mem.set_u32(header + 8, 0x8000_0001);
        e.mem.set_u32(data, 17);
        e.mem.set_u32(data + 4, 33);
        let old = copy(&e, header);
        e.mem.set_u32(data, 0);
        assert_eq!(old.count, 2);
        assert_eq!(old.pairs, vec![[17, 33]]);
        assert_eq!(copy(&e, header).pairs, vec![[0, 33]]);
        e.mem.set_u32(header + 4, u32::MAX);
        assert!(copy(&e, header).pairs.is_empty());
    }
}
