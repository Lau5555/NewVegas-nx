//! Cuántos cuerpos simula cada paso de física (consola, `NVSW_FISICA_CUENTA=1`; apagado no cuesta más que una lectura).
//! Una línea cada dos segundos, que escribe el hilo del latido: dice si después de una pelea los cuerpos siguen
//! despiertos, y si es porque se mueven o porque comparten isla con uno que se mueve.

use engine_core::prelude::*;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

const WORLD_ACTIVE_ISLANDS: u32 = 0x28;
const WORLD_INACTIVE_COUNT: u32 = 0x38;
const ISLAND_ENTITIES: u32 = 0x48;
const ISLAND_ENTITY_COUNT: u32 = 0x4c;
const ENTITY_MOTION: u32 = 0xe0;
/// `hkpMotion::m_type` de los cuerpos que mueve la animación.
const MOTION_KEYFRAMED: u8 = 4;
/// Las comprobaciones quietas que pide `00cf8da0` para dormir una isla (más de 5).
const STILL_CHECKS: u16 = 5;
/// Las fichas de choque de una isla: bloques de 0x200 bytes, el último hasta los bytes usados (`00d0d8b0`).
const ISLAND_SECTORS: u32 = 0x5c;
const ISLAND_SECTOR_COUNT: u32 = 0x60;
const ISLAND_BYTES_USED: u32 = 0x58;
const ENTRY_COLLIDABLES: [u32; 2] = [0x10, 0x14];
/// `hkpMotion::m_type` de los cuerpos fijos.
const MOTION_FIXED: u8 = 5;
/// Las capas del juego de los huesos de un personaje vivo y de un cadáver.
const LAYER_BIPED: u32 = 8;
const LAYER_DEAD_BIPED: u32 = 0x1d;
const EVERY: Duration = Duration::from_secs(2);

fn encendida() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("NVSW_FISICA_CUENTA").is_ok_and(|v| v.trim() == "1"))
}

// Count endpoints at the two root calls only, not recursive partitions.
// Each bucket is drained independently, so compare totals over several windows.
static BARRIDO: [AtomicU32; 4] = [const { AtomicU32::new(0) }; 4];

pub(super) fn barrido(lote: bool, hi: i32, apto: impl FnOnce() -> bool) {
    if encendida() && hi > 0 {
        let bucket = 2 * usize::from(lote) + usize::from(apto());
        BARRIDO[bucket].fetch_add(hi as u32 + 1, Relaxed);
    }
}

// Sólo con NVSW_FISICA_CUENTA y NVSW_SUENO. Eventos por isla, no por hueso.
// No retenemos punteros entre pasos (Havok puede mover o destruir la isla).
fn detalle() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| encendida() && std::env::var("NVSW_SUENO").is_ok_and(|v| v.trim() == "1"))
}

pub(super) enum Evento {
    Veto,
    Duerme,
    Despierta,
    Fusion,
    Cancelada,
}

static EVENTOS: [AtomicU32; 5] = [const { AtomicU32::new(0) }; 5];

fn muerto(e: &Engine, entity: u32) -> bool {
    e.mem.u32(entity + 0x2c) & 0x7f == LAYER_DEAD_BIPED
}

pub(super) fn evento(e: &Engine, island: u32, tipo: Evento) {
    if !detalle() {
        return;
    }
    let entities = e.mem.u32(island + ISLAND_ENTITIES);
    let size = e.mem.u32(island + ISLAND_ENTITY_COUNT);
    if (0..size).any(|i| muerto(e, e.mem.u32(entities + 4 * i))) {
        EVENTOS[tipo as usize].fetch_add(1, Relaxed);
    }
}

#[derive(Default)]
struct Sueno {
    huesos: u32,
    sin_sueno: u32,
    pendientes: u32,
    retenidos: u32,
    por_otros: u32,
    /// Cadáveres listos en islas donde lo único que no está listo es un cuerpo animado.
    por_animados: u32,
    /// Cadáveres en islas con todos los cuerpos listos: ahí sólo falta la prueba final (`veto`) o el permiso del mundo.
    listos: u32,
    /// Cadáveres que son, ellos mismos, cuerpos animados.
    muertos_animados: u32,
}

/// Los pares de choque de una isla despierta.
#[derive(Default)]
struct Pares {
    todos: u32,
    /// Ninguno de los dos se mueve por la física: el choque no puede empujar a nadie.
    inertes: u32,
    /// De ésos, los de un personaje vivo.
    inertes_vivos: u32,
    /// Los de un cadáver contra algo fijo.
    cadaver_fijo: u32,
}

impl Pares {
    fn sumar(&mut self, e: &Engine, island: u32) {
        let sectors = e.mem.u32(island + ISLAND_SECTORS);
        let count = e.mem.u32(island + ISLAND_SECTOR_COUNT);
        for sector in 0..count {
            let start = e.mem.u32(sectors + 4 * sector);
            let used = if sector + 1 == count {
                e.mem.u32(island + ISLAND_BYTES_USED)
            } else {
                0x200
            };
            let mut at = 0;
            while at < used {
                self.sumar_ficha(e, start + at);
                let size = u32::from(e.mem.u8(start + at + 3));
                if size == 0 {
                    break;
                }
                at += size;
            }
        }
    }

