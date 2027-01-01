use super::super::pruebas::{cstr, mundo, Prueba};
use super::*;
use engine_core::abi::RetVal;

const FONDO: u32 = 0x900;
const PARTIDAS: u32 = 0x901;
const PRINCIPAL: u32 = 0x910;
const SETTINGS: u32 = 0x911;
const PAGINA: u32 = 0x912;
const MENU: u32 = 0x913;
const CENTRO: u32 = 0x2700 + "_center_x".len() as u32;

/// Diez por letra; los tiles de 0xa00 son filas con flechas y los de 0xb00, barras.
fn puesta(nombre: &str) -> Prueba {
    let mut p = mundo(nombre);
    p.e.register_double(FUENTES, |_, _| RetVal::into_ret(1u32));
    p.e.register_double(MEDIR, |e, a| {
        assert_eq!((a[3], a[5]), (7, 0));
        // Como el juego: pasado el máximo corta el renglón, y el ancho es el del más largo.
        let entran = (f32::from_bits(a[4]) / 10.0).max(1.0) as usize;
        let largo = 10.0 * cstr(e, a[2]).len().min(entran) as f32;
        e.mem.set_f32(a[1], largo);
        RetVal::into_ret(a[1])
    });
    let m = p.m.clone();
    p.e.register_double(TILE_GET_STRING, move |e, a| {
        let texto = m.borrow().textos.get(&(a[0], a[1])).cloned().unwrap_or_default();
        let t = e.mem.alloc(texto.len() as u32 + 1);
        e.mem.set_cstr(t, &texto);
        RetVal::into_ret(t)
    });
    p.e.register_double(TILE_HIJO, |e, a| {
        RetVal::into_ret(match cstr(e, a[1]).as_slice() {
            b"container_background" => FONDO,
            b"saveload_container" => PARTIDAS,
            b"lb_toggle_value" if a[0] & 0xf00 == 0xa00 => 1,
            b"lb_meter_hotrect" if a[0] & 0xf00 == 0xb00 => 1,
            _ => 0u32,
        })
    });
    for (donde, tile) in [(0x28, PRINCIPAL), (0x2c, SETTINGS), (0x30, PAGINA), (4, MENU)] {
        p.e.mem.set_u32(p.menu + donde, tile);
    }
    for (tile, rasgo, valor) in [
        (PRINCIPAL, X, 1200),
        (PRINCIPAL, ANCHO, 375),
        (SETTINGS, X, 1195),
        (SETTINGS, ANCHO, 155),
        (SETTINGS, ALTO, 240),
        (PARTIDAS, X, 550),
        (PAGINA, X, 593),
        (PAGINA, Y, 300),
        (PAGINA, ANCHO, 520),
        (PAGINA, ALTO, 432),
        (FONDO, Y, -175),
        (FONDO, ALTO, 1310),
    ] {
        p.m.borrow_mut().numeros.insert((tile, rasgo), valor);
    }
    poner_filas(&mut p, LISTA_PRINCIPAL, 0x800, &[("Immersive Mode: Off", 0), ("Settings", 0)], 370);
    let settings = ["Gameplay", "Display", "Graphics", "Audio", "Controls", "Language"].map(|t| (t, 0));
    poner_filas(&mut p, LISTA_SETTINGS, 0x880, &settings, 150);
    p
}

fn poner_filas(p: &mut Prueba, lista: u32, primera: u32, filas: &[(&str, u32)], ancho: i32) {
    let mut nodo = p.menu + lista + 4;
    p.e.mem.set_u32(nodo, 0);
    p.e.mem.set_u32(nodo + 4, 0);
    for (tile, (texto, opcion)) in (primera..).zip(filas) {
        if p.e.mem.u32(nodo) != 0 {
            let otro = p.e.mem.alloc(8);
            p.e.mem.set_u32(nodo + 4, otro);
            nodo = otro;
        }
        let item = p.e.mem.alloc(0xc);
        p.e.mem.set_u32(item, tile);
        p.e.mem.set_u32(item + 4, *opcion);
        p.e.mem.set_u32(nodo, item);
        let mut m = p.m.borrow_mut();
        m.textos.insert((tile, STRING), texto.as_bytes().to_vec());
        m.numeros.insert((tile, ANCHO), ancho);
        m.numeros.insert((tile, ALTO), 48);
    }
}

fn opcion(p: &mut Prueba, valores: &[&str]) -> u32 {
    let o = p.e.mem.alloc(0x30);
    let textos = p.e.mem.alloc(4 * valores.len() as u32);
    for (i, v) in (0u32..).zip(valores) {
        let t = p.e.mem.alloc(v.len() as u32 + 1);
        p.e.mem.set_cstr(t, v.as_bytes());
        p.e.mem.set_u32(textos + 4 * i, t);
    }
    p.e.mem.set_u32(o + CANTIDAD, valores.len() as u32);
    p.e.mem.set_u32(o + VALORES, textos);
    o
}

fn abrir(p: &mut Prueba, primera: u32, filas: &[(&str, u32)]) {
    let ancho = p.numero(PAGINA, ANCHO) - 5;
    poner_filas(p, LISTA_OPCIONES, primera, filas, ancho);
    p.m.borrow_mut().numeros.insert((PAGINA, VISIBLE), 1);
    p.s.cuadro_medidas(&mut p.e);
}

