//! La rueda de objetos (`mando_mano::rueda`): con el botón de la cámara mantenido, una rueda como la de los
//! compañeros muestra las armas, las ayudas o la ropa que se llevan; la palanca derecha elige y soltar el
//! botón usa. No es del juego original y con la opción apagada no toca nada.
use super::hotkeys_wheel::{
    first_extra_data, hotkeys_wheel_highlight_hotkey, hotkeys_wheel_update_hotkey_list,
    B_SELECTING_HOTKEY, LAST_HIGHLIGHTED,
};
use super::rueda_dibujo;
use engine_core::abi::RetVal;
use engine_core::ptr::Ptr;
use engine_core::{typed_call, Engine};
use mando_mano::opciones::vigentes;
use mando_mano::rueda::{self, GAJOS, LUGARES, MUNICION};
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, PoisonError};

const JUGADOR: u32 = 0x011d_ea3c;
/// La rueda está en uso (`hud_main_menu_update_hotkeys_wheel`) y el último lugar que mostró.
const EN_USO: u32 = 0x011d_9e90;
const ULTIMO: u32 = 0x011a_0124;
const RELOJ: u32 = 0x011f_6394;
const MULTIPLICADOR: u32 = 0x011a_c3a0;
const LENTO: f32 = 0.25;
/// Los cuadros del jugador sin noticias de la interfaz después de los que se da por cerrada.
const OLVIDADA: u32 = 30;
/// En qué orden se llenan los lugares: los gajos, salvo el de la munición.
const ORDEN: [u8; LUGARES - 1] = {
    let mut orden = [0; LUGARES - 1];
    let mut n = 0;
    while n < orden.len() {
        orden[n] = GAJOS[n];
        n += 1;
    }
    orden
};
const MANDO_ACTIVO: u32 = 0x011f_35c8;

/// Lo que muestra la rueda. La cruceta, para los costados, pasa de uno a otro.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Lado {
    Armas,
    Ayudas,
    Ropa,
}

const LADOS: [Lado; 3] = [Lado::Armas, Lado::Ayudas, Lado::Ropa];

/// Un objeto del inventario: la ficha y la lista de datos de esa pieza.
type Objeto = (u32, u32);

struct Rueda {
    lista: Vec<Objeto>,
    pagina: usize,
    lento: bool,
}

static RUEDA: Mutex<Option<Rueda>> = Mutex::new(None);
/// El último de [`LADOS`] que se vio.
static LADO: AtomicU32 = AtomicU32::new(0);
/// El gajo marcado en el dibujo; -1, ninguno.
static MARCADO: AtomicI32 = AtomicI32::new(-1);
static SIN_NOTICIAS: AtomicU32 = AtomicU32::new(0);

fn cambios(e: &mut Engine) -> u32 {
    let jugador = e.mem.u32(JUGADOR);
    typed_call!(
        crate::forms::FAMILY,
        0x004b_f220,
        crate::forms::component_queries::inventory_changes_get_inventory_changes(e, jugador)
    )
}

fn borrar(e: &mut Engine, objeto: u32) {
    crate::forms::inventory_changes::delete_item_change(e, objeto);
}

/// Si la ficha es del lado y el juego la muestra en el inventario.
fn va(e: &mut Engine, ficha: u32, lado: Lado) -> bool {
    let tipo = match lado {
        Lado::Armas => 0x28,
        Lado::Ayudas => 0x2f,
        Lado::Ropa => 0x18,
    };
    if ficha == 0 || e.mem.u8(ficha + 4) != tipo {
        return false;
    }
    match lado {
        Lado::Armas => typed_call!(
            crate::forms::FAMILY,
            0x0047_bcf0,
            crate::forms::fields::test_bit_7_at_100(e, Ptr::new(ficha))
        ),
        Lado::Ropa => {
            let modelo = typed_call!(
                crate::forms::FAMILY,
                0x0048_0db0,
                crate::forms::biped::model_of(e, crate::word_as(ficha))
            )
            .addr();
            modelo == 0
                || typed_call!(
                    crate::forms::FAMILY,
                    0x0048_0d90,
                    crate::forms::fields::tes_biped_model_form_get_playable(e, crate::word_as(modelo))
                )
                .into_ret()
                .bool()
        }
        _ => true,
    }
}

