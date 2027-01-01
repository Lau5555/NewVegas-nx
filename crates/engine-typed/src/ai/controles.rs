//! Los botones de la rueda de objetos y de correr (`mando_mano::controles`): lo que hacen las flechas y la velocidad
//! del jugador. No es del juego original y con las opciones apagadas no toca nada.
use super::atajos::{cuantos, la_misma, lista_en_mano, mirar_inventario, poner, se_puede, CONTROLES, NOMBRE};
use super::manos::{arma_en_uso, cambiar_municion_o_guardar, curarse, salud_de, tipo, DE_TIRAR};
use super::playercharacter_p3::PlayerCharacter;
use super::FAMILY;
use crate::game_update::controls::{gamepad_state, mando_apretado};
use engine_core::ptr::Ptr;
use engine_core::{args, typed_call, Engine};
use mando_mano::atajos;
use mando_mano::controles::{self, Anterior, Carrera, Controles, Cuadro};
use mando_mano::maneras::{self, Funda};
use mando_mano::opciones::{self, Flecha};
use mando_mano::rueda;
use std::sync::{Mutex, PoisonError};

const JUGADOR: u32 = 0x011d_ea3c;
const MANDO_ACTIVO: u32 = 0x011f_35c8;
/// Los controles del juego.
const ATACAR: i32 = 4;
const ACTIVAR: i32 = 5;
const APUNTAR: i32 = 6;
const RECARGA: i32 = 7;
const CAMARA: i32 = 0xd;
const MUNICION: i32 = 0x12;
/// La cruceta en `gamepad_state`: izquierda, derecha y abajo; y el lugar de cada una en la rueda del juego.
const FLECHAS: [i32; 3] = [5, 4, 2];
const LUGARES: [u8; 3] = [3, 4, 6];
/// La palanca izquierda, para los cuatro lados.
const PALANCA: [i32; 4] = [0x13, 0x14, 0x16, 0x17];
/// Los puntos de acción, y quien los tiene.
const PUNTOS: u32 = 0xc;
const VALORES: u32 = 0xa4;
/// En las banderas del movimiento: corre; agachado o nadando.
const CORRE: u32 = 0x200;
const NO_CORRE: u32 = 0xc00;
const SEGUNDOS_DEL_AVISO: f32 = 2.0;

struct Estado {
    controles: Controles,
    carrera: Carrera,
    anterior: Anterior,
    /// De las dos últimas armas: la ficha, y cuál de las iguales era, con su salud.
    armas: [(u32, u32, f32); 2],
    /// La última de cada funda, igual: la corta de la cadera y la larga del hombro.
    fundas: [(u32, u32, f32); 2],
    /// Por cuánto se corre, en el cuadro anterior.
    rapidez: Option<f32>,
}

static ESTADO: Mutex<Estado> = Mutex::new(Estado {
    controles: Controles::nuevos(),
    carrera: Carrera::nueva(),
    anterior: Anterior::nueva(),
    armas: [(0, 0, 0.0); 2],
    fundas: [(0, 0, 0.0); 2],
    rapidez: None,
});

fn arma_afuera(e: &mut Engine, jugador: u32) -> bool {
    typed_call!(FAMILY, 0x008a_6970, super::actor_packages::is_weapon_out(e, Ptr::new(jugador))) != 0
}

fn quieto(e: &mut Engine, jugador: u32) -> bool {
    typed_call!(FAMILY, 0x008a_7570, super::actor_steps::anim_action(e, Ptr::new(jugador))) == -1
}

/// Recuerda el arma en la mano y la de antes.
fn recordar(e: &mut Engine, s: &mut Estado, jugador: u32, en_mano: u32) {
    if en_mano == 0 || atajos_en_camino() {
        return;
    }
    s.anterior.ver(en_mano);
    if s.armas[0].0 != en_mano {
        s.armas[1] = s.armas[0];
    }
    let lista = lista_en_mano(e, jugador);
    let salud = if lista != 0 { salud_de(e, lista) } else { 0.0 };
    s.armas[0] = (en_mano, lista, salud);
}

fn atajos_en_camino() -> bool {
    super::atajos::tirando()
}

