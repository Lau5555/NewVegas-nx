//! Solo en el recorrido serial de un actor. Nunca se omiten sus controladores, eventos,
//! cambios de equipo, luces o visibilidad. Se reutiliza aritmetica, no el recorrido.
pub(crate) mod matrices;
mod tabla;

use engine_core::{args, Engine};
use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering};
use tabla::{dormida, Cuenta, Id, Modo, Motivo, Opcion, Tabla};

static POSE: Opcion = Opcion::nueva(["NVSW_POSE_QUIETA", "NVSW_POSE_CUENTA", "NVSW_POSE_COMPARA"]);
static MUNDO: AtomicU64 = AtomicU64::new(1);
static HUESOS: Cuenta = Cuenta::nueva();
static PRODUCTOS: Cuenta = Cuenta::nueva();
static CAJAS: Cuenta = Cuenta::nueva();

#[derive(Clone, Copy, Default)]
struct Actor {
    direccion: u32,
    forma: u32,
    quieto: bool,
    veto: bool,
}

thread_local! {
    static ACTOR: Cell<Actor> = Cell::new(Actor::default());
}

struct Salida(Actor);

impl Drop for Salida {
    fn drop(&mut self) {
        ACTOR.set(self.0);
    }
}

#[inline]
pub(crate) fn recorrer(e: &mut Engine, actor: u32, recorrer: impl FnOnce(&mut Engine) -> bool) -> bool {
    let _salida = POSE.modo().map(|_| {
        let forma = e.mem.u32(actor + 0xc);
        Salida(ACTOR.replace(Actor { direccion: actor, forma, ..Actor::default() }))
    });
    recorrer(e)
}

fn aviso(c: &Cuenta, nombre: &str, m: &Modo) {
    if let Some(linea) = c.linea(nombre, m) {
        engine_core::avisos::dejar(linea);
    }
}

pub(crate) fn cuadro() {
    static PASO: AtomicU64 = AtomicU64::new(0);
    if PASO.fetch_add(1, Ordering::Relaxed) % 120 != 119 {
        return;
    }
    if let Some(m) = POSE.modo() {
        aviso(&HUESOS, "pose", m);
        aviso(&PRODUCTOS, "esqueleto", m);
        aviso(&CAJAS, "cajas", m);
    }
    matrices::informar();
}

pub(crate) fn vaciar() {
    MUNDO.fetch_add(1, Ordering::AcqRel);
    POSES.vaciar();
    MUNDOS.vaciar();
    LIMITES.vaciar();
    matrices::vaciar();
}

fn mundo() -> u64 {
    MUNDO.load(Ordering::Acquire)
}

fn leer<const N: usize>(e: &Engine, at: u32) -> [u8; N] {
    let mut bytes = [0; N];
    e.mem.read(at, &mut bytes);
    bytes
}

fn comparar(m: &Modo, nombre: &str, id: Id, corto: &[u8], real: &[u8], c: &Cuenta) {
    if corto == real {
        c.anotar(m, Motivo::Verificado);
    } else if let Some(linea) = m.diferencia(nombre, id, corto, real) {
        engine_core::avisos::dejar(linea);
    }
}

#[derive(PartialEq, Eq)]
struct Pose {
    objetos: [u32; 10],
    control: u16,
    posicion: [u8; 16],
    rotacion: [u8; 16],
    ajuste: [u8; 32],
    padre: [u8; 52],
    nodo: [u8; 104],
}

static POSES: Tabla<Pose, (), 1024> = Tabla::nueva();

