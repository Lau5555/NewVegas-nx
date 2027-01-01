//! La página «Comodidad» y las frases de sus avisos. Los valores son de `mando_mano::comodidad`.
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
    /// Qué mando vibra para encontrarlo.
    buscar: [&'static str; 4],
    /// Batería, tarjeta SD y peso; detrás va el número.
    avisos: [&'static str; 3],
}

/// Las filas de cada grupo, como se ven.
const GRUPOS: [&[Opcion]; 7] = [
    &[Opcion::Tactil, Opcion::Repetir, Opcion::Esquina, Opcion::Botin],
    &[Opcion::Rotar, Opcion::CadaTanto],
    &[Opcion::Zurdos, Opcion::PausaReposo, Opcion::PausaMando, Opcion::Buscar],
    &[Opcion::Bateria, Opcion::SdLlena, Opcion::Sobrepeso],
    &[Opcion::Latidos, Opcion::Geiger, Opcion::Sacudida],
    &[Opcion::BrilloPortatil, Opcion::ContrastePortatil, Opcion::BrilloTele, Opcion::ContrasteTele],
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
            _ => f.no_si.to_vec(),
        },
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
    let [sacar, robar, todo, abrir] = match idiomas::lengua() {
        Some(Lengua::Espanol) => ["Sacar", "Robar", "(mantener) Todo", "Derecha: abrir"],
        Some(Lengua::Frances) => ["Prendre", "Voler", "(maintenir) Tout", "Droite : ouvrir"],
        Some(Lengua::Italiano) => ["Prendi", "Ruba", "(tieni) Tutto", "Destra: apri"],
        Some(Lengua::Aleman) => ["Nehmen", "Stehlen", "(halten) Alles", "Rechts: öffnen"],
        _ => ["Take", "Steal", "(hold) All", "Right: Open"],
    };
    botin::rotular(Rotulos { sacar, robar, todo, abrir });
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
                "Buscar el mando (vibra)",
                "Restaurar esta página",
                "Restaurar Tweaks",
            ],
            no_si: ["No", "Sí"],
            sacudida: ["Normal", "Mitad", "Nada"],
            buscar: ["No", "Izquierdo", "Derecho", "Los dos"],
            avisos: [
                "Batería baja:",
                "Queda poco espacio en la tarjeta SD:",
                "Estás cerca del peso máximo:",
            ],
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
                "Trouver manette (vibre)",
                "Rétablir cette page",
                "Rétablir les Tweaks",
            ],
            no_si: ["Non", "Oui"],
            sacudida: ["Normal", "Moitié", "Aucune"],
            buscar: ["Non", "Gauche", "Droite", "Les deux"],
            avisos: [
                "Batterie faible :",
                "Peu d'espace libre sur la carte SD :",
                "Vous approchez du poids maximal :",
            ],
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
                "Trova controller (vibra)",
                "Ripristina questa pagina",
                "Ripristina Tweaks",
            ],
            no_si: ["No", "Sì"],
            sacudida: ["Normale", "Metà", "Nessuna"],
            buscar: ["No", "Sinistro", "Destro", "Entrambi"],
            avisos: [
                "Batteria scarica:",
                "Poco spazio libero sulla scheda SD:",
                "Sei vicino al peso massimo:",
            ],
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
                "Controller suchen (vibr.)",
                "Diese Seite zurücksetzen",
                "Tweaks zurücksetzen",
            ],
            no_si: ["Nein", "Ja"],
            sacudida: ["Normal", "Halb", "Aus"],
            buscar: ["Nein", "Links", "Rechts", "Beide"],
            avisos: [
                "Akku schwach:",
                "Wenig freier Platz auf der SD-Karte:",
                "Du bist nahe am Höchstgewicht:",
            ],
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
                "Find Controller (Rumble)",
                "Reset This Page",
                "Reset Tweaks",
            ],
            no_si: ["No", "Yes"],
            sacudida: ["Normal", "Half", "None"],
            buscar: ["No", "Left", "Right", "Both"],
            avisos: [
                "Low battery:",
                "The SD card is running out of space:",
                "You are close to your maximum weight:",
            ],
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
            let sueltos = sueltos.chain(&f.buscar);
            assert!(sueltos.flat_map(|t| t.chars()).all(|c| u32::from(c) < 0x100));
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
