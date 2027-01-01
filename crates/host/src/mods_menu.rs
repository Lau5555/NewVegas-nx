//! «Mods» in the main menu, below «Settings»: turns the mods of the `mods` folder and the plugins
//! of `Data` on and off and changes their order, with the menu's own list, buttons and sounds.
//!
//! «Update», below it, looks for a newer version of the port and puts it in place (`actualizador`;
//! only the Switch host prepares it).
//!
//! «Language», inside «Settings», picks the language of the texts and that of the voices among those
//! whose files are there (`idiomas`; it too only on the Switch host).
//!
//! «Graphics», inside «Settings» and also while playing, has the quick menu's graphics options and
//! writes the same files; what waits for a restart is shown in red (only on the Switch).
//!
//! «Immersive Mode», above everything, turns on the hand aiming of the right Joy-Con and the mode's own
//! saves (`engine_core::inmersivo`; only on the Switch, and off at every start).
//!
//! Every new game starts a character with its own saves, and the first row of the main menu's «Load»
//! page goes from one character to the next (`menu_mods::Partidas`; only on the Switch).
//!
//! A fix of the `fixes` preset ([`crate::fixes`]): **not 1:1 with FalloutNV.exe**; in the
//! `vanilla` preset nothing here runs. The page is `crates/menu-mods`; without
//! `mods_carpeta::instalar` (only the Switch host calls it) the menu stays as it was.

use crate::fixes::Fix;
use d3d9_wgpu::frame_rate::panel;
use engine::engine_typed::interface::menu_selection::start_confirm_new_game;
use engine::prelude::*;
use engine::units::fallout_interface::startmenu::{
    start_menu_choose_settings, start_menu_create_inner, start_menu_create_menu_elements,
    start_menu_do_click, start_menu_do_gamepad, start_menu_do_idle, StartMenu,
};
use engine::units::fallout_interface::startmenu_p2::{
    start_menu_set_save_game_screenshot, start_menu_update_highlighted_save_game_info,
};

/// The row in [`crate::fixes::FIXES`]. `install` also registers [`menu_mods::ABRIR`],
/// [`menu_mods::ABRIR_ACTUALIZAR`], [`menu_mods::ABRIR_IDIOMA`],
/// [`menu_mods::ABRIR_GRAFICOS`], [`menu_mods::ALTERNAR_INMERSIVO`] and the change functions of the
/// new options: outside the exe's image, so they are not addresses of the game's.
pub const FIX: Fix = Fix {
    name: "Mods in the main menu",
    env: "NV_MODS_MENU",
    addresses: &[
        0x007c_baf0,
        0x007c_c6e0,
        0x007c_e9b0,
        0x007c_efc0,
        0x007c_f9a0,
        0x007d_0700,
        0x007d_32b0,
        0x007d_4df0,
        0x007d_51a0,
    ],
    summary: "the main menu gets a Mods page, below Settings, where the mods and plugins are \
              turned on and off and put in order, Settings gets a Language page for the texts \
              and the voices, from the next start on, and a Graphics page with the quick \
              menu's options, a Tweaks page with the motion controls, the field of view and the reticle, and \
              Controls gets the rumble's strength; on the Switch, separate \
              saves for each character",
    install,
};

