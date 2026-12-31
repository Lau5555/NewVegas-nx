//! «Language» contra el menú de mentira de `pruebas`. Los idiomas, lo guardado y las etapas se dan
//! a mano: leerlos y prepararlos se prueba en `idiomas`.
use super::*;
use crate::pruebas::{cstr, mundo, Prueba};

const LENGUAS: [Option<Lengua>; 5] = [
    None,
    Some(Lengua::Espanol),
    Some(Lengua::Frances),
    Some(Lengua::Italiano),
    Some(Lengua::Aleman),
];

/// Los dos arreglos de opciones, vacíos, y el constructor de las que tienen valor.
pub(crate) fn con_valores(e: &mut Engine) {
    for arreglo in [OPCIONES, OPCIONES_CON_VALOR] {
        let datos = e.mem.alloc(0x40);
        e.mem.set_u32(arreglo + 4, datos);
        e.mem.set_u32(arreglo + 8, 0);
    }
    e.register_double(OPCION_CON_VALOR_NUEVA, |e, a| {
        let valores = e.mem.alloc(4 * a[5]);
        assert_eq!(a.len(), 7 + if a[4] == BARRA { 0 } else { a[5] as usize });
        for (i, &v) in (0u32..).zip(&a[7..]) {
            e.mem.set_u32(valores + 4 * i, v);
        }
        for (donde, v) in [(4, a[1]), (0xc, a[3]), (0x1c, a[4]), (0x20, a[5]), (0x28, valores), (0x2c, a[2])] {
            e.mem.set_u32(a[0] + donde, v);
        }
        engine_core::abi::RetVal::into_ret(a[0])
    });
}

const FILA: u32 = 0x5000;

fn puesta(nombre: &str, voces: Vec<&'static str>) -> Prueba {
    let mut p = mundo(nombre);
    con_valores(&mut p.e);
    // La fila de una opción: su dirección corrida, para no mirar la lista.
    p.e.register_double(LISTA_FILA_DE, |e, a| engine_core::abi::RetVal::into_ret(FILA + (e.mem.u32(a[1]) & 0xfff)));
    let textos = (vec!["English", "Español"], vec!["Français"]);
    p.s.poner_idioma(&mut p.e, frases(Some(Lengua::Espanol)), [textos, (voces, vec!["Italiano"])]);
    p
}

impl Prueba {
    fn renglones_de(&self, arreglo: u32) -> Vec<u32> {
        let datos = self.e.mem.u32(arreglo + 4);
        (0..self.e.mem.u32(arreglo + 8)).map(|i| self.e.mem.u32(datos + 4 * i)).collect()
    }
    fn mover(&mut self, cual: Cual, valor: u32) {
        self.m.borrow_mut().banderas = GUARDANDO;
        let opcion = self.renglones_de(OPCIONES_CON_VALOR)[cual as usize];
        self.e.mem.set_u32(opcion + VALOR, valor);
        self.s.cambiar_idioma(&mut self.e, opcion, cual, 0);
    }
    fn pasa(&mut self, ms: u64, responde: Result<bool, String>, etapa: Etapa) -> Option<(usize, usize)> {
        let mut pedido = None;
        let ahora = Instant::now() + Duration::from_millis(ms);
        let elegir = |t, v| {
            pedido = Some((t, v));
            responde
        };
        let f = frases(None);
        assert!(self.s.seguir_idioma(&mut self.e, ahora, f, elegir, || etapa.clone()));
        pedido
    }
    fn salir(&mut self) {
        let lista = self.menu + LISTA_OPCIONES;
        self.m.borrow_mut().habilitadas.remove(&lista);
    }
    fn dicho(&self) -> Vec<String> {
        let m = self.m.borrow();
        m.mensajes.iter().map(|t| String::from_utf8(t.clone()).unwrap()).collect()
    }
}

