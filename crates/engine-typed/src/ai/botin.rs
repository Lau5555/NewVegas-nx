//! El saqueo rápido (`mando_mano::botin`): lee lo que hay en el contenedor o el cuerpo que se mira y lo saca por
//! el mismo camino que «Sacar todo» del menú del juego. No es del juego original y con la opción apagada no
//! toca nada. Lo que tiene llave, guion propio o vida se abre como siempre.
use super::atajos::{se_puede, CONTROLES};
use super::playercharacter_p3::PlayerCharacter;
use crate::game_update::controls::{botones_del_mando, mascara_de};
use crate::{cell_refs, forms, word_as};
use engine_core::ptr::Ptr;
use engine_core::typed::leaf;
use engine_core::{args, typed_call, Engine};
use mando_mano::botin::{self, Fila, Lista, Orden, Tapa, ABAJO, ABRIENDO, ARRIBA, CERRADA, DERECHA};
use mando_mano::comodidad::{puesta, Opcion};
use std::sync::{Mutex, PoisonError};

const JUGADOR: u32 = 0x011d_ea3c;
/// Los montones de ceniza y de baba: guardan al cuerpo que eran.
const CENIZAS: [u32; 2] = [0x011c_a27c, 0x011c_a280];
const ACTIVAR: i32 = 5;
const RECARGA: i32 = 7;
/// Con recargar en un gatillo, sacar todo va en este botón.
const SIN_BOTON: u32 = 0x4000;
const TIPO: u32 = 4;
const IDENTIDAD: u32 = 0xc;
const CONTENEDOR: u8 = 0x1b;
const ARMA: u8 = 0x28;
const MUNICION: u8 = 0x29;
/// Cada cuánto se vuelve a leer lo que hay, en segundos.
const RELEER: f32 = 0.5;
/// Después de vaciarlo, cuánto se ignora activar para no abrir el menú sin querer.
const VACIADO: f32 = 0.5;

struct Estado {
    lista: Option<Lista>,
    /// El último objetivo mirado, tenga lista o no.
    clave: u32,
    falta: f32,
    vaciado: f32,
    tapa: u32,
    /// El contenedor que quedó abierto.
    abierto: Tapa,
}

static ESTADO: Mutex<Estado> =
    Mutex::new(Estado { lista: None, clave: 0, falta: 0.0, vaciado: 0.0, tapa: 0, abierto: Tapa::ninguna() });

/// El estado sale del candado mientras se llama al juego, que puede volver a entrar acá.
fn con_estado<T>(hacer: impl FnOnce(&mut Estado) -> T) -> T {
    hacer(&mut ESTADO.lock().unwrap_or_else(PoisonError::into_inner))
}

fn mirado(e: &mut Engine) -> u32 {
    typed_call!(crate::interface::FAMILY, 0x0070_3350, crate::interface::interface_cpp::fn_00703350(e))
}

fn base(e: &mut Engine, referencia: u32) -> u32 {
    typed_call!(leaf::FAMILY, 0x007a_f430, leaf::word_at_20(e, referencia))
}

/// De dónde se saca lo de `referencia`; `None`, se abre como siempre.
fn contenedor(e: &mut Engine, referencia: u32) -> Option<u32> {
    let mut de = referencia;
    let mut ficha = base(e, de);
    if ficha == 0 {
        return None;
    }
    if CENIZAS.iter().any(|&g| e.mem.u32(g) == ficha) {
        let extra = cell_refs::object_refr::extra_list(e, de);
        de = typed_call!(
            crate::extra_data::FAMILY,
            0x0041_e310,
            crate::extra_data::links::ash_pile_ref(e, extra)
        );
        if de == 0 {
            return None;
        }
        ficha = base(e, de);
    }
    if cell_refs::object_refr::is_actor(e, de) {
        return e.vcall(de, 0x22c, &args![0u32]).bool().then_some(de);
    }
    if ficha == 0 || e.mem.u8(ficha + TIPO) != CONTENEDOR {
        return None;
    }
    let llave = typed_call!(
        cell_refs::FAMILY,
        0x0056_9160,
        cell_refs::components::tes_object_refr_get_lock(e, Ptr::new(de))
    );
    let cerrado = llave != 0
        && typed_call!(
            forms::FAMILY,
            0x0050_21a0,
            forms::unplaced_a_004::flag_bit_0_at_8(e, Ptr::new(llave))
        );
    let guion =
        typed_call!(cell_refs::FAMILY, 0x0048_26d0, cell_refs::script::form_script(e, ficha));
    (!cerrado && guion == 0).then_some(de)
}

