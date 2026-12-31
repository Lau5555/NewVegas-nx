//! La opción «Language» de «Settings»: el idioma de los textos y el de las voces, por separado.
//!
//! No hay página propia que dibujar: son dos `UserOption` como las de «Display», con el
//! constructor, las flechas y el «Defaults» del juego. Sólo se ofrece en el menú principal. Los
//! idiomas del juego cuyos archivos no están (`idiomas`) se ven en gris, y dejar uno puesto da un
//! aviso y no cambia nada. Vale desde el próximo arranque.

use super::*;
use idiomas::{Cual, Etapa, Lengua};

/// Las funciones de la opción y de sus dos renglones. No son del juego: quedan fuera de su imagen.
pub const ABRIR_IDIOMA: u32 = 0x7ff0_0d70;
pub const CAMBIAR_TEXTOS: u32 = 0x7ff0_0d80;
pub const CAMBIAR_VOCES: u32 = 0x7ff0_0d90;

pub(super) const OPCIONES_CON_VALOR: u32 = 0x011d_ab50;
pub(super) const OPCION_CON_VALOR_NUEVA: u32 = 0x007d_6350;
pub(super) const TILE_DEL_MENU: u32 = 4;
pub(super) const LISTA_SETTINGS: u32 = 0xb4;
/// El modo de la lista de «Settings» y uno que no usa ninguna opción del juego.
pub(super) const MODO_SETTINGS: u32 = 4;
const MODO_IDIOMA: u32 = 0x4000;
/// Lo que las opciones de «Gameplay» dejan entre las flechas.
pub(super) const SEPARACION: u32 = 0x55;
/// El tipo de los renglones con barra.
pub(super) const BARRA: u32 = 2;
pub(super) const VALOR: u32 = 0x14;
pub(super) const VALOR_DE_FABRICA: u32 = 0x18;
/// `(lista, &opción) -> fila`.
const LISTA_FILA_DE: u32 = 0x007a_22d0;
/// Banderas del menú: en partida, y si un cambio se guarda (si no, se está cargando).
const EN_PARTIDA: u32 = 1;
pub(super) const GUARDANDO: u32 = 0x20;
/// Sin tocar las flechas por este rato, lo elegido se guarda.
pub(super) const ESPERA: Duration = Duration::from_millis(1500);

pub(super) struct Frases {
    opcion: &'static str,
    textos: &'static str,
    voces: &'static str,
    preparando: &'static str,
    reiniciar: &'static str,
    quedarse: &'static str,
    lista: &'static str,
    fallo: &'static str,
    falta: &'static str,
}

