//! Los renglones de «Controls» contra el menú de mentira de `pruebas`.
use super::*;
use crate::idioma::{con_valores, BARRA, OPCIONES_CON_VALOR};
use crate::pruebas::{cstr, mundo, Prueba};
use std::cell::Cell;

thread_local! {
    static VIBRACION: Cell<u8> = const { Cell::new(1) };
    static SENSOR: Cell<bool> = const { Cell::new(true) };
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
    con_sensor: || SENSOR.get(),
    guardar: |_| escribir(),
};

fn puesta(nombre: &str) -> Prueba {
    let mut p = mundo(nombre);
    con_valores(&mut p.e);
    p.s.agregar_controles(&mut p.e, &MANDO, frases(Some(Lengua::Espanol)));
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
    p.s.cuadro_controles(&mut p.e, &MANDO, Instant::now(), frases(None));
    p.m.borrow().mensajes.len()
}

#[test]
fn van_en_controls_con_los_textos_del_idioma() {
    let p = puesta("con-filas");
    let [vibracion, mano, sensibilidad, campo, reticula, al_apuntar] = renglones(&p)[..] else { panic!() };
    assert_eq!(cstr(&p.e, p.e.mem.u32(vibracion + 4)), b"Fuerza de la vibraci\xf3n");
    for (opcion, funcion, cuantos) in [
        (vibracion, CAMBIAR_VIBRACION, 3),
        (mano, CAMBIAR_MANO, 2),
        (sensibilidad, CAMBIAR_SENSIBILIDAD, 16),
        (campo, CAMBIAR_CAMPO, 10),
        (reticula, CAMBIAR_RETICULA, 2),
        (al_apuntar, CAMBIAR_AL_APUNTAR, 3),
    ] {
        assert_eq!(p.e.mem.u32(opcion + 0xc), 0x40);
        assert_eq!((p.e.mem.u32(opcion + 0x2c), p.e.mem.u32(opcion + 0x20)), (funcion, cuantos));
        assert_eq!(p.e.mem.u32(opcion + 0x1c), if opcion == sensibilidad { BARRA } else { 0 });
    }
}

#[test]
fn sin_sensor_no_estan_los_renglones_de_apuntar() {
    SENSOR.set(false);
    assert_eq!(renglones(&puesta("con-sin-mano")).len(), 3);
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
fn lo_elegido_vale_en_el_momento_y_se_guarda() {
    let mut p = puesta("con-campo");
    let campo = renglones(&p)[3];
    p.m.borrow_mut().banderas = GUARDANDO;
    p.e.mem.set_u32(campo + VALOR, 7);
    let antes = opciones::campo();
    p.s.cambiar(&mut p.e, campo, u32::from(antes), 0, |n| opciones::poner_campo(n as u8));
    assert_eq!((opciones::grados(), ESCRITURAS.get()), (Some(90.0), 0));
    salir(&mut p);
    assert_eq!(ESCRITURAS.get(), 1, "al salir de la página");
    salir(&mut p);
    assert_eq!(ESCRITURAS.get(), 1, "una sola vez");
    opciones::poner_campo(antes);
}

#[test]
fn la_barra_arranca_en_la_de_fabrica_y_moverla_escribe_una_vez() {
    let mut p = puesta("con-barra");
    let barra = renglones(&p)[2];
    let de_fabrica = u32::from(opciones::SENSIBILIDAD_DE_FABRICA);
    p.m.borrow_mut().banderas = 0;
    let puesta = Cell::new(de_fabrica);
    p.s.cambiar(&mut p.e, barra, puesta.get(), de_fabrica, |n| puesta.set(n));
    assert_eq!((p.e.mem.u32(barra + VALOR), p.e.mem.u32(barra + VALOR_DE_FABRICA)), (15, 15));
    p.m.borrow_mut().banderas = GUARDANDO;
    let lista = p.menu + LISTA_OPCIONES;
    p.m.borrow_mut().habilitadas.insert(lista);
    for n in 6..=9 {
        p.e.mem.set_u32(barra + VALOR, n);
        p.s.cambiar(&mut p.e, barra, puesta.get(), de_fabrica, |n| puesta.set(n));
        p.s.cuadro_controles(&mut p.e, &MANDO, Instant::now(), frases(None));
    }
    assert_eq!((puesta.get(), ESCRITURAS.get()), (9, 0), "moviéndose no escribe");
    p.s.cuadro_controles(&mut p.e, &MANDO, Instant::now() + QUIETA, frases(None));
    assert_eq!(ESCRITURAS.get(), 1);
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

#[test]
fn el_cero_dice_off_y_el_uno_on() {
    let p = puesta("con-textos");
    let filas = renglones(&p);
    for fila in [filas[1], filas[4]] {
        let dice = |n: u32| p.e.mem.u32(p.e.mem.u32(fila + 0x28) + 4 * n);
        assert_eq!((cstr(&p.e, dice(0)), cstr(&p.e, dice(1))), (b"Off".to_vec(), b"On".to_vec()));
    }
}
