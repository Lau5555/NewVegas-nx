//! Las manos del jugador (`mando_mano`): lo que el juego le cuenta al hilo del mando y lo que el arma
//! y los brazos de primera persona toman de él. No es del juego original y con «Apuntar con el mando»
//! apagado no toca nada.
use super::playercharacter_p3::{attach_blend_collision_object, PlayerCharacter};
use super::playercharacter_p3::{IDENTITY_MATRIX, VATS_MODE, WOBBLE_RESULT_MATRIX};
use super::FAMILY;
use engine_core::abi::RetVal;
use engine_core::ptr::Ptr;
use engine_core::{args, typed_call, Engine};
use mando_mano::gestos::{self, Arma, Fuerza};
use mando_mano::{Angulos, Mat3, Vec3};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;

/// Lleva los dos brazos y el arma; la cámara no cuelga de él.
const HUESO_DEL_ARMA: &[u8] = b"Bip01 Spine2\0";
const BRAZO_IZQUIERDO: &[u8] = b"Bip01 L UpperArm\0";
const BRAZO_DERECHO: &[u8] = b"Bip01 R UpperArm\0";
const MANO_IZQUIERDA: &[u8] = b"Bip01 L Hand\0";
const MANO_DERECHA: &[u8] = b"Bip01 R Hand\0";
const OJO: &[u8] = b"Camera1st\0";
/// Cuánto pasa el arma, en cada cuadro, de ladearse sobre la mano a ladearse sobre el ojo.
const HACIA_EL_OJO: f32 = 0.2;
const TYPE_COLLISION_BASE: u32 = super::playercharacter_p3::TYPE_COLLISION_BASE;
const TYPE_BLEND_COLLISION: u32 = super::playercharacter_p3::TYPE_BLEND_COLLISION;
const UNA_MANO: i32 = 1;
const DOS_MANOS: i32 = 2;
const PISTOLAS: std::ops::RangeInclusive<i32> = 3..=4;
/// Lo que se tira o se deja en el suelo: granadas, minas y arrojadizas.
const DE_TIRAR: std::ops::RangeInclusive<i32> = 10..=13;
/// La ranura de las animaciones de ataque, y cuántos segundos antes de soltar la mina se la detiene:
/// más que un cuadro lento.
const RANURA_DEL_ATAQUE: u32 = 4;
const ANTES_DE_SOLTAR: f64 = 0.1;
/// En `ucControlsDisabled`: un guion no deja pelear.
const PELEAR: u32 = 8;
const INVERTIR_Y: u32 = 0x011e_0a5c + 4;

/// El hueso que lleva el arma y cuánto se corre en el mundo.
static HUESO: [AtomicU32; 3] = [const { AtomicU32::new(0) }; 3];
static CORRIDO: [[AtomicU32; 3]; 3] = [const { [const { AtomicU32::new(0) }; 3] }; 3];
/// Cada lugar de [`HUESO`]: el que lleva el arma y los dos brazos.
const DEL_ARMA: usize = 0;
const DERECHO: usize = 1;
const IZQUIERDO: usize = 2;
/// De 0 a 1: cuánto se está mirando por la mira de hierro.
static EN_EL_OJO: AtomicU32 = AtomicU32::new(0);

/// Lo que quedó puesto en los huesos en el cuadro anterior.
#[derive(Clone, Copy, Default)]
struct Puesto {
    arma: Option<Angulos>,
    brazo: bool,
    /// El brazo derecho ladeado o adelantado aparte del arma.
    derecho: bool,
}
static PUESTO: Mutex<Puesto> = Mutex::new(Puesto { arma: None, brazo: false, derecho: false });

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
        if antes.arma.is_some() || antes.brazo || antes.derecho {
            soltar(e, this);
        }
        return;
    }
    let arma = lleva(e, this);
    gestos::publicar_arma(arma);
    if arma.guardada {
        soltar(e, this);
    }
    golpear(e, this, arma);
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