fn frases(lengua: Option<Lengua>) -> &'static Frases {
    match lengua {
        Some(Lengua::Espanol) => &Frases {
            opcion: "Idioma",
            textos: "Textos",
            voces: "Voces",
            preparando: "Preparando el idioma",
            reiniciar: "El idioma cambiará la próxima vez que inicies el juego.",
            quedarse: "Se está preparando el idioma. Quédate en el menú principal hasta que termine.",
            lista: "El idioma está listo. Cambiará la próxima vez que inicies el juego.",
            fallo: "No se pudo cambiar el idioma. Comprueba el espacio libre de la tarjeta SD.",
            falta: "No se encontraron los archivos de ese idioma. Cópialos en una carpeta dentro de «idiomas», al lado de «Data», y reinicia el juego.",
        },
        Some(Lengua::Frances) => &Frases {
            opcion: "Langue",
            textos: "Textes",
            voces: "Voix",
            preparando: "Préparation de la langue",
            reiniciar: "La langue changera au prochain démarrage du jeu.",
            quedarse: "Préparation de la langue en cours. Restez dans le menu principal jusqu'à la fin.",
            lista: "La langue est prête. Elle changera au prochain démarrage du jeu.",
            fallo: "Impossible de changer la langue. Vérifiez l'espace libre de la carte SD.",
            falta: "Les fichiers de cette langue sont introuvables. Copiez-les dans un dossier de « idiomas », à côté de « Data », puis redémarrez le jeu.",
        },
        Some(Lengua::Italiano) => &Frases {
            opcion: "Lingua",
            textos: "Testi",
            voces: "Voci",
            preparando: "Preparazione della lingua",
            reiniciar: "La lingua cambierà al prossimo avvio del gioco.",
            quedarse: "Preparazione della lingua in corso. Resta nel menu principale fino al termine.",
            lista: "La lingua è pronta. Cambierà al prossimo avvio del gioco.",
            fallo: "Impossibile cambiare la lingua. Controlla lo spazio libero della scheda SD.",
            falta: "I file di questa lingua non sono stati trovati. Copiali in una cartella dentro «idiomas», accanto a «Data», e riavvia il gioco.",
        },
        Some(Lengua::Aleman) => &Frases {
            opcion: "Sprache",
            textos: "Texte",
            voces: "Stimmen",
            preparando: "Sprache wird vorbereitet",
            reiniciar: "Die Sprache wird beim nächsten Start des Spiels geändert.",
            quedarse: "Die Sprache wird vorbereitet. Bleib bis zum Ende im Hauptmenü.",
            lista: "Die Sprache ist bereit. Sie wird beim nächsten Start des Spiels geändert.",
            fallo: "Die Sprache konnte nicht geändert werden. Prüfe den freien Platz der SD-Karte.",
            falta: "Die Dateien dieser Sprache wurden nicht gefunden. Kopiere sie in einen Ordner in »idiomas« neben »Data« und starte das Spiel neu.",
        },
        Some(Lengua::Ingles) | None => &Frases {
            opcion: "Language",
            textos: "Text",
            voces: "Voices",
            preparando: "Preparing the language",
            reiniciar: "The language will change the next time you start the game.",
            quedarse: "The language is being prepared. Stay in the main menu until it finishes.",
            lista: "The language is ready. It will change the next time you start the game.",
            fallo: "The language could not be changed. Check the free space on the SD card.",
            falta: "The files for that language were not found. Copy them into a folder inside \"idiomas\", next to \"Data\", and restart the game.",
        },
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Aviso {
    Reiniciar,
    Lista,
    Fallo,
}

pub(super) struct Idioma {
    /// Lo que se movió y todavía no se guardó: textos y voces.
    movido: [Option<usize>; 2],
    /// Cuándo se movió por última vez.
    cambio: Option<Instant>,
    /// Lo que hay que decir al salir de la página.
    aviso: Option<Aviso>,
    /// Hay una preparación cuyo final no se dijo.
    preparaba: bool,
    /// Cuántos idiomas están en cada renglón; los que siguen faltan.
    estan: [usize; 2],
    /// La opción del renglón que quedó en uno que falta.
    ausente: [Option<u32>; 2],
    /// El texto en gris de cada renglón y la transparencia que traía.
    gris: [Option<(u32, i32)>; 2],
    /// Hay que decir que no se encontró un idioma.
    falta: bool,
    /// El avance que está en pantalla.
    dibujado: Option<u32>,
    en_pagina: bool,
}

impl Idioma {
    pub(super) const fn nuevo() -> Idioma {
        Idioma {
            movido: [None; 2],
            cambio: None,
            aviso: None,
            preparaba: false,
            estan: [usize::MAX; 2],
            ausente: [None; 2],
            gris: [None; 2],
            falta: false,
            dibujado: None,
            en_pagina: false,
        }
    }
}

/// Antes de crear el menú (`StartMenu::Create`): «Language» es sólo del principal.
pub fn antes_de_crear(e: &mut Engine, principal: bool) {
    if !idiomas::con_pagina() {
        return;
    }
    con_estado(|s| s.antes_de_crear(e, principal, idiomas::elegir));
    if principal {
        idiomas::seguir();
    }
}

/// La opción «Language» ([`ABRIR_IDIOMA`]).
pub fn abrir_idioma(e: &mut Engine) {
    con_estado(|s| s.abrir_idioma(e));
}

/// La función de cambio de los dos renglones ([`CAMBIAR_TEXTOS`], [`CAMBIAR_VOCES`]).
pub fn cambiar_idioma(e: &mut Engine, opcion: u32, cual: Cual) {
    con_estado(|s| s.cambiar_idioma(e, opcion, cual, idiomas::elegido(cual)));
}

impl Estado {
    /// Agrega la opción a «Settings» y sus renglones: los idiomas que están y después los que faltan.
    pub(super) fn agregar_idioma(&mut self, e: &mut Engine) {
        let nombres = [Cual::Textos, Cual::Voces].map(|c| (idiomas::nombres(c), idiomas::faltan(c)));
        self.poner_idioma(e, frases(idiomas::lengua()), nombres);
    }

    fn poner_idioma(&mut self, e: &mut Engine, f: &Frases, nombres: [(Vec<&'static str>, Vec<&'static str>); 2]) {
        if self.opcion_nueva(e, f.opcion, ABRIR_IDIOMA, MODO_SETTINGS) == 0 {
            return;
        }
        let renglones = [(f.textos, CAMBIAR_TEXTOS), (f.voces, CAMBIAR_VOCES)];
        self.idioma.estan = [0, 1].map(|c| nombres[c].0.len());
        for ((texto, funcion), (estan, faltan)) in renglones.into_iter().zip(nombres) {
            let nombres: Vec<u32> = estan.into_iter().chain(faltan).map(|n| self.texto(e, n)).collect();
            self.opcion_con_valor(e, texto, funcion, MODO_IDIOMA, &nombres);
        }
    }

    /// Un renglón con flechas, como los del juego, en las páginas de `modo`.
    pub(super) fn opcion_con_valor(
        &mut self,
        e: &mut Engine,
        texto: &'static str,
        funcion: u32,
        modo: u32,
        valores: &[u32],
    ) {
        self.opcion_del_juego(e, texto, funcion, [modo, 0, valores.len() as u32, SEPARACION], valores);
    }

    /// Un renglón con barra de `pasos` posiciones, como «Mouse Sensitivity».
    pub(super) fn opcion_con_barra(
        &mut self,
        e: &mut Engine,
        texto: &'static str,
        funcion: u32,
        modo: u32,
        pasos: u32,
    ) {
        self.opcion_del_juego(e, texto, funcion, [modo, BARRA, pasos, 0], &[]);
    }

    /// `datos`: páginas, tipo, cuántos valores y separación de las flechas.
    fn opcion_del_juego(
        &mut self,
        e: &mut Engine,
        texto: &'static str,
        funcion: u32,
        datos: [u32; 4],
        valores: &[u32],
    ) {
        let bloque = e.call(OPERATOR_NEW, &args![0x30u32]).u32();
        if bloque == 0 {
            return;
        }
        let texto = self.texto(e, texto);
        let [modo, tipo, cuantos, separacion] = datos;
        let mut todo = args![bloque, texto, funcion, modo, tipo, cuantos, separacion];
        todo.extend_from_slice(valores);
        e.call(OPCION_CON_VALOR_NUEVA, &todo);
        agregar_al_arreglo(e, OPCIONES_CON_VALOR, bloque);
    }

    fn antes_de_crear(
        &mut self,
        e: &mut Engine,
        principal: bool,
        elegir: impl FnOnce(usize, usize) -> Result<bool, String>,
    ) {
        if self.idioma.cambio.is_some() {
            self.guardar_idioma(elegir);
        }
        self.soltar_ausentes(e);
        // El menú es nuevo: lo dibujado en el otro ya no está.
        self.idioma.gris = [None; 2];
        self.idioma.dibujado = None;
        self.idioma.en_pagina = false;
        let datos = e.mem.u32(OPCIONES + 4);
        for i in 0..e.mem.u32(OPCIONES + 8) {
            let opcion = e.mem.u32(datos + 4 * i);
            if opcion != 0 && e.mem.u32(opcion + 8) == ABRIR_IDIOMA {
                e.mem.set_u32(opcion + 0xc, if principal { MODO_SETTINGS } else { 0 });
            }
        }
    }

    fn abrir_idioma(&mut self, e: &mut Engine) {
        let menu = e.global::<u32>(START_MENU);
        if menu == 0 {
            return;
        }
        // Las filas son nuevas.
        self.idioma.gris = [None; 2];
        e.call(LISTA_HABILITAR, &args![menu + LISTA_SETTINGS, 0u32]);
        e.call(LLENAR_OPCIONES, &args![menu, MODO_IDIOMA]);
        // El juego centra la lista según el modo, y a éste no lo conoce: como «Gameplay».
        let tile = e.mem.u32(menu + TILE_DEL_MENU);
        if tile != 0 {
            let centro = e.call(TILE_GET_FLOAT, &args![tile, USER_1]).f32();
            let rasgo = self.rasgo(e, "_center_x");
            set_int(e, tile, rasgo, centro as i32);
        }
    }

    fn cambiar_idioma(&mut self, e: &mut Engine, opcion: u32, cual: Cual, elegido: usize) {
        let menu = e.global::<u32>(START_MENU);
        if menu != 0 && e.call(MENU_FLAGS_TEST, &args![menu, GUARDANDO]).bool() {
            let valor = e.mem.u32(opcion + VALOR) as usize;
            let esta = valor < self.idioma.estan[cual as usize];
            self.idioma.movido[cual as usize] = esta.then_some(valor);
            self.idioma.ausente[cual as usize] = (!esta).then_some(opcion);
            self.idioma.cambio = self.idioma.movido.iter().any(Option::is_some).then(Instant::now);
            self.pintar_idioma(e, menu, opcion, cual, !esta);
        } else {
            e.mem.set_u32(opcion + VALOR, elegido as u32);
            e.mem.set_u32(opcion + VALOR_DE_FABRICA, 0);
        }
    }

    /// El idioma que falta va en gris; al pasar a otro, el texto queda como estaba.
    fn pintar_idioma(&mut self, e: &mut Engine, menu: u32, opcion: u32, cual: Cual, gris: bool) {
        let antes = self.idioma.gris[cual as usize];
        if gris == antes.is_some() {
            return;
        }
        if let Some((hijo, suyo)) = self.idioma.gris[cual as usize].take() {
            set_int(e, hijo, ALPHA, suyo);
            return;
        }
        let fila = e.with_stack(4, |e, donde| {
            e.mem.set_u32(donde.addr(), opcion);
            e.call(LISTA_FILA_DE, &args![menu + LISTA_OPCIONES, donde]).u32()
        });
        if fila == 0 {
            return;
        }
        let del_valor = self.texto(e, "lb_toggle_value");
        let hijo = e.call(TILE_HIJO, &args![fila, del_valor]).u32();
        if hijo != 0 {
            let suyo = e.call(TILE_GET_FLOAT, &args![hijo, ALPHA]).f32() as i32;
            self.idioma.gris[cual as usize] = Some((hijo, suyo));
            set_int(e, hijo, ALPHA, APAGADO);
        }
    }

    /// Los renglones que quedaron en un idioma que falta vuelven al elegido. `true` si había.
    fn soltar_ausentes(&mut self, e: &mut Engine) -> bool {
        let mut habia = false;
        for (cual, opcion) in [Cual::Textos, Cual::Voces].into_iter().zip(std::mem::take(&mut self.idioma.ausente)) {
            if let Some(opcion) = opcion {
                e.mem.set_u32(opcion + VALOR, idiomas::elegido(cual) as u32);
                habia = true;
            }
        }
        habia
    }

    fn guardar_idioma(&mut self, elegir: impl FnOnce(usize, usize) -> Result<bool, String>) {
        self.idioma.cambio = None;
        let [textos, voces] = std::mem::take(&mut self.idioma.movido);
        let textos = textos.unwrap_or_else(|| idiomas::elegido(Cual::Textos));
        let voces = voces.unwrap_or_else(|| idiomas::elegido(Cual::Voces));
        self.idioma.aviso = match elegir(textos, voces) {
            Ok(true) => Some(Aviso::Reiniciar),
            Ok(false) => None,
            Err(_) => Some(Aviso::Fallo),
        };
    }

    /// En cada cuadro del menú.
    pub(super) fn cuadro_idioma(&mut self, e: &mut Engine, ahora: Instant) {
        if !idiomas::con_pagina() {
            return;
        }
        let f = frases(idiomas::lengua());
        if self.seguir_idioma(e, ahora, f, idiomas::elegir, idiomas::etapa) {
            idiomas::latido();
        }
    }

    /// `true` si es el menú principal.
    fn seguir_idioma(
        &mut self,
        e: &mut Engine,
        ahora: Instant,
        f: &Frases,
        elegir: impl FnOnce(usize, usize) -> Result<bool, String>,
        etapa: impl Fn() -> Etapa,
    ) -> bool {
        let menu = e.global::<u32>(START_MENU);
        if menu == 0 || e.call(MENU_FLAGS_TEST, &args![menu, EN_PARTIDA]).bool() {
            return false;
        }
        let en_pagina = e.call(LISTA_HABILITADA, &args![menu + LISTA_OPCIONES]).bool();
        if self.idioma.en_pagina != en_pagina {
            // Al salir de una página el juego esconde el renglón del avance.
            self.idioma.en_pagina = en_pagina;
            self.idioma.dibujado = None;
        }
        if self.idioma.cambio.is_some_and(|c| !en_pagina || ahora >= c + ESPERA) {
            self.guardar_idioma(elegir);
            // Puede fallar antes del primer avance.
            self.idioma.preparaba |= matches!(etapa(), Etapa::Fallo(_));
        }
        if !en_pagina && self.soltar_ausentes(e) {
            self.idioma.falta = true;
        }
        let etapa = etapa();
        if let Etapa::Preparando(n) = etapa {
            self.idioma.preparaba = true;
            let ocupado = self.abierta.as_ref().is_some_and(|p| p.aviso.is_some());
            if ocupado {
                self.idioma.dibujado = None;
            } else if self.idioma.dibujado != Some(n) {
                self.idioma.dibujado = Some(n);
                let texto = letras(&format!("{}: {n}%", f.preparando));
                con_texto(e, &texto, |e, texto| poner_version(e, menu, texto));
            }
        } else if std::mem::take(&mut self.idioma.preparaba) {
            if self.idioma.dibujado.take().is_some() {
                sacar_version(e, menu);
            }
            match etapa {
                Etapa::Lista => self.idioma.aviso = Some(Aviso::Lista),
                Etapa::Fallo(_) => self.idioma.aviso = Some(Aviso::Fallo),
                _ => {}
            }
        }
        if (self.idioma.falta || self.idioma.aviso.is_some())
            && !en_pagina
            && !e.call(MENU_FLAGS_TEST, &args![menu, OCUPADO]).bool()
        {
            if std::mem::take(&mut self.idioma.falta) {
                // El otro aviso, si hay, sale cuando se cierre éste.
                self.mensaje(e, f.falta);
            } else if let Some(aviso) = self.idioma.aviso {
                self.idioma.aviso = None;
                let texto = match aviso {
                    Aviso::Reiniciar if self.idioma.preparaba => f.quedarse,
                    Aviso::Reiniciar => f.reiniciar,
                    Aviso::Lista => f.lista,
                    Aviso::Fallo => f.fallo,
                };
                self.mensaje(e, texto);
            }
        }
        true
    }
}

#[cfg(test)]
#[path = "pruebas_idioma.rs"]
mod pruebas;
#[cfg(test)]
pub(super) use pruebas::con_valores;