// Solo bhkRigidBody o bhkRigidBodyT y SetTransform sin avisos. Ver havok/{bodies,objects}.rs.
// El bit de activacion solicitada tambien invalida, incluso antes del cambio de lista.
fn pose(e: &Engine, a: Actor, me: u32, nodo: u32, hk: u32) -> Result<(Id, Pose), Motivo> {
    if hk == 0 || nodo == 0 || e.mem.u8(me + 0xc) & 0x40 != 0 {
        return Err(Motivo::Otro);
    }
    let cuerpo = e.mem.u32(hk + 8);
    if cuerpo == 0 || !matches!(e.mem.u8(cuerpo + 0xe8), 1..=3 | 6) {
        return Err(Motivo::Otro);
    }
    let capa = e.mem.u32(cuerpo + 0x2c);
    if capa & 0x7f != 0x1d {
        return Err(Motivo::Otro);
    }
    // RemoveEntitySI borra el mundo antes de retirar el cuerpo de la isla.
    let mundo_hk = e.mem.u32(cuerpo + 8);
    if mundo_hk == 0 {
        return Err(Motivo::Otro);
    }
    let isla = e.mem.u32(cuerpo + 0xcc);
    if isla == 0 || !dormida(capa, e.mem.u8(isla + 0x26), e.mem.u16(isla + 0x22)) {
        return Err(Motivo::Activo);
    }
    let indice = u32::from(e.mem.u16(isla + 0x20));
    let lista = e.mem.u32(mundo_hk + 0x34);
    if lista == 0 || indice >= e.mem.u32(mundo_hk + 0x38) || e.mem.u32(lista + 4 * indice) != isla {
        return Err(Motivo::Activo);
    }
    let flags = e.mem.u32(me + 0xc);
    if (flags & 4 != 0 && e.mem.u32(0x0126_7b68) != 0) || e.mem.u8(0x0126_7b6c) != 0
        || crate::slot_target(e, me, 0xb8) != 0x00c6_bbb0
        || !crate::dispatch::math::registers_ok(e)
        || !e.typed_direct(crate::havok::FAMILY, 0x00c6_5a80)
        || !e.typed_direct(crate::havok::FAMILY, 0x00c6_bbb0)
    {
        return Err(Motivo::Otro);
    }
    let ajuste = match (crate::slot_target(e, hk, 0xd4), crate::slot_target(e, hk, 0xd8)) {
        (0x00c8_d0f0, 0x00c8_d130) => [0; 32],
        (0x00cb_3370, 0x00cb_3200) => leer(e, hk + 0x20),
        _ => return Err(Motivo::Otro),
    };
    let padre = e.mem.u32(nodo + 0x18);
    let id = Id(mundo(), nodo, cuerpo, e.mem.u32(cuerpo + 0xd4));
    let escala = e.mem.u32(0x011c_3d18);
    Ok((id, Pose {
        objetos: [me, hk, e.mem.u32(hk), mundo_hk, isla, flags, padre, escala, a.direccion, a.forma],
        control: engine_core::x87::control_word(),
        posicion: leer(e, cuerpo + 0x120),
        rotacion: leer(e, cuerpo + 0x160),
        ajuste,
        padre: if padre != 0 { leer(e, padre + 0x68) } else { [0; 52] },
        nodo: leer(e, nodo + 0x34),
    }))
}

// Solo se aprende un punto fijo: SetTransform no modifico ni un bit de local o mundo.
// Guardar simplemente la salida como nueva entrada seria incorrecto por las tolerancias.
pub(crate) fn pasar(e: &mut Engine, me: u32, nodo: u32, hk: u32, original: u32) {
    let normal = |e: &mut Engine| { e.call(original, &args![me]); };
    let Some(m) = POSE.modo() else { return normal(e) };
    let mut a = ACTOR.get();
    if a.direccion == 0 {
        return normal(e);
    }
    let (id, k) = match pose(e, a, me, nodo, hk) {
        Ok(par) => par,
        Err(motivo) => {
            a.veto = true;
            ACTOR.set(a);
            HUESOS.anotar(m, motivo);
            return normal(e);
        }
    };
    a.quieto = true;
    ACTOR.set(a);
    match POSES.buscar(id, &k) {
        Ok(()) => {
            HUESOS.anotar(m, Motivo::Acierto);
            if m.comprobar {
                normal(e);
                comparar(m, "pose", id, &k.nodo, &leer::<104>(e, nodo + 0x34), &HUESOS);
            }
        }
        Err(motivo) => {
            HUESOS.anotar(m, motivo);
            normal(e);
            if k.nodo == leer(e, nodo + 0x34) {
                let _ = POSES.poner(id, k, ());
            }
        }
    }
}