/// El nombre con que se ve en la lista; `None`, el juego no lo muestra.
fn visible(e: &mut Engine, ficha: u32) -> Option<String> {
    if ficha == 0 {
        return None;
    }
    let modelo = typed_call!(forms::FAMILY, 0x0048_0db0, forms::biped::model_of(e, Ptr::new(ficha))).addr();
    if modelo != 0
        && !typed_call!(
            forms::FAMILY,
            0x0048_0d90,
            forms::fields::tes_biped_model_form_get_playable(e, Ptr::new(modelo))
        )
    {
        return None;
    }
    let tipo = e.mem.u8(ficha + TIPO);
    if tipo == ARMA
        && !typed_call!(forms::FAMILY, 0x0047_bcf0, forms::fields::test_bit_7_at_100(e, Ptr::new(ficha)))
    {
        return None;
    }
    if tipo == MUNICION
        && !typed_call!(
            forms::FAMILY,
            0x004c_94d0,
            forms::fields::inventorychanges_test_bit_1_at_ac(e, Ptr::new(ficha))
        )
    {
        return None;
    }
    let texto = typed_call!(
        forms::FAMILY,
        0x0048_2720,
        forms::methods::tes_full_name_get_full_name(e, Ptr::new(ficha))
    )
    .addr();
    leer_texto(e, texto)
}

fn leer_texto(e: &Engine, texto: u32) -> Option<String> {
    (texto != 0).then(|| botin::leido(&e.mem.cstr(texto))).filter(|t| !t.is_empty())
}

/// Las pilas que se ven, con su nombre. Quien las pide las borra ([`borrar`]).
fn pilas(e: &mut Engine, de: u32) -> Vec<(u32, String)> {
    let cambios = typed_call!(
        forms::FAMILY,
        0x004b_f220,
        forms::component_queries::inventory_changes_get_inventory_changes(e, de)
    );
    let mut van = Vec::new();
    if cambios != 0 {
        forms::inventorychanges::for_each_fast_item(e, Ptr::new(cambios), |e, pila| {
            let ficha = e.mem.u32(pila + 8);
            let nombre = if e.mem.i32(pila + 4) > 0 { visible(e, ficha) } else { None };
            match nombre {
                Some(nombre) => van.push((pila, nombre)),
                None => forms::inventory_changes::delete_item_change(e, pila),
            }
            true
        });
    }
    van
}

fn borrar(e: &mut Engine, van: Vec<(u32, String)>) {
    for (pila, _) in van {
        forms::inventory_changes::delete_item_change(e, pila);
    }
}

fn leer(e: &mut Engine, de: u32) -> Vec<Fila> {
    let van = pilas(e, de);
    let mut filas: Vec<Fila> = Vec::new();
    for (pila, nombre) in &van {
        let (cantidad, ficha) = (e.mem.i32(pila + 4), e.mem.u32(pila + 8));
        match filas.iter_mut().find(|f| f.ficha == ficha) {
            Some(f) => f.cantidad = f.cantidad.saturating_add(cantidad),
            None => filas.push(Fila { ficha, nombre: nombre.clone(), cantidad }),
        }
    }
    borrar(e, van);
    filas
}

/// El dueño al que se le roba; 0, nadie: es del jugador, no es de nadie o es un cuerpo.
fn robado_a(e: &mut Engine, de: u32, jugador: u32) -> u32 {
    if cell_refs::object_refr::is_actor(e, de) {
        return 0;
    }
    let dueno =
        typed_call!(cell_refs::FAMILY, 0x0056_7790, cell_refs::refr_ownership::owner(e, word_as(de)));
    let suyo = dueno == 0
        || typed_call!(
            cell_refs::FAMILY,
            0x0057_85e0,
            cell_refs::scene_effects::tes_object_refr_is_an_owner(e, word_as(de), word_as(jugador), word_as(1u32))
        );
    if suyo { 0 } else { dueno }
}

