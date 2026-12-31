//! El Modo Seguro (`mando_mano::opciones`): sin sangre ni mutilaciones, y ropa en lugar de lencería. No es del juego
//! original y con las opciones apagadas no toca nada.
use engine_core::ptr::Ptr;
use engine_core::{typed_call, Engine};
use mando_mano::opciones;
use std::sync::{Mutex, PoisonError};

/// El valor de la opción del juego (`011df7f8`) que no deja sangrar ni mutilar a personas y criaturas con forma humana.
const SIN_SANGRE: u32 = 0x011d_f7fc;
/// Lo que da `0059f3a0` para un robot: no sangra, y se puede desarmar.
const ROBOT: u8 = 6;
/// El tipo de ficha de la ropa y las armaduras.
const ARMADURA: u8 = 0x18;
/// Lo que se cambia y lo que se muestra en su lugar, por su ficha en FalloutNV.esm.
const PRENDAS: [(u32, u32); 9] = [
    (0x0011_0a71, 0x0010_e1dd),
    (0x0011_0a72, 0x0010_e1de),
    (0x0011_0a73, 0x0010_e1df),
    (0x0012_0853, 0x0010_e1dd),
    (0x0012_0854, 0x0010_e1de),
    (0x0012_0855, 0x0010_e1df),
    (0x0003_40e6, 0x0012_58c2),
    (0x000c_8e07, 0x0012_58c2),
    (0x000c_b60e, 0x0010_e1e0),
];

/// Lo que tenía la opción del juego antes de prender la nuestra.
static ANTES: Mutex<Option<u8>> = Mutex::new(None);

pub fn sin_sangre() -> bool {
    opciones::vigentes().sin_sangre
}

/// Pone la opción del juego según la nuestra, y al apagarla deja la que había.
pub fn cada_cuadro(e: &mut Engine) {
    let mut antes = ANTES.lock().unwrap_or_else(PoisonError::into_inner);
    match (sin_sangre(), *antes) {
        (true, None) => {
            *antes = Some(e.mem.u8(SIN_SANGRE));
            e.mem.set_u8(SIN_SANGRE, 1);
        }
        (false, Some(valor)) => {
            e.mem.set_u8(SIN_SANGRE, valor);
            *antes = None;
        }
        _ => {}
    }
}

/// Si la opción cuida también a esta criatura: el juego sólo cuida a las que tienen forma humana.
pub fn cuida(e: &mut Engine, criatura: Ptr) -> bool {
    if criatura.is_null() || !sin_sangre() {
        return false;
    }
    let tipo = typed_call!(
        crate::scripts::FAMILY,
        0x0059_f3a0,
        crate::scripts::conditions::fn_0059f3a0(e, criatura)
    );
    tipo != ROBOT
}

/// El modelo que se muestra: el de la ropa, si `model` es de una prenda de [`PRENDAS`]. `form` es su ficha.
pub fn modelo(e: &mut Engine, model: Ptr, form: Ptr) -> Ptr {
    if form.is_null() || !opciones::vigentes().ropa {
        return model;
    }
    let ficha = e.mem.u32(form.addr() + 0xc);
    let Some(&(_, otra)) = PRENDAS.iter().find(|(prenda, _)| *prenda == ficha) else {
        return model;
    };
    let ropa = super::tesform::form_by_id(e, otra);
    if ropa == 0 || e.mem.u8(ropa + 4) != ARMADURA {
        return model;
    }
    Ptr::new(ropa.wrapping_add(model.addr().wrapping_sub(form.addr())))
}
