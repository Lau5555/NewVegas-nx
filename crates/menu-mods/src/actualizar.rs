//! La página «Update»: lo que va haciendo `actualizador`, en una fila, y las novedades debajo.
//!
//! El botón de A dice lo único que se puede hacer en cada momento. Volver atrás mientras baja
//! corta la descarga y deja la versión que estaba.
//!
//! El de X vuelve a la versión anterior, si hay una. Pide confirmar: la primera vez pregunta en la
//! fila, la segunda lo hace, y el de A se arrepiente.

use super::*;
use actualizador::{Atras, Etapa, Falla, Publicacion};

/// La función de la opción «Update». No es del juego: queda fuera de su imagen.
pub const ABRIR_ACTUALIZAR: u32 = 0x7ff0_0d60;
/// La función de «Quit» del menú, ya confirmada: el juego guarda lo suyo y sale.
pub(super) const SALIR: u32 = 0x007d_0bf0;
/// Más renglones no se leen en una lista.
const RENGLONES: usize = 60;

pub(super) struct Pagina {
    menu: u32,
    /// La primera es lo que está pasando; las demás, las novedades.
    filas: Vec<u32>,
    dicho: Option<Etapa>,
    /// El `user0` que tenían «Defaults» y «Device», que acá no van.
    previos: [f32; 2],
    /// La versión a la que se vuelve con X, mientras se pueda: número (0: no se sabe) y tamaño (0: no
    /// hay que bajarla).
    atras: Option<(u32, u64)>,
    /// Ya se apretó X una vez.
    confirma: bool,
}

/// Lo que hace el botón de A.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Accion {
    Buscar,
    Bajar,
    Cancelar,
    Reabrir,
}

/// Si en esta etapa se puede volver atrás.
fn puede_volver(etapa: Etapa) -> bool {
    matches!(etapa, Etapa::Nada | Etapa::AlDia | Etapa::Hay | Etapa::Falla(_))
}

/// Lo que se pregunta antes de volver atrás. Hasta [`LARGO`] letras.
fn pregunta((version, bytes): (u32, u64)) -> String {
    match (version, bytes) {
        (0, _) => "Go back to the previous version?".into(),
        (v, 0) => format!("Go back to b{v}?"),
        (v, b) => format!("Download b{v} ({} MB) and go back?", b.div_ceil(1_000_000)),
    }
}

fn accion(etapa: Etapa) -> Option<(Accion, &'static str)> {
    match etapa {
        Etapa::Nada | Etapa::AlDia => Some((Accion::Buscar, "Check again")),
        Etapa::Falla(_) => Some((Accion::Buscar, "Try again")),
        Etapa::Hay => Some((Accion::Bajar, "Download")),
        Etapa::Bajando(_) => Some((Accion::Cancelar, "Cancel")),
        Etapa::Puesta => Some((Accion::Reabrir, "Restart")),
        Etapa::Buscando | Etapa::Comprobando => None,
    }
}

/// Hasta [`LARGO`] letras: lo que entra en la fila.
fn frase(etapa: Etapa, actual: u32, nueva: Option<(u32, u64)>) -> String {
    let (version, megas) = nueva.map_or((0, 0), |(v, b)| (v, b.div_ceil(1_000_000)));
    match etapa {
        Etapa::Nada => format!("Installed version: b{actual}"),
        Etapa::Buscando => "Checking for updates...".into(),
        Etapa::AlDia => format!("b{actual} is the latest version"),
        Etapa::Hay => format!("New version: b{version} ({megas} MB)"),
        Etapa::Bajando(n) => format!("Downloading b{version}: {n}%"),
        Etapa::Comprobando => "Checking the download...".into(),
        Etapa::Puesta if version == 0 => "Previous version ready. Restart".into(),
        Etapa::Puesta => format!("b{version} installed. Restart to use it"),
        Etapa::Falla(Falla::SinRed) => "No connection to the server".into(),
        Etapa::Falla(Falla::GitHub(n)) => format!("GitHub did not answer ({n}). Try later"),
        Etapa::Falla(Falla::SinEspacio) => format!("The SD card needs {megas} MB free"),
        Etapa::Falla(Falla::Danada) => "The download was damaged".into(),
        Etapa::Falla(Falla::Archivo) => "Could not write to the SD card".into(),
    }
}

impl Estado {
    /// El menú es nuevo: la página de otro ya no existe, y nadie mira lo que se estuviera bajando.
    pub(super) fn olvidar_actualizar(&mut self) {
        if self.actualizar.take().is_some() {
            actualizador::cancelar();
        }
    }

