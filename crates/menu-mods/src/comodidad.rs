//! La página «Comodidad» y las frases de sus avisos. Los valores son de `mando_mano::comodidad`.
use crate::explicaciones;
use crate::graficos::Fila;
use idiomas::Lengua;
use mando_mano::botin::{self, Rotulos};
use mando_mano::comodidad::{self, Opcion, BATERIAS, CUANTAS, MINUTOS};
use mando_mano::opciones;
use mando_mano::vibracion::{self, Suceso};

struct Frases {
    grupos: [&'static str; 7],
    /// En el orden de [`Opcion`].
    filas: [&'static str; CUANTAS],
    no_si: [&'static str; 2],
    sacudida: [&'static str; 3],
    destellos: [&'static str; 3],
    /// Qué mando vibra para encontrarlo.
    buscar: [&'static str; 4],
    /// Batería, tarjeta SD y peso; detrás va el número.
    avisos: [&'static str; 3],
    /// Sin mensajes que releer, el reporte hecho (detrás va dónde) y el que falló.
    mensajes: [&'static str; 3],
    /// Lo de [`NOVEDADES_DE`].
    novedades: &'static str,
}

/// Las filas de cada grupo, como se ven.
const GRUPOS: [&[Opcion]; 7] = [
    &[
        Opcion::Tactil,
        Opcion::Repetir,
        Opcion::Esquina,
        Opcion::Botin,
        Opcion::BotinAmplio,
        Opcion::Inventario,
        Opcion::SaltearVistos,
        Opcion::Explicar,
    ],
    &[Opcion::Rotar, Opcion::CadaTanto, Opcion::GuardarBateria],
    &[Opcion::Zurdos, Opcion::PausaReposo, Opcion::PausaMando, Opcion::Buscar],
    &[
        Opcion::Bateria,
        Opcion::SdLlena,
        Opcion::Sobrepeso,
        Opcion::Novedades,
        Opcion::Mensajes,
        Opcion::Reportar,
    ],
    &[Opcion::Latidos, Opcion::Geiger, Opcion::Radio, Opcion::Sacudida],
    &[
        Opcion::HudJusto,
        Opcion::Destellos,
        Opcion::BrilloPortatil,
        Opcion::ContrastePortatil,
        Opcion::BrilloTele,
        Opcion::ContrasteTele,
    ],
    &[Opcion::Restaurar, Opcion::RestaurarTweaks],
];
const POR_CIENTO: [&str; BATERIAS.len()] = ["", "10%", "15%", "25%"];
const CADA: [&str; MINUTOS.len()] = ["", "5 min", "10 min", "15 min", "30 min"];
const NIVELES: [&str; 5] = ["-2", "-1", "0", "+1", "+2"];

pub fn filas_de_comodidad() -> Vec<Fila> {
    filas(frases(idiomas::lengua()))
}

fn filas(f: &'static Frases) -> Vec<Fila> {
    let fila = |grupo: usize, o: Opcion| Fila {
        id: o as usize,
        grupo: Some(f.grupos[grupo]),
        texto: f.filas[o as usize],
        valores: match o {
            Opcion::Bateria => [f.no_si[0]].into_iter().chain(POR_CIENTO.into_iter().skip(1)).collect(),
            Opcion::CadaTanto => [f.no_si[0]].into_iter().chain(CADA.into_iter().skip(1)).collect(),
            Opcion::BrilloPortatil | Opcion::ContrastePortatil | Opcion::BrilloTele | Opcion::ContrasteTele => {
                NIVELES.to_vec()
            }
            Opcion::Buscar => f.buscar.to_vec(),
            Opcion::Sacudida => f.sacudida.to_vec(),
            Opcion::Destellos => f.destellos.to_vec(),
            _ => f.no_si.to_vec(),
        },
        explica: explicaciones::en(&explicaciones::COMODIDAD[o as usize], idiomas::lengua()),
    };
    GRUPOS.iter().enumerate().flat_map(|(g, ids)| ids.iter().map(move |&o| fila(g, o))).collect()
}

pub fn estado_de_comodidad(id: usize) -> (usize, bool) {
    (usize::from(comodidad::valor(id)), false)
}

pub fn elegir_comodidad(id: usize, valor: usize) {
    let Ok(n) = u8::try_from(valor).map(|n| n.min(comodidad::cuantos(id))) else { return };
    comodidad::elegir(id, n);
    if n == 0 || n >= comodidad::cuantos(id) {
        return;
    }
    if id == Opcion::Buscar as usize {
        vibracion::sentir(Suceso::Buscar { lado: [0.0, -1.0, 1.0, 0.0][usize::from(n) & 3] });
    } else if id == Opcion::Restaurar as usize {
        comodidad::de_fabrica();
    } else if id == Opcion::RestaurarTweaks as usize {
        // Ésa también repone las de esta página, que tienen su propia fila.
        let antes: [u8; CUANTAS] = std::array::from_fn(comodidad::valor);
        opciones::de_fabrica();
        antes.into_iter().enumerate().for_each(|(i, v)| comodidad::elegir(i, v));
        comodidad::soltar_ordenes();
    }
}

/// Las palabras del saqueo rápido, en el idioma de ahora.
pub fn rotular_botin() {
    let [sacar, robar, todo, abrir, vacio] = match idiomas::lengua() {
        Some(Lengua::Espanol) => ["Sacar", "Robar", "(mantener) Todo", "Derecha: abrir", "Vacío"],
        Some(Lengua::Frances) => ["Prendre", "Voler", "(maintenir) Tout", "Droite : ouvrir", "Vide"],
        Some(Lengua::Italiano) => ["Prendi", "Ruba", "(tieni) Tutto", "Destra: apri", "Vuoto"],
        Some(Lengua::Aleman) => ["Nehmen", "Stehlen", "(halten) Alles", "Rechts: öffnen", "Leer"],
        _ => ["Take", "Steal", "(hold) All", "Right: Open", "Empty"],
    };
    botin::rotular(Rotulos { sacar, robar, todo, abrir, vacio });
}

pub fn aviso_de_bateria(queda: u32) -> String {
    format!("{} {queda}%", frases(idiomas::lengua()).avisos[0])
}

pub fn aviso_de_sd(megas: i64) -> String {
    format!("{} {megas} MB", frases(idiomas::lengua()).avisos[1])
}

pub fn aviso_de_peso(lleva: f32, tope: f32) -> String {
    format!("{} {lleva:.0}/{tope:.0}", frases(idiomas::lengua()).avisos[2])
}

/// La versión de la que hablan las novedades; se ven una vez.
pub const NOVEDADES_DE: u32 = 289;

pub fn novedades() -> &'static str {
    frases(idiomas::lengua()).novedades
}

/// Los últimos mensajes de la esquina, en la letra del juego.
pub fn mensajes_para_leer() -> Vec<u8> {
    let juntos = mando_mano::mensajes::juntos();
    if juntos.is_empty() {
        return crate::latin(frases(idiomas::lengua()).mensajes[0]);
    }
    juntos
}

/// `donde`: el archivo, o `None` si no se pudo escribir.
pub fn aviso_de_reporte(donde: Option<&str>) -> String {
    let [_, hecho, fallo] = frases(idiomas::lengua()).mensajes;
    donde.map_or_else(|| fallo.to_string(), |d| format!("{hecho}\n{d}"))
}

fn frases(lengua: Option<Lengua>) -> &'static Frases {
    match lengua {
        Some(Lengua::Espanol) => &Frases {
            grupos: ["MENÚS", "GUARDADO", "MANDOS", "AVISOS", "SENSACIONES", "IMAGEN", "RESTAURAR"],
            filas: [
                "Pantalla táctil en menús",
                "Pausar al volver del reposo",
                "Pausar al perder el mando",
                "Aviso de batería baja",
                "Aviso de tarjeta SD llena",
                "Aviso de sobrepeso al 90%",
                "Mandos para zurdos",
                "Latidos con poca vida",
                "Vibración por radiación",
                "Sacudida de la cámara",
                "Repetir cruceta mantenida",
                "Rotar 3 autoguardados",
                "Autoguardar cada",
                "Hora y batería en menús",
                "Brillo en portátil",
                "Contraste en portátil",
                "Brillo en el televisor",
                "Contraste en el televisor",
                "Saqueo rápido",
                "Guardar con batería baja",
                "Destellos de la imagen",
                "Sentir la radio (vibra)",
                "Vida y PA si hacen falta",
                "Saltear videos ya vistos",
                "Novedades al actualizar",
                "Saqueo rápido amplio",
                "Explicar cada opción",
                "Ordenar y buscar en el Pip-Boy",
                "Buscar el mando (vibra)",
                "Ver últimos mensajes",
                "Reportar un problema",
                "Restaurar esta página",
                "Restaurar Tweaks",
            ],
            no_si: ["No", "Sí"],
            sacudida: ["Normal", "Mitad", "Nada"],
            destellos: ["Normal", "Mitad", "Casi nada"],
            buscar: ["No", "Izquierdo", "Derecho", "Los dos"],
            avisos: [
                "Batería baja:",
                "Queda poco espacio en la tarjeta SD:",
                "Estás cerca del peso máximo:",
            ],
            mensajes: [
                "Todavía no hubo mensajes.",
                "El reporte quedó en la tarjeta SD:",
                "No se pudo escribir el reporte en la tarjeta SD.",
            ],
            novedades: "NOVEDADES DEL PORT\n\n\
                En Ajustes, página Comodidad, todo opcional:\n\
                - Guardar con batería baja\n\
                - Menos destellos\n\
                - Sentir la radio en el mando\n\
                - Vida y PA sólo cuando hacen falta\n\
                - Saltear los videos ya vistos\n\
                - Releer los últimos mensajes\n\
                - Reportar un problema",
        },
        Some(Lengua::Frances) => &Frases {
            grupos: ["MENUS", "SAUVEGARDE", "MANETTES", "ALERTES", "SENSATIONS", "IMAGE", "RÉTABLIR"],
            filas: [
                "Écran tactile des menus",
                "Pause au retour de veille",
                "Pause si manette perdue",
                "Alerte batterie faible",
                "Alerte carte SD pleine",
                "Alerte de surcharge à 90%",
                "Commandes pour gauchers",
                "Battements si vie faible",
                "Vibration des radiations",
                "Secousses de la caméra",
                "Répéter la croix maintenue",
                "Alterner 3 sauvegardes auto",
                "Sauvegarde auto toutes les",
                "Heure et batterie (menus)",
                "Luminosité en portable",
                "Contraste en portable",
                "Luminosité sur télé",
                "Contraste sur télé",
                "Butin rapide",
                "Sauver si batterie faible",
                "Flashs de l'image",
                "Sentir la radio (vibre)",
                "Vie et PA si nécessaire",
                "Passer les vidéos déjà vues",
                "Nouveautés de la version",
                "Butin rapide agrandi",
                "Expliquer les options",
                "Tri et recherche Pip-Boy",
                "Trouver manette (vibre)",
                "Voir derniers messages",
                "Signaler un problème",
                "Rétablir cette page",
                "Rétablir les Tweaks",
            ],
            no_si: ["Non", "Oui"],
            sacudida: ["Normal", "Moitié", "Aucune"],
            destellos: ["Normal", "Moitié", "Presque rien"],
            buscar: ["Non", "Gauche", "Droite", "Les deux"],
            avisos: [
                "Batterie faible :",
                "Peu d'espace libre sur la carte SD :",
                "Vous approchez du poids maximal :",
            ],
            mensajes: [
                "Aucun message pour l'instant.",
                "Le rapport est sur la carte SD :",
                "Impossible d'écrire le rapport sur la carte SD.",
            ],
            novedades: "NOUVEAUTÉS DU PORTAGE\n\n\
                Dans les réglages, page Confort, tout est facultatif :\n\
                - Sauvegarder si la batterie est faible\n\
                - Moins de flashs\n\
                - Sentir la radio dans la manette\n\
                - Vie et PA seulement si nécessaire\n\
                - Passer les vidéos déjà vues\n\
                - Relire les derniers messages\n\
                - Signaler un problème",
        },
        Some(Lengua::Italiano) => &Frases {
            grupos: ["MENU", "SALVATAGGIO", "CONTROLLER", "AVVISI", "SENSAZIONI", "IMMAGINE", "RIPRISTINA"],
            filas: [
                "Touch screen nei menu",
                "Pausa al ritorno da riposo",
                "Pausa se perdi controller",
                "Avviso batteria scarica",
                "Avviso scheda SD piena",
                "Avviso di peso al 90%",
                "Comandi per mancini",
                "Battito con poca vita",
                "Vibrazione da radiazioni",
                "Scossa della telecamera",
                "Ripeti croce tenuta",
                "Alterna 3 salvataggi auto",
                "Salvataggio auto ogni",
                "Ora e batteria nei menu",
                "Luminosità portatile",
                "Contrasto portatile",
                "Luminosità sulla TV",
                "Contrasto sulla TV",
                "Saccheggio rapido",
                "Salva con batteria scarica",
                "Lampi dell'immagine",
                "Senti la radio (vibra)",
                "Vita e PA se servono",
                "Salta i video già visti",
                "Novità della versione",
                "Saccheggio rapido ampio",
                "Spiega ogni opzione",
                "Ordina e cerca nel Pip-Boy",
                "Trova controller (vibra)",
                "Ultimi messaggi",
                "Segnala un problema",
                "Ripristina questa pagina",
                "Ripristina Tweaks",
            ],
            no_si: ["No", "Sì"],
            sacudida: ["Normale", "Metà", "Nessuna"],
            destellos: ["Normali", "Metà", "Quasi niente"],
            buscar: ["No", "Sinistro", "Destro", "Entrambi"],
            avisos: [
                "Batteria scarica:",
                "Poco spazio libero sulla scheda SD:",
                "Sei vicino al peso massimo:",
            ],
            mensajes: [
                "Ancora nessun messaggio.",
                "Il rapporto è sulla scheda SD:",
                "Impossibile scrivere il rapporto sulla scheda SD.",
            ],
            novedades: "NOVITÀ DEL PORT\n\n\
                Nelle impostazioni, pagina Comodità, tutto facoltativo:\n\
                - Salvare con la batteria scarica\n\
                - Meno lampi\n\
                - Sentire la radio nel controller\n\
                - Vita e PA solo quando servono\n\
                - Saltare i video già visti\n\
                - Rileggere gli ultimi messaggi\n\
                - Segnalare un problema",
        },
        Some(Lengua::Aleman) => &Frases {
            grupos: ["MENÜS", "SPEICHERN", "CONTROLLER", "HINWEISE", "GEFÜHL", "BILD", "ZURÜCKSETZEN"],
            filas: [
                "Touchscreen in Menüs",
                "Pause nach Ruhemodus",
                "Pause ohne Controller",
                "Hinweis: Akku schwach",
                "Hinweis: SD-Karte voll",
                "Hinweis: 90% Traglast",
                "Linkshänder-Steuerung",
                "Herzschlag bei wenig Leben",
                "Vibration bei Strahlung",
                "Kamerawackeln",
                "Steuerkreuz wiederholen",
                "3 Autosaves im Wechsel",
                "Autosave alle",
                "Uhr und Akku in Menüs",
                "Helligkeit im Handheld",
                "Kontrast im Handheld",
                "Helligkeit am Fernseher",
                "Kontrast am Fernseher",
                "Schnelles Plündern",
                "Bei schwachem Akku sichern",
                "Bildblitze",
                "Radio spüren (vibriert)",
                "TP und AP nur bei Bedarf",
                "Gesehene Videos auslassen",
                "Neuheiten der Version",
                "Schnelles Plündern groß",
                "Optionen erklären",
                "Pip-Boy sortieren und suchen",
                "Controller suchen (vibr.)",
                "Letzte Meldungen zeigen",
                "Problem melden",
                "Diese Seite zurücksetzen",
                "Tweaks zurücksetzen",
            ],
            no_si: ["Nein", "Ja"],
            sacudida: ["Normal", "Halb", "Aus"],
            destellos: ["Normal", "Halb", "Fast keine"],
            buscar: ["Nein", "Links", "Rechts", "Beide"],
            avisos: [
                "Akku schwach:",
                "Wenig freier Platz auf der SD-Karte:",
                "Du bist nahe am Höchstgewicht:",
            ],
            mensajes: [
                "Noch keine Meldungen.",
                "Der Bericht liegt auf der SD-Karte:",
                "Der Bericht konnte nicht auf die SD-Karte geschrieben werden.",
            ],
            novedades: "NEU IN DIESEM PORT\n\n\
                In den Einstellungen, Seite Komfort, alles optional:\n\
                - Bei schwachem Akku speichern\n\
                - Weniger Bildblitze\n\
                - Das Radio im Controller spüren\n\
                - TP und AP nur bei Bedarf\n\
                - Gesehene Videos auslassen\n\
                - Letzte Meldungen nachlesen\n\
                - Ein Problem melden",
        },
        _ => &Frases {
            grupos: ["MENUS", "SAVING", "CONTROLLERS", "WARNINGS", "FEEDBACK", "PICTURE", "RESET"],
            filas: [
                "Touch Screen in Menus",
                "Pause After Sleep",
                "Pause if Controller Is Lost",
                "Low Battery Warning",
                "SD Card Full Warning",
                "Warning at 90% Weight",
                "Left-Handed Controls",
                "Heartbeat at Low Health",
                "Radiation Vibration",
                "Camera Shake",
                "Repeat Held D-Pad",
                "Rotate 3 Autosaves",
                "Autosave Every",
                "Clock & Battery in Menus",
                "Handheld Brightness",
                "Handheld Contrast",
                "TV Brightness",
                "TV Contrast",
                "Quick Loot",
                "Save on Low Battery",
                "Screen Flashes",
                "Feel the Radio (Rumble)",
                "HP and AP Only When Needed",
                "Skip Videos Already Seen",
                "What's New After Updates",
                "Roomier quick loot",
                "Explain each option",
                "Pip-Boy Sort and Search",
                "Find Controller (Rumble)",
                "Show Recent Messages",
                "Report a Problem",
                "Reset This Page",
                "Reset Tweaks",
            ],
            no_si: ["No", "Yes"],
            sacudida: ["Normal", "Half", "None"],
            destellos: ["Normal", "Half", "Almost None"],
            buscar: ["No", "Left", "Right", "Both"],
            avisos: [
                "Low battery:",
                "The SD card is running out of space:",
                "You are close to your maximum weight:",
            ],
            mensajes: [
                "No messages yet.",
                "The report is on the SD card:",
                "The report could not be written to the SD card.",
            ],
            novedades: "WHAT'S NEW IN THE PORT\n\n\
                In Settings, Comfort page, all optional:\n\
                - Save on low battery\n\
                - Fewer screen flashes\n\
                - Feel the radio in the controller\n\
                - HP and AP only when needed\n\
                - Skip videos already seen\n\
                - Read recent messages again\n\
                - Report a problem",
        },
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_opcion_esta_una_vez_con_todos_sus_valores() {
        for lengua in
            [None, Some(Lengua::Espanol), Some(Lengua::Frances), Some(Lengua::Italiano), Some(Lengua::Aleman)]
        {
            let f = frases(lengua);
            let filas = filas(f);
            let mut ids: Vec<_> = filas.iter().map(|f| f.id).collect();
            ids.sort_unstable();
            assert_eq!(ids, (0..CUANTAS).collect::<Vec<_>>());
            for fila in &filas {
                assert_eq!(fila.valores.len(), usize::from(comodidad::cuantos(fila.id)), "{}", fila.texto);
                assert!(fila.texto.chars().count() <= 27, "{}", fila.texto);
                assert!(fila.valores.iter().all(|v| v.chars().count() <= 17), "{}", fila.texto);
            }
            let sueltos = f.avisos.iter().chain(&f.grupos).chain(&f.filas).chain(&f.sacudida).chain(&f.no_si);
            let sueltos = sueltos.chain(&f.buscar).chain(&f.destellos).chain(&f.mensajes);
            assert!(sueltos.flat_map(|t| t.chars()).all(|c| u32::from(c) < 0x100));
            assert!(f.novedades.chars().all(|c| c == '\n' || (' '..'\u{100}').contains(&c)));
            assert!(f.novedades.len() < 500 && f.novedades.lines().all(|l| l.chars().count() <= 60));
            assert!(!f.novedades.contains("  "), "{}", f.novedades);
        }
        for (dice, n) in POR_CIENTO.iter().zip(BATERIAS).skip(1) {
            assert_eq!(*dice, format!("{n}%"));
        }
        for (dice, n) in CADA.iter().zip(MINUTOS).skip(1) {
            assert_eq!(*dice, format!("{n} min"));
        }
    }

    #[test]
    fn elegir_cambia_solo_la_suya() {
        let _solo = crate::pruebas::un_solo_modo();
        let antes: Vec<_> = (0..CUANTAS).map(estado_de_comodidad).collect();
        crate::recordar_jugabilidad();
        elegir_comodidad(Opcion::Bateria as usize, 3);
        elegir_comodidad(Opcion::Zurdos as usize, 7);
        for (i, v) in antes.iter().enumerate() {
            let esperado = if i == Opcion::Bateria as usize { (3, false) } else { *v };
            assert_eq!(estado_de_comodidad(i), esperado);
        }
        crate::deshacer_jugabilidad();
        assert_eq!((0..CUANTAS).map(estado_de_comodidad).collect::<Vec<_>>(), antes);
    }

    #[test]
    fn restaurar_repone_lo_suyo_y_se_puede_deshacer() {
        let _solo = crate::pruebas::un_solo_modo();
        crate::recordar_jugabilidad();
        let fabrica = |f: fn()| {
            f();
            opciones::escribir()
        };
        let de_fabrica = fabrica(opciones::de_fabrica);
        elegir_comodidad(Opcion::BrilloTele as usize, 4);
        let con_brillo = opciones::escribir();
        assert_ne!(con_brillo, de_fabrica);
        elegir_comodidad(Opcion::RestaurarTweaks as usize, 1);
        assert_eq!(opciones::escribir(), con_brillo, "las de esta página se quedan");
        assert!(!comodidad::puesta(Opcion::RestaurarTweaks));
        elegir_comodidad(Opcion::Restaurar as usize, 1);
        assert_eq!(opciones::escribir(), de_fabrica);
        assert!(!comodidad::puesta(Opcion::Restaurar));
        elegir_comodidad(Opcion::Buscar as usize, 1);
        assert!(comodidad::puesta(Opcion::Buscar), "se queda para que la flecha siga al otro mando");
        crate::recordar_jugabilidad();
        assert!(!comodidad::puesta(Opcion::Buscar));
    }
}