/// Lo que se lleva de ese lado: primero lo que tiene acceso directo; después, de lo más caro a lo más barato, y las
/// ayudas, de lo que más hay a lo que menos.
fn juntar(e: &mut Engine, lado: Lado) -> Vec<Objeto> {
    let inventario = cambios(e);
    let mut hallados: Vec<(i32, f32, Objeto)> = Vec::new();
    if inventario != 0 {
        crate::forms::inventorychanges::for_each_fast_item(e, Ptr::new(inventario), |e, objeto| {
            let ficha = e.mem.u32(objeto + 8);
            let hay = e.mem.i32(objeto + 4);
            if hay > 0 && va(e, ficha, lado) {
                let nombre = typed_call!(
                    crate::forms::FAMILY,
                    0x004b_e2d0,
                    crate::forms::operations::item_change_get_full_name(e, crate::word_as(objeto))
                )
                .into_ret()
                .u32();
                if nombre != 0 && e.mem.u8(nombre) != 0 {
                    let acceso = typed_call!(
                        crate::forms::FAMILY,
                        0x004b_d7a0,
                        crate::forms::component_queries::item_change_get_hot_key(e, Ptr::new(objeto))
                    );
                    let peso = if lado == Lado::Ayudas {
                        hay as f32
                    } else {
                        typed_call!(
                            crate::forms::FAMILY,
                            0x004b_d400,
                            crate::forms::inventory_updates::item_change_get_item_value(e, Ptr::new(objeto))
                        )
                    };
                    let acceso = if acceso < 0 { i32::MAX } else { acceso };
                    hallados.push((acceso, peso, (ficha, first_extra_data(e, objeto))));
                }
            }
            borrar(e, objeto);
            true
        });
    }
    hallados.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)).then(a.2.cmp(&b.2)));
    hallados.into_iter().map(|h| h.2).collect()
}

/// Los objetos de la página, cada uno en su lugar; nada si la rueda del juego no es la nuestra.
fn pagina() -> Option<[Option<Objeto>; LUGARES]> {
    let rueda = RUEDA.lock().unwrap_or_else(PoisonError::into_inner);
    let rueda = rueda.as_ref()?;
    let mut lugares = [None; LUGARES];
    let desde = rueda.lista.iter().skip(rueda.pagina * ORDEN.len());
    for (&lugar, &objeto) in ORDEN.iter().zip(desde) {
        lugares[usize::from(lugar)] = Some(objeto);
    }
    Some(lugares)
}

/// Cambia lo que el juego iba a mostrar (un arreglo de ocho objetos suyos) por lo de la página.
pub fn llenar(e: &mut Engine, inventario: u32, objetos: u32) {
    let Some(lugares) = pagina() else { return };
    if objetos == 0 {
        return;
    }
    for n in 0..LUGARES as u32 {
        let viejo = e.mem.u32(objetos + 4 * n);
        if viejo != 0 {
            borrar(e, viejo);
            e.mem.set_u32(objetos + 4 * n, 0);
        }
    }
    crate::forms::inventorychanges::for_each_fast_item(e, Ptr::new(inventario), |e, objeto| {
        let este = (e.mem.u32(objeto + 8), first_extra_data(e, objeto));
        let lugar = lugares.iter().position(|&l| l == Some(este)).map(|n| objetos + 4 * n as u32);
        match lugar {
            Some(en) if e.mem.u32(en) == 0 => e.mem.set_u32(en, objeto),
            _ => borrar(e, objeto),
        }
        true
    });
}

/// El objeto de un lugar, que queda para quien lo pide: con la rueda nuestra, el suyo; si no, el acceso del juego.
pub fn objeto(e: &mut Engine, inventario: u32, lugar: i32) -> u32 {
    let Some(lugares) = pagina() else {
        return typed_call!(
            crate::forms::FAMILY,
            0x004b_f4b0,
            crate::forms::inventory_changes::fn_004bf4b0(e, crate::word_as(inventario), lugar)
        );
    };
    let Some(pedido) = usize::try_from(lugar).ok().and_then(|n| lugares.get(n).copied().flatten()) else {
        return 0;
    };
    let mut hallado = 0;
    crate::forms::inventorychanges::for_each_fast_item(e, Ptr::new(inventario), |e, objeto| {
        if (e.mem.u32(objeto + 8), first_extra_data(e, objeto)) == pedido {
            hallado = objeto;
            return false;
        }
        borrar(e, objeto);
        true
    });
    hallado
}

pub(super) fn nuestra() -> bool {
    RUEDA.lock().unwrap_or_else(PoisonError::into_inner).is_some()
}

fn sin_elegir(e: &mut Engine, wheel: Ptr) {
    hotkeys_wheel_highlight_hotkey(e, wheel, -1);
    e.mem.set_u8(wheel.addr() + B_SELECTING_HOTKEY, 0);
    e.mem.set_u32(wheel.addr() + LAST_HIGHLIGHTED, u32::from(MUNICION));
    e.mem.set_u32(ULTIMO, u32::MAX);
    MARCADO.store(-1, Relaxed);
}

/// Lo que dice el dibujo: la categoría, la página, cuántas hay y el lugar marcado.
pub(super) fn a_la_vista() -> Option<(usize, usize, usize, i32)> {
    let rueda = RUEDA.lock().unwrap_or_else(PoisonError::into_inner);
    let r = rueda.as_ref()?;
    let paginas = r.lista.len().div_ceil(ORDEN.len()).max(1);
    Some((LADO.load(Relaxed) as usize, r.pagina, paginas, MARCADO.load(Relaxed)))
}