    pub(super) fn abrir_actualizar(&mut self, e: &mut Engine) {
        let menu = e.global::<u32>(START_MENU);
        if menu == 0 || !actualizador::con_pagina() {
            return;
        }
        actualizador::buscar();
        // Modo 0: ninguna opción del juego. Vacía la lista, la habilita y la muestra.
        e.call(LLENAR_OPCIONES, &args![menu, 0u32]);
        let mut previos = [0.0; 2];
        for (boton, previo) in [BOTON_SUBIR, BOTON_BAJAR].into_iter().zip(&mut previos) {
            let tile = e.mem.u32(menu + boton);
            if tile != 0 {
                *previo = e.call(TILE_GET_FLOAT, &args![tile, USER_0]).f32();
                set_int(e, tile, USER_0, 0);
            }
        }
        self.actualizar = Some(Pagina { menu, filas: Vec::new(), dicho: None, previos, atras: None, confirma: false });
        self.renglon(e, "");
        fade(e, menu, BOTON_VOLVER, true);
        fade(e, menu, BOTON_ALTERNAR, true);
        self.cuadro_actualizar(e);
        let primera = self.actualizar.as_ref().and_then(|p| p.filas.first().copied());
        if let Some(primera) = primera {
            if e.call(MANDO_ACTIVO, &args![]).bool() {
                resaltar(e, menu, primera);
            }
        }
    }

    /// Agrega una fila al final.
    fn renglon(&mut self, e: &mut Engine, texto: &str) {
        let Some((menu, n)) = self.actualizar.as_ref().map(|p| (p.menu, p.filas.len())) else {
            return;
        };
        self.pedir_opciones(e, n + 1);
        let Some(&opcion) = self.opciones.get(n) else { return };
        let fila = con_texto(e, &letras(texto), |e, texto| {
            let lista = menu + LISTA_OPCIONES;
            e.call(LISTA_AGREGAR, &args![lista, opcion, texto, 0u32, PLANTILLA_FILA]).u32()
        });
        if fila != 0 {
            set_int(e, fila, USER_0, 0);
            set_int(e, fila, USER_2, ACTIVO);
            if let Some(p) = &mut self.actualizar {
                p.filas.push(fila);
            }
        }
    }

    /// En cada cuadro: si algo cambió, lo muestra.
    pub(super) fn cuadro_actualizar(&mut self, e: &mut Engine) {
        self.mostrar_etapa(e, actualizador::etapa(), actualizador::encontrada, || {
            actualizador::atras().map(|a| match a {
                Atras::Guardada(version) => (version, 0),
                Atras::Publicada(p) => (p.version, p.bytes),
            })
        });
    }

    fn mostrar_etapa(
        &mut self,
        e: &mut Engine,
        etapa: Etapa,
        nueva: impl FnOnce() -> Option<Publicacion>,
        atras: impl FnOnce() -> Option<(u32, u64)>,
    ) {
        let Some(pagina) = &mut self.actualizar else { return };
        if pagina.dicho == Some(etapa) || e.global::<u32>(START_MENU) != pagina.menu {
            return;
        }
        pagina.dicho = Some(etapa);
        pagina.confirma = false;
        pagina.atras = if puede_volver(etapa) { atras() } else { None };
        let (menu, filas, atras) = (pagina.menu, pagina.filas.clone(), pagina.atras);
        let nueva = nueva();
        let hallada = nueva.as_ref().map(|p| (p.version, p.bytes));
        // Lo que se está poniendo puede ser la de antes, no la nueva que se encontró.
        let cual = if etapa == Etapa::Hay { hallada } else { actualizador::poniendo().or(hallada) };
        if let Some(&fila) = filas.first() {
            let texto = letras(&frase(etapa, actualizador::version(), cual));
            con_texto(e, &texto, |e, texto| set_string(e, fila, texto));
        }
        match accion(etapa) {
            Some((_, texto)) => self.poner_alternar(e, menu, texto),
            None => {
                let boton = e.mem.u32(menu + BOTON_ALTERNAR);
                if boton != 0 {
                    set_int(e, boton, VISIBLE, 0);
                }
            }
        }
        self.poner_volver(e, menu, atras.map(|_| "Previous version"));
        // Las novedades entran una vez, cuando se sabe qué versión es.
        if let (1, Some(p)) = (filas.len(), nueva) {
            for renglon in actualizador::novedades(&p.notas, LARGO, RENGLONES) {
                self.renglon(e, &renglon);
            }
        }
    }