#[test]
fn settings_muestra_todas_sus_filas_y_no_pisa_al_menu() {
    let mut p = puesta("med-menu");
    p.s.acomodar_menu(&mut p.e, p.menu);
    assert_eq!(p.numero(SETTINGS, ALTO), 6 * 48, "«Language» es la sexta");
    // 19 letras, 20 de cada lado y los 5 que la lista le saca a la fila.
    assert_eq!((p.numero(PRINCIPAL, ANCHO), p.numero(PRINCIPAL, X)), (235, 1340));
    let borde = p.numero(SETTINGS, X) + p.numero(SETTINGS, ANCHO);
    assert_eq!(p.numero(SETTINGS, ANCHO), 125);
    assert!(borde < p.numero(PRINCIPAL, X));
    assert_eq!(p.numero(PARTIDAS, X), 550);
    // Si el juego recalcula, vuelve.
    p.m.borrow_mut().numeros.insert((SETTINGS, X), 1195);
    p.s.cuadro_medidas(&mut p.e);
    assert_eq!(p.numero(SETTINGS, X) + 125, borde);
}

#[test]
fn la_pagina_mide_lo_que_su_texto_y_el_fondo_sus_filas() {
    let mut p = puesta("med-pagina");
    p.s.acomodar_menu(&mut p.e, p.menu);
    let corta = opcion(&mut p, &["Off", "On"]);
    let larga = opcion(&mut p, &["Off", "Follows the target"]);
    abrir(&mut p, 0xa00, &[("Reticle", corta), ("Reticle when aiming", larga)]);
    let separacion = p.numero(0xa00, USER_4);
    assert_eq!((separacion, p.numero(0xa01, USER_4)), (90 + 14, 90 + 14), "según el valor más largo");
    let centro = p.numero(MENU, CENTRO);
    assert!(centro + 10 - separacion - 13 >= 10 + 190, "la flecha no pisa el nombre");
    let ancho = p.numero(PAGINA, ANCHO);
    assert!(centro + 10 + separacion + 13 <= ancho - 5, "ni se sale de la fila");
    assert!(p.numero(PAGINA, X) + ancho + 50 <= p.numero(SETTINGS, X) + 20, "ni el fondo pisa «Settings»");
    assert_eq!((p.numero(FONDO, Y), p.numero(FONDO, ALTO)), (260, 2 * 48 + 80));

    // Otra página, más corta, achica; y al salir el fondo vuelve para la lista de partidas.
    abrir(&mut p, 0xa10, &[("Reticle", corta)]);
    assert!(p.numero(PAGINA, ANCHO) < ancho);
    assert_eq!(p.numero(FONDO, ALTO), 48 + 80);

    // Con las filas más altas, el fondo las sigue y ninguna queda por la mitad.
    poner_filas(&mut p, LISTA_OPCIONES, 0xa20, &[("Reticle", corta), ("Blood", corta)], 400);
    for fila in [0xa20, 0xa21] {
        p.m.borrow_mut().numeros.insert((fila, ALTO), 62);
    }
    p.s.cuadro_medidas(&mut p.e);
    assert_eq!(p.numero(FONDO, ALTO), 2 * 62 + 80);
    p.m.borrow_mut().numeros.insert((PAGINA, VISIBLE), 0);
    p.s.cuadro_medidas(&mut p.e);
    assert_eq!((p.numero(FONDO, Y), p.numero(FONDO, ALTO)), (-175, 1310));
}

#[test]
fn las_barras_y_las_filas_simples_tambien_entran() {
    let mut p = puesta("med-simples");
    p.s.acomodar_menu(&mut p.e, p.menu);
    p.m.borrow_mut().numeros.insert((0xb00, USER_3), 20);
    abrir(&mut p, 0xb00, &[("Music", 0)]);
    let (centro, ancho) = (p.numero(MENU, CENTRO), p.numero(PAGINA, ANCHO));
    assert!(centro - 80 - 23 >= 10 + 50 && centro + 80 + 23 <= ancho - 5);

    let muchas = [("The Living Desert", 0); 12];
    abrir(&mut p, 0xc00, &muchas);
    assert_eq!(p.numero(PAGINA, ANCHO), 260, "nunca menos que el mínimo");
    assert_eq!(p.numero(FONDO, ALTO), 432 + 80, "sólo lo que se ve");
    p.m.borrow_mut().numeros.insert((0xd00, USER_0), CON_ICONO);
    abrir(&mut p, 0xd00, &[("The Living Desert", 0)]);
    assert_eq!(p.numero(PAGINA, ANCHO), 20 + 170 + 24 + 80 + 32 + 5);
}

#[test]
fn una_fila_larguisima_no_pisa_settings() {
    let mut p = puesta("med-larga");
    p.s.acomodar_menu(&mut p.e, p.menu);
    let nombre = "x".repeat(150);
    abrir(&mut p, 0xc00, &[(nombre.as_str(), 0)]);
    assert_eq!(p.numero(PAGINA, X), ORILLA as i32);
    assert!(p.numero(PAGINA, X) + p.numero(PAGINA, ANCHO) + 50 <= p.numero(SETTINGS, X) + 20);
}