#[inline]
fn actor() -> Option<(&'static Modo, Actor)> {
    let m = POSE.modo()?;
    let a = ACTOR.get();
    (a.quieto && !a.veto).then_some((m, a))
}

type Producto = (u32, u16, [u8; 52], [u8; 52]);
static MUNDOS: Tabla<Producto, [u8; 52], 2048> = Tabla::nueva();

// Solo el producto padre * local. Las ramas de copia y los flags siguen en update_world_transform.
#[inline]
pub(crate) fn producto(e: &mut Engine, nodo: u32, padre: u32, calcular: impl FnOnce(&mut Engine)) {
    let Some((m, a)) = actor() else { return calcular(e) };
    let id = Id(mundo(), nodo, a.direccion, a.forma);
    let k = (padre, engine_core::x87::control_word(), leer(e, padre + 0x68), leer(e, nodo + 0x34));
    let destino = nodo + 0x68;
    match MUNDOS.buscar(id, &k) {
        Ok(v) => {
            PRODUCTOS.anotar(m, Motivo::Acierto);
            if m.comprobar {
                calcular(e);
                comparar(m, "esqueleto", id, &v, &leer::<52>(e, destino), &PRODUCTOS);
            } else {
                e.mem.write(destino, &v);
            }
        }
        Err(motivo) => {
            PRODUCTOS.anotar(m, motivo);
            calcular(e);
            let _ = MUNDOS.poner(id, k, leer(e, destino));
        }
    }
}

#[derive(PartialEq, Eq)]
struct Caja {
    objetos: [u32; 5],
    control: u16,
    raiz: [u8; 52],
    piel: [u8; 52],
    partes: Vec<(u32, [u8; 52], [u8; 16])>,
}

const MAX: u32 = 64;
static LIMITES: Tabla<Caja, [u8; 16], 256> = Tabla::nueva();

// Una sola lista de trabajo en el hilo serial. No mantener ningun prestamo durante llamadas al motor.
thread_local! {
    static PARTES: Cell<Vec<(u32, [u8; 52], [u8; 16])>> = const { Cell::new(Vec::new()) };
}

#[inline]
pub(crate) fn caja(e: &mut Engine, piel: u32, destino: u32, calcular: impl FnOnce(&mut Engine)) {
    let Some((m, a)) = actor() else { return calcular(e) };
    let data = e.mem.u32(piel + 8);
    let raiz = e.mem.u32(piel + 0x10);
    let lista = e.mem.u32(piel + 0x14);
    let bases = e.mem.u32(data + 0x40);
    let n = e.mem.u32(data + 0x44);
    if !(1..=MAX).contains(&n) {
        CAJAS.anotar(m, Motivo::Limite);
        return calcular(e);
    }
    let id = Id(mundo(), piel, data, a.forma);
    let mut partes = PARTES.with(Cell::take);
    partes.clear();
    partes.reserve_exact(MAX as usize);
    for i in 0..n {
        let nodo = e.mem.u32(lista + i * 4);
        partes.push((nodo, leer(e, nodo + 0x68), leer(e, bases + 0x4c * i + 0x34)));
    }
    let k = Caja {
        objetos: [a.direccion, raiz, lista, bases, n],
        control: engine_core::x87::control_word(),
        raiz: leer(e, raiz + 0x68),
        piel: leer(e, data + 0xc),
        partes,
    };
    match LIMITES.buscar(id, &k) {
        Ok(v) => {
            let mut partes = k.partes;
            partes.clear();
            PARTES.set(partes);
            CAJAS.anotar(m, Motivo::Acierto);
            if m.comprobar {
                calcular(e);
                comparar(m, "cajas", id, &v, &leer::<16>(e, destino), &CAJAS);
            } else {
                e.mem.write(destino, &v);
            }
        }
        Err(motivo) => {
            CAJAS.anotar(m, motivo);
            calcular(e);
            if let Some(mut vieja) = LIMITES.poner(id, k, leer(e, destino)) {
                vieja.partes.clear();
                PARTES.set(vieja.partes);
            }
        }
    }
}
