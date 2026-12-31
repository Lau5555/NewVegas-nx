//! Las manos del jugador (`mando_mano`): lo que el juego le cuenta al hilo del mando y lo que el arma
//! y los brazos de primera persona toman de él. No es del juego original y con «Apuntar con el mando»
//! apagado no toca nada.
use super::playercharacter_p3::{attach_blend_collision_object, PlayerCharacter};
use super::playercharacter_p3::{IDENTITY_MATRIX, VATS_MODE, WOBBLE_RESULT_MATRIX};
use super::FAMILY;
use engine_core::abi::RetVal;
use engine_core::ptr::Ptr;
use engine_core::{args, typed_call, Engine};
use mando_mano::gestos::{self, Arma};
use mando_mano::{Angulos, Mat3};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;

/// Lleva los dos brazos y el arma; la cámara no cuelga de él.
const HUESO_DEL_ARMA: &[u8] = b"Bip01 Spine2\0";
const BRAZO_IZQUIERDO: &[u8] = b"Bip01 L UpperArm\0";
const TYPE_COLLISION_BASE: u32 = super::playercharacter_p3::TYPE_COLLISION_BASE;
const TYPE_BLEND_COLLISION: u32 = super::playercharacter_p3::TYPE_BLEND_COLLISION;
/// Los tipos de arma que se lanzan: granada y arrojadiza.
const LANZADAS: [i32; 2] = [10, 13];
const UNA_MANO: i32 = 1;
const INVERTIR_Y: u32 = 0x011e_0a5c + 4;

/// El hueso que lleva el arma y cuánto se corre en el mundo.
static HUESO: AtomicU32 = AtomicU32::new(0);
static CORRIDO: [AtomicU32; 3] = [const { AtomicU32::new(0) }; 3];

/// Lo que quedó puesto en los huesos en el cuadro anterior.
#[derive(Clone, Copy, Default)]
struct Puesto {
    arma: Option<Angulos>,
    brazo: bool,
}
static PUESTO: Mutex<Puesto> = Mutex::new(Puesto { arma: None, brazo: false });

fn puesto() -> Puesto {
    *PUESTO.lock().unwrap_or_else(|v| v.into_inner())
}

fn anotar(p: Puesto) {
    *PUESTO.lock().unwrap_or_else(|v| v.into_inner()) = p;
}

/// Una vez por cuadro, con cualquier arma: le cuenta al mando qué lleva el jugador y gira la vista lo
/// que la mano pidió.
pub fn cada_cuadro(e: &mut Engine, this: Ptr<PlayerCharacter>) {
    if !mando_mano::activa() {
        let antes = puesto();
        if antes.arma.is_some() || antes.brazo {
            soltar(e, this);
        }
        return;
    }
    let arma = lleva(e, this);
    gestos::publicar_arma(arma);
    if arma.guardada {
        soltar(e, this);
    }
    let vista = gestos::tomar_vista();
    if let Some([giro, cabeceo]) = vista.filter(|_| e.mem.u32(VATS_MODE) == 0) {
        typed_call!(
            FAMILY,
            0x0093_1e50,
            super::mobile_object::look_by(e, crate::word_as(this), crate::word_as(cabeceo))
        );
        typed_call!(
            FAMILY,
            0x0093_1d30,
            super::mobile_object::turn_by(e, crate::word_as(this), crate::word_as(giro))
        );
    }
}

fn arma_en_uso(e: &mut Engine, this: Ptr<PlayerCharacter>) -> u32 {
    typed_call!(
        FAMILY,
        0x008a_1710,
        super::actor_update::current_weapon(e, crate::word_as(this))
    )
    .into_ret()
    .u32()
}

fn tipo(e: &mut Engine, arma: u32) -> i32 {
    typed_call!(
        crate::cell_refs::FAMILY,
        0x0044_6390,
        crate::cell_refs::methods::modelloader_get_current_weapon(e, crate::word_as(arma))
    )
}

fn lleva(e: &mut Engine, this: Ptr<PlayerCharacter>) -> Arma {
    let proceso = e.get(this, PlayerCharacter::pCurrentProcess).addr();
    let arma = arma_en_uso(e, this);
    let de_golpe = arma == 0
        || typed_call!(
            crate::game_update::FAMILY,
            0x0064_50c0,
            crate::game_update::readers::is_melee(e, crate::word_as(arma))
        );
    let mira_visible = typed_call!(
        crate::interface::FAMILY,
        0x0070_9cc0,
        crate::interface::interface_cpp_p3::fn_00709cc0(e)
    );
    Arma {
        con_mira: !de_golpe && tiene_mira(e, proceso, arma),
        // En tercera persona tampoco se ve el arma de la mano: también se mueve la vista.
        en_la_mira: mira_visible || e.get(this, PlayerCharacter::b3rdPerson) != 0,
        de_golpe,
        arrojadiza: arma != 0 && LANZADAS.contains(&tipo(e, arma)),
        guardada: proceso == 0 || !e.vcall(proceso, 0x454, &args![]).bool(),
        invertida: e.mem.u8(INVERTIR_Y) != 0,
    }
}

