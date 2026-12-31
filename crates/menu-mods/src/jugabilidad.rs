//! La página «Tweaks» de «Settings»: cómo se juega con el movimiento de los Joy-Con, a gusto de cada
//! jugador, y lo que se ve al apuntar. Usa la página de [`graficos`](super::graficos) con las opciones
//! de `mando_mano::opciones`, que valen en el momento; el archivo lo escribe el host.

use super::*;
use graficos::Fila;
use idiomas::Lengua;
use mando_mano::botones::Accion;
use mando_mano::opciones::{self, Ajustes};
use std::sync::PoisonError;

const APUNTAR: usize = 0;
const SENSIBILIDAD: usize = 1;
const GIRAR: usize = 2;
const LADEO: usize = 3;
const AVANCE: usize = 4;
const DOS_MANOS: usize = 5;
const PIPBOY: usize = 6;
const ESTIMULANTE: usize = 7;
const GOLPES: usize = 8;
const ESFUERZO: usize = 9;
const LANZAR: usize = 10;
const ATRAVESAR: usize = 11;
const DOS_MANOS_PRECISA: usize = 12;
const DERRIBAR: usize = 13;
const EQUIPAR: usize = 14;
const SL_SR: usize = 15;
/// Los cuatro botones, cada uno con un toque y después manteniéndolo.
const BOTONES: usize = 16;
const ULTIMO_BOTON: usize = BOTONES + 7;
const ALTERNAR: usize = 24;
const SUAVIZADO: usize = 25;
const CAMPO: usize = 26;
const RETICULA: usize = 27;
const AL_APUNTAR: usize = 28;
/// Cuántas filas hay.
const FILAS: usize = 29;

/// Las que no usan el sensor.
const SIN_SENSOR: [usize; 2] = [CAMPO, RETICULA];

/// Los de `mando_mano::opciones::CAMPOS`, después del 0.
const GRADOS: [&str; opciones::CAMPOS.len() - 1] = ["60", "65", "70", "75", "80", "85", "90", "95", "100"];
const POR_CIENTO: [&str; opciones::SENSIBILIDADES as usize] = [
    "50%", "60%", "70%", "80%", "90%", "100%", "110%", "120%", "130%", "140%", "150%", "160%", "170%", "180%",
    "190%", "200%",
];