fn velocidad(e: &mut Engine, cuanto: f32) {
    typed_call!(
        crate::bs_core::FAMILY,
        0x00aa_4db0,
        crate::bs_core::bstimer::bs_timer_set_global_time_multiplier(e, Ptr::new(RELOJ), cuanto.to_bits(), 1)
    );
}

/// Lo que hay en el lado que está a `paso` del último, salteando los vacíos; si no hay nada en ninguno, nada.
fn elegir_lado(e: &mut Engine, paso: i32) -> Vec<Objeto> {
    let total = LADOS.len() as i32;
    let desde = LADO.load(Relaxed) as i32 + paso;
    let sentido = if paso < 0 { -1 } else { 1 };
    for n in 0..total {
        let cual = (desde + sentido * n).rem_euclid(total) as usize;
        let lista = juntar(e, LADOS[cual]);
        if !lista.is_empty() {
            LADO.store(cual as u32, Relaxed);
            return lista;
        }
    }
    Vec::new()
}

/// La interfaz, justo antes de mostrar la rueda del juego: si se pidió con su botón, es la nuestra. Devuelve el lugar
/// marcado.
pub fn abrir(e: &mut Engine, wheel: Ptr, marcado: i32) -> i32 {
    let opciones = vigentes();
    if !opciones.rueda || !rueda::pedida() || nuestra() {
        return marcado;
    }
    let lista = elegir_lado(e, 0);
    // Si algo ya cambió el tiempo (V.A.T.S., Turbo), no es nuestro.
    let lento = opciones.rueda_lenta && e.mem.f32(MULTIPLICADOR) == 1.0;
    if lento {
        velocidad(e, LENTO);
    }
    *RUEDA.lock().unwrap_or_else(PoisonError::into_inner) = Some(Rueda { lista, pagina: 0, lento });
    SIN_NOTICIAS.store(0, Relaxed);
    rueda::publicar(true);
    sin_elegir(e, wheel);
    i32::from(MUNICION)
}

/// La interfaz, en cada cuadro: con la rueda nuestra, el lugar marcado (el de la munición si todavía no se eligió) o
/// -1 si se soltó el botón. Con la opción apagada o sin mando, nada: lo dice el juego.
pub fn marcar(e: &mut Engine, wheel: Ptr) -> Option<i32> {
    if !nuestra() {
        if !vigentes().rueda || e.mem.u8(MANDO_ACTIVO) == 0 {
            return None;
        }
        // La cruceta ya no la abre: una flecha usa su acceso directo, si es lo que hace.
        if let Some(lugar) = rueda::tomar_acceso().map(i32::from) {
            hotkeys_wheel_highlight_hotkey(e, wheel, lugar);
            return Some(lugar);
        }
        if !rueda::pedida() {
            return Some(-1);
        }
        if e.mem.u8(EN_USO) == 0 {
            sin_elegir(e, wheel);
        }
        return Some(i32::from(MUNICION));
    }
    SIN_NOTICIAS.store(0, Relaxed);
    if !rueda::pedida() {
        if rueda::elegido() == Some(MUNICION) {
            rueda::pedir_municion();
        }
        return Some(-1);
    }
    let paso = rueda::tomar_categoria();
    let otra = rueda::tomar_pagina();
    if paso != 0 {
        let lista = elegir_lado(e, paso);
        if let Some(r) = RUEDA.lock().unwrap_or_else(PoisonError::into_inner).as_mut() {
            (r.lista, r.pagina) = (lista, 0);
        }
    } else if otra {
        if let Some(r) = RUEDA.lock().unwrap_or_else(PoisonError::into_inner).as_mut() {
            r.pagina = (r.pagina + 1) % r.lista.len().div_ceil(ORDEN.len()).max(1);
        }
    }
    if paso != 0 || otra {
        hotkeys_wheel_update_hotkey_list(e, wheel);
        sin_elegir(e, wheel);
        rueda_dibujo::pintar(e, wheel);
    }
    let Some(lugar) = rueda::elegido().map(i32::from) else {
        return Some(i32::from(MUNICION));
    };
    if MARCADO.swap(lugar, Relaxed) != lugar {
        hotkeys_wheel_highlight_hotkey(e, wheel, lugar);
        rueda_dibujo::marcar(e, wheel);
    }
    Some(lugar)
}

/// Al esconderse la rueda del juego.
pub fn cerrar(e: &mut Engine) {
    let Some(rueda) = RUEDA.lock().unwrap_or_else(PoisonError::into_inner).take() else {
        return;
    };
    rueda::publicar(false);
    e.mem.set_u8(EN_USO, 0);
    e.mem.set_u32(ULTIMO, u32::MAX);
    if rueda.lento && e.mem.f32(MULTIPLICADOR) == LENTO {
        velocidad(e, 1.0);
    }
}

/// El jugador, en cada cuadro: si la interfaz dejó de atenderla, se cierra, para no dejar el tiempo lento ni la
/// palanca tomada.
pub fn vigilar(e: &mut Engine) {
    if rueda::abierta() && SIN_NOTICIAS.fetch_add(1, Relaxed) > OLVIDADA {
        cerrar(e);
    }
}