/// Los golpes de cada mano, con los puños o un arma: el golpe del juego (daño, sonido y lo
/// que haya adelante) sin su animación, porque el brazo ya lo movió el jugador.
fn golpear(e: &mut Engine, this: Ptr<PlayerCharacter>, arma: Arma) {
    let golpes = gestos::tomar_golpes();
    if !arma.suelta
        || arma.guardada
        || golpes == [None; 2]
        || mando_mano::mano().is_none()
        || e.mem.u32(VATS_MODE) != 0
        || typed_call!(
            crate::game_update::FAMILY,
            0x005a_03f0,
            crate::game_update::readers::controls_disabled(e, crate::word_as(this), PELEAR)
        )
    {
        return;
    }
    for golpe in golpes.into_iter().flatten() {
        // Atacando con el gatillo, recargando, cubriéndose o cambiando de arma, manda el juego.
        let haciendo = typed_call!(
            FAMILY,
            0x008a_7570,
            super::actor_steps::anim_action(e, crate::word_as(this))
        );
        if haciendo != -1 {
            return;
        }
        typed_call!(
            FAMILY,
            0x0089_9200,
            super::actor_p3::fn_00899200(
                e,
                crate::word_as(this),
                crate::word_as(u32::from(golpe == Fuerza::Fuerte)),
                crate::word_as(1u32)
            )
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
    let clase = if arma == 0 { 0 } else { tipo(e, arma) };
    let una_mano = de_golpe && clase == UNA_MANO;
    let mira_visible = typed_call!(
        crate::interface::FAMILY,
        0x0070_9cc0,
        crate::interface::interface_cpp_p3::fn_00709cc0(e)
    );
    let en_tercera = e.get(this, PlayerCharacter::b3rdPerson) != 0;
    Arma {
        con_mira: !de_golpe && tiene_mira(e, proceso, arma),
        // En tercera persona tampoco se ve el arma de la mano: también se mueve la vista.
        en_la_mira: mira_visible || en_tercera,
        de_golpe,
        una_mano,
        dos_manos: de_golpe && clase == DOS_MANOS,
        otra_libre: una_mano || PISTOLAS.contains(&clase) || DE_TIRAR.contains(&clase),
        // Con «Lanzar con movimiento» apagado se tira como siempre.
        arrojadiza: DE_TIRAR.contains(&clase) && mando_mano::opciones::ajustes().lanzar,
        suelta: de_golpe && clase <= DOS_MANOS && !en_tercera,
        guardada: proceso == 0 || !e.vcall(proceso, 0x454, &args![]).bool(),
        invertida: e.mem.u8(INVERTIR_Y) != 0,
    }
}

/// Con el gatillo apretado, la mina ya activada espera en la mano: la animación se detiene justo antes
/// de soltarla, un cuadro por llamada, como hace el juego con las granadas. Dice si la detuvo.
pub(super) fn sostener_mina(e: &mut Engine, animaciones: [u32; 2]) -> bool {
    if !mando_mano::activa()
        || !gestos::arma().arrojadiza
        || e.mem.u32(VATS_MODE) != 0
        || !animaciones.into_iter().any(|a| a != 0 && por_soltar(e, a))
    {
        return false;
    }
    for animacion in animaciones.into_iter().filter(|a| *a != 0) {
        typed_call!(
            crate::animation::FAMILY,
            0x008e_eaa0,
            crate::animation::bs_group::animation_skip_update(
                e,
                crate::word_as(animacion),
                crate::word_as(RANURA_DEL_ATAQUE)
            )
        );
    }
    true
}

/// Si la animación pone una mina y está por soltarla.
fn por_soltar(e: &mut Engine, animacion: u32) -> bool {
    let paso = typed_call!(
        crate::interface::FAMILY,
        0x0070_f490,
        crate::interface::interface_manager::fn_0070f490(
            e,
            crate::word_as(animacion),
            crate::word_as(RANURA_DEL_ATAQUE)
        )
    );
    if paso != 0 {
        return false;
    }
    let secuencia = typed_call!(
        crate::animation::FAMILY,
        0x0049_1040,
        crate::animation::anim_object::current_sequence_of_group(
            e,
            crate::word_as(animacion),
            crate::word_as(RANURA_DEL_ATAQUE)
        )
    )
    .addr();
    if secuencia == 0 {
        return false;
    }
    let grupo = typed_call!(
        crate::animation::FAMILY,
        0x0048_f7f0,
        crate::animation::anim_object::sequence_group(e, crate::word_as(secuencia))
    );
    if grupo.is_null() {
        return false;
    }
    let cual = typed_call!(
        crate::extra_data::FAMILY,
        0x0043_01b0,
        crate::extra_data::objects::sequence_word(
            e,
            crate::word_as(animacion),
            crate::word_as(RANURA_DEL_ATAQUE)
        )
    )
    .into_ret()
    .u16();
    if !crate::animation::anim_group::es_de_poner(e, cual) {
        return false;
    }
    let suelta = f64::from(typed_call!(
        crate::animation::FAMILY,
        0x005f_3780,
        crate::animation::anim_group::time_at(e, crate::word_as(grupo.addr()), crate::word_as(1u32))
    ));
    let va = e.call(0x0049_3800, &args![animacion, secuencia]).f64();
    suelta - va <= ANTES_DE_SOLTAR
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
    let raiz = primera_persona(e, this);
    let padre = e.mem.u32(hueso + 0x18);
    if raiz == 0 || padre == 0 {
        return;
    }
    // Con los puños sueltos cada brazo se ladea por su cuenta.
    let suelto = sueltos(e, this, gestos::arma());
    let ladeo = if suelto { 0.0 } else { gestos::ladeo()[0] };
    let vista = leer(e, raiz + 0x68);
    let padre = leer(e, padre + 0x68);
    let local = leer(e, hueso + 0x34);
    let Some(giro) = mando_mano::rotacion_del_hueso(vista, padre, local, mano, ladeo) else {
        return;
    };
    let pulso = leer(e, WOBBLE_RESULT_MATRIX);
    escribir(e, WOBBLE_RESULT_MATRIX, mando_mano::producto(giro, pulso));
    mando_mano::aplicar(Some(mano));
    let adelante = mando_mano::desviar(vista.map(|f| f[1]), mano);
    // Sueltos, cada brazo avanza por su lado: ver `terminar`.
    let cuanto = if suelto { 0.0 } else { gestos::avance()[0] };
    let quieto = if ladeo == 0.0 {
        [0.0; 3]
    } else {
        // Dónde quedaría el hueso sin ladear: de ahí se mide la mano.
        let recto = mando_mano::rotacion_del_hueso(vista, padre, local, mano, 0.0).unwrap_or(giro);
        let recto = mando_mano::producto(mando_mano::producto(padre, local), recto);
        sin_correrse(e, this, raiz, hueso, vista, recto, mano, ladeo)
    };
    correr(DEL_ARMA, hueso, std::array::from_fn(|i| adelante[i] * cuanto + quieto[i]));
}

/// Desde ahora `hueso` se dibuja corrido.
fn correr(cual: usize, hueso: u32, cuanto: Vec3) {
    for (lugar, eje) in CORRIDO[cual].iter().zip(cuanto) {
        lugar.store(eje.to_bits(), Relaxed);
    }
    HUESO[cual].store(hueso, Relaxed);
}

/// Adelanta un brazo suelto hacia donde apunta su mano.
fn adelantar(e: &mut Engine, this: Ptr<PlayerCharacter>, cual: usize, hacia: Angulos, cuanto: f32) {
    let nombre = if cual == DERECHO { BRAZO_DERECHO } else { BRAZO_IZQUIERDO };
    let hueso = if cuanto == 0.0 { None } else { hueso_con_mezcla(e, this, nombre) };
    match hueso {
        Some((hueso, _)) => {
            let vista = primera_persona(e, this);
            let adelante = leer(e, vista + 0x68).map(|f| f[1]);
            correr(cual, hueso, mando_mano::desviar(adelante, hacia).map(|eje| eje * cuanto));
        }
        None => HUESO[cual].store(0, Relaxed),
    }
}

/// Lo que hay que correr el hueso ladeado para que gire en su lugar: sobre la mano que lleva el arma
/// o, con la mira de hierro, sobre el ojo, así la mira no se va del medio.
#[allow(clippy::too_many_arguments)]
fn sin_correrse(
    e: &mut Engine,
    this: Ptr<PlayerCharacter>,
    raiz: u32,
    hueso: u32,
    vista: Mat3,
    recto: Mat3,
    mano: Angulos,
    ladeo: f32,
) -> Vec3 {
    let en_la_mira = typed_call!(
        FAMILY,
        0x008b_bc10,
        super::actor_p6::iron_sights(e, crate::word_as(this))
    ) != 0;
    let parte = f32::from_bits(EN_EL_OJO.load(Relaxed));
    let parte = (parte + if en_la_mira { HACIA_EL_OJO } else { -HACIA_EL_OJO }).clamp(0.0, 1.0);
    EN_EL_OJO.store(parte.to_bits(), Relaxed);

    let lugar = lugar_de(e, hueso);
    let en_la_mano = match buscar(e, raiz, MANO_DERECHA) {
        0 => [0.0; 3],
        nodo => {
            // La mano cuelga del hueso: en los ejes de él no cambia al girarlo ni al correrlo.
            let propia = mando_mano::traer(leer(e, hueso + 0x68), resta(lugar_de(e, nodo), lugar));
            mando_mano::corrido_del_ladeo(vista, mano, ladeo, mando_mano::llevar(recto, propia))
        }
    };
    let ojo = if parte > 0.0 { buscar(e, raiz, OJO) } else { 0 };
    if ojo == 0 {
        return en_la_mano;
    }
    // El ojo no cuelga del hueso: se mide desde donde estaría sin el corrido del cuadro anterior.
    let sin_correr = resta(lugar, corrido(hueso).unwrap_or_default());
    let desde_el_ojo = resta(lugar_de(e, ojo), sin_correr);
    let en_el_ojo = mando_mano::corrido_del_ladeo(vista, mano, ladeo, desde_el_ojo);
    std::array::from_fn(|i| en_la_mano[i] + (en_el_ojo[i] - en_la_mano[i]) * parte)
}

/// Los puños y las armas de golpe de una mano: el otro brazo no sostiene nada.
fn sueltos(e: &mut Engine, this: Ptr<PlayerCharacter>, arma: Arma) -> bool {
    if !arma.de_golpe {
        return false;
    }
    let en_uso = arma_en_uso(e, this);
    en_uso == 0 || tipo(e, en_uso) <= UNA_MANO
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
    let suelto = sueltos(e, this, arma);
    // La espada la lleva la derecha sola: la mano libre se ve siempre, y agarra.
    let izquierda = mando_mano::izquierda()
        .filter(|_| gestos::agarrando() || suelto)
        .or(arma.una_mano.then_some([0.0; 2]));
    if izquierda.is_some() || antes.brazo {
        otro_brazo(e, this, antes.arma, derecha, izquierda, arma.una_mano);
    }
    let ladeo = if suelto { gestos::ladeo()[0] } else { 0.0 };
    let [avance, avance_izquierdo] = if suelto { gestos::avance() } else { [0.0; 2] };
    let derecho = ladeo != 0.0 || avance != 0.0;
    if derecho || antes.derecho {
        if let Some((hueso, mezcla)) = hueso_con_mezcla(e, this, BRAZO_DERECHO) {
            let giro = ladeo_del_brazo(e, this, hueso, MANO_DERECHA, ladeo);
            poner_giro(e, mezcla, giro);
        }
    }
    adelantar(e, this, DERECHO, derecha, avance);
    // Agarrando algo, lo que se acerca o se aleja es lo agarrado.
    let punio = mando_mano::izquierda().filter(|_| !gestos::agarrando());
    adelantar(
        e,
        this,
        IZQUIERDO,
        punio.unwrap_or_default(),
        punio.map_or(0.0, |_| avance_izquierdo),
    );
    anotar(Puesto { arma: Some(derecha), brazo: izquierda.is_some(), derecho });
}

/// El giro propio del brazo `hueso` para que su mano se ladee sin cambiar de lugar.
fn ladeo_del_brazo(
    e: &mut Engine,
    this: Ptr<PlayerCharacter>,
    hueso: u32,
    mano: &[u8],
    ladeo: f32,
) -> Option<Mat3> {
    if ladeo == 0.0 {
        return None;
    }
    let raiz = primera_persona(e, this);
    let mano = buscar(e, raiz, mano);
    if mano == 0 {
        return None;
    }
    let a_la_mano = resta(lugar_de(e, mano), lugar_de(e, hueso));
    mando_mano::ladeo_del_brazo(leer(e, hueso + 0x68), a_la_mano, ladeo)
}

fn otro_brazo(
    e: &mut Engine,
    this: Ptr<PlayerCharacter>,
    puesta: Option<Angulos>,
    derecha: Angulos,
    izquierda: Option<Angulos>,
    libre: bool,
) {
    let vista = primera_persona(e, this);
    let Some((hueso, mezcla)) = hueso_con_mezcla(e, this, BRAZO_IZQUIERDO) else {
        return;
    };
    let padre = e.mem.u32(hueso + 0x18);
    let giro = izquierda.filter(|_| padre != 0).and_then(|izquierda| {
        if libre {
            return brazo_libre(e, vista, padre, hueso, izquierda);
        }
        mando_mano::rotacion_del_otro_brazo(
            leer(e, vista + 0x68),
            leer(e, padre + 0x68),
            leer(e, hueso + 0x34),
            puesta.unwrap_or_default(),
            derecha,
            izquierda,
        )
    });
    // El ladeo va en los ejes del brazo, así que se suma después de apuntarlo.
    let ladeo = ladeo_del_brazo(e, this, hueso, MANO_IZQUIERDA, gestos::ladeo()[1]);
    let giro = giro.map(|giro| ladeo.map_or(giro, |ladeo| mando_mano::producto(giro, ladeo)));
    poner_giro(e, mezcla, giro);
}

/// El brazo izquierdo cuando la mano no sostiene nada: a la vista y siguiendo al mando.
fn brazo_libre(e: &mut Engine, vista: u32, padre: u32, hueso: u32, izquierda: Angulos) -> Option<Mat3> {
    let mano = buscar(e, vista, MANO_IZQUIERDA);
    if mano == 0 {
        return None;
    }
    let ojo = match buscar(e, vista, OJO) {
        0 => vista,
        ojo => ojo,
    };
    let lugar = lugar_de(e, hueso);
    let a_la_mano = mando_mano::traer(leer(e, hueso + 0x68), resta(lugar_de(e, mano), lugar));
    // El hombro sin lo que se adelantó en el cuadro anterior.
    let hombro = resta(resta(lugar, corrido(hueso).unwrap_or_default()), lugar_de(e, ojo));
    let brazo = mando_mano::producto(leer(e, padre + 0x68), leer(e, hueso + 0x34));
    mando_mano::brazo_libre(leer(e, vista + 0x68), brazo, hombro, a_la_mano, izquierda)
}

/// Sin giro, el hueso queda como lo pone el juego.
fn poner_giro(e: &mut Engine, mezcla: u32, giro: Option<Mat3>) {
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
    for hueso in &HUESO {
        hueso.store(0, Relaxed);
    }
    mando_mano::aplicar(None);
    let antes = puesto();
    let puestos = [
        (antes.arma.is_some(), HUESO_DEL_ARMA),
        (antes.brazo, BRAZO_IZQUIERDO),
        (antes.derecho, BRAZO_DERECHO),
    ];
    for (si, nombre) in puestos {
        if si {
            if let Some((_, mezcla)) = hueso_con_mezcla(e, this, nombre) {
                poner(e, mezcla, IDENTITY_MATRIX);
            }
        }
    }
    anotar(Puesto::default());
}

/// Lo que hay que correr `hueso` en el mundo, si es el que lleva el arma o un brazo suelto.
pub fn corrido(hueso: u32) -> Option<[f32; 3]> {
    let cual = HUESO.iter().position(|h| hueso != 0 && h.load(Relaxed) == hueso)?;
    Some([0, 1, 2].map(|i| f32::from_bits(CORRIDO[cual][i].load(Relaxed))))
}

fn primera_persona(e: &mut Engine, this: Ptr<PlayerCharacter>) -> u32 {
    typed_call!(
        FAMILY,
        0x0095_0bb0,
        super::actor_update::player_3d(e, crate::word_as(this), 1u8)
    )
}

fn buscar(e: &mut Engine, raiz: u32, nombre: &[u8]) -> u32 {
    if raiz == 0 {
        return 0;
    }
    e.with_stack(0x20, |e, texto| {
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
    })
}

fn lugar_de(e: &Engine, nodo: u32) -> Vec3 {
    [0u32, 4, 8].map(|i| e.mem.f32(nodo + 0x8c + i))
}

fn resta(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] - b[i])
}

/// El hueso de primera persona y el objeto que le suma un giro, que se le agrega si no tiene ninguno.
fn hueso_con_mezcla(e: &mut Engine, this: Ptr<PlayerCharacter>, nombre: &[u8]) -> Option<(u32, u32)> {
    let raiz = primera_persona(e, this);
    let hueso = buscar(e, raiz, nombre);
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