/// Saca las pilas de `ficha`, o todas con `None`, como «Sacar todo» del menú (`0075 e0b0` y su vecina).
fn sacar(e: &mut Engine, de: u32, ficha: Option<u32>) {
    let jugador = e.mem.u32(JUGADOR);
    if jugador == 0 {
        return;
    }
    let dueno = robado_a(e, de, jugador);
    let van = pilas(e, de);
    let (mut valor, mut sono) = (0.0f32, false);
    for &(pila, _) in &van {
        let (cantidad, cual) = (e.mem.i32(pila + 4), e.mem.u32(pila + 8));
        if ficha.is_some_and(|f| f != cual) {
            continue;
        }
        if dueno != 0 {
            let uno: f32 = typed_call!(
                forms::FAMILY,
                0x004b_d400,
                forms::inventory_updates::item_change_get_item_value(e, Ptr::new(pila))
            );
            valor += uno * cantidad as f32;
        }
        if !sono {
            sono = true;
            typed_call!(
                crate::ai::FAMILY,
                0x008a_ded0,
                super::actor_melee::play_pickup_sound(e, Ptr::new(jugador), Ptr::new(cual), 1u8, 0u8)
            );
        }
        mudar(e, de, jugador, pila, dueno != 0);
    }
    borrar(e, van);
    if dueno != 0 && valor > 0.0 {
        typed_call!(
            crate::ai::FAMILY,
            0x008b_fa40,
            super::actor_p7::steal_alarm(e, Ptr::new(jugador), Ptr::new(de), 0u32, 0u32, valor as u32, dueno)
        );
    }
    mostrar_cartel(e);
}

/// Vuelve a armar el cartel del juego sobre lo que se mira.
fn mostrar_cartel(e: &mut Engine) {
    typed_call!(
        crate::interface::FAMILY,
        0x0077_8b10,
        crate::interface::operations::hud_main_menu_refresh_info_for_ref(e)
    );
}

fn mudar(e: &mut Engine, de: u32, jugador: u32, pila: u32, robo: bool) {
    let nodo = e.mem.u32(pila);
    let extra = if nodo == 0 { 0 } else { e.mem.u32(nodo) };
    if extra != 0 {
        // Lo que era una referencia del mundo vuelve a serlo.
        let era = typed_call!(
            crate::extra_data::FAMILY,
            0x0041_de00,
            crate::extra_data::links::item_dropper(e, extra)
        );
        if era != 0
            && !typed_call!(leaf::FAMILY, 0x0044_0da0, leaf::form_flag_800(e, era))
            && !typed_call!(leaf::FAMILY, 0x0044_0d80, leaf::form_flag_20(e, era))
        {
            e.vcall(jugador, 0x3d0, &args![era, 1u32, 0u32]);
            return;
        }
    }
    let (cantidad, ficha) = (e.mem.u32(pila + 4), e.mem.u32(pila + 8));
    e.vcall(
        de,
        0x17c,
        &args![ficha, extra, cantidad, u32::from(robo), 0u32, jugador, 0u32, 0u32, 1u32, 0u32],
    );
}

fn armar(e: &mut Engine, clave: u32, apretados: u32) -> Option<Lista> {
    let de = contenedor(e, clave)?;
    let filas = leer(e, de);
    let nombre = typed_call!(
        cell_refs::FAMILY,
        0x0055_d520,
        cell_refs::object_refr::fn_0055d520(e, Ptr::new(clave))
    );
    let titulo = leer_texto(e, nombre).unwrap_or_default();
    let jugador = e.mem.u32(JUGADOR);
    let robo = robado_a(e, de, jugador) != 0;
    Some(Lista::nueva(clave, de, titulo, robo, filas, apretados))
}

fn identidad(e: &Engine, referencia: u32) -> u32 {
    if referencia == 0 { 0 } else { e.mem.u32(referencia + IDENTIDAD) }
}