/// El otro arrojable: con la granada rápida, el que se va a tirar; sin ella, a la mano.
fn otro_arrojable(e: &mut Engine, jugador: u32, en_mano: u32) {
    mirar_inventario(e, jugador);
    let opciones = opciones::vigentes();
    let ficha = if opciones.granada {
        controles::otro_arrojable(opciones.arrojable)
    } else if en_mano != 0 && DE_TIRAR.contains(&tipo(e, en_mano)) {
        controles::otro_arrojable(en_mano)
    } else {
        atajos::cual(0)
    };
    if ficha == 0 {
        return;
    }
    if !opciones.granada {
        if ficha != en_mano && quieto(e, jugador) {
            poner(e, jugador, ficha, 0, false);
        }
        return;
    }
    opciones::cambiar_ajustes(|a| a.arrojable = ficha);
    let nombre = e.mem.u32(ficha + NOMBRE);
    if nombre != 0 {
        e.call(0x0070_52f0, &args![nombre, 0u32, 0x0104_9638u32, 0u32, SEGUNDOS_DEL_AVISO, 0u32]);
    }
}

fn usar_flecha(e: &mut Engine, s: &Estado, this: Ptr<PlayerCharacter>, cual: usize, en_mano: u32) {
    let jugador = this.addr();
    match opciones::vigentes().flechas[cual] {
        Flecha::Nada => {}
        Flecha::Acceso => rueda::pedir_acceso(LUGARES[cual]),
        Flecha::Estimulante => curarse(e, this),
        Flecha::Pipboy => controles::PIPBOY.dar(),
        Flecha::Linterna => controles::LINTERNA.dar(),
        Flecha::Municion => cambiar_municion_o_guardar(e, this, false),
        Flecha::Guardar => cambiar_municion_o_guardar(e, this, true),
        // Con una granada en camino, el arma la devuelve ella.
        Flecha::Anterior | Flecha::Arrojable if atajos_en_camino() => {}
        Flecha::Arrojable => otro_arrojable(e, jugador, en_mano),
        Flecha::Anterior => {
            let ficha = s.anterior.cual(en_mano);
            if ficha == 0 || !quieto(e, jugador) || cuantos(e, jugador, ficha) <= 0 {
                return;
            }
            let (_, lista, salud) = s.armas.into_iter().find(|a| a.0 == ficha).unwrap_or((0, 0, 0.0));
            let lista = la_misma(e, jugador, ficha, lista, salud);
            poner(e, jugador, ficha, lista, false);
        }
    }
}

/// Si el jugador va corriendo, de pie, sin apuntar ni atacar.
fn puede_correr(e: &mut Engine, this: Ptr<PlayerCharacter>, mando: u32) -> bool {
    let banderas =
        typed_call!(FAMILY, 0x0088_46e0, super::actor_frame::mover_flags(e, crate::word_as(this)));
    banderas & CORRE != 0
        && banderas & NO_CORRE == 0
        && super::actor_p6::iron_sights(e, Ptr::new(this.addr())) == 0
        && !e.vcall(this.addr(), 0x358, &args![]).bool()
        && !mando_apretado(e, mando, ATACAR)
        && !mando_apretado(e, mando, APUNTAR)
}

fn correr(e: &mut Engine, s: &mut Estado, this: Ptr<PlayerCharacter>, mando: u32, pide: bool, segundos: f32) {
    let jugador = this.addr();
    let opciones = opciones::vigentes();
    let puede = pide && puede_correr(e, this, mando);
    // 0x0c: los puntos que quedan. 0x14 es sólo lo gastado: cero con la barra llena.
    let puntos = if puede { e.vcall(jugador + VALORES, 0x0c, &args![PUNTOS]).f64() as f32 } else { 0.0 };
    let (corre, gasta) = s.carrera.paso(segundos, pide, puede, puntos, opciones.gasto());
    if gasta > 0.0 {
        // El de la ficha del jugador, como al atacar: «restaurar» no deja bajar los puntos.
        e.vcall(jugador, 0x3ac, &args![PUNTOS, -gasta, 0u32]);
    }
    let rapidez = corre.then(|| opciones.rapidez());
    if rapidez != s.rapidez {
        s.rapidez = rapidez;
        controles::publicar_rapidez(rapidez);
        // El juego guarda la velocidad hasta que algo la cambia.
        super::actor_p2_speed::clear_cached_speeds(e, Ptr::new(jugador));
    }
}

/// La velocidad de correr de un actor, con la carrera del jugador.
pub(super) fn velocidad(e: &Engine, actor: u32, velocidad: f32) -> f32 {
    match controles::rapidez() {
        Some(r) if actor == e.mem.u32(JUGADOR) => velocidad * r,
        _ => velocidad,
    }
}

