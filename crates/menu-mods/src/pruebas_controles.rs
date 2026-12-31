//! Los renglones de «Controls» contra el menú de mentira de `pruebas`.
use super::*;
use crate::idioma::{con_valores, OPCIONES_CON_VALOR};
use crate::pruebas::{cstr, mundo, Prueba};
use std::cell::Cell;

thread_local! {
    static VIBRACION: Cell<u8> = const { Cell::new(1) };
    static ESCRITURAS: Cell<u32> = const { Cell::new(0) };
    static SD: Cell<bool> = const { Cell::new(true) };
}

fn escribir() -> bool {
    ESCRITURAS.set(ESCRITURAS.get() + 1);
    SD.get()
}

const MANDO: Mando = Mando {
    vibracion: || VIBRACION.get(),
    poner_vibracion: |n| {
        VIBRACION.set(n);
        escribir()
    },
};

fn puesta(nombre: &str) -> Prueba {
    let mut p = mundo(nombre);
    con_valores(&mut p.e);
    p.s.agregar_controles(&mut p.e, frases(Some(Lengua::Espanol)));
    p
}

fn renglones(p: &Prueba) -> Vec<u32> {
    let datos = p.e.mem.u32(OPCIONES_CON_VALOR + 4);
    (0..p.e.mem.u32(OPCIONES_CON_VALOR + 8)).map(|i| p.e.mem.u32(datos + 4 * i)).collect()
}

/// Lo que hace el juego al mover las flechas: el valor nuevo y la función de cambio.
fn mover(p: &mut Prueba, opcion: u32, valor: u32) -> Option<u32> {
    p.m.borrow_mut().banderas = GUARDANDO;
    p.e.mem.set_u32(opcion + VALOR, valor);
    p.s.elegido(&mut p.e, opcion, u32::from(VIBRACION.get()), 0)
}

fn salir(p: &mut Prueba) -> usize {
    let lista = p.menu + LISTA_OPCIONES;
    p.m.borrow_mut().habilitadas.remove(&lista);
    p.m.borrow_mut().banderas = 0;
    p.s.cuadro_controles(&mut p.e, frases(None));
    p.m.borrow().mensajes.len()
}

#[test]
fn van_en_controls_con_los_textos_del_idioma() {
    let p = puesta("con-filas");
    let [vibracion] = renglones(&p)[..] else { panic!() };
    assert_eq!(cstr(&p.e, p.e.mem.u32(vibracion + 4)), b"Fuerza de la vibraci\xf3n");
    assert_eq!(p.e.mem.u32(vibracion + 0xc), 0x40);
    assert_eq!((p.e.mem.u32(vibracion + 0x2c), p.e.mem.u32(vibracion + 0x20)), (CAMBIAR_VIBRACION, 3));
}

#[test]
fn al_abrir_muestra_lo_guardado_y_no_escribe() {
    VIBRACION.set(2);
    let mut p = puesta("con-abrir");
    let vibracion = renglones(&p)[0];
    p.m.borrow_mut().banderas = 0;
    assert_eq!(p.s.elegido(&mut p.e, vibracion, 2, 1), None);
    assert_eq!((p.e.mem.u32(vibracion + VALOR), p.e.mem.u32(vibracion + VALOR_DE_FABRICA)), (2, 1));
    assert_eq!(ESCRITURAS.get(), 0);
}

#[test]
fn solo_un_valor_distinto_se_guarda() {
    let mut p = puesta("con-mover");
    let vibracion = renglones(&p)[0];
    assert_eq!(mover(&mut p, vibracion, 1), None);
    assert_eq!(mover(&mut p, vibracion, 2), Some(2));
}

#[test]
fn si_la_sd_no_escribe_lo_dice() {
    SD.set(false);
    let mut p = puesta("con-fallo");
    p.s.controles.fallo = !(MANDO.poner_vibracion)(0);
    assert_eq!(salir(&mut p), 1);
    assert!(p.m.borrow().mensajes[0].starts_with(b"The option could not be saved"));
    assert_eq!(salir(&mut p), 1, "una sola vez");
}
