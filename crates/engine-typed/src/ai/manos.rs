//! Las manos del jugador (`mando_mano`): lo que el juego le cuenta al hilo del mando y lo que el arma
//! y los brazos de primera persona toman de él. No es del juego original y con «Apuntar con el mando»
//! apagado no toca nada.
use super::playercharacter_p3::{attach_blend_collision_object, PlayerCharacter};
use super::player_character_p3::PlayerCharacter as JugadorQueAgarra;
use super::playercharacter_p3::{IDENTITY_MATRIX, VATS_MODE, WOBBLE_RESULT_MATRIX};
use super::FAMILY;
use engine_core::abi::RetVal;
use engine_core::ptr::Ptr;
use engine_core::{args, typed_call, Engine};
use mando_mano::brazo::{self, Brazo, Llegada};
use mando_mano::dedos::{self, Cierre, Pose, Seguido};
use mando_mano::gestos::{self, Arma, Fuerza};
use mando_mano::hoja::{self, Cuerpo, Hoja};
use mando_mano::maneras;
use mando_mano::opciones::Cuando;
use mando_mano::punta;
use mando_mano::recorte;
use mando_mano::sujetar::{self, Mano};
use mando_mano::{Angulos, Mat3, Vec3};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::Instant;

/// Lleva los dos brazos y el arma; la cámara no cuelga de él.
const HUESO_DEL_ARMA: &[u8] = b"Bip01 Spine2\0";
const BRAZO_IZQUIERDO: &[u8] = b"Bip01 L UpperArm\0";
const BRAZO_DERECHO: &[u8] = b"Bip01 R UpperArm\0";
const ANTEBRAZO_IZQUIERDO: &[u8] = b"Bip01 L Forearm\0";
const ANTEBRAZO_DERECHO: &[u8] = b"Bip01 R Forearm\0";
pub(super) const MANO_IZQUIERDA: &[u8] = b"Bip01 L Hand\0";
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
pub(super) const DE_TIRAR: std::ops::RangeInclusive<i32> = 10..=13;
/// La ranura de las animaciones de ataque, y cuántos segundos antes de soltar la mina se la detiene:
/// más que un cuadro lento.
const RANURA_DEL_ATAQUE: u32 = 4;
const ANTES_DE_SOLTAR: f64 = 0.1;
/// En `ucControlsDisabled`: un guion no deja pelear, o no deja abrir el Pip-Boy.
pub(super) const PELEAR: u32 = 8;
const PIPBOY: u32 = 4;
/// La vida, entre los valores de un personaje.
const VIDA: u32 = 0x10;
/// En las banderas del movimiento: ahora no se puede sacar el arma.
const SIN_ARMA: u32 = 0x800;
/// `Actor::pCurrentProcess`.
pub(super) const PROCESO: u32 = 0x68;
/// El estimulante, entre los objetos que el juego conoce por su número.
const ESTIMULANTE: u32 = 0;
/// Desde esta condición, en %, el arma atraviesa: por debajo el juego ya le baja el daño.
const ATRAVIESA: f32 = 75.0;
/// Hasta dónde llega la mano para derribar a alguien de un tirón.
const AL_ALCANCE: f32 = 150.0;
/// Hacia dónde mira alguien, en radianes.
const RUMBO: u32 = 0x2c;
/// `bhkCharacterController::SetVelocityModifier`, y un tiempo que alcanza para un solo paso de la física.
const EMPUJAR: u32 = 0x00c6_d4d0;
const UN_PASO: f32 = 0.01;
/// Lo que pesa el tirón para el juego, en daño: lo mismo que usa al derribar de un golpe.
const FUERZA_DEL_TIRON: i32 = 5;
/// El tipo de ficha de una persona; las criaturas tienen otro.
const PERSONA: u8 = 0x2a;
/// Los tipos de ficha que se equipan al recogerlos con la mano.
const ROPA: u8 = 0x18;
pub(super) const ARMA: u8 = 0x28;
/// Cuántas piezas iguales, cada una con su estado, se miran como mucho en el inventario.
const PIEZAS: usize = 64;
/// Si el jugador lleva algo agarrado.
const AGARRA_ALGO: u32 = 0x011e_0d5c;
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
    /// Los antebrazos doblados o estirados: el derecho y el izquierdo.
    codos: [bool; 2],
    /// Los dedos de la izquierda, cerrados sobre lo agarrado.
    dedos: bool,
    /// La mano derecha, girada para que la hoja vaya de punta.
    punta: bool,
}
static PUESTO: Mutex<Puesto> =
    Mutex::new(Puesto { arma: None, brazo: false, derecho: false, codos: [false; 2], dedos: false, punta: false });
/// A quién sujeta la izquierda.
static SUJETO: Mutex<Mano> = Mutex::new(Mano::Abierta);
/// Cuánto está cerrada la mano izquierda.
static CIERRE: Mutex<Cierre> = Mutex::new(Cierre::ABIERTA);
/// Cada brazo suelto siguiendo a su mano, el derecho y el izquierdo.
static SEGUIDOS: Mutex<[Seguido; 2]> = Mutex::new([Seguido::QUIETO; 2]);
/// Hasta dónde se ve llegar un puñetazo suave y uno fuerte.
const PUNIETAZO: [f32; 2] = [14.0, 18.0];
/// La mano izquierda yendo hacia lo agarrado.
static LLEGADA: Mutex<Llegada> = Mutex::new(Llegada::NADA);
/// Hacia dónde dobla cada codo, el derecho y el izquierdo.
static EJES: Mutex<[Option<Vec3>; 2]> = Mutex::new([None; 2]);
/// El esqueleto de primera persona del cuadro anterior.
static RAIZ: AtomicU32 = AtomicU32::new(0);
/// Lo agarrado se toma por adelante: la mano queda un poco antes de su centro.
const ANTES_DEL_CENTRO: f32 = 8.0;
/// Del medio de una persona a su ropa.
const HASTA_EL_PECHO: f32 = 18.0;
/// Si lo agarrado quedó a más que esto de donde el juego lo sostiene (trabado en una pared), la mano no lo sigue.
const SE_QUEDO: f32 = 80.0;
/// De unidades de la física a las del juego.
const ESCALA_DE_LA_FISICA: u32 = 0x011c_3d18;

/// Lo que lleva el arma en la mano.
const NODO_DEL_ARMA: &[u8] = b"Weapon\0";
/// La esfera que encierra a un nodo: su centro y su radio.
const ESFERA: u32 = 0x20;
/// Lo que puede medir un arma de mano, desde la mano.
const LARGO: std::ops::RangeInclusive<f32> = 8.0..=160.0;
/// Los milisegundos sin cuadros con los que un golpe a medias se olvida.
const CORTE: f32 = 400.0;
/// La punta y el medio de un cadáver, y lo ancho del torso.
const CADERA: &[u8] = b"Bip01 Pelvis\0";
const CABEZA: &[u8] = b"Bip01 Head\0";
const GRUESO_DEL_TORSO: f32 = 22.0;
/// Lo que un cuerpo caído puede estar corrido de donde el juego lo cuenta.
const CUERPO_TENDIDO: f32 = 100.0;
/// Cuántos se miran por golpe.
const CERCANOS: usize = 8;

/// El golpe que la hoja está dando.
struct Barrido {
    hoja: Hoja,
    antes: Option<Instant>,
    fuerte: bool,
    /// A quiénes les puede pegar: se buscan una vez por golpe.
    cerca: Vec<u32>,
    /// Los cadáveres, sólo si no hay nadie vivo a quien pegarle.
    muertos: Vec<u32>,
    alcance: f32,
    hasta: usize,
    /// No había nadie enfrente: si tampoco toca a nadie, pega contra lo que haya.
    contra_algo: bool,
}
static BARRIDO: Mutex<Barrido> = Mutex::new(Barrido {
    hoja: Hoja::QUIETA,
    antes: None,
    fuerte: false,
    cerca: Vec::new(),
    muertos: Vec::new(),
    alcance: 0.0,
    hasta: 0,
    contra_algo: false,
});

fn llegada() -> std::sync::MutexGuard<'static, Llegada> {
    LLEGADA.lock().unwrap_or_else(|v| v.into_inner())
}