fn estado_de(e: &mut Engine, referencia: u32) -> u32 {
    typed_call!(
        forms::FAMILY,
        0x0047_b250,
        forms::file_records::bgs_open_close_form_get_open_state(e, referencia)
    )
}

/// Abre o cierra la tapa con la animación del juego.
fn mover_tapa(e: &mut Engine, referencia: u32) {
    let jugador = e.mem.u32(JUGADOR);
    typed_call!(
        forms::FAMILY,
        0x0047_a560,
        forms::bgsopencloseform::bgs_open_close_form_handle_activate(
            e,
            word_as(referencia),
            word_as(jugador),
            word_as(0u32)
        )
    );
}

/// El sonido que hace el menú del juego al abrirse o cerrarse sobre `referencia`.
fn sonar(e: &mut Engine, referencia: u32, abre: bool) {
    typed_call!(
        crate::interface::FAMILY,
        0x0075_baf0,
        crate::interface::menu_navigation::container_menu_play_container_sound(
            e,
            Ptr::new(0),
            referencia,
            u8::from(abre)
        )
    );
}

/// Al sacar algo por primera vez, el contenedor se abre como con el menú. Los cuerpos no tienen tapa.
fn abrir_tapa(e: &mut Engine, de: u32) {
    let quien = identidad(e, de);
    if quien == 0
        || cell_refs::object_refr::is_actor(e, de)
        || con_estado(|s| s.abierto.cual() == quien)
        || estado_de(e, de) != CERRADA
    {
        return;
    }
    // Antes de moverla: sin animación, el juego avisa enseguida que terminó.
    con_estado(|s| s.abierto.abrir(quien));
    sonar(e, de, true);
    mover_tapa(e, de);
}

/// Cierra la que quedó abierta si ya no se mira (`mira`, 0: nada).
fn cerrar_tapa(e: &mut Engine, mira: u32) {
    let cual = con_estado(|s| s.abierto.cual());
    if cual == 0 {
        return;
    }
    if cual == identidad(e, mira) {
        // Se volvió a mirar antes de que terminara de abrirse: sigue abierta.
        con_estado(|s| s.abierto.irse(cual, ABRIENDO));
        return;
    }
    // Por el identificador: tras una carga o un viaje el puntero ya no vale.
    let referencia = typed_call!(forms::FAMILY, 0x0048_39c0, forms::tesform::form_by_id(e, cual));
    if referencia == 0 {
        con_estado(|s| s.abierto.soltar());
        return;
    }
    let estado = estado_de(e, referencia);
    if con_estado(|s| s.abierto.irse(0, estado)).is_some() {
        sonar(e, referencia, false);
        mover_tapa(e, referencia);
    }
}

/// El juego avisa que `referencia` terminó de abrirse: verdadero si fue el saqueo rápido y no va su menú.
pub(crate) fn se_abrio(e: &mut Engine, referencia: u32) -> bool {
    let quien = identidad(e, referencia);
    let fue = con_estado(|s| s.abierto.termino(quien));
    if fue.cerrar {
        sonar(e, referencia, false);
        mover_tapa(e, referencia);
    }
    fue.es_nuestra
}

/// Saca y deja la lista al día.
fn sacar_y_releer(e: &mut Engine, mut lista: Lista, ficha: Option<u32>) -> Lista {
    abrir_tapa(e, lista.de);
    sacar(e, lista.de, ficha);
    lista.cambiar(leer(e, lista.de));
    let queda = !lista.filas.is_empty();
    con_estado(|s| {
        s.falta = RELEER;
        if !queda {
            s.vaciado = VACIADO;
        }
    });
    lista
}

/// El botón de activar sobre `referencia`: verdadero si fue para la lista.
pub(crate) fn activar(e: &mut Engine, referencia: u32) -> bool {
    if referencia == 0 || !puesta(Opcion::Botin) {
        return false;
    }
    let (lista, recien) = con_estado(|s| {
        let es = s.lista.as_ref().is_some_and(|l| l.clave == referencia);
        let lista = if es { s.lista.take() } else { None };
        (lista, s.clave == referencia && s.vaciado > 0.0)
    });
    let Some(lista) = lista else { return recien };
    let ficha = lista.elegida();
    if ficha.is_none() {
        // Vacío: el botón abre el menú, para dejar algo.
        con_estado(|s| {
            s.lista = Some(lista);
            if !recien {
                s.abierto.soltar();
            }
        });
        return recien;
    }
    let lista = sacar_y_releer(e, lista, ficha);
    con_estado(|s| s.lista = Some(lista));
    true
}

