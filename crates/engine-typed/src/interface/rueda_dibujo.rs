//! El dibujo de la rueda de objetos: el de la rueda de compañeros del juego (sus imágenes, sus gajos y su
//! orden), colgado de la rueda de accesos. Con la rueda nuestra se esconden los cuadritos del juego; con la
//! del juego, éste.
use super::hotkeys_wheel::{
    get_string, hotkey_tile, is_trait_true, set_string, set_trait_from_int, HOTKEY_ASSIGNED_NAME,
    HOTKEY_ICON_NAME, P_WHEEL, TRAIT_STRING, TRAIT_VISIBLE,
};
use super::menu_manager_p2::child_by_name;
use super::rueda;
use engine_core::ptr::Ptr;
use engine_core::{typed_call, Engine};
use mando_mano::rueda::{GAJOS, LUGARES, MUNICION};
use std::f32::consts::PI;
use std::fmt::Write;

const NOMBRE: &str = "nv_rueda";
const LADO: f32 = 560.0;
/// A qué distancia del centro va cada ícono, y su tamaño.
const RADIO: f32 = 165.0;
const ICONO: f32 = 72.0;
/// Los nombres de las categorías del inventario del juego, en el orden de `rueda::LADOS`, y el de la munición.
const CATEGORIAS: [u32; 3] = [0x011d_29b8, 0x011d_40b4, 0x011d_4d50];
const MUNICIONES: u32 = 0x011d_3258;

const DIBUJO: &str = r#"<rect name="nv_rueda">
<_nv_px> 0 </_nv_px> <_nv_py> 0 </_nv_py> <_nv_gajo> -1 </_nv_gajo>
<locus> &true; </locus> <systemcolor> &hudmain; </systemcolor> <depth> 10 </depth>
<width> 560 </width> <height> 560 </height>
<x> <copy src="screen()" trait="width"/> <sub src="me()" trait="width"/> <div> 2 </div>
 <sub src="me()" trait="_nv_px"/> </x>
<y> <copy src="screen()" trait="height"/> <sub src="me()" trait="height"/> <div> 2 </div>
 <sub src="me()" trait="_nv_py"/> </y>
<image name="nv_rueda_fondo"> <filename> Interface\companion_wheel\hud_comp_bkg.dds </filename> <zoom> &scale; </zoom>
 <x> -11 </x> <y> -11 </y> <width> 582 </width> <height> 582 </height> <brightness> 128 </brightness>
 <alpha> <copy src="globals()" trait="_background_fill_alpha"/> </alpha> <depth> 1 </depth> </image>
<image name="nv_rueda_aro"> <filename> Interface\companion_wheel\hud_comp_pie.dds </filename> <zoom> &scale; </zoom>
 <width> 560 </width> <height> 560 </height> <alpha> 255 </alpha> <depth> 2 </depth> </image>
<text name="nv_rueda_titulo"> <x> 280 </x> <y> 62 </y> <justify> &center; </justify>
 <wrapwidth> 220 </wrapwidth> <string> </string> <depth> 4 </depth> </text>
<text name="nv_rueda_pagina"> <x> 280 </x> <y> 98 </y> <justify> &center; </justify>
 <string> </string> <depth> 4 </depth> </text>
<text name="nv_rueda_nombre"> <x> 280 </x>
 <y> <copy src="me()" trait="height"/> <div> -2 </div> <add> 455 </add> </y> <font> 3 </font>
 <justify> &center; </justify> <wrapwidth> 190 </wrapwidth> <string> </string> <depth> 4 </depth> </text>
"#;

/// El centro del ícono de un gajo.
fn centro(gajo: usize) -> (f32, f32) {
    let grados = if gajo < 4 { 45.0 } else { 105.0 } + 30.0 * gajo as f32;
    let (x, y) = (grados * PI / 180.0).sin_cos();
    (LADO / 2.0 + RADIO * x, LADO / 2.0 - RADIO * y)
}