#[test]
fn va_en_settings_con_los_idiomas_que_hay() {
    let p = puesta("idi-opcion", vec!["English", "Español", "Deutsch"]);
    let [opcion] = p.renglones_de(OPCIONES)[..] else { panic!() };
    assert_eq!(cstr(&p.e, p.e.mem.u32(opcion + 4)), b"Idioma");
    assert_eq!((p.e.mem.u32(opcion + 8), p.e.mem.u32(opcion + 0xc)), (ABRIR_IDIOMA, 4));
    let [textos, voces] = p.renglones_de(OPCIONES_CON_VALOR)[..] else { panic!() };
    assert_eq!((p.e.mem.u32(textos + 0x2c), p.e.mem.u32(voces + 0x2c)), (CAMBIAR_TEXTOS, CAMBIAR_VOCES));
    assert_eq!((p.e.mem.u32(textos + 0x20), p.e.mem.u32(voces + 0x20)), (3, 4));
    let segundo = p.e.mem.u32(p.e.mem.u32(textos + 0x28) + 4);
    assert_eq!(cstr(&p.e, segundo), b"Espa\xf1ol", "la ñ en la letra del juego");
}

/// El que falta se ve en gris, no se guarda, avisa al salir y el renglón vuelve al elegido.
#[test]
fn uno_que_falta_avisa_y_no_cambia_nada() {
    let mut p = puesta("idi-falta", vec!["English"]);
    p.s.abrir_idioma(&mut p.e);
    let [textos, voces] = p.renglones_de(OPCIONES_CON_VALOR)[..] else { panic!() };
    let hijo = FILA + (voces & 0xfff) + 0x1000;
    p.m.borrow_mut().numeros.insert((hijo, ALPHA), 255);
    p.mover(Cual::Voces, 1);
    assert_eq!(p.numero(hijo, ALPHA), APAGADO);
    p.mover(Cual::Voces, 0);
    assert_eq!(p.numero(hijo, ALPHA), 255);
    p.mover(Cual::Voces, 1);
    p.mover(Cual::Textos, 1);
    // Lo que está se guarda igual; lo que falta queda como estaba.
    assert_eq!(p.pasa(2000, Ok(true), Etapa::Nada), Some((1, 0)));
    assert!(p.dicho().is_empty());
    p.mover(Cual::Textos, 2);
    assert_eq!(p.pasa(9000, Ok(true), Etapa::Nada), None);
    p.m.borrow_mut().banderas = 0;
    p.salir();
    p.pasa(9000, Ok(true), Etapa::Nada);
    p.pasa(9000, Ok(true), Etapa::Nada);
    p.pasa(9000, Ok(true), Etapa::Nada);
    assert_eq!(p.dicho(), [frases(None).falta, frases(None).reiniciar]);
    assert_eq!((p.e.mem.u32(textos + VALOR), p.e.mem.u32(voces + VALOR)), (0, 0));
}

#[test]
fn en_la_pausa_no_aparece() {
    let mut p = puesta("idi-pausa", vec!["English", "Español"]);
    let opcion = p.renglones_de(OPCIONES)[0];
    for (principal, modo) in [(false, 0), (true, 4)] {
        p.s.antes_de_crear(&mut p.e, principal, |_, _| panic!("no se movió nada"));
        assert_eq!(p.e.mem.u32(opcion + 0xc), modo);
    }
    p.m.borrow_mut().banderas = EN_PARTIDA;
    let ahora = Instant::now();
    assert!(!p.s.seguir_idioma(&mut p.e, ahora, frases(None), |_, _| panic!(), || panic!()));
}

#[test]
fn abre_sus_renglones_y_los_centra_como_gameplay() {
    let mut p = puesta("idi-abre", vec!["English", "Español"]);
    p.e.mem.set_u32(p.menu + TILE_DEL_MENU, 0x30);
    p.m.borrow_mut().numeros.insert((0x30, USER_1), 420);
    p.s.abrir_idioma(&mut p.e);
    assert_eq!(p.m.borrow().modo, MODO_IDIOMA);
    assert_eq!(p.numero(0x30, 0x2700 + "_center_x".len() as u32), 420);
}

#[test]
fn cargar_pone_el_elegido_y_no_guarda() {
    let mut p = puesta("idi-cargar", vec!["English", "Español"]);
    let opcion = p.renglones_de(OPCIONES_CON_VALOR)[0];
    p.e.mem.set_u32(opcion + VALOR_DE_FABRICA, 7);
    p.s.cambiar_idioma(&mut p.e, opcion, Cual::Textos, 1);
    assert_eq!((p.e.mem.u32(opcion + VALOR), p.e.mem.u32(opcion + VALOR_DE_FABRICA)), (1, 0));
    assert_eq!(p.pasa(9000, Ok(true), Etapa::Nada), None);
}

