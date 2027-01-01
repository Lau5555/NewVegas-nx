//! «Gráficos» contra el menú de mentira de `pruebas`, con un panel de tres filas.
use super::*;
use crate::pruebas::{cstr, mundo, Prueba};
use std::cell::RefCell;

/// Perfil (cambia también la sombra), sombra (espera un reinicio, con un valor propio) y una avanzada.
#[derive(Clone, Default)]
struct Falso {
    valores: [usize; 3],
    base: [usize; 3],
    al_abrir: [usize; 3],
    guardadas: usize,
    deshechas: usize,
    falla: bool,
    /// Cuadros en que la página dijo que se ve.
    vistas: usize,
}

thread_local!(static FALSO: RefCell<Falso> = RefCell::default());

const PANEL: Panel = Panel {
    pagina: PaginaPropia::Graficos,
    disponible: || true,
    filas: |es| {
        let fila = |id, grupo, texto, valores| Fila {
            id,
            grupo,
            texto,
            valores,
            explica: ["", "Lo que hace."][usize::from(id == 1)],
        };
        vec![
            fila(0, Some("RENDIMIENTO"), if es { "Perfil" } else { "Profile" }, vec!["Switch", "PC"]),
            fila(1, Some("SOMBRAS"), "Sombra", vec!["OFF", "ON"]),
            fila(1000, None, "Bordes", vec!["OFF", "ON"]),
        ]
    },
    estado: |id| FALSO.with_borrow(|f| {
        let i = id.min(2);
        (f.valores[i], id != 0 && f.valores[i] != f.base[i])
    }),
    propio: |id, es| if id != 1 { "-" } else if es { "propio" } else { "own" },
    elegir: |id, valor| FALSO.with_borrow_mut(|f| {
        f.valores[id.min(2)] = valor;
        if id == 0 {
            f.valores[1] = valor;
        }
    }),
    a_la_vista: |_| FALSO.with_borrow_mut(|f| f.vistas += 1),
    guardar: || FALSO.with_borrow_mut(|f| {
        f.guardadas += 1;
        if f.falla { Err("llena".into()) } else { Ok(()) }
    }),
    recordar: || FALSO.with_borrow_mut(|f| f.al_abrir = f.valores),
    deshacer: || FALSO.with_borrow_mut(|f| {
        f.deshechas += 1;
        f.valores = f.al_abrir;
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
        let r = &self.s.graficos[0].renglones[i];
        self.e.mem.set_u32(r.opcion + VALOR, valor);
        let opcion = r.opcion;
        self.s.cambiar_graficos(&mut self.e, opcion, &PANEL, Instant::now());
    }
    fn se_ve(&self, i: usize) -> (String, bool) {
        let r = &self.s.graficos[0].renglones[i];
        let valor = self.m.borrow().textos[&(r.tile, USER_0)].clone();
        let rojo = self.numero(r.textos[0].0, 0x2700 + "systemcolor".len() as u32) == ROJO;
        (String::from_utf8(valor).unwrap(), rojo)
    }
    fn pasan(&mut self, ms: u64) {
        let ahora = Instant::now() + Duration::from_millis(ms);
        self.s.cuadro_graficos(&mut self.e, &PANEL, frases(PaginaPropia::Graficos, None), ahora);
    }
    fn boton(&mut self, codigo: i32) -> bool {
        let menu = self.menu;
        self.s.clic_graficos(&mut self.e, menu, codigo, &PANEL, Instant::now())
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
    p.s.opcion_nueva(
        &mut p.e,
        frases(PaginaPropia::Graficos, Some(Lengua::Espanol)).opcion,
        ABRIR_GRAFICOS,
        MODO_SETTINGS,
    );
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
    assert_eq!(p.m.borrow().resaltada, p.s.graficos[0].renglones[0].tile, "no el separador");
    assert_eq!(p.e.mem.u32(OPCIONES_CON_VALOR_CANTIDAD), 0, "fuera del arreglo del juego");
    // Otra visita vuelve a usar las mismas opciones.
    let antes: Vec<u32> = p.s.graficos[0].renglones.iter().map(|r| r.opcion).collect();
    p.s.abrir_graficos(&mut p.e, &PANEL, Some(Lengua::Espanol));
    assert_eq!(p.s.graficos[0].renglones.iter().map(|r| r.opcion).collect::<Vec<_>>(), antes);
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
    assert_eq!(p.vuelve(), [frases(PaginaPropia::Graficos, None).reiniciar.as_bytes().to_vec()]);
    p.pasan(3000);
    assert_eq!((guardadas(), p.m.borrow().mensajes.len()), (1, 1), "una sola vez");
}

#[test]
fn avisa_que_se_ve_solo_mientras_esta_abierta() {
    let vistas = || FALSO.with_borrow(|f| f.vistas);
    let mut p = abierta("graficos-vista", [0, 0, 0]);
    let antes = vistas();
    p.pasan(10);
    p.pasan(10);
    assert_eq!(vistas(), antes + 2);
    p.vuelve();
    let al_salir = vistas();
    p.pasan(10);
    assert_eq!(vistas(), al_salir);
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
    let opcion = p.s.graficos[0].renglones[1].opcion;
    assert_eq!((p.se_ve(1).0, p.e.mem.u32(opcion + CANTIDAD)), ("propio".into(), 3));
    p.elige(1, 0);
    assert_eq!((p.se_ve(1).0, p.e.mem.u32(opcion + CANTIDAD)), ("OFF".into(), 2));
    // Pedir el que ya no está deja todo como estaba y no guarda nada más.
    p.pasan(2000);
    p.elige(1, 2);
    p.pasan(4000);
    assert_eq!((p.se_ve(1).0, p.e.mem.u32(opcion + VALOR), guardadas()), ("OFF".into(), 0, 1));
}

/// Con el valor propio puesto, el perfil lo saca y «Deshacer» lo trae: nunca se dibuja otro texto.
#[test]
fn deshacer_trae_el_valor_propio_aunque_se_haya_guardado() {
    let mut p = abierta("gra-deshacer", [0, 2, 0]);
    let opcion = p.s.graficos[0].renglones[1].opcion;
    p.elige(0, 1);
    p.elige(1, 0);
    p.elige(2, 1);
    p.pasan(2000);
    assert_eq!((p.se_ve(1).0, guardadas()), ("OFF".into(), 1));
    assert!(p.boton(CLIC_SUBIR));
    assert_eq!([p.se_ve(0), p.se_ve(1), p.se_ve(2)].map(|v| v.0), ["Switch", "propio", "OFF"]);
    assert_eq!((p.e.mem.u32(opcion + VALOR), p.e.mem.u32(opcion + CANTIDAD)), (2, 3));
    assert!(p.vuelve().is_empty(), "no queda nada que avisar ni que guardar");
    assert_eq!(guardadas(), 1);
    assert!(!p.boton(CLIC_SUBIR), "fuera de la página, el clic es del juego");
}

/// Un valor propio que aparece con la página ya hecha: las filas no se vuelven a crear.
#[test]
fn un_valor_propio_puede_aparecer_despues() {
    let mut p = abierta("gra-despues", [0, 1, 0]);
    FALSO.with_borrow_mut(|f| f.valores[1] = 2);
    p.pasan(500);
    assert_eq!(p.se_ve(1).0, "propio");
    p.s.graficos[0].menu = None;
    p.s.abrir_graficos(&mut p.e, &PANEL, None);
    assert_eq!(p.se_ve(1).0, "propio");
}

#[test]
fn el_boton_del_mando_no_rompe_la_lista() {
    let mut p = abierta("gra-device", [0, 0, 0]);
    p.elige(2, 1);
    assert!(p.boton(CLIC_BAJAR));
    assert_eq!((p.se_ve(2).0, FALSO.with_borrow(|f| f.deshechas)), ("ON".into(), 0));
    // Cerrar el menú sigue siendo del juego, pero antes se guarda.
    assert!(!p.boton(CLIC_CERRAR));
    assert_eq!(guardadas(), 1);
}

#[test]
fn si_deshacer_no_se_pudo_escribir_se_intenta_al_salir() {
    let mut p = abierta("gra-debe", [0, 0, 0]);
    FALSO.with_borrow_mut(|f| f.falla = true);
    p.elige(2, 1);
    assert!(p.boton(CLIC_SUBIR));
    assert_eq!(p.se_ve(2), ("OFF".into(), false));
    FALSO.with_borrow_mut(|f| f.falla = false);
    assert!(p.vuelve().is_empty());
    assert_eq!(guardadas(), 1);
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
    // El plazo vence y falla; sin tocar nada más no se insiste en cada cuadro.
    p.pasan(2000);
    p.pasan(3000);
    p.pasan(4000);
    assert_eq!(guardadas(), 1);
    assert_eq!(p.vuelve(), [frases(PaginaPropia::Graficos, None).fallo.as_bytes().to_vec()]);
    assert_eq!(guardadas(), 2, "al salir se prueba otra vez");
}

#[test]
fn si_el_segundo_intento_guarda_no_se_dice_nada_malo() {
    let mut p = abierta("gra-segundo", [0, 0, 0]);
    FALSO.with_borrow_mut(|f| f.falla = true);
    p.elige(2, 1);
    p.pasan(2000);
    FALSO.with_borrow_mut(|f| f.falla = false);
    assert_eq!(p.vuelve(), [frases(PaginaPropia::Graficos, None).reiniciar.as_bytes().to_vec()]);
}

#[test]
fn el_menu_de_antes_no_se_toca_mas() {
    let mut p = abierta("gra-otro", [0, 0, 0]);
    let (opcion, tile) = (p.s.graficos[0].renglones[2].opcion, p.s.graficos[0].renglones[2].tile);
    p.s.graficos[0].menu = None;
    p.e.mem.set_u32(opcion + VALOR, 1);
    p.s.cambiar_graficos(&mut p.e, opcion, &PANEL, Instant::now());
    p.pasan(9000);
    assert_eq!(p.m.borrow().textos[&(tile, USER_0)], b"OFF");
    assert_eq!(guardadas(), 0);
}

#[test]
fn el_rojo_se_repone_si_el_juego_lo_pisa() {
    let mut p = abierta("gra-pisado", [0, 0, 0]);
    let color = 0x2700 + "systemcolor".len() as u32;
    let textos = p.s.graficos[0].renglones[2].textos;
    let suyos = textos.map(|t| p.numero(t.0, color));
    p.elige(2, 1);
    for (hijo, _) in textos {
        p.m.borrow_mut().numeros.insert((hijo, color), 1);
    }
    p.pasan(3000);
    assert_eq!(textos.map(|t| p.numero(t.0, color)), [ROJO; 2]);
    p.elige(2, 0);
    assert_eq!(textos.map(|t| p.numero(t.0, color)), suyos, "vuelve el de antes");
}

#[test]
fn si_el_menu_desaparece_se_guarda_y_se_suelta() {
    let mut p = abierta("gra-nulo", [0, 0, 0]);
    let opcion = p.s.graficos[0].renglones[2].opcion;
    p.elige(2, 1);
    p.e.mem.set_u32(START_MENU, 0);
    // Un cambio que llega tarde no toca nada.
    p.elige(2, 0);
    assert_eq!(FALSO.with_borrow(|f| f.valores[2]), 1);
    p.pasan(0);
    assert_eq!((guardadas(), p.s.graficos[0].menu), (1, None));
    assert!(p.s.graficos[0].renglones.iter().all(|r| r.tile == 0 && r.dibujado.is_none()));
    let menu = p.menu;
    p.e.mem.set_u32(START_MENU, menu);
    p.s.cambiar_graficos(&mut p.e, opcion, &PANEL, Instant::now());
    p.pasan(9000);
    assert_eq!(guardadas(), 1, "una sola vez");
}

#[test]
fn las_dos_paginas_no_se_mezclan() {
    const OTRA: Panel = Panel { pagina: PaginaPropia::Jugabilidad, ..PANEL };
    let mut p = abierta("graficos-dos", [0, 0, 0]);
    p.s.graficos[0].soltar();
    p.s.abrir_graficos(&mut p.e, &OTRA, Some(Lengua::Espanol));
    let fila = |p: &Prueba, i: usize| p.s.graficos[i].renglones[0].opcion;
    let (grafica, otra) = (fila(&p, 0), fila(&p, 1));
    assert_eq!(p.e.mem.u32(grafica + 0x2c), CAMBIAR_GRAFICOS);
    assert_eq!(p.e.mem.u32(otra + 0x2c), CAMBIAR_JUGABILIDAD);
    p.e.mem.set_u32(otra + VALOR, 1);
    p.s.cambiar_graficos(&mut p.e, otra, &PANEL, Instant::now());
    assert_eq!(FALSO.with_borrow(|f| f.valores[0]), 0, "no es de esa página");
    p.s.cambiar_graficos(&mut p.e, otra, &OTRA, Instant::now());
    assert_eq!(FALSO.with_borrow(|f| f.valores[0]), 1);
    let menu = p.menu;
    assert!(!p.s.clic_graficos(&mut p.e, menu, CLIC_SUBIR, &PANEL, Instant::now()));
    assert!(p.s.clic_graficos(&mut p.e, menu, CLIC_SUBIR, &OTRA, Instant::now()));
}

#[test]
fn al_pie_se_explica_la_elegida_y_al_salir_queda_como_estaba() {
    let mut p = abierta("gra-pie", [0, 0, 0]);
    let version = p.e.mem.u32(p.menu + VERSION);
    assert_ne!(version, 0);
    for (rasgo, valor) in [(Y, 900), (ANCHO_DEL_TEXTO, 77), (ALTO, 90)] {
        p.m.borrow_mut().numeros.insert((version, rasgo), valor);
    }
    let sombra = p.s.graficos[0].renglones[1].tile;
    p.pasan(0);
    assert_eq!(p.numero(version, ANCHO_DEL_TEXTO), 77, "la primera no dice nada");
    p.m.borrow_mut().resaltada = sombra;
    p.pasan(0);
    assert_eq!(p.m.borrow().textos[&(version, STRING)], b"Lo que hace.");
    assert_eq!((p.numero(version, VISIBLE), p.numero(version, ANCHO_DEL_TEXTO)), (1, ANCHO_DEL_PIE));
    assert_eq!(p.numero(version, Y), 900 - (90 - RENGLON_DEL_PIE));
    p.pasan(0);
    assert_eq!(p.numero(version, Y), 900 - (90 - RENGLON_DEL_PIE), "no sigue subiendo");
    p.vuelve();
    assert_eq!((p.numero(version, VISIBLE), p.numero(version, FONT)), (0, LETRA_VERSION));
    assert_eq!((p.numero(version, Y), p.numero(version, ANCHO_DEL_TEXTO)), (900, 77));
    assert!(p.s.graficos[0].pie.is_none());
}