struct Frases {
    /// Movimiento, combate, SL y SR, accesibilidad y pantalla.
    grupos: [&'static str; 5],
    /// Los textos de las filas, por su número.
    filas: [&'static str; FILAS],
    no_si: [&'static str; 2],
    esfuerzo: [&'static str; 3],
    zl: [&'static str; 2],
    suavizado: [&'static str; 3],
    /// En el orden de `mando_mano::botones::Accion`.
    acciones: [&'static str; Accion::TODAS.len()],
    del_juego: &'static str,
    /// En el orden de `mando_mano::opciones::AlApuntar`.
    donde: [&'static str; 3],
}

fn frases(lengua: Option<Lengua>) -> &'static Frases {
    match lengua {
        Some(Lengua::Espanol) => &Frases {
            grupos: ["MOVIMIENTO", "COMBATE", "BOTONES SL Y SR", "ACCESIBILIDAD", "PANTALLA"],
            filas: [
                "Control por movimiento",
                "Sensibilidad",
                "Girar el cuerpo con la mano",
                "Girar la muñeca",
                "Acercar y alejar el arma",
                "Arma con las dos manos",
                "Pip-Boy con la muñeca",
                "Estimulante al pecho",
                "Golpear con movimiento",
                "Fuerza para golpear",
                "Lanzar con movimiento",
                "Atravesar enemigos",
                "Más precisión a dos manos",
                "Derribar con un tirón",
                "Equipar lo agarrado con A",
                "Usar SL y SR",
                "SL izquierdo: tocar",
                "SL izquierdo: mantener",
                "SR izquierdo: tocar",
                "SR izquierdo: mantener",
                "SL derecho: tocar",
                "SL derecho: mantener",
                "SR derecho: tocar",
                "SR derecho: mantener",
                "Agarrar con ZL",
                "Suavizar el pulso",
                "Campo de visión",
                "Retícula adaptable",
                "Retícula al apuntar",
            ],
            no_si: ["No", "Sí"],
            esfuerzo: ["Poca", "Normal", "Mucha"],
            zl: ["Mantener", "Alternar"],
            suavizado: ["Normal", "Alto", "Máximo"],
            acciones: [
                "Nada",
                "Pip-Boy",
                "Linterna",
                "Estimulante",
                "Cambiar munición",
                "Guardar el arma",
                "Centrar la mano",
                "Unir las manos",
            ],
            del_juego: "Del juego",
            donde: ["Sigue al mando", "Apagada", "Estándar"],
        },
        Some(Lengua::Frances) => &Frases {
            grupos: ["MOUVEMENT", "COMBAT", "BOUTONS SL ET SR", "ACCESSIBILITÉ", "AFFICHAGE"],
            filas: [
                "Commandes par mouvements",
                "Sensibilité",
                "Tourner avec la main",
                "Rotation du poignet",
                "Avancer et reculer l'arme",
                "Arme à deux mains",
                "Pip-Boy au poignet",
                "Stimpak sur la poitrine",
                "Frapper par mouvements",
                "Force pour frapper",
                "Lancer par mouvements",
                "Transpercer l'ennemi",
                "Précision à deux mains",
                "Renverser en tirant",
                "Équiper objet tenu avec A",
                "Utiliser SL et SR",
                "SL gauche: appuyer",
                "SL gauche: maintenir",
                "SR gauche: appuyer",
                "SR gauche: maintenir",
                "SL droit: appuyer",
                "SL droit: maintenir",
                "SR droit: appuyer",
                "SR droit: maintenir",
                "Saisir avec ZL",
                "Lisser les tremblements",
                "Champ de vision",
                "Réticule adaptatif",
                "Réticule en visée",
            ],
            no_si: ["Non", "Oui"],
            esfuerzo: ["Faible", "Normale", "Élevée"],
            zl: ["Maintenir", "Alterner"],
            suavizado: ["Normal", "Élevé", "Maximum"],
            acciones: [
                "Rien",
                "Pip-Boy",
                "Lampe",
                "Stimpak",
                "Changer munitions",
                "Ranger l'arme",
                "Recentrer la main",
                "Joindre les mains",
            ],
            del_juego: "Du jeu",
            donde: ["Suit la manette", "Masqué", "Standard"],
        },
        Some(Lengua::Italiano) => &Frases {
            grupos: ["MOVIMENTO", "COMBATTIMENTO", "PULSANTI SL E SR", "ACCESSIBILITÀ", "SCHERMO"],
            filas: [
                "Comandi di movimento",
                "Sensibilità",
                "Girarsi con la mano",
                "Rotazione del polso",
                "Avvicina e allontana arma",
                "Arma con due mani",
                "Pip-Boy con il polso",
                "Stimpak al petto",
                "Colpire col movimento",
                "Forza per colpire",
                "Lanciare col movimento",
                "Trapassare i nemici",
                "Precisione a due mani",
                "Atterrare con uno strattone",
                "Equipaggia oggetto con A",
                "Usa SL e SR",
                "SL sinistro: premi",
                "SL sinistro: tieni",
                "SR sinistro: premi",
                "SR sinistro: tieni",
                "SL destro: premi",
                "SL destro: tieni",
                "SR destro: premi",
                "SR destro: tieni",
                "Afferrare con ZL",
                "Attenua il tremolio",
                "Campo visivo",
                "Mirino adattivo",
                "Mirino in movimento",
            ],
            no_si: ["No", "Sì"],
            esfuerzo: ["Poca", "Normale", "Molta"],
            zl: ["Tieni premuto", "Alterna"],
            suavizado: ["Normale", "Alto", "Massimo"],
            acciones: [
                "Niente",
                "Pip-Boy",
                "Torcia",
                "Stimpak",
                "Cambia munizioni",
                "Riponi l'arma",
                "Centra la mano",
                "Unisci le mani",
            ],
            del_juego: "Del gioco",
            donde: ["Segue il Joy-Con", "Spento", "Standard"],
        },
        Some(Lengua::Aleman) => &Frases {
            grupos: ["BEWEGUNG", "KAMPF", "SL- UND SR-TASTEN", "BEDIENUNGSHILFEN", "ANZEIGE"],
            filas: [
                "Bewegungssteuerung",
                "Empfindlichkeit",
                "Drehen mit der Hand",
                "Handgelenk drehen",
                "Waffe vor und zurück",
                "Waffe mit beiden Händen",
                "Pip-Boy am Handgelenk",
                "Stimpak an die Brust",
                "Schlagen per Bewegung",
                "Kraft zum Schlagen",
                "Werfen per Bewegung",
                "Gegner durchbohren",
                "Beidhändig genauer",
                "Umreißen per Ruck",
                "Gehaltenes mit A anlegen",
                "SL und SR verwenden",
                "SL links: drücken",
                "SL links: halten",
                "SR links: drücken",
                "SR links: halten",
                "SL rechts: drücken",
                "SL rechts: halten",
                "SR rechts: drücken",
                "SR rechts: halten",
                "Greifen mit ZL",
                "Zittern glätten",
                "Sichtfeld",
                "Adaptives Fadenkreuz",
                "Fadenkreuz beim Zielen",
            ],
            no_si: ["Nein", "Ja"],
            esfuerzo: ["Wenig", "Normal", "Viel"],
            zl: ["Halten", "Umschalten"],
            suavizado: ["Normal", "Hoch", "Maximal"],
            acciones: [
                "Nichts",
                "Pip-Boy",
                "Licht",
                "Stimpak",
                "Munition wechseln",
                "Waffe wegstecken",
                "Hand zentrieren",
                "Hände verbinden",
            ],
            del_juego: "Vom Spiel",
            donde: ["Folgt dem Joy-Con", "Aus", "Standard"],
        },
        _ => &Frases {
            grupos: ["MOTION", "COMBAT", "SL AND SR BUTTONS", "ACCESSIBILITY", "DISPLAY"],
            filas: [
                "Motion Controls",
                "Sensitivity",
                "Turn Body with Hand",
                "Wrist Rotation",
                "Move Weapon In and Out",
                "Two-Handed Aiming",
                "Wrist Pip-Boy",
                "Stimpak to Chest",
                "Motion Melee",
                "Melee Swing Force",
                "Motion Throwing",
                "Pierce Through Enemies",
                "Two-Handed Accuracy",
                "Pull Enemies Down",
                "Equip Held Item with A",
                "Use SL and SR",
                "Left SL: Tap",
                "Left SL: Hold",
                "Left SR: Tap",
                "Left SR: Hold",
                "Right SL: Tap",
                "Right SL: Hold",
                "Right SR: Tap",
                "Right SR: Hold",
                "Grab with ZL",
                "Smooth Hand Tremor",
                "Field of View",
                "Adaptive Reticle",
                "Motion Aiming Reticle",
            ],
            no_si: ["No", "Yes"],
            esfuerzo: ["Low", "Normal", "High"],
            zl: ["Hold", "Toggle"],
            suavizado: ["Normal", "High", "Maximum"],
            acciones: [
                "Nothing",
                "Pip-Boy",
                "Light",
                "Stimpak",
                "Switch Ammo",
                "Holster Weapon",
                "Recenter Hand",
                "Join Hands",
            ],
            del_juego: "Game default",
            donde: ["Follows Joy-Con", "Off", "Standard"],
        },
    }
}

/// Las filas en orden. Sin sensor quedan sólo las que no lo usan.
pub fn filas_de_jugabilidad(con_sensor: bool) -> Vec<Fila> {
    filas(con_sensor, frases(idiomas::lengua()))
}

fn filas(con_sensor: bool, f: &'static Frases) -> Vec<Fila> {
    let fila = |id: usize| Fila {
        id,
        grupo: Some(
            f.grupos[match id {
                APUNTAR..=ESTIMULANTE => 0,
                GOLPES..=EQUIPAR => 1,
                SL_SR..=ULTIMO_BOTON => 2,
                ALTERNAR | SUAVIZADO => 3,
                _ => 4,
            }],
        ),
        texto: f.filas[id],
        valores: match id {
            SENSIBILIDAD => POR_CIENTO.to_vec(),
            ESFUERZO => f.esfuerzo.to_vec(),
            BOTONES..=ULTIMO_BOTON => f.acciones[..Accion::elegibles(boton(id).1).len()].to_vec(),
            ALTERNAR => f.zl.to_vec(),
            SUAVIZADO => f.suavizado.to_vec(),
            CAMPO => [f.del_juego].into_iter().chain(GRADOS).collect(),
            AL_APUNTAR => f.donde.to_vec(),
            _ => f.no_si.to_vec(),
        },
    };
    (0..f.filas.len()).filter(|id| con_sensor || SIN_SENSOR.contains(id)).map(fila).collect()
}

/// El botón de una fila y la forma de apretarlo.
fn boton(id: usize) -> (usize, usize) {
    ((id - BOTONES) / 2, (id - BOTONES) % 2)
}

/// El valor de una fila. Ninguna espera un reinicio.
pub fn estado_de_jugabilidad(id: usize) -> (usize, bool) {
    let a = opciones::ajustes();
    let valor = match id {
        APUNTAR => opciones::apuntar().into(),
        SENSIBILIDAD => opciones::sensibilidad().into(),
        GIRAR => a.girar.into(),
        LADEO => a.ladeo.into(),
        AVANCE => a.avance.into(),
        DOS_MANOS => a.dos_manos.into(),
        PIPBOY => a.pipboy.into(),
        ESTIMULANTE => a.estimulante.into(),
        GOLPES => a.golpes.into(),
        ESFUERZO => a.esfuerzo.into(),
        LANZAR => a.lanzar.into(),
        ATRAVESAR => a.atravesar.into(),
        DOS_MANOS_PRECISA => a.dos_manos_precisa.into(),
        DERRIBAR => a.derribar.into(),
        EQUIPAR => a.equipar.into(),
        SL_SR => a.sl_sr.into(),
        BOTONES..=ULTIMO_BOTON => {
            let (cual, forma) = boton(id);
            a.botones[cual][forma] as usize
        }
        ALTERNAR => a.alternar.into(),
        SUAVIZADO => a.suavizado.into(),
        CAMPO => opciones::campo().into(),
        RETICULA => opciones::adaptable().into(),
        _ => opciones::al_apuntar() as usize,
    };
    (valor, false)
}

pub fn elegir_jugabilidad(id: usize, valor: usize) {
    let (n, si) = (valor.min(255) as u8, valor != 0);
    let ajuste = |cambio: fn(&mut Ajustes, u8)| opciones::cambiar_ajustes(|a| cambio(a, n));
    match id {
        APUNTAR => opciones::poner_apuntar(si),
        SENSIBILIDAD => opciones::poner_sensibilidad(n),
        GIRAR => ajuste(|a, n| a.girar = n != 0),
        LADEO => ajuste(|a, n| a.ladeo = n != 0),
        AVANCE => ajuste(|a, n| a.avance = n != 0),
        DOS_MANOS => ajuste(|a, n| a.dos_manos = n != 0),
        PIPBOY => ajuste(|a, n| a.pipboy = n != 0),
        ESTIMULANTE => ajuste(|a, n| a.estimulante = n != 0),
        GOLPES => ajuste(|a, n| a.golpes = n != 0),
        ESFUERZO => ajuste(|a, n| a.esfuerzo = n.min(2)),
        LANZAR => ajuste(|a, n| a.lanzar = n != 0),
        ATRAVESAR => ajuste(|a, n| a.atravesar = n != 0),
        DOS_MANOS_PRECISA => ajuste(|a, n| a.dos_manos_precisa = n != 0),
        DERRIBAR => ajuste(|a, n| a.derribar = n != 0),
        EQUIPAR => ajuste(|a, n| a.equipar = n != 0),
        SL_SR => ajuste(|a, n| a.sl_sr = n != 0),
        BOTONES..=ULTIMO_BOTON => {
            let (cual, forma) = boton(id);
            if let Some(&accion) = Accion::elegibles(forma).get(valor) {
                opciones::cambiar_ajustes(|a| a.botones[cual][forma] = accion);
            }
        }
        ALTERNAR => ajuste(|a, n| a.alternar = n != 0),
        SUAVIZADO => ajuste(|a, n| a.suavizado = n.min(2)),
        CAMPO => opciones::poner_campo(n),
        RETICULA => opciones::poner_adaptable(si),
        AL_APUNTAR => opciones::poner_al_apuntar(n),
        _ => {}
    }
}

/// Lo que había al abrir la página.
static AL_ABRIR: Mutex<String> = Mutex::new(String::new());

pub fn recordar_jugabilidad() {
    *AL_ABRIR.lock().unwrap_or_else(PoisonError::into_inner) = opciones::escribir();
}

/// Vuelve a lo que había al abrir. Falta guardarlo.
pub fn deshacer_jugabilidad() {
    opciones::leer(&AL_ABRIR.lock().unwrap_or_else(PoisonError::into_inner));
}

/// Lo que hay que guardar.
pub fn jugabilidad_escrita() -> String {
    opciones::escribir()
}

/// Lo guardado, al arrancar o al cambiar de personaje. Lo que falte queda de fábrica, no como lo tenía el otro.
pub fn leer_jugabilidad(texto: &str) {
    opciones::de_fabrica();
    opciones::leer(texto);
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const LENGUAS: [Option<Lengua>; 5] =
        [None, Some(Lengua::Espanol), Some(Lengua::Frances), Some(Lengua::Italiano), Some(Lengua::Aleman)];

    /// Una sola prueba: el estado es de todo el proceso.
    #[test]
    fn cada_fila_cambia_lo_suyo_y_se_deshace() {
        // También las mira la prueba del modo inmersivo.
        let _solo = crate::pruebas::un_solo_modo();
        let de_fabrica = opciones::escribir();
        recordar_jugabilidad();
        for fila in filas(true, frases(None)) {
            for valor in 0..fila.valores.len() {
                let otras =
                    |id: usize| (0..FILAS).filter(|&i| i != id).map(estado_de_jugabilidad).collect::<Vec<_>>();
                let antes = otras(fila.id);
                elegir_jugabilidad(fila.id, valor);
                assert_eq!(estado_de_jugabilidad(fila.id), (valor, false), "{}", fila.texto);
                assert_eq!(otras(fila.id), antes, "{}", fila.texto);
            }
        }
        assert_ne!(opciones::escribir(), de_fabrica);
        deshacer_jugabilidad();
        assert_eq!(opciones::escribir(), de_fabrica);
        // Lo que dice la barra es lo que gira el arma.
        for (i, dice) in POR_CIENTO.iter().enumerate() {
            elegir_jugabilidad(SENSIBILIDAD, i);
            assert_eq!(*dice, format!("{:.0}%", opciones::por_grado() * 100.0));
        }
        deshacer_jugabilidad();
    }

    #[test]
    fn sin_sensor_quedan_las_de_la_vista() {
        let ids: Vec<_> = filas(false, frases(None)).iter().map(|f| f.id).collect();
        assert_eq!(ids, SIN_SENSOR);
    }

    #[test]
    fn los_textos_entran_en_la_fila_y_en_la_letra_del_juego() {
        for lengua in LENGUAS {
            for fila in filas(true, frases(lengua)) {
                assert!(fila.texto.chars().count() <= 27, "{}", fila.texto);
                for texto in fila.valores.iter().chain([&fila.texto]).chain(&fila.grupo) {
                    assert!(texto.chars().all(|c| u32::from(c) < 0x100), "{texto}");
                }
                assert!(fila.valores.iter().all(|v| v.chars().count() <= 17), "{}", fila.texto);
            }
        }
    }
}
