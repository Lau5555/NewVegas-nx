//! «Update» contra el menú de mentira de `pruebas`. Las etapas se le dan a mano: en la PC el
//! actualizador no tiene red y buscar termina siempre en «No connection».
use super::*;
use crate::pruebas::{mundo, Prueba};

fn nueva() -> Option<Publicacion> {
    Some(Publicacion {
        version: 281,
        url: "u".into(),
        bytes: 125_502_442,
        sha256: String::new(),
        notas: "## English\n- First thing.\n- Second thing.\n".into(),
    })
}

fn abierta(nombre: &str) -> Prueba {
    let mut p = mundo(nombre);
    actualizador::instalar(280, "sdmc:/switch/nvswitch.nro");
    p.s.abrir_actualizar(&mut p.e);
    p
}

impl Prueba {
    fn etapa(&mut self, etapa: Etapa) {
        self.s.mostrar_etapa(&mut self.e, etapa, nueva, || None);
    }
    fn renglones(&self) -> Vec<String> {
        let filas = self.m.borrow().filas.clone();
        filas.iter().map(|f| String::from_utf8(self.texto(f.0)).unwrap()).collect()
    }
    fn clic_a(&mut self, codigo: i32, tile: u32) -> bool {
        self.s.clic_actualizar(&mut self.e, self.menu, codigo, tile)
    }
}

#[test]
fn todo_entra_en_la_fila() {
    let fallas = [Falla::SinRed, Falla::GitHub(503), Falla::SinEspacio, Falla::Danada, Falla::Archivo];
    let etapas = [
        Etapa::Nada,
        Etapa::Buscando,
        Etapa::AlDia,
        Etapa::Hay,
        Etapa::Bajando(100),
        Etapa::Comprobando,
        Etapa::Puesta,
    ];
    for etapa in etapas.into_iter().chain(fallas.map(Etapa::Falla)) {
        let t = frase(etapa, 1280, Some((1281, 125_502_442)));
        assert!(t.len() <= LARGO, "{t}: {}", t.len());
    }
    assert_eq!(frase(Etapa::Hay, 280, Some((281, 125_502_442))), "New version: b281 (126 MB)");
}

#[test]
fn abre_con_una_fila_y_sin_defaults_ni_device() {
    let p = abierta("act-abre");
    assert_eq!(p.renglones().len(), 1);
    let fila = p.m.borrow().filas[0].0;
    assert_eq!(p.numero(fila, USER_2), ACTIVO);
    assert_eq!((p.numero(0x10, USER_0), p.numero(0x12, USER_0)), (0, 0));
    assert_eq!(p.m.borrow().fades, [(5, 1), (21, 1)]);
    assert_eq!(p.m.borrow().resaltada, fila);
}

#[test]
fn las_novedades_entran_una_sola_vez() {
    let mut p = abierta("act-novedades");
    p.s.mostrar_etapa(&mut p.e, Etapa::Buscando, || None, || None);
    assert_eq!(p.renglones(), ["Checking for updates..."]);
    assert_eq!(p.numero(0x13, VISIBLE), 0, "mientras busca no hay nada que apretar");
    p.etapa(Etapa::Hay);
    assert_eq!(p.renglones(), ["New version: b281 (126 MB)", "- First thing.", "- Second thing."]);
    assert_eq!((p.texto(0x13), p.numero(0x13, VISIBLE)), (b"Download".to_vec(), 1));
    p.etapa(Etapa::Bajando(7));
    assert_eq!(p.renglones()[0], "Downloading b281: 7%");
    assert_eq!(p.renglones().len(), 3);
    assert_eq!(p.texto(0x13), b"Cancel");
}

#[test]
fn volver_atras_pregunta_y_se_puede_cancelar() {
    let mut p = abierta("act-atras");
    for a in [(0, 0), (1280, 0), (1280, 125_502_442)] {
        assert!(pregunta(a).len() <= LARGO, "{}", pregunta(a));
    }
    let con = |p: &mut Prueba, etapa, a| p.s.mostrar_etapa(&mut p.e, etapa, nueva, || a);
    con(&mut p, Etapa::Bajando(1), Some((279, 0)));
    assert_eq!(p.numero(0x10, USER_0), 0, "mientras baja no se puede");
    con(&mut p, Etapa::Hay, Some((279, 0)));
    assert_eq!((p.texto(0x10), p.numero(0x10, USER_0)), (b"Previous version".to_vec(), 1));
    assert!(p.clic_a(CLIC_SUBIR, 0x10));
    assert_eq!(p.renglones()[0], "Go back to b279?");
    assert_eq!((p.texto(0x10), p.texto(0x13)), (b"Confirm".to_vec(), b"Cancel".to_vec()));
    // A: se arrepiente y no baja nada.
    assert!(p.clic_a(CLIC_ALTERNAR, 0x13));
    con(&mut p, Etapa::Hay, Some((279, 0)));
    assert_eq!(p.renglones()[0], "New version: b281 (126 MB)");
    assert_eq!((p.texto(0x10), p.texto(0x13)), (b"Previous version".to_vec(), b"Download".to_vec()));
    // Sin versión de antes, X no hace nada.
    con(&mut p, Etapa::AlDia, None);
    assert!(p.clic_a(CLIC_SUBIR, 0x10));
    assert_eq!((p.renglones()[0].as_str(), p.numero(0x10, USER_0)), ("b280 is the latest version", 0));
}

#[test]
fn x_e_y_no_llegan_al_juego() {
    let mut p = abierta("act-xy");
    p.etapa(Etapa::Comprobando);
    assert!(p.clic_a(CLIC_SUBIR, 0x10));
    assert!(p.clic_a(CLIC_BAJAR, 0x12));
    assert!(!p.clic_a(CLIC_VOLVER, 0x11), "volver lo atiende el juego");
    assert!(p.s.actualizar.is_some());
}

#[test]
fn volver_deja_los_botones_como_estaban() {
    let mut p = mundo("act-volver");
    p.m.borrow_mut().numeros.extend([((0x10, USER_0), 1), ((0x12, USER_0), 1)]);
    actualizador::instalar(280, "sdmc:/switch/nvswitch.nro");
    p.s.abrir_actualizar(&mut p.e);
    p.etapa(Etapa::Hay);
    assert!(p.s.volver_actualizar(&mut p.e));
    assert_eq!((p.numero(0x10, USER_0), p.numero(0x12, USER_0), p.numero(0x13, VISIBLE)), (1, 1, 0));
    assert!(!p.s.volver_actualizar(&mut p.e), "ya estaba cerrada");
}

#[test]
fn reiniciar_cierra_la_pagina_y_sale_del_juego() {
    let mut p = abierta("act-salir");
    let salidas = std::rc::Rc::new(std::cell::Cell::new(0));
    let n = salidas.clone();
    p.e.register_double(SALIR, move |_, _| {
        n.set(n.get() + 1);
        engine_core::abi::RetVal::into_ret(0u32)
    });
    p.etapa(Etapa::Puesta);
    assert_eq!(p.texto(0x13), b"Restart");
    assert!(p.clic_a(CLIC_ALTERNAR, 0x13));
    assert_eq!(salidas.get(), 1);
    assert!(p.s.actualizar.is_none());
}