/// La cuenta del juego para mostrar la mira telescópica.
fn tiene_mira(e: &mut Engine, proceso: u32, arma: u32) -> bool {
    let modelo = typed_call!(
        crate::forms::FAMILY,
        0x0050_4e60,
        crate::forms::fields::member_address_at_1e8(e, crate::word_as(arma))
    );
    let largo = typed_call!(
        crate::forms::FAMILY,
        0x0048_cee0,
        crate::forms::component_parts::string_part_length(e, crate::word_as(modelo))
    );
    if largo == 0 {
        return false;
    }
    let por_modificacion = typed_call!(
        crate::game_update::FAMILY,
        0x004a_d030,
        crate::game_update::readers::biped_flag_2000(e, crate::word_as(arma))
    );
    if !por_modificacion {
        return true;
    }
    let llevada = if proceso == 0 { 0 } else { e.vcall(proceso, 0x148, &args![]).u32() };
    llevada != 0
        && e.with_stack(4, |e, salida| {
            e.mem.set_f32(salida.addr(), 0.0);
            typed_call!(
                crate::forms::FAMILY,
                0x004b_d8d0,
                crate::forms::component_queries::item_change_has_mod_effect_active(
                    e,
                    crate::word_as(llevada),
                    crate::word_as(0xeu32),
                    crate::word_as(salida)
                )
            )
            .into_ret()
            .bool()
        })
}

/// Suma la mano derecha al pulso que está por copiarse en [`WOBBLE_RESULT_MATRIX`]. En VATS y en
/// tercera persona apunta el juego.
pub fn apuntar(e: &mut Engine, this: Ptr<PlayerCharacter>, hueso: u32) {
    if !mando_mano::activa() || e.mem.u32(VATS_MODE) != 0 {
        return;
    }
    let Some(mano) = mando_mano::mano() else {
        return;
    };
    let vista = primera_persona(e, this);
    let padre = e.mem.u32(hueso + 0x18);
    if vista == 0 || padre == 0 {
        return;
    }
    let vista = leer(e, vista + 0x68);
    let padre = leer(e, padre + 0x68);
    let local = leer(e, hueso + 0x34);
    let Some(giro) = mando_mano::rotacion_del_hueso(vista, padre, local, mano) else {
        return;
    };
    let pulso = leer(e, WOBBLE_RESULT_MATRIX);
    escribir(e, WOBBLE_RESULT_MATRIX, mando_mano::producto(giro, pulso));
    mando_mano::aplicar(Some(mano));
    let adelante = mando_mano::desviar(vista.map(|f| f[1]), mano);
    let cuanto = gestos::avance();
    for (lugar, eje) in CORRIDO.iter().zip(adelante) {
        lugar.store((eje * cuanto).to_bits(), Relaxed);
    }
    HUESO.store(hueso, Relaxed);
}

/// Después del pulso del arma: los puños y las armas de golpe, que el juego no mueve, y el otro brazo.
pub fn terminar(e: &mut Engine, this: Ptr<PlayerCharacter>) {
    let arma = gestos::arma();
    if !mando_mano::activa() || arma.guardada {
        return;
    }
    if mando_mano::aplicada().is_none() && arma.de_golpe {
        if let Some((hueso, mezcla)) = hueso_con_mezcla(e, this, HUESO_DEL_ARMA) {
            copiar(e, IDENTITY_MATRIX, WOBBLE_RESULT_MATRIX);
            apuntar(e, this, hueso);
            poner(e, mezcla, WOBBLE_RESULT_MATRIX);
        }
    }
    let Some(derecha) = mando_mano::aplicada() else {
        soltar(e, this);
        return;
    };
    let antes = puesto();
    let en_uso = arma_en_uso(e, this);
    let suelto = arma.de_golpe && (en_uso == 0 || tipo(e, en_uso) <= UNA_MANO);
    let izquierda = mando_mano::izquierda().filter(|_| suelto);
    if izquierda.is_some() || antes.brazo {
        otro_brazo(e, this, antes.arma, derecha, izquierda);
    }
    anotar(Puesto { arma: Some(derecha), brazo: izquierda.is_some() });
}