#[test]
fn guarda_una_vez_cuando_se_deja_de_mover_y_avisa_al_salir() {
    let mut p = puesta("idi-guarda", vec!["English", "Español"]);
    p.s.abrir_idioma(&mut p.e);
    p.mover(Cual::Textos, 1);
    p.mover(Cual::Voces, 1);
    p.mover(Cual::Voces, 0);
    assert_eq!(p.pasa(100, Ok(true), Etapa::Nada), None);
    assert_eq!(p.pasa(2000, Ok(true), Etapa::Nada), Some((1, 0)));
    assert_eq!(p.pasa(9000, Ok(true), Etapa::Nada), None);
    assert!(p.dicho().is_empty(), "en la página no molesta");
    p.salir();
    p.m.borrow_mut().banderas = OCUPADO;
    p.pasa(9000, Ok(true), Etapa::Nada);
    assert!(p.dicho().is_empty(), "espera a que se cierre el otro mensaje");
    p.m.borrow_mut().banderas = 0;
    p.pasa(9000, Ok(true), Etapa::Nada);
    p.pasa(9000, Ok(true), Etapa::Nada);
    assert_eq!(p.dicho(), [frases(None).reiniciar]);
}

#[test]
fn salir_enseguida_tambien_guarda_y_volver_atras_no_avisa() {
    let mut p = puesta("idi-salir", vec!["English", "Español"]);
    p.s.abrir_idioma(&mut p.e);
    p.mover(Cual::Textos, 0);
    p.salir();
    assert_eq!(p.pasa(0, Ok(false), Etapa::Nada), Some((0, 0)));
    assert!(p.dicho().is_empty());
}

#[test]
fn muestra_el_avance_y_dice_cuando_esta() {
    let mut p = puesta("idi-avance", vec!["English", "Español"]);
    p.s.abrir_idioma(&mut p.e);
    p.mover(Cual::Textos, 1);
    p.pasa(2000, Ok(true), Etapa::Preparando(3));
    assert_eq!((p.texto(0x20), p.numero(0x20, VISIBLE)), (b"Preparing the language: 3%".to_vec(), 1));
    // Al salir el juego lo esconde: se vuelve a mostrar.
    p.salir();
    p.m.borrow_mut().numeros.insert((0x20, VISIBLE), 0);
    p.pasa(2000, Ok(true), Etapa::Preparando(3));
    assert_eq!(p.numero(0x20, VISIBLE), 1);
    assert_eq!(p.dicho(), [frases(None).quedarse]);
    p.pasa(2000, Ok(true), Etapa::Lista);
    p.pasa(2000, Ok(true), Etapa::Lista);
    assert_eq!(p.dicho()[1..], [frases(None).lista]);
    assert_eq!((p.texto(0x20), p.numero(0x20, VISIBLE)), (b"1.4".to_vec(), 0));
}

#[test]
fn los_fallos_se_dicen_una_vez() {
    let mut p = puesta("idi-fallo", vec!["English", "Español"]);
    p.mover(Cual::Textos, 1);
    p.pasa(0, Err("sin lugar".into()), Etapa::Nada);
    p.mover(Cual::Textos, 1);
    p.pasa(0, Ok(true), Etapa::Fallo("sin espacio".into()));
    p.pasa(0, Ok(true), Etapa::Fallo("sin espacio".into()));
    assert_eq!(p.dicho(), [frases(None).fallo; 2]);
}

#[test]
fn las_frases_entran_y_estan_en_la_letra_del_juego() {
    for f in LENGUAS.map(frases) {
        assert!(format!("{}: 100%", f.preparando).chars().count() <= LARGO, "{}", f.preparando);
        for t in [f.opcion, f.textos, f.voces, f.preparando, f.reiniciar, f.quedarse, f.lista, f.fallo, f.falta] {
            assert!(!latin(t).contains(&b'?'), "{t}");
        }
    }
}
