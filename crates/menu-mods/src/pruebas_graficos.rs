//! «Gráficos» contra el menú de mentira de `pruebas`, con un panel de tres filas.
use super::*;
use crate::pruebas::{cstr, mundo, Prueba};
use std::cell::RefCell;

/// Perfil (cambia también la sombra), sombra (espera un reinicio, con un valor propio) y una avanzada.
#[derive(Clone, Default)]
struct Falso {
    valores: [usize; 3],
    base: [usize; 3],
    guardadas: usize,
    falla: bool,
}

thread_local!(static FALSO: RefCell<Falso> = RefCell::default());

const PANEL: Panel = Panel {
    disponible: || true,
    filas: |es| {
        let fila = |id, grupo, texto, valores, otro| Fila { id, grupo, texto, valores, otro };
        vec![
            fila(0, Some("RENDIMIENTO"), if es { "Perfil" } else { "Profile" }, vec!["Switch", "PC"], false),
            fila(1, Some("SOMBRAS"), "Sombra", vec!["OFF", "ON", "777"], true),
            fila(1000, None, "Bordes", vec!["OFF", "ON"], false),
        ]
    },
    estado: |id| FALSO.with_borrow(|f| {
        let i = id.min(2);
        (f.valores[i], id != 0 && f.valores[i] != f.base[i])
    }),
    elegir: |id, valor| FALSO.with_borrow_mut(|f| {
        f.valores[id.min(2)] = valor;
        if id == 0 {
            f.valores[1] = valor;
        }
    }),
    guardar: || FALSO.with_borrow_mut(|f| {
        f.guardadas += 1;
        if f.falla { Err("llena".into()) } else { Ok(()) }
    }),
};

fn abierta(nombre: &str, valores: [usize; 3]) -> Prueba {
    FALSO.set(Falso { valores, base: valores, ..Falso::default() });
    let mut p = mundo(nombre);
    idioma::con_valores(&mut p.e);
    let m = p.m.clone();
    p.e.register_double(MOSTRAR_OPCION, move |e, a| {
        let (valor, cuantos) = (e.mem.u32(a[1] + VALOR), e.mem.u32(a[1] + CANTIDAD));
        assert!(valor < cuantos);
        let texto = e.mem.u32(e.mem.u32(a[1] + 0x28) + 4 * valor);
        m.borrow_mut().textos.insert((a[2], USER_0), cstr(e, texto));
        engine_core::abi::RetVal::into_ret(0u32)
    });
    p.s.abrir_graficos(&mut p.e, &PANEL, Some(Lengua::Espanol));
    p
}

impl Prueba {
    fn elige(&mut self, i: usize, valor: u32) {
        let r = &self.s.graficos.renglones[i];
        self.e.mem.set_u32(r.opcion + VALOR, valor);
        let opcion = r.opcion;
        self.s.cambiar_graficos(&mut self.e, opcion, &PANEL, Instant::now());
    }
    fn se_ve(&self, i: usize) -> (String, bool) {
        let r = &self.s.graficos.renglones[i];
        let valor = self.m.borrow().textos[&(r.tile, USER_0)].clone();
        let rojo = self.numero(r.textos[0].0, 0x2700 + "systemcolor".len() as u32) == ROJO;
        (String::from_utf8(valor).unwrap(), rojo)
    }
    fn pasan(&mut self, ms: u64) {
        let ahora = Instant::now() + Duration::from_millis(ms);
        self.s.cuadro_graficos(&mut self.e, &PANEL, frases(None), ahora);
    }
    fn vuelve(&mut self) -> Vec<Vec<u8>> {
        let lista = self.menu + LISTA_OPCIONES;
        self.m.borrow_mut().habilitadas.remove(&lista);
        self.pasan(0);
        self.m.borrow().mensajes.clone()
    }
}

fn guardadas() -> usize {
    FALSO.with_borrow(|f| f.guardadas)
}

#[test]
fn va_en_settings_tambien_en_la_pausa() {
    let mut p = mundo("gra-opcion");
    idioma::con_valores(&mut p.e);
    p.s.opcion_nueva(&mut p.e, frases(Some(Lengua::Espanol)).opcion, ABRIR_GRAFICOS, MODO_SETTINGS);
    let opcion = p.e.mem.u32(p.e.mem.u32(OPCIONES + 4));
    assert_eq!(cstr(&p.e, p.e.mem.u32(opcion + 4)), b"Gr\xe1ficos");
    assert_eq!((p.e.mem.u32(opcion + 8), p.e.mem.u32(opcion + 0xc)), (ABRIR_GRAFICOS, MODO_SETTINGS));
}