pub(super) fn cada_cuadro(e: &mut Engine, jugador: u32, delta: f32) {
    if !puesta(Opcion::Botin) {
        let habia = con_estado(|s| {
            let habia = s.lista.take().is_some() || s.tapa != 0;
            (s.clave, s.tapa) = (0, 0);
            habia
        });
        if habia {
            botin::publicar(None);
            botin::tapar(0);
            mostrar_cartel(e);
        }
        cerrar_tapa(e, 0);
        return;
    }
    let apretados = botones_del_mando(e);
    let clave = if se_puede(e, Ptr::<PlayerCharacter>::new(jugador)) { mirado(e) } else { 0 };
    let mut se_veia = false;
    let (mut lista, leer_de_nuevo) = con_estado(|s| {
        se_veia = s.lista.is_some();
        s.vaciado = (s.vaciado - delta).max(0.0);
        s.falta -= delta;
        let otra = s.clave != clave;
        if otra {
            (s.clave, s.vaciado, s.lista) = (clave, 0.0, None);
        }
        let ya = otra || s.falta <= 0.0;
        if ya {
            s.falta = RELEER;
        }
        (s.lista.take(), ya)
    });
    if clave == 0 {
        lista = None;
    } else if leer_de_nuevo {
        // Entero otra vez: el cuerpo pudo revivir, y el contenedor cerrarse o cambiar de dueño.
        let nueva = armar(e, clave, apretados);
        lista = match (lista, nueva) {
            (Some(mut l), Some(n)) if l.de == n.de => {
                l.robo = n.robo;
                l.cambiar(n.filas);
                Some(l)
            }
            (_, n) => n,
        };
    }
    let controles = e.mem.u32(CONTROLES);
    let (boton, recarga) = if controles == 0 {
        (0, 0)
    } else {
        (mascara_de(e, controles, ACTIVAR), mascara_de(e, controles, RECARGA))
    };
    let todo = if recarga == 0 { SIN_BOTON } else { recarga };
    if let Some(mut l) = lista.take() {
        lista = match l.cuadro(apretados, todo, delta) {
            Orden::Nada => Some(l),
            Orden::Todo => Some(sacar_y_releer(e, l, None)),
            Orden::Abrir => {
                // Desde acá es del juego: muestra su menú y después la cierra.
                con_estado(|s| s.abierto.soltar());
                typed_call!(
                    crate::interface::FAMILY,
                    0x0070_62e0,
                    crate::interface::interface_cpp_p2::interface_set_info_for_ref(
                        e,
                        word_as(0u32),
                        word_as(0u32),
                        word_as(0u32)
                    )
                );
                typed_call!(
                    cell_refs::FAMILY,
                    0x0057_3170,
                    cell_refs::object_refr_p4::tes_object_refr_activate(
                        e,
                        word_as(clave),
                        word_as(jugador),
                        word_as(0u32),
                        word_as(0u32),
                        word_as(1u32)
                    )
                );
                Some(l)
            }
        };
    }
    cerrar_tapa(e, lista.as_ref().map_or(0, |l| l.de));
    if lista.is_some() {
        crate::interface::hud_main_menu::esconder_lo_mirado(e);
    } else if se_veia && clave != 0 {
        mostrar_cartel(e);
    }
    botin::publicar(lista.as_ref().map(|l| l.texto(botin::rotulos(), boton, todo)));
    let con_algo = lista.as_ref().is_some_and(|l| !l.filas.is_empty());
    let suyos = (if con_algo { ARRIBA | ABAJO | DERECHA | todo } else { DERECHA }) & !boton;
    let tapa = con_estado(|s| {
        s.tapa = botin::tapa(lista.is_some(), suyos, s.tapa, apretados);
        s.lista = lista;
        s.tapa
    });
    botin::tapar(tapa);
}