fn install(e: &mut Engine) {
    let (at, f) = engine::entry!(0x007c_baf0, create_inner(Ptr<StartMenu>, u8, u8));
    e.register(at, f);
    let (at, f) = engine::entry!(0x007c_c6e0, create_menu_elements());
    e.register(at, f);
    let (at, f) = engine::entry!(0x007c_e9b0, do_click(Ptr<StartMenu>, i32, Ptr));
    e.register(at, f);
    let (at, f) = engine::entry!(0x007c_f9a0, do_idle(Ptr<StartMenu>));
    e.register(at, f);
    let (at, f) = engine::entry!(0x007d_0700, choose_settings());
    e.register(at, f);
    let (at, f) = engine::entry!(0x007d_32b0, confirm_new_game());
    e.register(at, f);
    let (at, f) = engine::entry!(0x007c_efc0, do_gamepad(Ptr<StartMenu>, i32, u32) -> bool);
    e.register(at, f);
    let (at, f) = engine::entry!(0x007d_4df0, show_highlighted_save(Ptr<StartMenu>));
    e.register(at, f);
    let (at, f) = engine::entry!(0x007d_51a0, show_screenshot(Ptr<StartMenu>, u32) -> bool);
    e.register(at, f);
    if !e.is_registered(menu_mods::ABRIR) {
        let (_, f) = engine::entry!(0x7ff0_0d50, open_mods());
        e.register(menu_mods::ABRIR, f);
    }
    if !e.is_registered(menu_mods::ABRIR_ACTUALIZAR) {
        let (_, f) = engine::entry!(0x7ff0_0d60, open_update());
        e.register(menu_mods::ABRIR_ACTUALIZAR, f);
    }
    if !e.is_registered(menu_mods::ABRIR_IDIOMA) {
        let (_, f) = engine::entry!(0x7ff0_0d70, open_language());
        e.register(menu_mods::ABRIR_IDIOMA, f);
        let (_, f) = engine::entry!(0x7ff0_0d80, change_texts(Ptr));
        e.register(menu_mods::CAMBIAR_TEXTOS, f);
        let (_, f) = engine::entry!(0x7ff0_0d90, change_voices(Ptr));
        e.register(menu_mods::CAMBIAR_VOCES, f);
    }
    if !e.is_registered(menu_mods::CAMBIAR_VIBRACION) {
        let (_, f) = engine::entry!(0x7ff0_0da0, change_rumble(Ptr));
        e.register(menu_mods::CAMBIAR_VIBRACION, f);
    }
    if !e.is_registered(menu_mods::ABRIR_GRAFICOS) {
        let (_, f) = engine::entry!(0x7ff0_0e10, open_graphics());
        e.register(menu_mods::ABRIR_GRAFICOS, f);
        let (_, f) = engine::entry!(0x7ff0_0e20, change_graphics(Ptr));
        e.register(menu_mods::CAMBIAR_GRAFICOS, f);
    }
    if !e.is_registered(menu_mods::ABRIR_JUGABILIDAD) {
        let (_, f) = engine::entry!(0x7ff0_0e30, open_gameplay());
        e.register(menu_mods::ABRIR_JUGABILIDAD, f);
        let (_, f) = engine::entry!(0x7ff0_0e40, change_gameplay(Ptr));
        e.register(menu_mods::CAMBIAR_JUGABILIDAD, f);
        menu_mods::leer_jugabilidad(&panel::controls(0).unwrap_or_default());
    }
    if !e.is_registered(menu_mods::ABRIR_COMODIDAD) {
        let (_, f) = engine::entry!(0x7ff0_0e50, open_comfort());
        e.register(menu_mods::ABRIR_COMODIDAD, f);
        let (_, f) = engine::entry!(0x7ff0_0e60, change_comfort(Ptr));
        e.register(menu_mods::CAMBIAR_COMODIDAD, f);
    }
    if !e.is_registered(menu_mods::ALTERNAR_INMERSIVO) {
        let (_, f) = engine::entry!(0x7ff0_0dc0, toggle_immersive());
        e.register(menu_mods::ALTERNAR_INMERSIVO, f);
    }
}

fn create_inner(e: &mut Engine, this: Ptr<StartMenu>, in_game: u8, flag_b: u8) {
    menu_mods::antes_de_crear(e, in_game == 0);
    menu_mods::antes_de_graficos(&GRAPHICS);
    menu_mods::antes_de_graficos(&GAMEPLAY);
    menu_mods::antes_de_graficos(&COMFORT);
    menu_mods::elegir_personaje(e, in_game == 0, &SAVES);
    start_menu_create_inner(e, this, in_game, flag_b);
    menu_mods::habilitar_personajes(e, this.addr(), in_game == 0);
    menu_mods::acomodar_menu(e, this.addr());
}

fn create_menu_elements(e: &mut Engine) {
    start_menu_create_menu_elements(e);
    menu_mods::agregar_graficos(e, &COMFORT);
    menu_mods::agregar_graficos(e, &GAMEPLAY);
    menu_mods::agregar_graficos(e, &GRAPHICS);
    menu_mods::agregar_opcion(e);
    menu_mods::agregar_inmersivo(e, &IMMERSIVE);
    menu_mods::agregar_controles(e);
}

