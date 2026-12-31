//! La opción «Immersive Mode» contra el menú de mentira de `pruebas`.
use super::*;
use crate::pruebas::{cstr, mundo, un_solo_modo};
use std::cell::Cell;
use std::rc::Rc;

const CARPETA_JUEGO: &[u8] = br"C:\juego\Saves\";
const FILA: u32 = 0x900;
const CONTINUAR: u32 = 0x901;
const CARGAR: u32 = 0x902;
const HABILITADA: u32 = 0x2222;

#[test]
fn cambia_de_partidas_y_deja_el_menu_como_estaba() {
    let _solo = un_solo_modo();
    let mut p = mundo("inmersivo");
    let datos = p.e.mem.alloc(0x40);
    p.e.mem.set_u32(OPCIONES + 4, datos);
    p.e.mem.set_u32(OPCIONES + 8, 2);
    let otras: Vec<u32> = (0..2).map(|_| p.e.mem.alloc(0x10)).collect();
    for (i, &o) in (0u32..).zip(&otras) {
        p.e.mem.set_u32(datos + 4 * i, o);
    }
    let f = frases(None);
    p.s.agregar_inmersivo(&mut p.e, f);
    let (_, todas) = opciones(&p.e);
    assert_eq!(todas[1..], otras[..], "va primera y no cambia el orden de las demás");
    let nuestra = todas[0];
    assert_eq!(cstr(&p.e, p.e.mem.u32(nuestra + 4)), b"Immersive Mode: Off");
    assert_eq!((p.e.mem.u32(nuestra + 8), p.e.mem.u32(nuestra + 0xc)), (ALTERNAR_INMERSIVO, 1));

    // El menú del juego: su lista, las filas que apaga y el dueño de las partidas.
    let menu = p.menu;
    let tabla = p.e.mem.u32(menu + LISTA_OPCIONES);
    p.e.mem.set_u32(menu + LISTA_PRINCIPAL, tabla);
    p.e.mem.set_u32(menu + FILA_CONTINUAR, CONTINUAR);
    p.e.mem.set_u32(menu + FILA_CARGAR, CARGAR);
    p.e.mem.set_u32(menu + RASGO_HABILITADA, HABILITADA);
    p.m.borrow_mut().filas = vec![(FILA, nuestra), (CONTINUAR, otras[0])];
    p.e.map(PARTIDAS & !0xfff, 0x1000);
    let partidas = p.e.mem.alloc(0x20);
    let lista = p.e.mem.alloc(8);
    p.e.mem.set_u32(PARTIDAS, partidas);
    p.e.mem.set_u32(partidas, lista);
    p.e.mem.set_u32(lista, 0x1234);
    p.e.mem.set_u32(partidas + ULTIMA, 0x5678);
    p.e.register_double(CARPETA_DE_PARTIDAS, |e, a| {
        e.mem.set_cstr(a[1], CARPETA_JUEGO);
        engine_core::abi::RetVal::into_ret(0u32)
    });
    let borrado = Rc::new(Cell::new(0));
    let b = borrado.clone();
    p.e.register_double(OPERATOR_DELETE, move |_, a| {
        b.set(a[0]);
        engine_core::abi::RetVal::into_ret(0u32)
    });
    // Como el juego: hay partidas normales y ninguna inmersiva.
    let leidas = Rc::new(Cell::new(0));
    let l = leidas.clone();
    p.e.register_double(LEER_PARTIDAS, move |e, a| {
        l.set(l.get() + 1);
        let lista = e.mem.u32(a[0]);
        e.mem.set_u32(lista, if modo::encendido() { 0 } else { 0x1234 });
        engine_core::abi::RetVal::into_ret(0u32)
    });

    // Recién abierto, lo resaltado pasa a «Continue», una sola vez.
    p.s.cuadro_inmersivo(&mut p.e, f);
    p.m.borrow_mut().resaltada = FILA;
    p.s.cuadro_inmersivo(&mut p.e, f);
    assert_eq!(p.m.borrow().resaltada, CONTINUAR);
    p.m.borrow_mut().resaltada = FILA;
    p.s.cuadro_inmersivo(&mut p.e, f);
    assert_eq!(p.m.borrow().resaltada, FILA);

    // Sin dónde guardar no se enciende, y el menú sigue andando.
    p.s.inmersivo.elegida(FILA);
    let personajes = Partidas { disponible: || true, carpeta: |_| None, preparar: |_, _| false, ajustes: |_, _| {} };
    let sin_sd = Inmersion { disponible: || true, preparar: || false };
    p.s.alternar_inmersivo(&mut p.e, &sin_sd, &personajes, f);
    assert!(!modo::encendido() && leidas.get() == 0);
    assert!(!mando_mano::opciones::inmersivo());
    assert!(p.m.borrow().habilitadas.contains(&(menu + LISTA_PRINCIPAL)));
    assert_eq!(p.m.borrow().mensajes.last().unwrap(), f.fallo.as_bytes());

    let bien = Inmersion { disponible: || true, preparar: || true };
    p.m.borrow_mut().habilitadas.clear();
    p.m.borrow_mut().resaltada = 0;
    p.s.alternar_inmersivo(&mut p.e, &bien, &personajes, f);
    assert!(modo::encendido() && mando_mano::opciones::inmersivo());
    assert!(mando_mano::opciones::escribir().starts_with("apuntar=0\n"), "no cambia lo guardado");
    assert_eq!(
        modo::desviar(br"C:\juego\Saves\Save 1.fos").as_deref(),
        Some(br"C:\juego\Saves\Inmersivo\Save 1.fos".as_slice())
    );
    assert_eq!((borrado.get(), p.e.mem.u32(partidas + ULTIMA)), (0x5678, 0));
    assert_eq!((p.numero(CONTINUAR, HABILITADA), p.numero(CARGAR, HABILITADA)), (0, 0));
    assert_eq!(p.texto(FILA), b"Immersive Mode: On");
    assert_eq!(cstr(&p.e, p.e.mem.u32(nuestra + 4)), b"Immersive Mode: On");
    assert!(p.m.borrow().habilitadas.contains(&(menu + LISTA_PRINCIPAL)));
    assert_eq!(p.m.borrow().resaltada, FILA);
    assert_eq!(p.m.borrow().mensajes.last().unwrap(), f.explica.as_bytes());

    // El aviso del mando desconectado sale una vez, cuando el menú de pausa ya atiende.
    modo::pedir_aviso();
    let cuantos = p.m.borrow().mensajes.len();
    p.m.borrow_mut().banderas = OCUPADO;
    p.s.cuadro_inmersivo(&mut p.e, f);
    assert_eq!(p.m.borrow().mensajes.len(), cuantos);
    p.m.borrow_mut().banderas = 0;
    p.s.cuadro_inmersivo(&mut p.e, f);
    p.s.cuadro_inmersivo(&mut p.e, f);
    assert_eq!(p.m.borrow().mensajes.len(), cuantos + 1);
    assert_eq!(p.m.borrow().mensajes.last().unwrap(), f.suelto.as_bytes());

    // Apagado, todo vuelve; la explicación no se repite.
    p.s.alternar_inmersivo(&mut p.e, &bien, &personajes, f);
    assert!(!mando_mano::opciones::inmersivo());
    assert!(!modo::encendido() && modo::desviar(br"C:\juego\Saves\Save 1.fos").is_none());
    assert_eq!((p.numero(CONTINUAR, HABILITADA), p.numero(CARGAR, HABILITADA)), (1, 1));
    assert_eq!(p.texto(FILA), b"Immersive Mode: Off");
    p.s.alternar_inmersivo(&mut p.e, &bien, &personajes, f);
    p.s.alternar_inmersivo(&mut p.e, &bien, &personajes, f);
    assert_eq!(p.m.borrow().mensajes.len(), cuantos + 1);
    assert_eq!(leidas.get(), 4);
}

#[test]
fn los_textos_entran_en_la_letra_del_juego() {
    for l in [None, Some(Lengua::Espanol), Some(Lengua::Frances), Some(Lengua::Italiano), Some(Lengua::Aleman)] {
        let f = frases(l);
        for t in [f.opcion[0], f.opcion[1], f.explica, f.fallo, f.suelto] {
            assert!(!latin(t).contains(&b'?'), "{t}");
            assert!(!t.contains("  "), "{t}");
        }
        assert!(f.opcion.iter().all(|t| latin(t).len() <= LARGO));
    }
}
