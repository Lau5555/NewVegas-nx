//! Las partidas por personaje, con archivos de verdad y el menú de mentira de `pruebas`.
use super::*;
use crate::pruebas::{mundo, un_solo_modo, Prueba};
use engine_core::abi::RetVal;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

const JUEGO: &[u8] = br"C:\juego\Saves\";
const HABILITADA: u32 = 0x2222;
const FILA: u32 = 0x910;
const CARGAR: u32 = 0x902;
const VACIADA: u32 = 0x4000;
const TABLA: u32 = 0x0100_0000;
const RESALTADA: u32 = 0x4010;

thread_local! {
    static CARPETA: RefCell<PathBuf> = const { RefCell::new(PathBuf::new()) };
    static AJUSTES: RefCell<Vec<(u32, bool)>> = const { RefCell::new(Vec::new()) };
    static ENTRA: Cell<bool> = const { Cell::new(true) };
}

const PARTIDAS: Partidas = Partidas {
    disponible: || true,
    carpeta: |inmersivo| Some(CARPETA.with_borrow(|c| if inmersivo { c.join("Inmersivo") } else { c.clone() })),
    preparar: |_, n| {
        let c = CARPETA.with_borrow(|c| c.join(modo::carpeta_de_personaje(n)));
        ENTRA.get() && std::fs::create_dir_all(c).is_ok()
    },
    ajustes: |n, nuevo| AJUSTES.with_borrow_mut(|a| a.push((n, nuevo))),
};

fn cabecera(nombre: &[u8]) -> Vec<u8> {
    let mut c = b"FO3SAVEGAME".to_vec();
    c.extend([0; 8]);
    c.push(b'|');
    c.extend([0; 64]);
    c.push(b'|');
    for _ in 0..3 {
        c.extend([7, 0, 0, 0, b'|']);
    }
    c.extend((nombre.len() as u16).to_le_bytes());
    c.push(b'|');
    c.extend(nombre);
    c.extend(b"|resto");
    c
}

/// Una partida guardada `hace` segundos después de la primera.
fn guardar(carpeta: &str, archivo: &str, nombre: &[u8], hace: u64) {
    let c = CARPETA.with_borrow(|c| c.join(carpeta));
    std::fs::create_dir_all(&c).unwrap();
    std::fs::write(c.join(archivo), cabecera(nombre)).unwrap();
    let a = std::fs::File::options().write(true).open(c.join(archivo)).unwrap();
    a.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000 + hace)).unwrap();
}