fn do_click(e: &mut Engine, this: Ptr<StartMenu>, code: i32, tile: Ptr) {
    if !menu_mods::clic(e, this.addr(), code, tile.addr())
        && !menu_mods::clic_graficos(e, this.addr(), code, &GRAPHICS)
        && !menu_mods::clic_graficos(e, this.addr(), code, &GAMEPLAY)
        && !menu_mods::clic_graficos(e, this.addr(), code, &COMFORT)
    {
        start_menu_do_click(e, this, code, tile);
    }
}

fn do_gamepad(e: &mut Engine, this: Ptr<StartMenu>, button: i32, unused: u32) -> bool {
    menu_mods::mando_personajes(e, this.addr(), button) || start_menu_do_gamepad(e, this, button, unused)
}

// `startmenu_p2` declares its own `StartMenu`, the same object: the calls below pass its address.
/// With the character's row highlighted, the picture and the data are those of its newest save.
fn show_highlighted_save(e: &mut Engine, this: Ptr<StartMenu>) {
    menu_mods::con_la_ultima(e, this.addr(), |e| start_menu_update_highlighted_save_game_info(e, Ptr::new(this.addr())));
}

/// The menu asks for the picture half a second later, by what is highlighted (`entry` 0).
fn show_screenshot(e: &mut Engine, this: Ptr<StartMenu>, entry: u32) -> bool {
    if entry != 0 {
        return start_menu_set_save_game_screenshot(e, Ptr::new(this.addr()), entry);
    }
    menu_mods::con_la_ultima(e, this.addr(), |e| start_menu_set_save_game_screenshot(e, Ptr::new(this.addr()), 0))
}

fn do_idle(e: &mut Engine, this: Ptr<StartMenu>) {
    start_menu_do_idle(e, this);
    menu_mods::cuadro(e);
    menu_mods::cuadro_graficos(e, &GRAPHICS);
    menu_mods::cuadro_graficos(e, &GAMEPLAY);
    menu_mods::cuadro_graficos(e, &COMFORT);
    menu_mods::cuadro_controles(e);
    menu_mods::cuadro_inmersivo(e);
    menu_mods::cuadro_personajes(e, &SAVES);
    menu_mods::cuadro_medidas(e);
}

fn confirm_new_game(e: &mut Engine) {
    menu_mods::personaje_nuevo(e, &SAVES);
    start_confirm_new_game(e);
}

fn choose_settings(e: &mut Engine) {
    if !menu_mods::volver(e) {
        start_menu_choose_settings(e);
    }
}

fn open_mods(e: &mut Engine) {
    menu_mods::abrir(e);
}

fn open_update(e: &mut Engine) {
    menu_mods::abrir_actualizar(e);
}

fn open_language(e: &mut Engine) {
    menu_mods::abrir_idioma(e);
}

fn change_texts(e: &mut Engine, option: Ptr) {
    menu_mods::cambiar_idioma(e, option.addr(), menu_mods::Cual::Textos);
}

fn change_voices(e: &mut Engine, option: Ptr) {
    menu_mods::cambiar_idioma(e, option.addr(), menu_mods::Cual::Voces);
}

fn open_graphics(e: &mut Engine) {
    menu_mods::abrir_graficos(e, &GRAPHICS);
}

fn change_graphics(e: &mut Engine, option: Ptr) {
    menu_mods::cambiar_graficos(e, option.addr(), &GRAPHICS);
}

/// The quick menu's own rows, so both menus always show the same and write the same files.
const GRAPHICS: menu_mods::Panel = menu_mods::Panel {
    pagina: menu_mods::PaginaPropia::Graficos,
    disponible: || cfg!(target_os = "horizon"),
    filas: graphics_rows,
    estado: panel::menu_state,
    propio: |id, spanish| panel::menu_custom(id, !spanish),
    elegir: panel::menu_choose,
    guardar: panel::menu_save,
    recordar: panel::menu_remember,
    deshacer: panel::menu_undo,
    a_la_vista: |spanish| panel::calculator_seen(!spanish),
};