    fn sumar_ficha(&mut self, e: &Engine, entry: u32) {
        let [a, b] = ENTRY_COLLIDABLES.map(|at| {
            let collidable = e.mem.u32(entry + at);
            // El cuerpo dueño empieza a la distancia (con signo) que guarda `+0x10` del collidable.
            let owner = collidable.wrapping_add(e.mem.i8(collidable + 0x10) as i32 as u32);
            let motion = e.mem.u8(owner + ENTITY_MOTION + 8);
            (motion, e.mem.u32(collidable + 0x1c) & 0x7f)
        });
        let inert = |motion: u8| motion == MOTION_KEYFRAMED || motion == MOTION_FIXED;
        self.todos += 1;
        if inert(a.0) && inert(b.0) {
            self.inertes += 1;
            self.inertes_vivos += u32::from(a.1 == LAYER_BIPED || b.1 == LAYER_BIPED);
        }
        let dead_on = |x: (u8, u32), y: (u8, u32)| x.1 == LAYER_DEAD_BIPED && y.0 == MOTION_FIXED;
        self.cadaver_fijo += u32::from(dead_on(a, b) || dead_on(b, a));
    }
}

/// Suma un paso de `world` y, cada dos segundos, deja la línea. La llama el hilo que da el paso, después de darlo.
pub fn tras_paso(e: &Engine, world: u32) {
    if !encendida() || world == 0 {
        return;
    }
    static STATE: Mutex<Option<(Instant, u32)>> = Mutex::new(None);
    let steps = {
        let mut state = STATE.lock().unwrap_or_else(PoisonError::into_inner);
        let (since, steps) = state.get_or_insert_with(|| (Instant::now(), 0));
        *steps += 1;
        if since.elapsed() < EVERY {
            return;
        }
        let steps = *steps;
        *state = Some((Instant::now(), 0));
        steps
    };
    let islands = e.mem.u32(world + WORLD_ACTIVE_ISLANDS);
    let count = e.mem.u32(world + WORLD_ACTIVE_ISLANDS + 4);
    let (mut bodies, mut keyframed, mut still, mut largest) = (0u32, 0u32, 0u32, 0u32);
    // Islas despiertas donde algunos cuerpos ya están quietos y otros no.
    let mut held = 0u32;
    let mut pairs = Pares::default();
    let mut sueno = Sueno::default();
    let medir = detalle();
    for index in 0..count {
        let island = e.mem.u32(islands + 4 * index);
        let entities = e.mem.u32(island + ISLAND_ENTITIES);
        let size = e.mem.u32(island + ISLAND_ENTITY_COUNT);
        let mut quiet = 0u32;
        let mut dead = 0u32;
        let mut pending = 0u32;
        let mut restless_unanimated = 0u32;
        for slot in 0..size {
            let entity = e.mem.u32(entities + 4 * slot);
            let motion = entity + ENTITY_MOTION;
            let animated = e.mem.u8(motion + 8) == MOTION_KEYFRAMED;
            keyframed += u32::from(animated);
            let checks = |at: u32| e.mem.u16(motion + at) & 0x7f;
            let ready = checks(0xa).max(checks(0xc)) > STILL_CHECKS;
            if medir && muerto(e, entity) {
                dead += 1;
                pending += u32::from(!ready);
                sueno.muertos_animados += u32::from(animated);
                sueno.sin_sueno += u32::from(e.mem.u8(motion + 9) == 0xff);
            }
            if ready {
                quiet += 1;
            } else if !animated {
                restless_unanimated += 1;
            }
        }
        if dead != 0 {
            sueno.huesos += dead;
            sueno.pendientes += pending;
            if quiet < size {
                sueno.retenidos += dead - pending;
                if pending == 0 {
                    sueno.por_otros += dead;
                }
                if restless_unanimated == 0 {
                    sueno.por_animados += dead - pending;
                }
            } else {
                sueno.listos += dead;
            }
        }
        pairs.sumar(e, island);
        bodies += size;
        still += quiet;
        largest = largest.max(size);
        held += u32::from(quiet != 0 && quiet != size);
    }
    let asleep = e.mem.u32(world + WORLD_INACTIVE_COUNT);
    let [cache, cache_ok, lote, lote_ok] =
        std::array::from_fn(|i| BARRIDO[i].swap(0, Relaxed));
    engine_core::avisos::dejar(format!(
        "[barrido] cache_base={cache} cache_aptos={cache_ok} lote_base={lote} lote_aptos={lote_ok}"
    ));
    let (searches, reuses) = super::caja::sacar_cuenta();
    engine_core::avisos::dejar(format!(
        "[fisica258] pasos={steps} islas={count} dormidas={asleep} cuerpos={bodies} animados={keyframed} quietos={still} mayor={largest} mezcladas={held} busquedas={searches} ahorradas={reuses} pares={} inertes={} inertes_vivos={} cadaver_fijo={}",
        pairs.todos, pairs.inertes, pairs.inertes_vivos, pairs.cadaver_fijo
    ));
    if medir {
        let [veto, duerme, despierta, fusion, cancelada] =
            EVENTOS.each_ref().map(|v| v.swap(0, Relaxed));
        let habilitado = e.mem.u8(world + 0xd5);
        engine_core::avisos::dejar(format!(
            "[sueno] mundo={habilitado} huesos={} sin_sueno={} pendientes={} retenidos={} por_otros={} por_animados={} listos={} muertos_animados={} veto={veto} duerme={duerme} despierta={despierta} fusion={fusion} cancelada={cancelada}",
            sueno.huesos, sueno.sin_sueno, sueno.pendientes, sueno.retenidos, sueno.por_otros,
            sueno.por_animados, sueno.listos, sueno.muertos_animados
        ));
    }
}