/// En qué funda va un arma: los puños no tienen, lo que se tira tampoco.
fn funda_de(clase: i32) -> Option<Funda> {
    match clase {
        1 | 3 | 4 => Some(Funda::Cadera),
        2 | 5..=9 => Some(Funda::Hombro),
        _ => None,
    }
}

/// Recuerda la última arma corta y la última larga, y saca o guarda la de la funda a la que fue la mano.
fn fundas(e: &mut Engine, this: Ptr<PlayerCharacter>) {
    let jugador = this.addr();
    let en_mano = arma_en_uso(e, this);
    let suya = if en_mano == 0 { None } else { funda_de(tipo(e, en_mano)) };
    if let Some(funda) = suya.filter(|_| !atajos_en_camino()) {
        let mut s = ESTADO.lock().unwrap_or_else(PoisonError::into_inner);
        let lugar = &mut s.fundas[funda as usize - 1];
        if lugar.0 != en_mano {
            let lista = lista_en_mano(e, jugador);
            let salud = if lista != 0 { salud_de(e, lista) } else { 0.0 };
            *lugar = (en_mano, lista, salud);
        }
    }
    let Some(pedida) = maneras::tomar_funda() else {
        return;
    };
    if atajos_en_camino() || !se_puede(e, this) || !quieto(e, jugador) {
        return;
    }
    if suya == Some(pedida) {
        // Ya es ésa: la guarda, o la saca.
        cambiar_municion_o_guardar(e, this, true);
        return;
    }
    let (ficha, lista, salud) =
        ESTADO.lock().unwrap_or_else(PoisonError::into_inner).fundas[pedida as usize - 1];
    if ficha == 0 || cuantos(e, jugador, ficha) <= 0 {
        return;
    }
    let lista = la_misma(e, jugador, ficha, lista, salud);
    let afuera = arma_afuera(e, jugador);
    poner(e, jugador, ficha, lista, false);
    if !afuera {
        cambiar_municion_o_guardar(e, this, true);
    }
}

/// El jugador, en cada cuadro.
pub fn cada_cuadro(e: &mut Engine, this: Ptr<PlayerCharacter>, segundos: f32) {
    let volvio = controles::empezar();
    let opciones = opciones::vigentes();
    if opciones.fundas {
        fundas(e, this);
    }
    let mando = e.mem.u32(CONTROLES);
    let con_mando = mando != 0 && e.mem.u8(MANDO_ACTIVO) != 0;
    let (con_rueda, con_correr) = (opciones.rueda && con_mando, opciones.correr && con_mando);
    let mut s = ESTADO.lock().unwrap_or_else(PoisonError::into_inner);
    if !con_rueda && !con_correr {
        s.controles.paso(Cuadro::default());
        rueda::pedir(false, 0, false);
        if s.rapidez.is_some() {
            correr(e, &mut s, this, mando, false, segundos);
        }
        return;
    }
    let jugador = this.addr();
    let en_mano = arma_en_uso(e, this);
    recordar(e, &mut s, jugador, en_mano);
    let cuadro = Cuadro {
        segundos: segundos.max(0.0),
        volvio,
        con_rueda,
        con_correr,
        libre: se_puede(e, this),
        abierta: rueda::abierta(),
        afuera: arma_afuera(e, jugador),
        se_mueve: PALANCA
            .into_iter()
            .any(|lado| typed_call!(crate::game_update::FAMILY, 0x00a2_3e10, gamepad_state(e, mando, lado, 0))),
        activar: mando_apretado(e, mando, ACTIVAR),
        recarga: mando_apretado(e, mando, RECARGA),
        camara: mando_apretado(e, mando, CAMARA),
        arriba: mando_apretado(e, mando, MUNICION),
        flechas: FLECHAS
            .map(|f| typed_call!(crate::game_update::FAMILY, 0x00a2_3e10, gamepad_state(e, mando, f, 0))),
    };
    let salida = s.controles.paso(cuadro);
    rueda::pedir(salida.rueda, salida.categoria, salida.pagina);
    if salida.municion | rueda::tomar_municion() {
        cambiar_municion_o_guardar(e, this, false);
    }
    if let Some(cual) = salida.flecha {
        usar_flecha(e, &s, this, cual, en_mano);
    }
    correr(e, &mut s, this, mando, salida.correr, segundos);
}
