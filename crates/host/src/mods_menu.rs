//! «Mods» in the main menu, below «Settings»: turns the mods of the `mods` folder and the plugins
//! of `Data` on and off and changes their order, with the menu's own list, buttons and sounds.
//!
//! «Update», below it, looks for a newer version of the port and puts it in place (`actualizador`;
//! only the Switch host prepares it).
//!
//! «Language», inside «Settings», picks the language of the texts and that of the voices among those
//! whose files are there (`idiomas`; it too only on the Switch host).
//!
//! A fix of the `fixes` preset ([`crate::fixes`]): **not 1:1 with FalloutNV.exe**; in the
//! `vanilla` preset nothing here runs. The page is `crates/menu-mods`; without
//! `mods_carpeta::instalar` (only the Switch host calls it) the menu stays as it was.

use crate::fixes::Fix;
use engine::prelude::*;
use engine::units::fallout_interface::startmenu::{
    start_menu_choose_settings, start_menu_create_inner, start_menu_create_menu_elements,
    start_menu_do_click, start_menu_do_idle, StartMenu,
};

/// The row in [`crate::fixes::FIXES`]. `install` also registers [`menu_mods::ABRIR`],
/// [`menu_mods::ABRIR_ACTUALIZAR`], [`menu_mods::ABRIR_IDIOMA`] and the change functions of the two
/// languages, the new options' own functions: outside the exe's image, so they are not addresses of
/// the game's.
pub const FIX: Fix = Fix {
    name: "Mods in the main menu",
    env: "NV_MODS_MENU",
    addresses: &[
        0x007c_baf0,
        0x007c_c6e0,
        0x007c_e9b0,
        0x007c_f9a0,
        0x007d_0700,
    ],
    summary: "the main menu gets a Mods page, below Settings, where the mods and plugins are \
              turned on and off and put in order, and Settings gets a Language page for the \
              texts and the voices, from the next start on",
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
}

fn create_inner(e: &mut Engine, this: Ptr<StartMenu>, in_game: u8, flag_b: u8) {
    menu_mods::antes_de_crear(e, in_game == 0);
    start_menu_create_inner(e, this, in_game, flag_b);
}

fn create_menu_elements(e: &mut Engine) {
    start_menu_create_menu_elements(e);
    menu_mods::agregar_opcion(e);
}

fn do_click(e: &mut Engine, this: Ptr<StartMenu>, code: i32, tile: Ptr) {
    if !menu_mods::clic(e, this.addr(), code, tile.addr()) {
        start_menu_do_click(e, this, code, tile);
    }
}

fn do_idle(e: &mut Engine, this: Ptr<StartMenu>) {
    start_menu_do_idle(e, this);
    menu_mods::cuadro(e);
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
