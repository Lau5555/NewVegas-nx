//! La granada rápida (`mando_mano::atajos`): mantener V.A.T.S. equipa el arrojable elegido, lo tira y vuelve al arma
//! que había. No es del juego original y con la opción apagada no toca nada.
use super::manos::{arma_en_uso, piezas, salud_de, tipo, ARMA, DE_TIRAR, PELEAR, PROCESO};
use super::playercharacter_p3::{PlayerCharacter, VATS_MODE};
use super::FAMILY;
use engine_core::abi::RetVal;
use engine_core::ptr::Ptr;
use engine_core::{args, typed_call, Engine};
use mando_mano::atajos::{self, Cuadro, Granada, Orden};
use std::sync::{Mutex, PoisonError};

/// `OSInputGlobals` y el control de V.A.T.S.
pub(super) const CONTROLES: u32 = 0x011f_35cc;
const BOTON_VATS: i32 = 0x10;
/// Cada cuántos segundos se mira qué arrojables se llevan.
const RECORRER: f32 = 3.0;
/// Lo más que se espera para guardar el arma que estaba guardada.
const GUARDAR: f32 = 3.0;
/// `TESFullName` de un arma: dónde está el texto.
pub(super) const NOMBRE: u32 = 0x34;

#[derive(Clone, Copy)]
struct Estado {
    granada: Granada,
    /// Cuánto hace que se miró el inventario.
    hace: f32,
    /// Cuál de las armas iguales había en la mano, y su salud.
    lista: u32,
    salud: f32,
    /// El arma que falta guardar y cuánto se espera todavía.
    guardar: Option<(u32, f32)>,
}

static ESTADO: Mutex<Estado> =
    Mutex::new(Estado { granada: Granada::nueva(), hace: RECORRER, lista: 0, salud: 0.0, guardar: None });

pub(super) fn cuantos(e: &mut Engine, jugador: u32, ficha: u32) -> i32 {
    if ficha == 0 {
        return 0;
    }
    typed_call!(
        FAMILY,
        0x0057_5610,
        super::actor_core::item_count_in_container(e, Ptr::new(jugador), ficha)
    ) as i32
}

pub(super) fn se_puede(e: &mut Engine, this: Ptr<PlayerCharacter>) -> bool {
    e.mem.u32(VATS_MODE) == 0
        && !typed_call!(
            crate::interface::FAMILY,
            0x0070_2360,
            crate::interface::interface_cpp::interface_is_in_menu_mode(e)
        )
        && !e.vcall(this.addr(), 0x22c, &args![0u32]).bool()
        && !typed_call!(
            crate::game_update::FAMILY,
            0x005a_03f0,
            crate::game_update::readers::controls_disabled(e, crate::word_as(this), PELEAR)
        )
}

/// Le cuenta al menú los arrojables que se llevan.
pub(super) fn mirar_inventario(e: &mut Engine, jugador: u32) {
    let cambios = typed_call!(
        crate::forms::FAMILY,
        0x004b_f220,
        crate::forms::component_queries::inventory_changes_get_inventory_changes(e, jugador)
    );
    let mut lista: Vec<(u32, String, i32)> = Vec::new();
    if cambios != 0 {
        crate::forms::inventorychanges::for_each_fast_item(e, Ptr::new(cambios), |e, objeto| {
            let hay = e.mem.i32(objeto + 4);
            let ficha = e.mem.u32(objeto + 8);
            crate::forms::inventory_changes::delete_item_change(e, objeto);
            if hay <= 0 || ficha == 0 || e.mem.u8(ficha + 4) != ARMA || !DE_TIRAR.contains(&tipo(e, ficha)) {
                return true;
            }
            if let Some(igual) = lista.iter_mut().find(|a| a.0 == ficha) {
                igual.2 += hay;
                return true;
            }
            let jugable = typed_call!(
                crate::forms::FAMILY,
                0x0047_bcf0,
                crate::forms::fields::test_bit_7_at_100(e, Ptr::new(ficha))
            );
            let texto = e.mem.u32(ficha + NOMBRE);
            if jugable && texto != 0 {
                let nombre: String = e.mem.cstr(texto).into_iter().map(char::from).collect();
                if !nombre.trim().is_empty() {
                    lista.push((ficha, nombre, hay));
                }
            }
            true
        });
    }
    atajos::publicar_arrojables(lista);
}

/// Cambia lo que hay en la mano por el mismo camino que la rueda del juego.
pub(super) fn poner(e: &mut Engine, jugador: u32, ficha: u32, lista: u32, sacar: bool) {
    // De lo que se tira se lleva en la mano toda la pila.
    let cantidad = if DE_TIRAR.contains(&tipo(e, ficha)) { cuantos(e, jugador, ficha).max(1) } else { 1 };
    let (quien, que, pieza) = (Ptr::new(jugador), Ptr::new(ficha), Ptr::new(lista));
    if sacar {
        typed_call!(
            FAMILY,
            0x0088_c790,
            super::actor_p2_equip::queue_un_equip_object(e, quien, que, cantidad, pieza, 0, 0, 1)
        );
    } else {
        typed_call!(
            FAMILY,
            0x0088_c650,
            super::actor_p2_equip::queue_equip_object(e, quien, que, cantidad, pieza, 0, 0, 1)
        );
    }
    typed_call!(
        FAMILY,
        0x0095_0030,
        super::operations::player_character_update_player_3d(e, crate::word_as(jugador))
    );
    let proceso = e.mem.u32(jugador + PROCESO);
    if proceso != 0 {
        e.vcall(proceso, 0x580, &args![1u32, 0u32, 0u32]);
    }
    e.vcall(jugador, 0x3c4, &args![]);
}

