//! La luz del Pip-Boy sigue al brazo izquierdo (`mando_mano::luz`): con el mando por movimiento, en primera
//! persona y con la mano a la vista, la luz que el juego cuelga del cuerpo se corre hasta el antebrazo. No
//! es del juego original y con la opción apagada no toca nada.
use super::manos::{buscar, el_ojo, leer, lugar_de, primera_persona, MANO_IZQUIERDA};
use super::playercharacter_p3::PlayerCharacter;
use engine_core::ptr::Ptr;
use engine_core::{typed_call, Engine};
use mando_mano::luz::{lugar, Luz};
use mando_mano::{gestos, opciones, Vec3};
use std::sync::{Mutex, PoisonError};

/// `NiAVObject`: de quién cuelga, dónde está respecto de él, y la rotación, el lugar y la escala finales.
const PADRE: u32 = 0x18;
const LOCAL: u32 = 0x58;
const ROTACION: u32 = 0x68;
const MUNDO: u32 = 0x8c;
const ESCALA: u32 = 0x98;

static LUZ: Mutex<Luz> = Mutex::new(Luz::ninguna());

/// Dónde va la luz en el mundo; `None`, en su lugar.
fn destino(e: &mut Engine, this: Ptr<PlayerCharacter>) -> Option<Vec3> {
    let a_la_vista = !gestos::arma().guardada || gestos::agarrando();
    if !a_la_vista || e.get(this, PlayerCharacter::b3rdPerson) != 0 {
        return None;
    }
    let ojo = el_ojo(e, this)?;
    let vista = primera_persona(e, this);
    let mano = buscar(e, vista, MANO_IZQUIERDA);
    if mano == 0 {
        return None;
    }
    lugar(ojo, lugar_de(e, mano))
}

/// Una vez por cuadro del jugador.
pub(super) fn cada_cuadro(e: &mut Engine, this: Ptr<PlayerCharacter>, segundos: f32) {
    let puesta = mando_mano::activa() && opciones::vigentes().luz_pipboy;
    let mut luz = *LUZ.lock().unwrap_or_else(PoisonError::into_inner);
    if !puesta && !luz.corrida() {
        return;
    }
    // Lo que guarda el personaje es un dato que empieza con el puntero a la luz.
    let dato = typed_call!(
        crate::refr_3d::FAMILY,
        0x0057_2750,
        crate::refr_3d::queries::tes_object_refr_get_spell_effect_light(e, crate::word_as(this))
    );
    let quien = if dato == 0 { 0 } else { e.mem.u32(dato) };
    let padre = if quien == 0 { 0 } else { e.mem.u32(quien + PADRE) };
    let escala = if padre == 0 { 0.0 } else { e.mem.f32(padre + ESCALA) };
    if escala.is_nan() || escala <= 0.0 {
        *LUZ.lock().unwrap_or_else(PoisonError::into_inner) = Luz::ninguna();
        return;
    }
    let (giro, base) = (leer(e, padre + ROTACION), lugar_de(e, padre));
    let va = if puesta { destino(e, this) } else { None };
    let va = va.map(|d| {
        mando_mano::traer(giro, [d[0] - base[0], d[1] - base[1], d[2] - base[2]]).map(|x| x / escala)
    });
    let local = [0u32, 4, 8].map(|i| e.mem.f32(quien + LOCAL + i));
    if let Some(nueva) = luz.paso(quien, local, va, segundos) {
        let girada = mando_mano::llevar(giro, nueva);
        for i in 0..3 {
            e.mem.set_f32(quien + LOCAL + 4 * i as u32, nueva[i]);
            e.mem.set_f32(quien + MUNDO + 4 * i as u32, base[i] + girada[i] * escala);
        }
    }
    *LUZ.lock().unwrap_or_else(PoisonError::into_inner) = luz;
}
