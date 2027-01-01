//! La página «Comodidad» y las frases de sus avisos. Los valores son de `mando_mano::comodidad`.
use crate::graficos::Fila;
use idiomas::Lengua;
use mando_mano::comodidad::{self, Opcion, BATERIAS, CUANTAS};

struct Frases {
    grupos: [&'static str; 4],
    /// En el orden de [`Opcion`].
    filas: [&'static str; CUANTAS],
    no_si: [&'static str; 2],
    sacudida: [&'static str; 3],
    /// Batería, tarjeta SD y peso; detrás va el número.
    avisos: [&'static str; 3],
}

/// Las filas de cada grupo, como se ven.
const GRUPOS: [&[Opcion]; 4] = [
    &[Opcion::Tactil, Opcion::Repetir],
    &[Opcion::Zurdos, Opcion::PausaReposo, Opcion::PausaMando],
    &[Opcion::Bateria, Opcion::SdLlena, Opcion::Sobrepeso],
    &[Opcion::Latidos, Opcion::Geiger, Opcion::Sacudida],
];
const POR_CIENTO: [&str; BATERIAS.len()] = ["", "10%", "15%", "25%"];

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
    if let Ok(n) = u8::try_from(valor) {
        comodidad::elegir(id, n);
    }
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
            grupos: ["MENÚS", "MANDOS", "AVISOS", "SENSACIONES"],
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
            ],
            no_si: ["No", "Sí"],
            sacudida: ["Normal", "Mitad", "Nada"],
            avisos: [
                "Batería baja:",
                "Queda poco espacio en la tarjeta SD:",
                "Estás cerca del peso máximo:",
            ],
        },
        Some(Lengua::Frances) => &Frases {
            grupos: ["MENUS", "MANETTES", "ALERTES", "SENSATIONS"],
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
            ],
            no_si: ["Non", "Oui"],
            sacudida: ["Normal", "Moitié", "Aucune"],
            avisos: [
                "Batterie faible :",
                "Peu d'espace libre sur la carte SD :",
                "Vous approchez du poids maximal :",
            ],
        },
        Some(Lengua::Italiano) => &Frases {
            grupos: ["MENU", "CONTROLLER", "AVVISI", "SENSAZIONI"],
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
            ],
            no_si: ["No", "Sì"],
            sacudida: ["Normale", "Metà", "Nessuna"],
            avisos: [
                "Batteria scarica:",
                "Poco spazio libero sulla scheda SD:",
                "Sei vicino al peso massimo:",
            ],
        },
        Some(Lengua::Aleman) => &Frases {
            grupos: ["MENÜS", "CONTROLLER", "HINWEISE", "GEFÜHL"],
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
            ],
            no_si: ["Nein", "Ja"],
            sacudida: ["Normal", "Halb", "Aus"],
            avisos: [
                "Akku schwach:",
                "Wenig freier Platz auf der SD-Karte:",
                "Du bist nahe am Höchstgewicht:",
            ],
        },
        _ => &Frases {
            grupos: ["MENUS", "CONTROLLERS", "WARNINGS", "FEEDBACK"],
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
            ],
            no_si: ["No", "Yes"],
            sacudida: ["Normal", "Half", "None"],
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
            assert!(sueltos.flat_map(|t| t.chars()).all(|c| u32::from(c) < 0x100));
        }
        for (dice, n) in POR_CIENTO.iter().zip(BATERIAS).skip(1) {
            assert_eq!(*dice, format!("{n}%"));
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
}