fn graphics_rows(spanish: bool) -> Vec<menu_mods::Fila> {
    let row = |r: panel::MenuRow| menu_mods::Fila {
        id: r.id,
        grupo: r.section,
        texto: r.title,
        valores: r.values,
        explica: "",
    };
    panel::menu_rows(!spanish).into_iter().map(row).collect()
}

fn open_gameplay(e: &mut Engine) {
    menu_mods::abrir_graficos(e, &GAMEPLAY);
}

fn change_gameplay(e: &mut Engine, option: Ptr) {
    menu_mods::cambiar_graficos(e, option.addr(), &GAMEPLAY);
}

/// The Tweaks page: `menu-mods` has the values and the panel the file.
const GAMEPLAY: menu_mods::Panel = menu_mods::Panel {
    pagina: menu_mods::PaginaPropia::Jugabilidad,
    disponible: || true,
    filas: |_| menu_mods::filas_de_jugabilidad(cfg!(target_os = "horizon")),
    estado: menu_mods::estado_de_jugabilidad,
    propio: |_, _| "",
    elegir: menu_mods::elegir_jugabilidad,
    guardar: save_gameplay,
    recordar: menu_mods::recordar_jugabilidad,
    deshacer: || {
        menu_mods::deshacer_jugabilidad();
        save_gameplay()
    },
    a_la_vista: |_| {},
};

fn open_comfort(e: &mut Engine) {
    menu_mods::abrir_graficos(e, &COMFORT);
}

fn change_comfort(e: &mut Engine, option: Ptr) {
    menu_mods::cambiar_graficos(e, option.addr(), &COMFORT);
}

/// The Comfort page: kept in the same file as the Tweaks.
const COMFORT: menu_mods::Panel = menu_mods::Panel {
    pagina: menu_mods::PaginaPropia::Comodidad,
    disponible: || cfg!(target_os = "horizon"),
    filas: |_| menu_mods::filas_de_comodidad(),
    estado: menu_mods::estado_de_comodidad,
    elegir: menu_mods::elegir_comodidad,
    ..GAMEPLAY
};

fn save_gameplay() -> Result<(), String> {
    match panel::set_controls(engine_core::inmersivo::personaje(), &menu_mods::jugabilidad_escrita()) {
        true => Ok(()),
        false => Err("the Tweaks file was not written".into()),
    }
}

fn toggle_immersive(e: &mut Engine) {
    menu_mods::alternar_inmersivo(e, &IMMERSIVE, &SAVES);
}

/// Turned off: the motion controls are options of the Tweaks page now, for any save. The saves made
/// in this mode stay in their folder.
const IMMERSIVE: menu_mods::Inmersion = menu_mods::Inmersion {
    disponible: || false,
    preparar: crate::save_out::make_immersive_folder,
};

const SAVES: menu_mods::Partidas = menu_mods::Partidas {
    disponible: || cfg!(target_os = "horizon"),
    carpeta: crate::save_out::mode_folder,
    preparar: crate::save_out::make_character_folder,
    ajustes: character_settings,
};

/// Each character has their own Tweaks. One without a file starts from character 0's, or from the
/// ones in use if it is new, and keeps them from then on whatever the others change.
fn character_settings(n: u32, new: bool) {
    let own = if new { None } else { panel::controls(n) };
    if let Some(text) = own {
        return menu_mods::leer_jugabilidad(&text);
    }
    if !new {
        menu_mods::leer_jugabilidad(&panel::controls(0).unwrap_or_default());
    }
    if new || n != 0 {
        panel::set_controls(n, &menu_mods::jugabilidad_escrita());
    }
}

/// The vibration is the quick menu's own value, so both menus always show the same.
const PAD: menu_mods::Mando = menu_mods::Mando {
    vibracion: panel::vibration,
    poner_vibracion: panel::set_vibration,
};

fn change_rumble(e: &mut Engine, option: Ptr) {
    menu_mods::cambiar_vibracion(e, option.addr(), &PAD);
}