    /// El botón de X con ese texto; sin texto, no se ve.
    fn poner_volver(&mut self, e: &mut Engine, menu: u32, texto: Option<&'static str>) {
        let boton = e.mem.u32(menu + BOTON_SUBIR);
        if boton == 0 {
            return;
        }
        if let Some(texto) = texto {
            let texto = self.texto(e, texto);
            set_string(e, boton, texto);
        }
        set_int(e, boton, USER_0, i32::from(texto.is_some()));
    }

    /// X: la primera vez pregunta; la segunda vuelve a la versión de antes.
    fn clic_volver_atras(&mut self, e: &mut Engine) {
        let Some(pagina) = &mut self.actualizar else { return };
        let Some(atras) = pagina.atras else { return };
        if pagina.confirma {
            pagina.atras = None;
            pagina.dicho = None;
            actualizador::volver();
            return;
        }
        pagina.confirma = true;
        let (menu, fila) = (pagina.menu, pagina.filas.first().copied());
        if let Some(fila) = fila {
            con_texto(e, &letras(&pregunta(atras)), |e, texto| set_string(e, fila, texto));
        }
        self.poner_volver(e, menu, Some("Confirm"));
        self.poner_alternar(e, menu, "Cancel");
    }

    pub(super) fn clic_actualizar(&mut self, e: &mut Engine, menu: u32, codigo: i32, tile: u32) -> bool {
        let Some(pagina) = &mut self.actualizar else { return false };
        if pagina.menu != menu || codigo == CLIC_VOLVER {
            return false;
        }
        if e.call(MENU_FLAGS_TEST, &args![menu, OCUPADO]).bool() {
            return false;
        }
        let en_fila = pagina.filas.contains(&tile);
        if codigo == CLIC_CERRAR && !en_fila {
            if !e.call(MENU_FLAGS_TEST, &args![menu, SIN_CERRAR]).bool() {
                self.cerrar_actualizar(e);
            }
            return false;
        }
        if !e.call(LISTA_HABILITADA, &args![menu + LISTA_OPCIONES]).bool() {
            return false;
        }
        if !en_fila && codigo != CLIC_ALTERNAR {
            // «Device» no se ve, pero Y lo sigue llamando.
            if codigo == CLIC_SUBIR {
                self.clic_volver_atras(e);
            }
            return codigo == CLIC_SUBIR || codigo == CLIC_BAJAR;
        }
        if pagina.confirma {
            // Se arrepintió: el próximo cuadro vuelve a mostrar lo de antes.
            pagina.confirma = false;
            pagina.dicho = None;
            return true;
        }
        // Lo que dice el botón en pantalla, no lo que haya cambiado recién.
        match pagina.dicho.and_then(accion) {
            Some((Accion::Buscar, _)) => actualizador::buscar(),
            Some((Accion::Bajar, _)) => actualizador::bajar(),
            Some((Accion::Cancelar, _)) => actualizador::cancelar(),
            Some((Accion::Reabrir, _)) => {
                // Si el cargador no sabe reabrir, igual se sale: la nueva ya está en su lugar.
                actualizador::reabrir_al_salir();
                self.cerrar_actualizar(e);
                e.call(SALIR, &args![]);
            }
            None => {}
        }
        true
    }

    pub(super) fn volver_actualizar(&mut self, e: &mut Engine) -> bool {
        let menu = e.global::<u32>(START_MENU);
        if self.actualizar.as_ref().is_none_or(|p| p.menu != menu) {
            return false;
        }
        self.cerrar_actualizar(e);
        e.call(LISTA_HABILITAR, &args![menu + LISTA_PRINCIPAL, 1u32]);
        e.call(LISTA_DESMARCAR, &args![menu + LISTA_PRINCIPAL, 1u32]);
        fade(e, menu, BOTON_VOLVER, false);
        true
    }

    /// Corta lo que esté en marcha y deja los botones como estaban.
    fn cerrar_actualizar(&mut self, e: &mut Engine) {
        let Some(pagina) = self.actualizar.take() else { return };
        actualizador::cancelar();
        for (boton, previo) in [BOTON_SUBIR, BOTON_BAJAR].into_iter().zip(pagina.previos) {
            let tile = e.mem.u32(pagina.menu + boton);
            if tile != 0 {
                if boton == BOTON_SUBIR {
                    let texto = e.call(TEXTO_DE_AJUSTE, &args![AJUSTE_DEFAULTS]).u32();
                    set_string(e, tile, texto);
                }
                set_int(e, tile, USER_0, previo as i32);
            }
        }
        let alternar = e.mem.u32(pagina.menu + BOTON_ALTERNAR);
        if alternar != 0 {
            set_int(e, alternar, VISIBLE, 0);
        }
    }
}

#[cfg(test)]
#[path = "pruebas_actualizar.rs"]
mod pruebas;