fn texto() -> String {
    let mut t = String::from(DIBUJO);
    for (n, &lugar) in GAJOS.iter().enumerate() {
        let (x, y) = centro(n);
        let (x, y) = ((x - ICONO / 2.0).round(), (y - ICONO / 2.0).round());
        let (archivo, visible) = if lugar == MUNICION {
            (r"interface\icons\typeicons\hot_keys_icon_ammoswap.dds".into(), "&true;".into())
        } else {
            (
                format!(r#"<copy src="parent()" trait="_nv_ico{n}"/>"#),
                format!(r#"<copy src="parent()" trait="_nv_hay{n}"/>"#),
            )
        };
        let _ = write!(
            t,
            r#"<_nv_ico{n}></_nv_ico{n}> <_nv_hay{n}> 0 </_nv_hay{n}>
<image name="nv_rueda_gajo{n}"> <filename> Interface\companion_wheel\hud_comp_slice{gajo}.dds </filename>
 <zoom> &scale; </zoom> <width> 560 </width> <height> 560 </height> <depth> 3 </depth>
 <visible> <copy src="parent()" trait="_nv_gajo"/> <eq> {n} </eq> </visible> </image>
<image name="nv_rueda_icono{n}"> <filename> {archivo} </filename> <zoom> &scale; </zoom> <depth> 4 </depth>
 <x> {x} </x> <y> {y} </y> <width> {ICONO} </width> <height> {ICONO} </height> <visible> {visible} </visible> </image>
"#,
            gajo = n + 1,
        );
    }
    t.push_str("</rect>\n");
    t
}

fn con_texto<R>(e: &mut Engine, texto: &[u8], f: impl FnOnce(&mut Engine, u32) -> R) -> R {
    e.with_stack(texto.len() as u32 + 1, |e, en| {
        e.mem.set_cstr(en.addr(), texto);
        f(e, en.addr())
    })
}

fn hijo(e: &mut Engine, de: u32, nombre: &str) -> u32 {
    con_texto(e, nombre.as_bytes(), |e, nombre| child_by_name(e, de, nombre))
}

fn rasgo(e: &mut Engine, nombre: u32) -> i32 {
    typed_call!(
        crate::dispatch::FAMILY,
        0x00a0_1860,
        crate::dispatch::text_traits::lookup(e, Ptr::new(nombre))
    )
}

fn rasgo_propio(e: &mut Engine, nombre: &str) -> i32 {
    con_texto(e, nombre.as_bytes(), rasgo)
}

fn escribir(e: &mut Engine, rueda: u32, cual: &str, texto: &[u8]) {
    let tile = hijo(e, rueda, cual);
    if tile != 0 {
        con_texto(e, texto, |e, texto| set_string(e, tile, TRAIT_STRING, texto));
    }
}

/// Lo que dice el juego en el idioma en que se juega.
fn dicho(e: &mut Engine, ajuste: u32) -> Vec<u8> {
    let texto = crate::game_update::readers::setting_string(e, ajuste);
    if texto == 0 {
        Vec::new()
    } else {
        e.mem.cstr(texto)
    }
}

/// Cuelga el dibujo, escondido, al crearse la pantalla de juego. Leer un dibujo pide el candado del
/// renderizador: al abrir la rueda, desde el hilo de los personajes, lo tiene tomado el principal, que
/// espera a ese hilo, y el juego queda congelado.
pub(super) fn armar(e: &mut Engine, padre: u32) {
    if padre == 0 || hijo(e, padre, NOMBRE) != 0 {
        return;
    }
    // Los rasgos propios, antes de que se lean.
    for n in 0..LUGARES {
        for nombre in [format!("_nv_ico{n}"), format!("_nv_hay{n}")] {
            registrar(e, &nombre);
        }
    }
    for nombre in ["_nv_px", "_nv_py", "_nv_gajo"] {
        registrar(e, nombre);
    }
    let dibujo = con_texto(e, NOMBRE.as_bytes(), |e, nombre| {
        let texto = texto();
        crate::dispatch::tile_graph::read_text(e, Ptr::new(padre), Ptr::new(nombre), texto.as_bytes()).addr()
    });
    if dibujo != 0 {
        set_trait_from_int(e, dibujo, TRAIT_VISIBLE, 0);
    }
}

/// La rueda del juego, recién mostrada: se ve un dibujo o el otro. Acá no se arma nada: ver [`armar`].
pub(super) fn vestir(e: &mut Engine, wheel: Ptr) {
    let padre = e.mem.u32(wheel.addr() + P_WHEEL);
    if padre == 0 {
        return;
    }
    let dibujo = hijo(e, padre, NOMBRE);
    // Sin dibujo, queda la del juego.
    let nuestra = dibujo != 0 && rueda::nuestra();
    for n in 0..LUGARES as u32 {
        let suyo = if n == u32::from(MUNICION) { hijo(e, padre, "IM_AmmoSwap") } else { hotkey_tile(e, wheel, n) };
        if suyo != 0 {
            set_trait_from_int(e, suyo, TRAIT_VISIBLE, i32::from(!nuestra));
        }
    }
    if dibujo == 0 {
        return;
    }
    set_trait_from_int(e, dibujo, TRAIT_VISIBLE, i32::from(nuestra));
    if nuestra {
        let x = crate::dispatch::tile::absolute_x(e, Ptr::new(padre));
        let y = crate::dispatch::tile::absolute_y(e, Ptr::new(padre));
        for (nombre, cuanto) in [("_nv_px", x), ("_nv_py", y)] {
            let cual = rasgo_propio(e, nombre);
            set_trait_from_int(e, dibujo, cual, cuanto.round() as i32);
        }
        pintar(e, wheel);
    }
}

fn registrar(e: &mut Engine, nombre: &str) {
    con_texto(e, nombre.as_bytes(), |e, nombre| {
        typed_call!(
            crate::dispatch::FAMILY,
            0x00a0_0940,
            crate::dispatch::tile_graph::add_user_trait(e, Ptr::new(nombre), -1)
        )
    });
}

/// Los íconos y los textos, sólo cuando cambia la página o la categoría.
pub(super) fn pintar(e: &mut Engine, wheel: Ptr) {
    let padre = e.mem.u32(wheel.addr() + P_WHEEL);
    let Some((categoria, pagina, paginas, _)) = rueda::a_la_vista() else { return };
    let dibujo = if padre == 0 { 0 } else { hijo(e, padre, NOMBRE) };
    if dibujo == 0 {
        return;
    }
    let (del_icono, puesto) = (rasgo(e, HOTKEY_ICON_NAME), rasgo(e, HOTKEY_ASSIGNED_NAME));
    for (n, &lugar) in GAJOS.iter().enumerate() {
        if lugar == MUNICION {
            continue;
        }
        let tile = hotkey_tile(e, wheel, lugar.into());
        let hay = tile != 0 && is_trait_true(e, tile, puesto);
        if hay {
            let icono = get_string(e, tile, del_icono);
            if icono != 0 {
                let cual = rasgo_propio(e, &format!("_nv_ico{n}"));
                set_string(e, dibujo, cual, icono);
            }
        }
        let cual = rasgo_propio(e, &format!("_nv_hay{n}"));
        set_trait_from_int(e, dibujo, cual, hay.into());
    }
    let titulo = dicho(e, CATEGORIAS[categoria]);
    escribir(e, dibujo, "nv_rueda_titulo", &titulo);
    let pagina = if paginas > 1 { format!("{}/{paginas}", pagina + 1) } else { String::from(" ") };
    escribir(e, dibujo, "nv_rueda_pagina", pagina.as_bytes());
    marcar(e, wheel);
}

/// El gajo marcado y su nombre.
pub(super) fn marcar(e: &mut Engine, wheel: Ptr) {
    let padre = e.mem.u32(wheel.addr() + P_WHEEL);
    let Some((.., marcado)) = rueda::a_la_vista() else { return };
    let dibujo = if padre == 0 { 0 } else { hijo(e, padre, NOMBRE) };
    if dibujo == 0 {
        return;
    }
    let gajo = GAJOS.iter().position(|&g| i32::from(g) == marcado);
    let cual = rasgo_propio(e, "_nv_gajo");
    set_trait_from_int(e, dibujo, cual, gajo.map_or(-1, |n| n as i32));
    let mut nombre = Vec::new();
    if marcado == i32::from(MUNICION) {
        nombre = dicho(e, MUNICIONES);
    } else if gajo.is_some() {
        let tile = hotkey_tile(e, wheel, marcado as u32);
        let texto = if tile == 0 { 0 } else { get_string(e, tile, TRAIT_STRING) };
        if texto != 0 {
            nombre = e.mem.cstr(texto);
        }
    }
    if nombre.is_empty() {
        nombre.push(b' ');
    }
    escribir(e, dibujo, "nv_rueda_nombre", &nombre);
}