/// El menú principal con la página de cargar a la vista. Devuelve cuántas veces se leyó y se preparó la página.
fn abierto(nombre: &str) -> (Prueba, Rc<Cell<(u32, u32)>>) {
    let mut p = mundo(nombre);
    let dir = std::env::temp_dir().join(format!("menu-mods-{}-{nombre}/saves", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    CARPETA.set(dir);
    ENTRA.set(true);
    let (e, menu) = (&mut p.e, p.menu);
    e.mem.set_u32(menu + inmersivo::FILA_CARGAR, CARGAR);
    e.mem.set_u32(menu + inmersivo::RASGO_HABILITADA, HABILITADA);
    e.map(inmersivo::PARTIDAS & !0xfff, 0x1000);
    let (partidas, lista) = (e.mem.alloc(0x20), e.mem.alloc(8));
    e.mem.set_u32(inmersivo::PARTIDAS, partidas);
    e.mem.set_u32(partidas, lista);
    e.register_double(inmersivo::CARPETA_DE_PARTIDAS, |e, a| {
        e.mem.set_cstr(a[1], JUEGO);
        RetVal::into_ret(0u32)
    });
    let cuenta = Rc::new(Cell::new((0, 0)));
    let c = cuenta.clone();
    e.register_double(inmersivo::LEER_PARTIDAS, move |e, a| {
        c.set((c.get().0 + 1, c.get().1));
        let suya = CARPETA.with_borrow(|c| c.join(modo::carpeta_de_personaje(modo::personaje())));
        let hay = std::fs::read_dir(suya).is_ok_and(|d| d.flatten().any(|x| x.path().is_file()));
        let lista = e.mem.u32(a[0]);
        e.mem.set_u32(lista, u32::from(hay));
        RetVal::into_ret(0u32)
    });
    let c = cuenta.clone();
    e.register_double(PREPARAR_PAGINA, move |_, _| {
        c.set((c.get().0, c.get().1 + 1));
        RetVal::into_ret(0u32)
    });
    e.register_double(PARTIDAS_HABILITADAS, |_, _| RetVal::into_ret(1u32));
    e.register_double(PRIMERA_FILA, |_, _| RetVal::into_ret(FILA));
    e.register_double(TIENE_FILA, |_, a| RetVal::into_ret(u32::from(a[1] == FILA || a[1] == FILA + 1)));
    e.register_double(DATO_DE_FILA, |_, a| RetVal::into_ret(if a[1] == FILA { 0 } else { 0x77u32 }));
    for a in [PARTIDAS_FILTRAR, MOSTRAR_RESALTADA, SONIDO, VACIADA] {
        e.register_double(a, |_, _| RetVal::into_ret(0u32));
    }
    let resaltada = Rc::new(Cell::new(0));
    let r = resaltada.clone();
    e.register_double(VACIADA + 1, move |_, a| {
        r.set(a[1]);
        RetVal::into_ret(1u32)
    });
    e.register_double(RESALTADA, move |_, _| RetVal::into_ret(resaltada.get()));
    e.put_vtable(TABLA, &[VACIADA + 1, RESALTADA, 0, 0, 0, 0, 0, VACIADA]);
    e.mem.set_u32(menu + LISTA_PARTIDAS, TABLA);
    inmersivo::leer_partidas(e);
    cuenta.set((0, 0));
    (p, cuenta)
}

impl Prueba {
    fn cuadro(&mut self) {
        self.s.cuadro_personajes(&mut self.e, &PARTIDAS, frases(None));
    }
}

#[test]
fn cada_personaje_tiene_su_lugar_y_se_pasa_de_uno_a_otro() {
    let _solo = un_solo_modo();
    let (mut p, cuenta) = abierto("personajes");
    let menu = p.menu;

    // Un solo personaje: la fila dice quién es, sin sacar el mando de la última partida, y explica cómo tener otro.
    guardar("", "Save 1.fos", b"Ana", 0);
    inmersivo::leer_partidas(&mut p.e);
    cuenta.set((0, 0));
    assert!(!p.s.revisar_personajes(&mut p.e, &PARTIDAS) && !p.s.personajes.varios());
    assert!(!p.s.clic_personajes(&mut p.e, menu, CLIC_CERRAR, FILA), "sin la fila puesta");
    p.e.vcall(menu + LISTA_PARTIDAS, RESALTAR, &args![FILA + 1]);
    p.cuadro();
    assert_eq!((p.texto(FILA), p.numero(FILA, HABILITADA)), (b"< Ana (1 of 1) >".to_vec(), 1));
    assert_eq!(p.e.vcall(menu + LISTA_PARTIDAS, FILA_RESALTADA, &args![]).u32(), FILA + 1);
    assert!(!p.s.clic_personajes(&mut p.e, menu, CLIC_CERRAR, FILA + 1), "las partidas se cargan como siempre");
    assert!(p.s.clic_personajes(&mut p.e, menu, CLIC_CERRAR, FILA));
    p.cuadro();
    p.cuadro();
    assert_eq!(p.m.borrow().mensajes, [frases(None).unico.as_bytes()]);
    assert_eq!((modo::personaje(), cuenta.get()), (0, (0, 0)));
    p.m.borrow_mut().mensajes.clear();
    p.m.borrow_mut().numeros.clear();

    // Una partida nueva va aparte, y no queda ninguna del otro para volver al morir.
    p.s.personaje_nuevo(&mut p.e, &PARTIDAS);
    assert_eq!((modo::personaje(), cuenta.get()), (1, (1, 0)));
    assert_eq!(AJUSTES.take(), [(1, true)], "empieza con los ajustes puestos");
    assert!(!inmersivo::hay_partidas(&p.e));
    // Empezar otra vez sin haber guardado usa el mismo lugar.
    p.s.personaje_nuevo(&mut p.e, &PARTIDAS);
    assert_eq!(modo::personaje(), 1);

    // De vuelta en el menú sin guardar, se sigue con el que tiene partidas.
    assert!(p.s.revisar_personajes(&mut p.e, &PARTIDAS));
    assert_eq!(modo::personaje(), 0);

    // Con partidas de los dos, al abrir el juego queda el último que guardó.
    guardar("Personaje 1", "autosave.fos", "Íñigo".chars().map(|c| c as u8).collect::<Vec<_>>().as_slice(), 60);
    p.s.personajes.usado = [None; 2];
    assert!(p.s.revisar_personajes(&mut p.e, &PARTIDAS));
    assert_eq!(modo::personaje(), 1);
    inmersivo::leer_partidas(&mut p.e);
    // Y en la misma sesión, el que se venía usando.
    guardar("", "Save 2.fos", b"Ana", 120);
    assert!(!p.s.revisar_personajes(&mut p.e, &PARTIDAS));

    // La fila dice de quién son; una vez puesta, no se toca más.
    p.cuadro();
    assert_eq!(p.texto(FILA), b"< \xcd\xf1igo (2 of 2) >");
    assert_eq!(p.numero(FILA, HABILITADA), 1);
    p.m.borrow_mut().textos.clear();
    p.cuadro();
    assert!(p.m.borrow().textos.is_empty());

    // Sólo nuestra fila, y sólo cargando desde el menú principal.
    assert!(!p.s.clic_personajes(&mut p.e, menu, CLIC_CERRAR, FILA + 1));
    assert!(!p.s.clic_personajes(&mut p.e, menu, CLIC_CERRAR, 0));
    for bandera in [EN_PARTIDA, MODO_GUARDAR, OCUPADO, SIN_CERRAR] {
        p.m.borrow_mut().banderas = bandera;
        assert!(!p.s.clic_personajes(&mut p.e, menu, CLIC_CERRAR, FILA));
    }
    p.m.borrow_mut().banderas = 0;
    assert!(p.s.clic_personajes(&mut p.e, menu, CLIC_BORRAR, 0), "no hay partida que borrar");

    // Pasa al otro en el cuadro siguiente, y vuelve a empezar después del último.
    cuenta.set((0, 0));
    p.e.mem.set_u32(menu + PARTIDA_ELEGIDA, 0x55);
    assert!(p.s.clic_personajes(&mut p.e, menu, CLIC_CERRAR, FILA));
    assert_eq!(modo::personaje(), 1);
    p.cuadro();
    assert_eq!((modo::personaje(), cuenta.get()), (0, (1, 1)));
    assert_eq!((p.e.mem.u32(menu + PARTIDA_ELEGIDA), p.numero(CARGAR, HABILITADA)), (0, 1));
    p.m.borrow_mut().numeros.clear();
    p.cuadro();
    assert_eq!(p.texto(FILA), b"< Ana (1 of 2) >");

    // Sin lugar para otro, la partida nueva sigue con las de ahora y el próximo menú lo dice.
    ENTRA.set(false);
    p.s.personaje_nuevo(&mut p.e, &PARTIDAS);
    assert_eq!(modo::personaje(), 0);
    p.m.borrow_mut().banderas = OCUPADO;
    p.cuadro();
    assert!(p.m.borrow().mensajes.is_empty());
    p.m.borrow_mut().banderas = EN_PARTIDA;
    p.cuadro();
    p.cuadro();
    assert_eq!(p.m.borrow().mensajes, [frases(None).fallo.as_bytes()]);

    // Los números de los que ya tienen partidas no se vuelven a usar.
    ENTRA.set(true);
    guardar("Personaje 3", "Save 1.fos", b"Tres", 10);
    p.s.personaje_nuevo(&mut p.e, &PARTIDAS);
    assert_eq!(modo::personaje(), 2);
    assert!(modo::elegir_personaje(0, JUEGO));
}

#[test]
fn izquierda_y_derecha_cambian_y_la_fila_muestra_la_ultima_partida() {
    let _solo = un_solo_modo();
    let (mut p, _) = abierto("personajes-mando");
    let (menu, lista) = (p.menu, p.menu + LISTA_PARTIDAS);
    // Sin la fila puesta, el mando sigue siendo del juego.
    p.e.vcall(lista, RESALTAR, &args![FILA]);
    assert!(!p.s.mando_personajes(&mut p.e, menu, DERECHA));

    for (n, carpeta) in ["", "Personaje 1", "Personaje 2"].into_iter().enumerate() {
        guardar(carpeta, "Save 1.fos", &[b'A' + n as u8], n as u64);
    }
    p.s.personajes.usado = [Some(0), None];
    p.s.revisar_personajes(&mut p.e, &PARTIDAS);
    assert_eq!(modo::personaje(), 0);
    p.e.vcall(lista, RESALTAR, &args![0u32]);
    p.cuadro();
    assert_eq!(p.e.vcall(lista, FILA_RESALTADA, &args![]).u32(), FILA, "queda resaltada al abrir");
    for (boton, quien) in [(DERECHA, 1), (DERECHA, 2), (DERECHA, 0), (IZQUIERDA, 2), (IZQUIERDA, 1), (IZQUIERDA, 0)] {
        assert!(p.s.mando_personajes(&mut p.e, menu, boton));
        p.cuadro();
        assert_eq!(modo::personaje(), quien);
        // El juego vuelve a armar la página, con la fila apagada.
        p.m.borrow_mut().numeros.remove(&(FILA, HABILITADA));
        p.cuadro();
        assert!(p.texto(FILA).starts_with(&[b'<', b' ', b'A' + quien as u8, b' ']));
    }
    let puestos = [(1, false), (2, false), (0, false), (2, false), (1, false), (0, false)];
    assert!(AJUSTES.take().ends_with(&puestos), "cada uno con sus ajustes");
    assert!(!p.s.mando_personajes(&mut p.e, menu, 1), "arriba y abajo son del juego");

    // La lista: la fila, la partida más nueva y otra.
    let filas = [(FILA, 0), (FILA + 1, 0x77), (FILA + 2, 0x88)].map(|(tile, dato)| {
        let x = p.e.mem.alloc(8);
        p.e.mem.set_u32(x, tile);
        p.e.mem.set_u32(x + DATO, dato);
        x
    });
    let nodos = [lista + 4, p.e.mem.alloc(8), p.e.mem.alloc(8)];
    for i in 0..3 {
        p.e.mem.set_u32(nodos[i], filas[i]);
        p.e.mem.set_u32(nodos[i] + 4, nodos.get(i + 1).copied().unwrap_or(0));
    }
    let borrar = p.e.mem.u32(menu + BOTON_SUBIR);
    p.m.borrow_mut().numeros.insert((borrar, TARGET), 1);
    assert_eq!(con_la_ultima(&mut p.e, menu, |e| e.mem.u32(filas[0] + DATO)), 0x77);
    assert_eq!((p.e.mem.u32(filas[0] + DATO), p.numero(borrar, TARGET)), (0, 0), "queda como estaba");

    // Con otra fila, guardando o sin partidas, lo del juego.
    p.m.borrow_mut().banderas = MODO_GUARDAR;
    assert_eq!(con_la_ultima(&mut p.e, menu, |e| e.mem.u32(filas[0] + DATO)), 0);
    p.m.borrow_mut().banderas = 0;
    p.e.vcall(lista, RESALTAR, &args![FILA + 1]);
    assert_eq!(con_la_ultima(&mut p.e, menu, |e| e.mem.u32(filas[0] + DATO)), 0);
    assert!(!p.s.mando_personajes(&mut p.e, menu, DERECHA));
    p.e.vcall(lista, RESALTAR, &args![FILA]);
    p.e.mem.set_u32(nodos[0] + 4, 0);
    assert_eq!(con_la_ultima(&mut p.e, menu, |e| e.mem.u32(filas[0] + DATO)), 0);
    assert!(modo::elegir_personaje(0, JUEGO));
}

#[test]
fn el_nombre_sale_de_la_partida_y_entra_en_la_fila() {
    let _solo = un_solo_modo();
    let c = cabecera(b"Ana");
    assert_eq!(nombre_de(&c).unwrap(), b"Ana");
    assert_eq!((c[0x66], c[0x67]), (b'|', b'A'), "como en una partida de verdad");
    assert_eq!(nombre_de(&cabecera(b"A\nB\0C")).unwrap(), b"A B");
    for largo in 0..c.len() - 6 {
        assert_eq!(nombre_de(&c[..largo]), None);
    }
    assert_eq!(nombre_de(&[0; 0x200]), None);

    let ranura = |numero, nombre: &[u8]| Ranura { numero, nombre: nombre.to_vec(), fecha: SystemTime::UNIX_EPOCH };
    for l in [None, Some(Lengua::Espanol), Some(Lengua::Frances), Some(Lengua::Italiano), Some(Lengua::Aleman)] {
        let f = frases(l);
        for t in [f.nuevo, f.de, f.fallo] {
            assert!(!latin(t).contains(&b'?') && !t.contains("  "), "{t}");
        }
        let mut p = Personajes::nuevo();
        p.ranuras = vec![ranura(0, &[b'W'; 60]), ranura(999, b"x")];
        assert_eq!(p.fila(f).len(), LARGO);
        // El que está en uso todavía no guardó.
        p.ranuras.remove(0);
        assert!(p.varios() && p.fila(f).len() <= LARGO);
        assert!(p.fila(f).ends_with(latin(&format!("{} (1 {} 2) >", f.nuevo, f.de)).as_slice()));
    }
}