fn otro_brazo(
    e: &mut Engine,
    this: Ptr<PlayerCharacter>,
    puesta: Option<Angulos>,
    derecha: Angulos,
    izquierda: Option<Angulos>,
) {
    let vista = primera_persona(e, this);
    let Some((hueso, mezcla)) = hueso_con_mezcla(e, this, BRAZO_IZQUIERDO) else {
        return;
    };
    let padre = e.mem.u32(hueso + 0x18);
    let giro = izquierda.filter(|_| padre != 0).and_then(|izquierda| {
        mando_mano::rotacion_del_otro_brazo(
            leer(e, vista + 0x68),
            leer(e, padre + 0x68),
            leer(e, hueso + 0x34),
            puesta.unwrap_or_default(),
            derecha,
            izquierda,
        )
    });
    match giro {
        Some(giro) => e.with_stack(0x24, |e, matriz| {
            escribir(e, matriz.addr(), giro);
            poner(e, mezcla, matriz.addr());
        }),
        None => poner(e, mezcla, IDENTITY_MATRIX),
    }
}

/// Deja los brazos como los pone el juego. Sin esto el último giro quedaría en el Pip-Boy, por ejemplo.
fn soltar(e: &mut Engine, this: Ptr<PlayerCharacter>) {
    HUESO.store(0, Relaxed);
    mando_mano::aplicar(None);
    let antes = puesto();
    for (si, nombre) in [(antes.arma.is_some(), HUESO_DEL_ARMA), (antes.brazo, BRAZO_IZQUIERDO)] {
        if si {
            if let Some((_, mezcla)) = hueso_con_mezcla(e, this, nombre) {
                poner(e, mezcla, IDENTITY_MATRIX);
            }
        }
    }
    anotar(Puesto::default());
}

/// Lo que hay que correr `hueso` en el mundo, si es el que lleva el arma.
pub fn corrido(hueso: u32) -> Option<[f32; 3]> {
    (hueso != 0 && HUESO.load(Relaxed) == hueso)
        .then(|| [0, 1, 2].map(|i| f32::from_bits(CORRIDO[i].load(Relaxed))))
}

fn primera_persona(e: &mut Engine, this: Ptr<PlayerCharacter>) -> u32 {
    typed_call!(
        FAMILY,
        0x0095_0bb0,
        super::actor_update::player_3d(e, crate::word_as(this), 1u8)
    )
}

/// El hueso de primera persona y el objeto que le suma un giro, que se le agrega si no tiene ninguno.
fn hueso_con_mezcla(e: &mut Engine, this: Ptr<PlayerCharacter>, nombre: &[u8]) -> Option<(u32, u32)> {
    let raiz = primera_persona(e, this);
    if raiz == 0 {
        return None;
    }
    let hueso = e.with_stack(0x20, |e, texto| {
        e.mem.write(texto.addr(), nombre);
        typed_call!(
            crate::dispatch::FAMILY,
            0x004a_ae30,
            crate::dispatch::forward::bipedanim_forward_find_object_by_name(
                e,
                crate::word_as(raiz),
                crate::word_as(texto)
            )
        )
        .addr()
    });
    if hueso == 0 {
        return None;
    }
    if choque(e, hueso) == 0 {
        attach_blend_collision_object(e, hueso, 0);
    }
    let mezcla = [TYPE_COLLISION_BASE, TYPE_BLEND_COLLISION]
        .into_iter()
        .fold(choque(e, hueso), |objeto, clase| {
            if objeto == 0 {
                return 0;
            }
            typed_call!(
                crate::dispatch::FAMILY,
                0x0065_3270,
                crate::dispatch::scene::cast_if(e, crate::word_as(clase), crate::word_as(objeto))
            )
        });
    (mezcla != 0).then_some((hueso, mezcla))
}

fn choque(e: &mut Engine, hueso: u32) -> u32 {
    typed_call!(
        crate::dispatch::FAMILY,
        0x0068_38b0,
        crate::dispatch::scene::collision_word(e, crate::word_as(hueso))
    )
}

fn poner(e: &mut Engine, mezcla: u32, matriz: u32) {
    typed_call!(
        crate::animation::FAMILY,
        0x004f_0110,
        crate::animation::bip::copy_bip_matrix(e, crate::word_as(mezcla), crate::word_as(matriz))
    );
}

fn copiar(e: &mut Engine, de: u32, a: u32) {
    let m = leer(e, de);
    escribir(e, a, m);
}

fn leer(e: &Engine, en: u32) -> Mat3 {
    let fila = |f: u32| [0u32, 4, 8].map(|c| e.mem.f32(en + 12 * f + c));
    [fila(0), fila(1), fila(2)]
}

fn escribir(e: &mut Engine, en: u32, m: Mat3) {
    for (i, valor) in (0u32..).zip(m.into_iter().flatten()) {
        e.mem.set_f32(en + 4 * i, valor);
    }
}