#[test]
fn cada_grupo_lleva_su_separador_y_las_de_nvrs_van_en_avanzadas() {
    let mut p = abierta("gra-filas", [0, 1, 0]);
    let filas: Vec<_> = p.m.borrow().filas.iter().map(|f| p.texto(f.0)).collect();
    let deben: [&[u8]; 6] = [b"RENDIMIENTO", b"Perfil", b"SOMBRAS", b"Sombra", b"AVANZADAS", b"Bordes"];
    assert_eq!(filas, deben);
    assert_eq!(p.texto(p.e.mem.u32(p.menu + BOTON_SUBIR)), b"Deshacer");
    assert_eq!(p.m.borrow().resaltada, p.s.graficos.renglones[0].tile, "no el separador");
    assert_eq!(p.e.mem.u32(OPCIONES_CON_VALOR_CANTIDAD), 0, "fuera del arreglo del juego");
    // Otra visita vuelve a usar las mismas opciones.
    let antes: Vec<u32> = p.s.graficos.renglones.iter().map(|r| r.opcion).collect();
    p.s.abrir_graficos(&mut p.e, &PANEL, Some(Lengua::Espanol));
    assert_eq!(p.s.graficos.renglones.iter().map(|r| r.opcion).collect::<Vec<_>>(), antes);
    assert_eq!(p.m.borrow().filas.len(), 6);
}

const OPCIONES_CON_VALOR_CANTIDAD: u32 = idioma::OPCIONES_CON_VALOR + 8;

#[test]
fn lo_que_espera_un_reinicio_queda_en_rojo_y_se_avisa_al_volver() {
    let mut p = abierta("gra-rojo", [0, 0, 0]);
    assert_eq!(p.se_ve(2), ("OFF".into(), false));
    p.elige(2, 1);
    assert_eq!(p.se_ve(2), ("ON".into(), true));
    p.pasan(100);
    assert_eq!(guardadas(), 0, "todavía se está eligiendo");
    p.pasan(2000);
    assert_eq!(guardadas(), 1);
    assert_eq!(p.vuelve(), [frases(None).reiniciar.as_bytes().to_vec()]);
    p.pasan(3000);
    assert_eq!((guardadas(), p.m.borrow().mensajes.len()), (1, 1), "una sola vez");
}

#[test]
fn volver_al_valor_de_antes_saca_el_rojo_y_no_avisa() {
    let mut p = abierta("gra-vuelta", [0, 0, 0]);
    p.elige(2, 1);
    p.elige(2, 0);
    assert_eq!(p.se_ve(2), ("OFF".into(), false));
    assert!(p.vuelve().is_empty());
    assert_eq!(guardadas(), 1, "al salir se guarda sin esperar");
}

#[test]
fn el_perfil_pone_al_dia_las_otras_filas() {
    let mut p = abierta("gra-perfil", [0, 0, 0]);
    p.elige(0, 1);
    assert_eq!((p.se_ve(0), p.se_ve(1)), (("PC".into(), false), ("ON".into(), true)));
}

#[test]
fn el_valor_propio_del_ini_se_ve_hasta_que_se_elige_otro() {
    let mut p = abierta("gra-propio", [0, 2, 0]);
    let opcion = p.s.graficos.renglones[1].opcion;
    assert_eq!((p.se_ve(1).0, p.e.mem.u32(opcion + CANTIDAD)), ("777".into(), 3));
    p.elige(1, 0);
    assert_eq!((p.se_ve(1).0, p.e.mem.u32(opcion + CANTIDAD)), ("OFF".into(), 2));
    // «Deshacer» pide el que ya no está: queda como estaba y no se guarda nada más.
    p.pasan(2000);
    p.elige(1, 2);
    p.pasan(4000);
    assert_eq!((p.se_ve(1).0, p.e.mem.u32(opcion + VALOR), guardadas()), ("OFF".into(), 0, 1));
}

#[test]
fn lo_que_cambia_el_menu_rapido_se_ve_en_la_pagina() {
    let mut p = abierta("gra-rapido", [0, 0, 0]);
    p.pasan(0);
    FALSO.with_borrow_mut(|f| f.valores[2] = 1);
    p.pasan(100);
    assert_eq!(p.se_ve(2).0, "OFF");
    p.pasan(400);
    assert_eq!(p.se_ve(2), ("ON".into(), true));
    assert!(p.vuelve().is_empty(), "el aviso es de lo que se cambió acá");
}

#[test]
fn si_no_se_pudo_guardar_se_dice() {
    let mut p = abierta("gra-falla", [0, 0, 0]);
    FALSO.with_borrow_mut(|f| f.falla = true);
    p.elige(2, 1);
    assert_eq!(p.vuelve(), [frases(None).fallo.as_bytes().to_vec()]);
}

#[test]
fn el_menu_de_antes_no_se_toca_mas() {
    let mut p = abierta("gra-otro", [0, 0, 0]);
    let (opcion, tile) = (p.s.graficos.renglones[2].opcion, p.s.graficos.renglones[2].tile);
    p.s.graficos.menu = None;
    p.e.mem.set_u32(opcion + VALOR, 1);
    p.s.cambiar_graficos(&mut p.e, opcion, &PANEL, Instant::now());
    p.pasan(9000);
    assert_eq!(p.m.borrow().textos[&(tile, USER_0)], b"OFF");
    assert_eq!(guardadas(), 0);
}