/// Entre las armas iguales, la que se llevaba: por su lista, o si cambió, por su salud. 0, cualquiera.
pub(super) fn la_misma(e: &mut Engine, jugador: u32, ficha: u32, lista: u32, salud: f32) -> u32 {
    let ahora = piezas(e, jugador, ficha);
    let misma = ahora.iter().copied().find(|&l| l == lista);
    misma.or_else(|| ahora.into_iter().find(|&l| salud_de(e, l) == salud)).unwrap_or(0)
}

/// Si la granada rápida está en camino.
pub(super) fn tirando() -> bool {
    ESTADO.lock().unwrap_or_else(PoisonError::into_inner).granada.tira().is_some()
}

/// La lista de datos del arma que se lleva en la mano.
pub(super) fn lista_en_mano(e: &mut Engine, jugador: u32) -> u32 {
    let proceso = e.mem.u32(jugador + PROCESO);
    if proceso == 0 {
        return 0;
    }
    let objeto = e.vcall(proceso, 0x148, &args![]).u32();
    let nodo = if objeto != 0 { e.mem.u32(objeto) } else { 0 };
    if nodo != 0 {
        e.mem.u32(nodo)
    } else {
        0
    }
}

fn mostrar_arma(e: &mut Engine, jugador: u32, afuera: u8) {
    typed_call!(
        FAMILY,
        0x008a_6840,
        super::actor_packages::set_weapon_out(e, Ptr::new(jugador), afuera)
    );
}

/// El jugador, en cada cuadro.
pub fn cada_cuadro(e: &mut Engine, this: Ptr<PlayerCharacter>, segundos: f32) {
    let opciones = mando_mano::opciones::vigentes();
    let mut s = *ESTADO.lock().unwrap_or_else(PoisonError::into_inner);
    if !opciones.granada && s.granada.tira().is_none() && s.guardar.is_none() {
        atajos::publicar(false, false, false);
        return;
    }
    let jugador = this.addr();
    s.hace += segundos.max(0.0);
    if s.hace >= RECORRER && opciones.granada {
        s.hace = 0.0;
        mirar_inventario(e, jugador);
    }
    let elegido = if opciones.granada { atajos::cual(opciones.arrojable) } else { 0 };
    let quedan = cuantos(e, jugador, s.granada.tira().unwrap_or(elegido));
    let puede = se_puede(e, this);
    let controles = e.mem.u32(CONTROLES);
    let apretado = typed_call!(
        crate::game_update::FAMILY,
        0x00a2_4660,
        crate::game_update::controls::control_state(e, controles, BOTON_VATS, 0)
    ) > 0;
    let en_mano = arma_en_uso(e, this);
    let afuera =
        typed_call!(FAMILY, 0x008a_6970, super::actor_packages::is_weapon_out(e, Ptr::new(jugador))) != 0;
    let quieto = typed_call!(FAMILY, 0x008a_7570, super::actor_steps::anim_action(e, Ptr::new(jugador))) == -1;
    let (orden, toque) =
        s.granada.paso(Cuadro { segundos, apretado, puede, elegido, quedan, en_mano, afuera, quieto });
    match orden {
        Orden::Nada => {}
        Orden::Equipar(ficha) => {
            s.guardar = None;
            s.lista = if en_mano != 0 { lista_en_mano(e, jugador) } else { 0 };
            s.salud = if s.lista != 0 { salud_de(e, s.lista) } else { 0.0 };
            poner(e, jugador, ficha, 0, false);
        }
        Orden::Sacar => mostrar_arma(e, jugador, 1),
        Orden::Volver { ficha, guardar } => {
            let volvio = if ficha == en_mano {
                true
            } else if ficha == 0 {
                let lista = lista_en_mano(e, jugador);
                poner(e, jugador, en_mano, lista, true);
                true
            } else if cuantos(e, jugador, ficha) > 0 {
                let lista = la_misma(e, jugador, ficha, s.lista, s.salud);
                poner(e, jugador, ficha, lista, false);
                true
            } else {
                false
            };
            s.guardar = (guardar && volvio).then_some((ficha, GUARDAR));
        }
    }
    if let (Some((ficha, falta)), Orden::Nada) = (s.guardar, orden) {
        if en_mano == ficha && quieto && puede {
            if afuera {
                mostrar_arma(e, jugador, 0);
            }
            s.guardar = None;
        } else {
            let falta = falta - segundos.max(0.0);
            s.guardar = (falta > 0.0 && s.granada.tira().is_none()).then_some((ficha, falta));
        }
    }
    // Sin nada que tirar el botón queda como siempre.
    let nuestro = toque || s.granada.tira().is_some() || (puede && elegido != 0 && quedan > 0);
    atajos::publicar(nuestro, toque, s.granada.atacar());
    *ESTADO.lock().unwrap_or_else(PoisonError::into_inner) = s;
}