fn seguidos() -> std::sync::MutexGuard<'static, [Seguido; 2]> {
    SEGUIDOS.lock().unwrap_or_else(|v| v.into_inner())
}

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
    mirar_el_esqueleto(e, this);
    let arma = lleva(e, this);
    gestos::publicar_arma(arma);
    // Con el arma guardada sólo se mueve la izquierda, mientras lleva algo o vuelve.
    if arma.guardada && (puesto().arma.is_some() || !llegada().en_marcha(Instant::now())) {
        soltar(e, this);
    }
    golpear(e, this, arma);
    derribar(e, this);
    sujetar(e, this, arma);
    pesar(e, this);
    culatazo(e, this, arma);
    if mando_mano::posturas::tomar_estimulante() {
        curarse(e, this);
    }
    let municion = mando_mano::botones::tomar_municion();
    let guardar = mando_mano::botones::tomar_guardar();
    if municion || guardar {
        cambiar_municion_o_guardar(e, this, guardar);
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

/// Los golpes de cada mano, con los puños o un arma: el golpe del juego (daño, sonido y lo
/// que haya adelante) sin su animación, porque el brazo ya lo movió el jugador.
fn golpear(e: &mut Engine, this: Ptr<PlayerCharacter>, arma: Arma) {
    let golpes = gestos::tomar_golpes();
    let con_hoja = seguir_la_hoja(e, this, arma);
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
    let punios = !arma.una_mano && !arma.dos_manos;
    for (cual, golpe) in golpes.into_iter().enumerate() {
        let Some(golpe) = golpe else {
            continue;
        };
        // Atacando con el gatillo, recargando, cubriéndose o cambiando de arma, manda el juego.
        let haciendo = typed_call!(
            FAMILY,
            0x008a_7570,
            super::actor_steps::anim_action(e, crate::word_as(this))
        );
        if haciendo != -1 {
            return;
        }
        let fuerte = golpe == Fuerza::Fuerte;
        if punios && mando_mano::opciones::vigentes().golpe_visible {
            seguidos()[cual].golpear(PUNIETAZO[usize::from(fuerte)], Instant::now());
        }
        if con_hoja {
            empezar_el_barrido(e, this, fuerte);
            return;
        }
        let otros = atravesados(e, this, arma);
        typed_call!(
            FAMILY,
            0x0089_9200,
            super::actor_p3::fn_00899200(
                e,
                crate::word_as(this),
                crate::word_as(u32::from(fuerte)),
                crate::word_as(1u32)
            )
        );
        for otro in otros.into_iter().filter(|&otro| otro != 0) {
            typed_call!(
                FAMILY,
                0x0089_9cb0,
                super::actor_p3::actor_combat_hit(
                    e,
                    crate::word_as(this),
                    crate::word_as(otro),
                    u8::from(fuerte),
                    Ptr::new(0),
                    0
                )
            );
        }
    }
}

/// Anota por dónde va la hoja y, si hay un golpe en marcha, le pega a quien toca. `false` si el golpe
/// va como siempre: sin la opción, con los puños, o con un arma que no se sabe dónde está.
fn seguir_la_hoja(e: &mut Engine, this: Ptr<PlayerCharacter>, arma: Arma) -> bool {
    let usa = mando_mano::opciones::vigentes().hoja
        && (arma.una_mano || arma.dos_manos)
        && arma.suelta
        && !arma.guardada
        && e.mem.u32(VATS_MODE) == 0;
    let donde = if usa { donde_va_la_hoja(e, this) } else { None };
    // Se trabaja sobre una copia: pegar puede volver a entrar acá.
    let mut b = std::mem::replace(
        &mut *BARRIDO.lock().unwrap_or_else(|v| v.into_inner()),
        Barrido {
            hoja: Hoja::QUIETA,
            antes: None,
            fuerte: false,
            cerca: Vec::new(),
            muertos: Vec::new(),
            alcance: 0.0,
            hasta: 0,
            contra_algo: false,
        },
    );
    let Some((mango, punta, ojo)) = donde else {
        return false;
    };
    let ahora = Instant::now();
    let ms = b.antes.replace(ahora).map_or(1000.0, |t| ahora.duration_since(t).as_secs_f32() * 1000.0);
    // Tras una carga o una pausa larga, los de la lista pueden no estar más.
    let seguia = b.hoja.pegando() && ms < CORTE;
    b.hoja.mover(mango, punta, ms);
    b.hoja.poner_de_punta(arma.una_mano && gestos::punta() > 0.5);
    if seguia {
        pegar_con_la_hoja(e, this, &mut b, ojo, false);
        if !b.hoja.pegando() && !b.hoja.toco() && b.contra_algo {
            typed_call!(
                FAMILY,
                0x008a_e660,
                super::actor_melee::melee_swing(e, crate::word_as(this), u8::from(b.fuerte))
            );
        }
    }
    *BARRIDO.lock().unwrap_or_else(|v| v.into_inner()) = b;
    true
}

/// El mando avisó de un golpe: el juego hace su ruido y gasta su cansancio, y la hoja elige a quién.
fn empezar_el_barrido(e: &mut Engine, this: Ptr<PlayerCharacter>, fuerte: bool) {
    let primero = typed_call!(
        FAMILY,
        0x0089_90f0,
        super::actor_p3::fn_008990f0(e, crate::word_as(this))
    );
    let alcance = alcance_del_arma(e, this);
    let mut cerca = super::run_009a6050::a_mano(e, this.addr(), alcance, CERCANOS);
    // A quien no pelea sólo se le pega si es el que está enfrente, como siempre.
    cerca.retain(|&otro| otro == primero || es_enemigo(e, this, otro));
    let muertos = if primero == 0 && cerca.is_empty() {
        super::run_009a6050::cadaveres(e, this.addr(), alcance + CUERPO_TENDIDO, CERCANOS)
    } else {
        Vec::new()
    };
    let atraviesa =
        mando_mano::opciones::vigentes().atravesar && condicion(e, this) >= ATRAVIESA;
    typed_call!(
        FAMILY,
        0x0089_9200,
        super::actor_p3::fn_00899200(
            e,
            crate::word_as(this),
            crate::word_as(u32::from(fuerte)),
            crate::word_as(0u32)
        )
    );
    let Some(ojo) = el_ojo(e, this) else {
        return;
    };
    let mut b = BARRIDO.lock().unwrap_or_else(|v| v.into_inner());
    b.hoja.empezar();
    (b.fuerte, b.cerca, b.muertos, b.alcance) = (fuerte, cerca, muertos, alcance);
    b.hasta = if atraviesa { hoja::TOCADOS } else { 1 };
    b.contra_algo = primero == 0;
    let mut mio = Barrido {
        hoja: std::mem::take(&mut b.hoja),
        cerca: std::mem::take(&mut b.cerca),
        muertos: std::mem::take(&mut b.muertos),
        ..*b
    };
    drop(b);
    pegar_con_la_hoja(e, this, &mut mio, ojo, true);
    *BARRIDO.lock().unwrap_or_else(|v| v.into_inner()) = mio;
}

/// Les pega a los que la hoja acaba de tocar.
fn pegar_con_la_hoja(e: &mut Engine, this: Ptr<PlayerCharacter>, b: &mut Barrido, ojo: Vec3, empieza: bool) {
    let mut cuerpos = Vec::with_capacity(b.cerca.len());
    for &otro in &b.cerca {
        // Uno de ellos pudo morir con el golpe anterior.
        if e.vcall(otro, 0x22c, &args![0u32]).u8() == 0 {
            cuerpos.extend(cuerpo(e, otro, ojo));
        }
    }
    for otro in b.hoja.tocar(&cuerpos, b.alcance, empieza, b.hasta) {
        typed_call!(
            FAMILY,
            0x0089_9cb0,
            super::actor_p3::actor_combat_hit(
                e,
                crate::word_as(this),
                crate::word_as(otro),
                u8::from(b.fuerte),
                Ptr::new(0),
                0
            )
        );
    }
    if b.hoja.toco() {
        return;
    }
    let mut tendidos = Vec::with_capacity(b.muertos.len());
    for &otro in &b.muertos {
        tendidos.extend(tendido(e, otro, ojo));
    }
    // Uno solo: el golpe a un cadáver es el del juego contra lo que tenga adelante, llevado hasta él.
    let Some(&quien) = b.hoja.tocar(&tendidos, b.alcance, empieza, 1).first() else {
        return;
    };
    if let Some(c) = tendidos.iter().find(|c| c.quien == quien) {
        let donde = b.hoja.donde(c, b.alcance);
        super::actor_melee::apuntar_el_golpe(Some(std::array::from_fn(|i| ojo[i] + donde[i])));
        typed_call!(
            FAMILY,
            0x008a_e660,
            super::actor_melee::melee_swing(e, crate::word_as(this), u8::from(b.fuerte))
        );
        super::actor_melee::apuntar_el_golpe(None);
    }
}

/// Un cadáver, por sus huesos: la ficha puede haber quedado donde murió.
fn tendido(e: &mut Engine, otro: u32, ojo: Vec3) -> Option<Cuerpo> {
    let nodo = e.vcall(otro, 0x1d0, &args![]).u32();
    let (centro, radio) = esfera(e, nodo)?;
    let [cadera, cabeza] = [CADERA, CABEZA].map(|nombre| match buscar(e, nodo, nombre) {
        0 => None,
        hueso => Some(lugar_de(e, hueso)),
    });
    match (cadera, cabeza) {
        (Some(a), Some(b)) => Cuerpo::tendido(otro, resta(a, ojo), resta(b, ojo), GRUESO_DEL_TORSO.min(radio)),
        (uno, otra) => {
            let medio = resta(uno.or(otra).unwrap_or(centro), ojo);
            Cuerpo::tendido(otro, medio, medio, radio * 0.5)
        }
    }
}

/// Qué lugar ocupa alguien, visto desde el ojo.
fn cuerpo(e: &mut Engine, otro: u32, ojo: Vec3) -> Option<Cuerpo> {
    let nodo = e.vcall(otro, 0x1d0, &args![]).u32();
    let (centro, radio) = esfera(e, nodo)?;
    let pies = lugar(e, otro);
    Cuerpo::nuevo(otro, resta(pies, ojo), resta(centro, ojo), radio)
}

fn esfera(e: &Engine, nodo: u32) -> Option<(Vec3, f32)> {
    let en = if nodo != 0 { e.mem.u32(nodo + ESFERA) } else { 0 };
    (en != 0).then(|| ([0u32, 4, 8].map(|i| e.mem.f32(en + i)), e.mem.f32(en + 12)))
}

pub(super) fn el_ojo(e: &mut Engine, this: Ptr<PlayerCharacter>) -> Option<Vec3> {
    let vista = primera_persona(e, this);
    let ojo = buscar(e, vista, OJO);
    (ojo != 0).then(|| lugar_de(e, ojo))
}

/// La mano y la punta del arma, desde el ojo, y el ojo en el mundo. La hoja va de la mano al centro del
/// arma y otro tanto más: así no importa para qué lado está hecho cada modelo.
fn donde_va_la_hoja(e: &mut Engine, this: Ptr<PlayerCharacter>) -> Option<(Vec3, Vec3, Vec3)> {
    let vista = primera_persona(e, this);
    let ojo = el_ojo(e, this)?;
    let mano = buscar(e, vista, MANO_DERECHA);
    let arma = buscar(e, vista, NODO_DEL_ARMA);
    if mano == 0 {
        return None;
    }
    let (centro, radio) = esfera(e, arma)?;
    let mango = lugar_de(e, mano);
    let va = resta(centro, mango);
    let medio = va[0].hypot(va[1]).hypot(va[2]);
    let largo = medio + radio;
    if !LARGO.contains(&largo) || medio < 1.0 {
        return None;
    }
    let punta = std::array::from_fn(|i| mango[i] + va[i] / medio * largo);
    Some((resta(mango, ojo), resta(punta, ojo), ojo))
}

/// A quién más alcanza el golpe después del primero, con un arma de mano en buena condición. Sólo
/// enemigos: a un compañero o a quien no pelea no le llega de rebote.
fn atravesados(e: &mut Engine, this: Ptr<PlayerCharacter>, arma: Arma) -> [u32; 2] {
    if !mando_mano::opciones::vigentes().atravesar
        || !(arma.una_mano || arma.dos_manos)
        || condicion(e, this) < ATRAVIESA
    {
        return [0; 2];
    }
    let primero = typed_call!(
        FAMILY,
        0x0089_90f0,
        super::actor_p3::fn_008990f0(e, crate::word_as(this))
    );
    if primero == 0 {
        return [0; 2];
    }
    let alcance = alcance_del_arma(e, this);
    super::run_009a6050::tambien_alcanza(e, this.addr(), primero, alcance)
        .map(|otro| if otro != 0 && es_enemigo(e, this, otro) { otro } else { 0 })
}

/// Hasta dónde llega el arma de mano en uso, para el juego.
fn alcance_del_arma(e: &mut Engine, this: Ptr<PlayerCharacter>) -> f32 {
    let ficha = arma_en_uso(e, this);
    let crudo = typed_call!(
        crate::forms::FAMILY,
        0x0064_47f0,
        crate::forms::fields::combatformulas_read_f32_at_fc(e, crate::word_as(ficha))
    );
    let alcance = typed_call!(
        crate::forms::FAMILY,
        0x0064_63e0,
        crate::forms::entry_conditions::combat_formulas_calc_weapon_reach(e, crate::word_as(crudo))
    );
    let escala = typed_call!(
        crate::cell_refs::FAMILY,
        0x0056_7400,
        crate::cell_refs::refr_ownership::scale(e, crate::word_as(this))
    );
    (escala as f64 * alcance as f64) as f32
}

/// La condición del arma en uso, en %. La que no se gasta cuenta como nueva.
fn condicion(e: &mut Engine, this: Ptr<PlayerCharacter>) -> f32 {
    let proceso = e.get(this, PlayerCharacter::pCurrentProcess).addr();
    if proceso == 0 {
        return 0.0;
    }
    let item = e.vcall(proceso, 0x148, &args![]).u32();
    if item == 0 {
        return 0.0;
    }
    let salud = typed_call!(
        crate::forms::FAMILY,
        0x004b_cdb0,
        crate::forms::component_queries::item_change_get_item_health(e, Ptr::new(item), true)
    );
    if salud < 0.0 {
        100.0
    } else {
        salud
    }
}

fn es_enemigo(e: &mut Engine, this: Ptr<PlayerCharacter>, otro: u32) -> bool {
    if es_fantasma(e, otro) {
        return false;
    }
    e.with_stack(4, |e, reaccion| {
        e.mem.set_u32(reaccion.addr(), 0);
        typed_call!(
            FAMILY,
            0x008b_06d0,
            super::actor_reactions::should_attack_actor(
                e,
                Ptr::new(otro),
                crate::word_as(this),
                false,
                crate::word_as(reaccion),
                true
            )
        )
    })
}

fn es_fantasma(e: &mut Engine, actor: u32) -> bool {
    typed_call!(FAMILY, 0x008a_ce90, super::actor_life_state::is_ghost(e, Ptr::new(actor))) != 0
}

/// Un estimulante del inventario, al golpearse el pecho o con una flecha: lo mismo que usarlo desde el Pip-Boy.
pub(super) fn curarse(e: &mut Engine, this: Ptr<PlayerCharacter>) {
    let jugador = this.addr();
    if e.mem.u32(VATS_MODE) != 0
        || e.vcall(jugador, 0x22c, &args![0u32]).bool()
        || typed_call!(
            crate::game_update::FAMILY,
            0x005a_03f0,
            crate::game_update::readers::controls_disabled(e, crate::word_as(this), PIPBOY)
        )
        || typed_call!(FAMILY, 0x0089_3590, super::actor_p3::actor_get_health_percentage(e, Ptr::new(jugador)))
            >= 1.0
    {
        return;
    }
    let objeto = typed_call!(
        crate::forms::FAMILY,
        0x0058_db10,
        crate::forms::bgs_default_object_manager::get_default_object(e, ESTIMULANTE)
    );
    if objeto == 0
        || typed_call!(
            FAMILY,
            0x0057_5610,
            super::actor_core::item_count_in_container(e, Ptr::new(jugador), objeto)
        ) as i32
            <= 0
    {
        return;
    }
    typed_call!(
        FAMILY,
        0x0088_c650,
        super::actor_p2_equip::queue_equip_object(
            e,
            Ptr::new(jugador),
            Ptr::new(objeto),
            1,
            Ptr::new(0),
            0,
            0,
            1
        )
    );
}

/// Lo que hacen el botón de la munición o, con `guardar`, el de recargar mantenido: desde SL y SR, o con una flecha.
pub(super) fn cambiar_municion_o_guardar(e: &mut Engine, this: Ptr<PlayerCharacter>, guardar: bool) {
    if e.mem.u32(VATS_MODE) != 0
        || typed_call!(
            crate::game_update::FAMILY,
            0x005a_03f0,
            crate::game_update::readers::controls_disabled(e, crate::word_as(this), PELEAR)
        )
        || typed_call!(FAMILY, 0x008a_7570, super::actor_steps::anim_action(e, crate::word_as(this))) != -1
    {
        return;
    }
    let jugador = this.addr();
    let afuera = typed_call!(
        FAMILY,
        0x008a_6970,
        super::actor_packages::is_weapon_out(e, crate::word_as(this))
    ) != 0;
    if guardar {
        // Colgado o a caballo de algo, el juego tampoco deja sacarla.
        let trabado = typed_call!(FAMILY, 0x0088_46e0, super::actor_frame::mover_flags(e, crate::word_as(this)))
            & SIN_ARMA
            != 0;
        if afuera || !trabado {
            typed_call!(
                FAMILY,
                0x008a_6840,
                super::actor_packages::set_weapon_out(e, crate::word_as(this), u8::from(!afuera))
            );
        }
        return;
    }
    let proceso = e.mem.u32(jugador + PROCESO);
    if afuera
        && proceso != 0
        && e.vcall(proceso, 0x148, &args![]).u32() != 0
        && typed_call!(FAMILY, 0x008a_16d0, super::actor_p3::actor_is_weapon_drawn(e, Ptr::new(jugador))) != 0
    {
        crate::game_update::player::next_ammo(e, jugador);
    }
}

/// La persona de pie que se mira, al alcance de la mano: quién, dónde está, hacia dónde y a cuánto.
fn persona_enfrente(e: &mut Engine, this: Ptr<PlayerCharacter>) -> Option<(u32, Vec3, Vec3, f32)> {
    let mirada = typed_call!(
        crate::interface::FAMILY,
        0x0070_3350,
        crate::interface::interface_cpp::fn_00703350(e)
    );
    // Peleando o apuntando, el juego puede no marcar a nadie en el centro: vale el que está enfrente.
    let otro = if mirada == 0 || !se_puede_derribar(e, mirada) {
        typed_call!(
            FAMILY,
            0x009a_60e0,
            super::run_009a6050::fn_009a60e0(e, crate::word_as(this), crate::word_as(AL_ALCANCE))
        )
    } else {
        mirada
    };
    if otro == 0 || otro == this.addr() || otro != mirada && !se_puede_derribar(e, otro) {
        return None;
    }
    let suyo = lugar(e, otro);
    let hacia = resta(suyo, lugar(e, this.addr()));
    let lejos = hacia[0].hypot(hacia[1]);
    (1.0..=AL_ALCANCE).contains(&lejos).then_some((otro, suyo, hacia, lejos))
}

/// Con ZL, la persona de pie que se mira queda sujeta: sigue de pie y va adonde la lleva la mano. Es un
/// empujón por cuadro a su cuerpo, así no atraviesa paredes y en la partida no queda nada guardado.
fn sujetar(e: &mut Engine, this: Ptr<PlayerCharacter>, arma: Arma) {
    let puede = mando_mano::opciones::vigentes().sujetar
        && (arma.guardada || arma.otra_libre)
        && e.mem.u32(VATS_MODE) == 0
        && !typed_call!(
            crate::game_update::FAMILY,
            0x005a_03f0,
            crate::game_update::readers::controls_disabled(e, crate::word_as(this), PELEAR)
        );
    let jugador: Ptr<JugadorQueAgarra> = crate::word_as(this);
    let ocupada = e.get(jugador, JugadorQueAgarra::pGrabbedObject).addr() != 0;
    let mut mano = sujeto().paso(puede && gestos::agarrando(), ocupada);
    let mut hay = false;
    if puede && !ocupada && (mano == Mano::Busca || mano == Mano::Abierta && !arma.guardada) {
        if let Some((otro, _, _, lejos)) = persona_enfrente(e, this) {
            // Con un arma de mano, delante de un enemigo ZL sigue siendo para cubrirse.
            hay = arma.guardada || !arma.de_golpe || !es_enemigo(e, this, otro);
            if mano == Mano::Busca && hay {
                mano = Mano::tomar(e.mem.u32(otro + 0xc), lejos, gestos::avance()[1]);
                // Deja de caminar una vez: pedirlo en cada cuadro le haría buscar camino de nuevo.
                super::actor_p2_speed::stop_moving(e, Ptr::new(otro));
            }
        }
    }
    sujetar::publicar_persona(hay);
    if let Mano::Sujeta { quien, lejos } = mano {
        if !llevar(e, this, quien, lejos + gestos::avance()[1]) {
            mano = Mano::Vacia;
        }
    }
    *SUJETO.lock().unwrap_or_else(|v| v.into_inner()) = mano;
}

fn sujeto() -> Mano {
    *SUJETO.lock().unwrap_or_else(|v| v.into_inner())
}

/// Empuja a la persona sujeta adonde va la mano. `false` si ya no se la puede sujetar.
fn llevar(e: &mut Engine, this: Ptr<PlayerCharacter>, quien: u32, lejos: f32) -> bool {
    // Por su ficha: entre un cuadro y otro el juego pudo borrarla.
    let otro = typed_call!(
        crate::forms::FAMILY,
        0x0048_39c0,
        crate::forms::tesform::form_by_id(e, quien)
    );
    if otro == 0 || !se_puede_derribar(e, otro) {
        return false;
    }
    let rumbo = e.mem.f32(this.addr() + RUMBO);
    let (mio, suyo) = (lugar(e, this.addr()), lugar(e, otro));
    let Some(velocidad) = sujetar::velocidad(mio, suyo, rumbo, lejos) else {
        return false;
    };
    let cuerpo = typed_call!(
        FAMILY,
        0x0093_06d0,
        super::mobile_object::char_controller(e, Ptr::new(otro))
    );
    if cuerpo == 0 {
        return false;
    }
    e.with_stack(0x10, |e, empuje| {
        for (i, v) in velocidad.into_iter().enumerate() {
            e.mem.set_f32(empuje.addr() + 4 * i as u32, v);
        }
        e.call(EMPUJAR, &args![cuerpo, empuje, UN_PASO]);
    });
    true
}

/// Con ZL apretado y un tirón de la izquierda, la persona de pie que se mira se cae hacia el
/// jugador; ya caída, la mano la agarra como a un cuerpo.
fn derribar(e: &mut Engine, this: Ptr<PlayerCharacter>) {
    if !gestos::tomar_tiron()
        || !mando_mano::opciones::vigentes().derribar
        || e.mem.u32(VATS_MODE) != 0
        || typed_call!(
            crate::game_update::FAMILY,
            0x005a_03f0,
            crate::game_update::readers::controls_disabled(e, crate::word_as(this), PELEAR)
        )
    {
        return;
    }
    let Some((otro, suyo, [x, y, _], lejos)) = persona_enfrente(e, this) else {
        return;
    };
    let enemigo = es_enemigo(e, this, otro);
    // El empuje sale de detrás de la persona: cae hacia el jugador.
    let desde = [suyo[0] + x / lejos * 50.0, suyo[1] + y / lejos * 50.0, suyo[2]];
    let velocidad = e.call(0x0064_6580, &args![otro + 0xa4, FUERZA_DEL_TIRON]).f32();
    let proceso = e.mem.u32(otro + 0x68);
    e.vcall(proceso, 0x418, &args![otro, desde[0], desde[1], desde[2], velocidad]);
    gestos::publicar_derribo(true);
    if !enemigo {
        // Es una agresión: la víctima se enoja y los testigos también cuentan.
        typed_call!(
            FAMILY,
            0x008c_0460,
            super::actor_p7::attack_alarm(e, Ptr::new(otro), crate::word_as(this), true, 1)
        );
    }
}

/// Lo que pesa el arma, con sus mejoras.
fn peso_de(e: &mut Engine, arma: u32) -> f32 {
    if arma == 0 {
        return 0.0;
    }
    typed_call!(
        crate::forms::FAMILY,
        0x004b_e380,
        crate::forms::inventory_updates::tes_object_weap_get_form_weight(
            e,
            crate::word_as(arma),
            crate::word_as(1u32)
        )
    )
}

/// Con «Peso del arma», le cuenta al mando cuánto pesa la que se lleva.
fn pesar(e: &mut Engine, this: Ptr<PlayerCharacter>) {
    if mando_mano::opciones::vigentes().peso {
        let arma = arma_en_uso(e, this);
        maneras::publicar_peso(peso_de(e, arma));
    }
}

/// El daño de un culatazo: lo que lastima cualquiera, lo que suma cada libra y como mucho.
const CULATAZO: [f32; 3] = [8.0, 1.5, 30.0];

/// Un empujón con el arma de fuego le pega al enemigo que está enfrente. A los demás no: el gesto se puede escapar.
fn culatazo(e: &mut Engine, this: Ptr<PlayerCharacter>, arma: Arma) {
    if !maneras::tomar_culatazo()
        || !mando_mano::opciones::vigentes().culatazo
        || arma.guardada
        || arma.de_golpe
        || e.mem.u32(VATS_MODE) != 0
        || typed_call!(
            crate::game_update::FAMILY,
            0x005a_03f0,
            crate::game_update::readers::controls_disabled(e, crate::word_as(this), PELEAR)
        )
        || typed_call!(FAMILY, 0x008a_7570, super::actor_steps::anim_action(e, crate::word_as(this))) != -1
    {
        return;
    }
    let otro = typed_call!(
        FAMILY,
        0x009a_60e0,
        super::run_009a6050::fn_009a60e0(e, crate::word_as(this), crate::word_as(AL_ALCANCE))
    );
    if otro == 0
        || otro == this.addr()
        || e.vcall(otro, 0x22c, &args![0u32]).bool()
        || !es_enemigo(e, this, otro)
    {
        return;
    }
    let ficha = arma_en_uso(e, this);
    let [base, por_libra, tope] = CULATAZO;
    let golpe = (base + peso_de(e, ficha).max(0.0) * por_libra).min(tope);
    let choque = super::vibracion::choque_con(e, otro);
    super::vibracion::sentir(e, choque);
    e.vcall(otro, 0x3ac, &args![VIDA, -golpe, this.addr()]);
}

/// Lo que hay que recordar de una pieza antes de guardarla: su ficha y las iguales que ya había.
pub struct DeLaMano {
    ficha: u32,
    antes: Vec<u32>,
}

/// Si `pieza` es un arma o ropa que lleva la mano izquierda, la suelta (al guardarla deja de existir y
/// el resorte quedaría enganchado a ella) y devuelve lo necesario para [`equipar`].
pub fn soltar_para_equipar(e: &mut Engine, jugador: u32, pieza: u32) -> Option<DeLaMano> {
    if pieza == 0
        || !mando_mano::activa()
        || !mando_mano::opciones::vigentes().equipar
        || !gestos::agarrando()
        || e.mem.u32(jugador + 0x63c) != 1
        || e.mem.u32(jugador + 0x638) != pieza
    {
        return None;
    }
    let ficha = e.mem.u32(pieza + 0x20);
    if ficha == 0 || !matches!(e.mem.u8(ficha + 4), ROPA | ARMA) {
        return None;
    }
    typed_call!(
        FAMILY,
        0x0096_1280,
        super::methods::playercharacter_release(e, Ptr::new(jugador))
    );
    e.mem.set_u8(AGARRA_ALGO, 0);
    let antes = piezas(e, jugador, ficha);
    Some(DeLaMano { ficha, antes })
}

/// Equipa la pieza recién guardada, y no otra igual en distinto estado. El juego pone sus límites:
/// rota, servoarmadura sin entrenamiento o equipo trabado.
pub fn equipar(e: &mut Engine, jugador: u32, pieza: u32, cuantas: u32, de: DeLaMano) {
    let ahora = piezas(e, jugador, de.ficha);
    let nueva = ahora.iter().copied().find(|lista| !de.antes.contains(lista));
    // Sin lista nueva se sumó a una idéntica: sirve cualquiera con la misma salud.
    let salud = salud_de(e, pieza + 0x44);
    let lista = nueva.or_else(|| ahora.into_iter().find(|&lista| salud_de(e, lista) == salud));
    typed_call!(
        FAMILY,
        0x0088_c650,
        super::actor_p2_equip::queue_equip_object(
            e,
            Ptr::new(jugador),
            Ptr::new(de.ficha),
            cuantas.max(1) as i32,
            Ptr::new(lista.unwrap_or(0)),
            0,
            0,
            1
        )
    );
}

/// Las listas de datos (estado, mejoras) de las piezas de esa ficha que lleva el jugador.
pub(super) fn piezas(e: &mut Engine, jugador: u32, ficha: u32) -> Vec<u32> {
    let cambios = typed_call!(
        crate::forms::FAMILY,
        0x004b_f220,
        crate::forms::component_queries::inventory_changes_get_inventory_changes(
            e,
            crate::word_as(jugador)
        )
    );
    if cambios == 0 {
        return Vec::new();
    }
    let entrada = typed_call!(
        crate::dispatch::FAMILY,
        0x004b_fba0,
        crate::dispatch::refs::entry_for(e, Ptr::new(cambios), ficha, 0, 0)
    );
    let mut listas = Vec::new();
    let mut nodo = if entrada != 0 { e.mem.u32(entrada) } else { 0 };
    while nodo != 0 && listas.len() < PIEZAS {
        let lista = e.mem.u32(nodo);
        if lista != 0 {
            listas.push(lista);
        }
        nodo = e.mem.u32(nodo + 4);
    }
    listas
}

pub(super) fn salud_de(e: &mut Engine, lista: u32) -> f32 {
    typed_call!(
        crate::extra_data::FAMILY,
        0x0041_86f0,
        crate::extra_data::access::health(e, lista)
    )
}

/// Una persona viva y de pie, que el juego deja caer: ni chicos, ni compañeros, ni fantasmas.
fn se_puede_derribar(e: &mut Engine, otro: u32) -> bool {
    if e.vcall(otro, 0x100, &args![]).u8() == 0 || e.vcall(otro, 0x22c, &args![0u32]).u8() != 0 {
        return false;
    }
    let ficha = e.mem.u32(otro + 0x20);
    let proceso = e.mem.u32(otro + 0x68);
    if ficha == 0 || e.mem.u8(ficha + 4) != PERSONA || proceso == 0 || e.mem.u32(proceso + 0x28) != 0 {
        return false;
    }
    let p = Ptr::new(otro);
    !es_fantasma(e, otro)
        && !typed_call!(FAMILY, 0x0088_4560, super::actor_frame::knocked(e, p))
        && typed_call!(FAMILY, 0x0056_6950, super::movement::force_next_update(e, p)) == 0
        && !typed_call!(FAMILY, 0x008d_40e0, super::run_008d40e0::is_child(e, p, 0))
        && typed_call!(FAMILY, 0x0088_45a0, super::actor_frame::can_knock_down(e, p))
}

fn lugar(e: &mut Engine, actor: u32) -> Vec3 {
    let en = e.vcall(actor, 0x1f4, &args![]).u32();
    std::array::from_fn(|i| e.mem.f32(en + 4 * i as u32))
}

pub(super) fn arma_en_uso(e: &mut Engine, this: Ptr<PlayerCharacter>) -> u32 {
    typed_call!(
        FAMILY,
        0x008a_1710,
        super::actor_update::current_weapon(e, crate::word_as(this))
    )
    .into_ret()
    .u32()
}

pub(crate) fn tipo(e: &mut Engine, arma: u32) -> i32 {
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
    let ajustes = mando_mano::opciones::vigentes();
    if ajustes.simple {
        // Sólo apunta: ni golpes, ni manos libres, ni nada que lanzar.
        let en_la_mira = mira_visible
            || typed_call!(FAMILY, 0x008b_bc10, super::actor_p6::iron_sights(e, crate::word_as(this))) != 0;
        let toca = match ajustes.cuando {
            Cuando::Siempre => true,
            Cuando::ConLaMira => en_la_mira,
            Cuando::SinLaMira => !en_la_mira,
        };
        return Arma {
            con_mira: !de_golpe && tiene_mira(e, proceso, arma),
            en_la_mira: en_tercera || mira_visible || en_la_mira && ajustes.mira_vista,
            quieta: de_golpe || !toca,
            guardada: proceso == 0 || !e.vcall(proceso, 0x454, &args![]).bool(),
            invertida: e.mem.u8(INVERTIR_Y) != 0,
            ..Arma::default()
        };
    }
    Arma {
        con_mira: !de_golpe && tiene_mira(e, proceso, arma),
        // En tercera persona tampoco se ve el arma de la mano: también se mueve la vista.
        en_la_mira: mira_visible || en_tercera,
        de_golpe,
        una_mano,
        dos_manos: de_golpe && clase == DOS_MANOS,
        otra_libre: una_mano || PISTOLAS.contains(&clase) || DE_TIRAR.contains(&clase),
        // Con «Lanzar con movimiento» apagado se tira como siempre.
        arrojadiza: DE_TIRAR.contains(&clase) && ajustes.lanzar,
        suelta: de_golpe && clase <= DOS_MANOS && !en_tercera,
        guardada: proceso == 0 || !e.vcall(proceso, 0x454, &args![]).bool(),
        invertida: e.mem.u8(INVERTIR_Y) != 0,
        quieta: false,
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
    let mano = if suelto { diestra_suelta(mano).hacia } else { mano };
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

/// La derecha suelta en este cuadro, sin saltos.
fn diestra_suelta(hacia: Angulos) -> Pose {
    let mano = Pose { hacia, avance: gestos::avance()[0], ladeo: gestos::ladeo()[0] };
    seguir(0, mano)
}

/// Sin «Ver ir y volver el golpe», el brazo queda donde está la mano.
fn seguir(cual: usize, mano: Pose) -> Pose {
    if !mando_mano::opciones::vigentes().golpe_visible {
        return mano;
    }
    seguidos()[cual].paso(mano, Instant::now())
}

/// Desde ahora `hueso` se dibuja corrido.
fn correr(cual: usize, hueso: u32, cuanto: Vec3) {
    for (lugar, eje) in CORRIDO[cual].iter().zip(cuanto) {
        lugar.store(eje.to_bits(), Relaxed);
    }
    HUESO[cual].store(hueso, Relaxed);
}

/// Adelanta un brazo suelto hacia donde apunta su mano.
fn adelantar(e: &Engine, cual: usize, miembro: Option<&Miembro>, hacia: Angulos, cuanto: f32) {
    match miembro.filter(|_| cuanto != 0.0) {
        Some(miembro) => {
            let adelante = leer(e, miembro.vista + 0x68).map(|f| f[1]);
            correr(cual, miembro.hueso, mando_mano::desviar(adelante, hacia).map(|eje| eje * cuanto));
        }
        None => HUESO[cual].store(0, Relaxed),
    }
}

/// Un brazo de primera persona, buscado una sola vez por cuadro.
struct Miembro {
    vista: u32,
    hueso: u32,
    /// El objeto que le suma un giro al brazo.
    mezcla: u32,
    /// 0 si el esqueleto no la tiene.
    mano: u32,
}

fn miembro(e: &mut Engine, this: Ptr<PlayerCharacter>, cual: usize) -> Option<Miembro> {
    let (brazo, mano) = if cual == DERECHO {
        (BRAZO_DERECHO, MANO_DERECHA)
    } else {
        (BRAZO_IZQUIERDO, MANO_IZQUIERDA)
    };
    let vista = primera_persona(e, this);
    let hueso = buscar(e, vista, brazo);
    let mezcla = mezcla_de(e, hueso, true)?;
    let mano = buscar(e, vista, mano);
    Some(Miembro { vista, hueso, mezcla, mano })
}

/// Un brazo que se estira y se dobla: a dónde va su mano.
struct Alcance {
    /// Lo que la mano avanza hacia donde apunta.
    hacia: Angulos,
    avance: f32,
    /// Lo agarrado, en el mundo, y qué parte del camino hasta ahí lleva hecha la mano.
    agarrado: Option<(Vec3, f32)>,
    ladeo: f32,
}

/// Lleva la mano a su lugar doblando el codo, a partir de `giro`, el que el brazo ya tenía. `false` si el
/// esqueleto no es el de siempre: entonces se adelanta el brazo entero.
fn estirar(
    e: &mut Engine,
    cual: usize,
    miembro: &Miembro,
    giro: Option<Mat3>,
    alcance: &Alcance,
) -> bool {
    let &Miembro { vista, hueso, mezcla, mano } = miembro;
    let codo = buscar(e, vista, if cual == DERECHO { ANTEBRAZO_DERECHO } else { ANTEBRAZO_IZQUIERDO });
    let padre = e.mem.u32(hueso + 0x18);
    if mano == 0
        || codo == 0
        || padre == 0
        || e.mem.u32(mano + 0x18) != codo
        || e.mem.u32(codo + 0x18) != hueso
    {
        return false;
    }
    let Some(mezcla_del_codo) = mezcla_de(e, codo, true) else {
        return false;
    };
    let superior = mando_mano::producto(leer(e, padre + 0x68), leer(e, hueso + 0x34));
    let quieto = Brazo {
        // Sin lo que se corrió en el cuadro anterior.
        hombro: resta(lugar_de(e, hueso), corrido(hueso).unwrap_or_default()),
        superior: giro.map_or(superior, |giro| mando_mano::producto(superior, giro)),
        codo: lugar_local(e, codo),
        antebrazo: leer(e, codo + 0x34),
        mano: lugar_local(e, mano),
    };
    let adelante = mando_mano::desviar(leer(e, vista + 0x68).map(|f| f[1]), alcance.hacia);
    let puesta = quieto.lugar();
    let avanzada: Vec3 = std::array::from_fn(|i| puesta[i] + adelante[i] * alcance.avance);
    let lugar = alcance.agarrado.map_or(avanzada, |(agarrado, parte)| {
        std::array::from_fn(|i| avanzada[i] + (agarrado[i] - avanzada[i]) * parte)
    });
    let mut ejes = EJES.lock().unwrap_or_else(|v| v.into_inner());
    let eje = &mut ejes[cual - DERECHO];
    let Some(estirado) = quieto.estirar(lugar, alcance.ladeo, *eje) else {
        return false;
    };
    *eje = Some(estirado.eje);
    drop(ejes);
    let giro = giro.map_or(estirado.superior, |giro| mando_mano::producto(giro, estirado.superior));
    poner_giro(e, mezcla, Some(giro));
    poner_giro(e, mezcla_del_codo, Some(estirado.antebrazo));
    correr(cual, hueso, estirado.corrido);
    true
}

/// Deja un hueso como lo pone el juego. Si no se le había agregado nada, no hay nada que sacar.
fn soltar_hueso(e: &mut Engine, raiz: u32, nombre: &[u8]) {
    let hueso = buscar(e, raiz, nombre);
    if let Some(mezcla) = mezcla_de(e, hueso, false) {
        poner(e, mezcla, IDENTITY_MATRIX);
    }
}

/// Dónde va la mano que lleva algo: desde el ojo y en los ejes de la vista. `None` si no lleva nada.
fn lo_agarrado(e: &mut Engine, this: Ptr<PlayerCharacter>) -> Option<Vec3> {
    let jugador: Ptr<JugadorQueAgarra> = crate::word_as(this);
    if !gestos::agarrando() {
        return None;
    }
    let (lejos, antes, lugar) = match sujeto() {
        Mano::Sujeta { quien, lejos } => (lejos + gestos::avance()[1], HASTA_EL_PECHO, pecho_de(e, quien)),
        _ if e.get(jugador, JugadorQueAgarra::pGrabbedObject).addr() == 0 => return None,
        _ => (e.get(jugador, JugadorQueAgarra::fGrabDistance), ANTES_DEL_CENTRO, punto_de_agarre(e, jugador)),
    };
    let (ojo, vista) = el_ojo_y_la_vista(e, this)?;
    let lugar = lugar
        .map(|lugar| mando_mano::traer(vista, resta(lugar, ojo)))
        .filter(|v| v[0].hypot(v[1]).hypot(v[2]) <= lejos + SE_QUEDO)
        .unwrap_or([0.0, lejos, 0.0]);
    let angulos = [JugadorQueAgarra::f1stPersonFOV, JugadorQueAgarra::fWorldFOV].map(|cual| e.get(jugador, cual));
    brazo::sobre_lo_agarrado(lugar, antes, angulos)
}

/// De dónde tira el juego de lo agarrado, en el mundo: el resorte guarda el cuerpo y el punto en sus ejes. Un
/// cadáver cuelga de ahí. `None` si no lo lleva con un resorte.
fn punto_de_agarre(e: &Engine, jugador: Ptr<JugadorQueAgarra>) -> Option<Vec3> {
    let seguir = |en: u32| Some(e.mem.u32(en)).filter(|&otro| otro != 0);
    let resorte = seguir(jugador.at(JugadorQueAgarra::spGrabSpring).addr())?;
    let accion = seguir(resorte + 8)?;
    let cuerpo = seguir(accion + 0x18)?;
    let vector = |en: u32| -> Vec3 { [0u32, 4, 8].map(|i| e.mem.f32(en + i)) };
    let (propio, centro) = (vector(accion + 0x20), vector(cuerpo + 0x120));
    // La física guarda la rotación por columnas.
    let ejes = [0xf0u32, 0x100, 0x110].map(|i| vector(cuerpo + i));
    let escala = e.global::<f32>(ESCALA_DE_LA_FISICA);
    Some(std::array::from_fn(|i| {
        let girado: f32 = (0..3).map(|eje| ejes[eje][i] * propio[eje]).sum();
        (girado + centro[i]) * escala
    }))
}

/// Dónde está ahora el pecho de la persona sujeta.
fn pecho_de(e: &mut Engine, quien: u32) -> Option<Vec3> {
    let otro = typed_call!(
        crate::forms::FAMILY,
        0x0048_39c0,
        crate::forms::tesform::form_by_id(e, quien)
    );
    if otro == 0 {
        return None;
    }
    let cuerpo = e.vcall(otro, 0x1d0, &args![]).u32();
    let pecho = buscar(e, cuerpo, HUESO_DEL_ARMA);
    (pecho != 0).then(|| lugar_de(e, pecho))
}

fn el_ojo_y_la_vista(e: &mut Engine, this: Ptr<PlayerCharacter>) -> Option<(Vec3, Mat3)> {
    let vista = primera_persona(e, this);
    let ojo = buscar(e, vista, OJO);
    (ojo != 0).then(|| (lugar_de(e, ojo), leer(e, vista + 0x68)))
}

/// El lugar en el mundo al que va la mano y cuánto del camino lleva. Al soltar vuelve desde el último.
fn hacia_lo_agarrado(
    e: &mut Engine,
    this: Ptr<PlayerCharacter>,
    lugar: Option<Vec3>,
) -> Option<(Vec3, f32)> {
    let (lugar, parte) = llegada().paso(lugar, Instant::now())?;
    let (ojo, vista) = el_ojo_y_la_vista(e, this)?;
    let desde_el_ojo = mando_mano::llevar(vista, lugar);
    Some((std::array::from_fn(|i| ojo[i] + desde_el_ojo[i]), parte))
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
    if !mando_mano::activa() {
        return;
    }
    if arma.guardada {
        solo_la_izquierda(e, this);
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
    let estira = mando_mano::opciones::vigentes().estirar;
    let mut codos = [false; 2];
    let lugar = lo_agarrado(e, this);
    let agarrado = if estira {
        hacia_lo_agarrado(e, this, lugar)
    } else {
        *llegada() = Llegada::NADA;
        None
    };
    let diestra = if suelto {
        diestra_suelta(mando_mano::mano().unwrap_or(derecha))
    } else {
        *seguidos() = [Seguido::QUIETO; 2];
        Pose::default()
    };
    let (ladeo, avance) = (diestra.ladeo, diestra.avance);
    // Agarrando algo, lo que se acerca o se aleja es lo agarrado.
    let punio = mando_mano::izquierda().filter(|_| !gestos::agarrando());
    let mut zurda = Pose {
        hacia: izquierda.unwrap_or_default(),
        avance: if suelto && punio.is_some() { gestos::avance()[1] } else { 0.0 },
        ladeo: gestos::ladeo()[1],
    };
    if suelto {
        zurda = seguir(1, zurda);
    }
    let izquierda = izquierda.map(|_| zurda.hacia);
    let punio = punio.map(|hacia| if suelto { zurda.hacia } else { hacia });
    let avance_izquierdo = punio.map_or(0.0, |_| zurda.avance);
    let mut izquierdo = None;
    if izquierda.is_some() || antes.brazo || agarrado.is_some() {
        izquierdo = miembro(e, this, IZQUIERDO);
    }
    if let Some(miembro) = &izquierdo {
        let giro = giro_del_otro_brazo(e, miembro, antes.arma, derecha, izquierda, arma.una_mano);
        let alcance = Alcance {
            hacia: punio.unwrap_or_default(),
            avance: avance_izquierdo,
            agarrado,
            ladeo: zurda.ladeo,
        };
        // Al soltar, la mano vuelve de a poco aunque el arma no deje el brazo libre.
        let llega = agarrado.is_some() || (giro.is_some() && avance_izquierdo != 0.0);
        codos[1] = estira && llega && estirar(e, IZQUIERDO, miembro, giro, &alcance);
        if !codos[1] {
            ladear_el_otro_brazo(e, miembro, giro, zurda.ladeo);
        }
    }
    let derecho = ladeo != 0.0 || avance != 0.0;
    let mut diestro = None;
    if derecho || antes.derecho {
        diestro = miembro(e, this, DERECHO);
    }
    if let Some(miembro) = &diestro {
        let alcance = Alcance { hacia: derecha, avance, agarrado: None, ladeo };
        codos[0] = estira && avance != 0.0 && estirar(e, DERECHO, miembro, None, &alcance);
        if !codos[0] {
            let giro = ladeo_del_brazo(e, miembro, ladeo);
            poner_giro(e, miembro.mezcla, giro);
        }
    }
    if !codos[0] {
        adelantar(e, DERECHO, diestro.as_ref(), derecha, avance);
    }
    if !codos[1] {
        adelantar(e, IZQUIERDO, izquierdo.as_ref(), punio.unwrap_or_default(), avance_izquierdo);
    }
    for (i, nombre) in [ANTEBRAZO_DERECHO, ANTEBRAZO_IZQUIERDO].into_iter().enumerate() {
        if antes.codos[i] && !codos[i] {
            let raiz = primera_persona(e, this);
            soltar_hueso(e, raiz, nombre);
            EJES.lock().unwrap_or_else(|v| v.into_inner())[i] = None;
        }
    }
    let brazo = izquierda.is_some() || codos[1];
    let dedos = cerrar_la_mano(e, this, lugar.is_some(), antes.dedos);
    recortar(e, this, codos[1] && agarrado.is_some());
    let punta = poner_de_punta(e, this, arma, derecha, antes.punta);
    anotar(Puesto { arma: Some(derecha), brazo, derecho, codos, dedos, punta });
}

/// Gira la mano derecha, con el arma que lleva, hacia donde apunta. Dice si quedó girada.
fn poner_de_punta(e: &mut Engine, this: Ptr<PlayerCharacter>, arma: Arma, hacia: Angulos, antes: bool) -> bool {
    let parte = if arma.una_mano && arma.suelta { gestos::punta() } else { 0.0 };
    if parte <= 0.0 && !antes {
        return false;
    }
    let vista = primera_persona(e, this);
    let mano = buscar(e, vista, MANO_DERECHA);
    let giro = if parte > 0.0 { giro_de_la_punta(e, vista, mano, hacia, parte) } else { None };
    if giro.is_some() || antes {
        if let Some(mezcla) = mezcla_de(e, mano, giro.is_some()) {
            poner_giro(e, mezcla, giro);
            return giro.is_some();
        }
    }
    false
}

fn giro_de_la_punta(e: &mut Engine, vista: u32, mano: u32, hacia: Angulos, parte: f32) -> Option<Mat3> {
    let padre = if mano != 0 { e.mem.u32(mano + 0x18) } else { 0 };
    if padre == 0 {
        return None;
    }
    let arma = buscar(e, vista, NODO_DEL_ARMA);
    let (centro, _) = esfera(e, arma)?;
    // El arma cuelga de la mano: vista desde ella sale siempre para el mismo lado, esté girada o no.
    let hoja = mando_mano::traer(leer(e, mano + 0x68), resta(centro, lugar_de(e, mano)));
    let sin_girar = mando_mano::producto(leer(e, padre + 0x68), leer(e, mano + 0x34));
    let adelante = mando_mano::desviar(leer(e, vista + 0x68).map(|f| f[1]), hacia);
    punta::giro(sin_girar, hoja, adelante, parte)
}

/// Con el arma guardada el juego mueve los brazos solo: se le cambia nada más que la mano que lleva algo.
fn solo_la_izquierda(e: &mut Engine, this: Ptr<PlayerCharacter>) {
    let antes = puesto();
    if antes.arma.is_some() || antes.derecho || antes.codos[0] || antes.punta {
        soltar(e, this);
    }
    let lugar = lo_agarrado(e, this).filter(|_| mando_mano::opciones::vigentes().estirar);
    let mut estirado = false;
    if let Some(agarrado) = hacia_lo_agarrado(e, this, lugar) {
        if let Some(miembro) = miembro(e, this, IZQUIERDO) {
            let ladeo = gestos::ladeo()[1];
            let alcance = Alcance { hacia: [0.0; 2], avance: 0.0, agarrado: Some(agarrado), ladeo };
            estirado = estirar(e, IZQUIERDO, &miembro, None, &alcance);
        }
    }
    if !estirado {
        soltar(e, this);
        return;
    }
    let dedos = cerrar_la_mano(e, this, lugar.is_some(), puesto().dedos);
    recortar(e, this, true);
    anotar(Puesto { brazo: true, codos: [false, true], dedos, ..Puesto::default() });
}

/// Cierra los dedos de la izquierda mientras agarra, y los abre de a poco al soltar. Dice si quedó algo puesto.
fn cerrar_la_mano(e: &mut Engine, this: Ptr<PlayerCharacter>, lleva: bool, antes: bool) -> bool {
    let cierra = gestos::agarrando() && mando_mano::opciones::vigentes().cerrar_mano;
    let cierre = CIERRE
        .lock()
        .unwrap_or_else(|v| v.into_inner())
        .paso(cierra, lleva, Instant::now());
    let raiz = primera_persona(e, this);
    if cierre <= 0.0 {
        if antes {
            abrir_los_dedos(e, raiz);
        }
        return false;
    }
    for (nombre, cerrado) in dedos::IZQUIERDOS {
        let hueso = buscar(e, raiz, nombre);
        if let Some(mezcla) = mezcla_de(e, hueso, true) {
            let giro = dedos::doblar(leer(e, hueso + 0x34), cerrado, cierre);
            poner_giro(e, mezcla, Some(giro));
        }
    }
    true
}

fn abrir_los_dedos(e: &mut Engine, raiz: u32) {
    for (nombre, _) in dedos::IZQUIERDOS {
        soltar_hueso(e, raiz, nombre);
    }
}

/// Le dice al dibujo qué huesos no van, según «Brazos a la vista». `estirado`: la izquierda llega a lo agarrado.
fn recortar(e: &mut Engine, this: Ptr<PlayerCharacter>, estirado: bool) {
    let modo = mando_mano::opciones::vigentes().recortar;
    if modo != recorte::ENTEROS && !recorte::anotado() {
        let raiz = primera_persona(e, this);
        let nodos = recorte::HUESOS.map(|(nombre, _)| buscar(e, raiz, nombre));
        let manos = [MANO_DERECHA, MANO_IZQUIERDA].map(|nombre| buscar(e, raiz, nombre));
        recorte::publicar(nodos, manos);
    }
    recorte::prender(modo, estirado);
}

/// El giro propio del brazo para que su mano se ladee sin cambiar de lugar.
fn ladeo_del_brazo(e: &Engine, miembro: &Miembro, ladeo: f32) -> Option<Mat3> {
    let &Miembro { hueso, mano, .. } = miembro;
    if ladeo == 0.0 || mano == 0 {
        return None;
    }
    let a_la_mano = resta(lugar_de(e, mano), lugar_de(e, hueso));
    mando_mano::ladeo_del_brazo(leer(e, hueso + 0x68), a_la_mano, ladeo)
}

/// El giro que lleva el brazo izquierdo hacia donde apunta su mano.
fn giro_del_otro_brazo(
    e: &mut Engine,
    miembro: &Miembro,
    puesta: Option<Angulos>,
    derecha: Angulos,
    izquierda: Option<Angulos>,
    libre: bool,
) -> Option<Mat3> {
    let izquierda = izquierda?;
    let padre = e.mem.u32(miembro.hueso + 0x18);
    if padre == 0 {
        return None;
    }
    if libre {
        return brazo_libre(e, miembro, padre, izquierda);
    }
    mando_mano::rotacion_del_otro_brazo(
        leer(e, miembro.vista + 0x68),
        leer(e, padre + 0x68),
        leer(e, miembro.hueso + 0x34),
        puesta.unwrap_or_default(),
        derecha,
        izquierda,
    )
}

fn ladear_el_otro_brazo(e: &mut Engine, miembro: &Miembro, giro: Option<Mat3>, ladeo: f32) {
    // El ladeo va en los ejes del brazo, así que se suma después de apuntarlo.
    let ladeo = ladeo_del_brazo(e, miembro, ladeo);
    let giro = giro.map(|giro| ladeo.map_or(giro, |ladeo| mando_mano::producto(giro, ladeo)));
    poner_giro(e, miembro.mezcla, giro);
}

/// El brazo izquierdo cuando la mano no sostiene nada: a la vista y siguiendo al mando.
fn brazo_libre(e: &mut Engine, miembro: &Miembro, padre: u32, izquierda: Angulos) -> Option<Mat3> {
    let &Miembro { vista, hueso, mano, .. } = miembro;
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
    let antes = puesto();
    let raiz = primera_persona(e, this);
    let puestos = [
        (antes.arma.is_some(), HUESO_DEL_ARMA),
        (antes.brazo, BRAZO_IZQUIERDO),
        (antes.derecho, BRAZO_DERECHO),
        (antes.codos[0], ANTEBRAZO_DERECHO),
        (antes.codos[1], ANTEBRAZO_IZQUIERDO),
        (antes.punta, MANO_DERECHA),
    ];
    for (si, nombre) in puestos {
        if si {
            soltar_hueso(e, raiz, nombre);
        }
    }
    if antes.dedos {
        abrir_los_dedos(e, raiz);
    }
    olvidar();
}

/// Nada puesto y ningún movimiento a medias.
fn olvidar() {
    for hueso in &HUESO {
        hueso.store(0, Relaxed);
    }
    mando_mano::aplicar(None);
    *llegada() = Llegada::NADA;
    *EJES.lock().unwrap_or_else(|v| v.into_inner()) = [None; 2];
    *CIERRE.lock().unwrap_or_else(|v| v.into_inner()) = Cierre::ABIERTA;
    *seguidos() = [Seguido::QUIETO; 2];
    recorte::prender(recorte::ENTEROS, false);
    anotar(Puesto::default());
}

/// Al cargar, los brazos son otros: lo anotado era de los de antes. Si el juego guardó éstos y los vuelve a
/// usar, pueden traer un giro nuestro.
fn mirar_el_esqueleto(e: &mut Engine, this: Ptr<PlayerCharacter>) {
    let raiz = primera_persona(e, this);
    if RAIZ.swap(raiz, Relaxed) == raiz {
        return;
    }
    let huesos =
        [HUESO_DEL_ARMA, BRAZO_IZQUIERDO, BRAZO_DERECHO, ANTEBRAZO_DERECHO, ANTEBRAZO_IZQUIERDO, MANO_DERECHA];
    for nombre in huesos {
        soltar_hueso(e, raiz, nombre);
    }
    abrir_los_dedos(e, raiz);
    recorte::borrar();
    olvidar();
}

/// Lo que hay que correr `hueso` en el mundo, si es el que lleva el arma o un brazo suelto.
pub fn corrido(hueso: u32) -> Option<[f32; 3]> {
    let cual = HUESO.iter().position(|h| hueso != 0 && h.load(Relaxed) == hueso)?;
    Some([0, 1, 2].map(|i| f32::from_bits(CORRIDO[cual][i].load(Relaxed))))
}

pub(super) fn primera_persona(e: &mut Engine, this: Ptr<PlayerCharacter>) -> u32 {
    typed_call!(
        FAMILY,
        0x0095_0bb0,
        super::actor_update::player_3d(e, crate::word_as(this), 1u8)
    )
}

pub(super) fn buscar(e: &mut Engine, raiz: u32, nombre: &[u8]) -> u32 {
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

pub(super) fn lugar_de(e: &Engine, nodo: u32) -> Vec3 {
    [0u32, 4, 8].map(|i| e.mem.f32(nodo + 0x8c + i))
}

/// Un hueso visto desde su padre.
fn lugar_local(e: &Engine, nodo: u32) -> Vec3 {
    [0u32, 4, 8].map(|i| e.mem.f32(nodo + 0x58 + i))
}

fn resta(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] - b[i])
}

/// El hueso de primera persona y el objeto que le suma un giro, que se le agrega si no tiene ninguno.
fn hueso_con_mezcla(e: &mut Engine, this: Ptr<PlayerCharacter>, nombre: &[u8]) -> Option<(u32, u32)> {
    let raiz = primera_persona(e, this);
    let hueso = buscar(e, raiz, nombre);
    Some((hueso, mezcla_de(e, hueso, true)?))
}

/// El objeto que le suma un giro a `hueso`. Si no tiene ninguno, con `agregar` se le pone.
fn mezcla_de(e: &mut Engine, hueso: u32, agregar: bool) -> Option<u32> {
    if hueso == 0 {
        return None;
    }
    if agregar && choque(e, hueso) == 0 {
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
    (mezcla != 0).then_some(mezcla)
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

pub(super) fn leer(e: &Engine, en: u32) -> Mat3 {
    let fila = |f: u32| [0u32, 4, 8].map(|c| e.mem.f32(en + 12 * f + c));
    [fila(0), fila(1), fila(2)]
}

fn escribir(e: &mut Engine, en: u32, m: Mat3) {
    for (i, valor) in (0u32..).zip(m.into_iter().flatten()) {
        e.mem.set_f32(en + 4 * i, valor);
    }
}
