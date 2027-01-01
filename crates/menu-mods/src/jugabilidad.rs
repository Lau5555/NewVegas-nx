//! La página «Tweaks» de «Settings»: cómo se juega con el movimiento de los Joy-Con, a gusto de cada
//! jugador, y lo que se ve al apuntar. Usa la página de [`graficos`](super::graficos) con las opciones
//! de `mando_mano::opciones`, que valen en el momento; el archivo lo escribe el host.

use super::*;
use graficos::Fila;
use idiomas::Lengua;
use mando_mano::botones::Accion;
use mando_mano::opciones::{self, Ajustes, Cuando, Flecha};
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
const VERTICAL: usize = 29;
const INVERTIR: usize = 30;
const CUANDO: usize = 31;
const MIRA_VISTA: usize = 32;
const GIRO: usize = 33;
const GRANADA: usize = 34;
const ARROJABLE: usize = 35;
const RUEDA: usize = 36;
/// Izquierda, derecha y abajo de la cruceta.
const LADOS: usize = 37;
const ULTIMO_LADO: usize = LADOS + 2;
const RUEDA_LENTA: usize = 40;
const CORRER: usize = 41;
const CORRER_VELOCIDAD: usize = 42;
const CORRER_GASTO: usize = 43;
const VIBRACION: usize = 44;
const ESTIRAR: usize = 45;
const SIN_SANGRE: usize = 46;
const ROPA: usize = 47;
const RECORTAR: usize = 48;
const TIRO: usize = 49;
const CERRAR_MANO: usize = 50;
const GOLPE_VISIBLE: usize = 51;
const HOJA: usize = 52;
const MAZO: usize = 53;
const MATERIALES: usize = 54;
const PESO: usize = 55;
const BLOQUEAR: usize = 56;
const CULATAZO: usize = 57;
const RECARGAR: usize = 58;
const FUNDAS: usize = 59;
const SUJETAR: usize = 60;
const APUNIALAR: usize = 61;
const LUZ_PIPBOY: usize = 62;
/// Cuántas filas hay.
const FILAS: usize = 63;

/// La página en orden, un renglón por grupo: primero cómo se apunta, después lo que se hace con las manos,
/// lo que va con botones y lo que se ve. Los números no cambian al mover una fila.
const GRUPOS: [&[usize]; 12] = [
    &[APUNTAR, SENSIBILIDAD, GIRAR],
    &[CUANDO, MIRA_VISTA, VERTICAL, INVERTIR, GIRO],
    &[
        LADEO, AVANCE, ESTIRAR, RECORTAR, CERRAR_MANO, DOS_MANOS, DOS_MANOS_PRECISA, PIPBOY, LUZ_PIPBOY, ESTIMULANTE,
        EQUIPAR, SUJETAR, DERRIBAR, RECARGAR, FUNDAS,
    ],
    &[GOLPES, GOLPE_VISIBLE, ESFUERZO, HOJA, APUNIALAR, ATRAVESAR, MAZO, PESO, BLOQUEAR, CULATAZO, LANZAR, TIRO],
    &[SL_SR, 16, 17, 18, 19, 20, 21, 22, ULTIMO_BOTON],
    &[GRANADA, ARROJABLE],
    &[RUEDA, LADOS, LADOS + 1, ULTIMO_LADO, RUEDA_LENTA],
    &[CORRER, CORRER_VELOCIDAD, CORRER_GASTO],
    &[ALTERNAR, SUAVIZADO],
    &[CAMPO, RETICULA, AL_APUNTAR],
    &[VIBRACION, MATERIALES],
    &[SIN_SANGRE, ROPA],
];

/// Las que no usan el sensor.
const SIN_SENSOR: [usize; 16] = [
    GRANADA,
    ARROJABLE,
    RUEDA,
    LADOS,
    LADOS + 1,
    ULTIMO_LADO,
    RUEDA_LENTA,
    CORRER,
    CORRER_VELOCIDAD,
    CORRER_GASTO,
    CAMPO,
    RETICULA,
    VIBRACION,
    MATERIALES,
    SIN_SANGRE,
    ROPA,
];

/// Los de `mando_mano::opciones::VERTICALES` y `VELOCIDADES`.
const VERTICALES: [&str; opciones::VERTICALES.len()] = ["50%", "75%", "100%", "125%", "150%"];
const VELOCIDADES: [&str; opciones::VELOCIDADES.len()] = ["+25%", "+40%", "+60%", "+80%", "+100%"];

/// Los de `mando_mano::opciones::CAMPOS`, después del 0.
const GRADOS: [&str; opciones::CAMPOS.len() - 1] = ["60", "65", "70", "75", "80", "85", "90", "95", "100"];
const POR_CIENTO: [&str; opciones::SENSIBILIDADES as usize] = [
    "50%", "60%", "70%", "80%", "90%", "100%", "110%", "120%", "130%", "140%", "150%", "160%", "170%", "180%",
    "190%", "200%",
];

struct Frases {
    /// Los títulos de [`GRUPOS`].
    grupos: [&'static str; GRUPOS.len()],
    /// Los textos de las filas, por su número.
    filas: [&'static str; FILAS],
    no_si: [&'static str; 2],
    esfuerzo: [&'static str; 3],
    zl: [&'static str; 2],
    /// Enteros, hasta el codo y sólo las manos.
    brazos: [&'static str; 4],
    suavizado: [&'static str; 3],
    /// En el orden de `mando_mano::botones::Accion`.
    acciones: [&'static str; Accion::TODAS.len()],
    del_juego: &'static str,
    /// En el orden de `mando_mano::opciones::AlApuntar`.
    donde: [&'static str; 3],
    /// Apagado, simple y completo.
    apuntar: [&'static str; 3],
    /// En el orden de `mando_mano::opciones::Cuando`.
    cuando: [&'static str; 3],
    giro: [&'static str; 3],
    /// El que más tenga, y el elegido que ya no lleva.
    arrojable: [&'static str; 2],
    /// En el orden de `mando_mano::opciones::Flecha`.
    lados: [&'static str; Flecha::TODAS.len()],
    gasto: [&'static str; 4],
}

fn frases(lengua: Option<Lengua>) -> &'static Frases {
    match lengua {
        Some(Lengua::Espanol) => &Frases {
            grupos: [
                "CONTROL POR MOVIMIENTO",
                "APUNTADO POR MOVIMIENTO SIMPLE",
                "GESTOS",
                "COMBATE",
                "BOTONES SL Y SR",
                "GRANADA RÁPIDA",
                "RUEDA DE OBJETOS",
                "MOVIMIENTOS",
                "ACCESIBILIDAD",
                "PANTALLA",
                "VIBRACIÓN",
                "MODO SEGURO",
            ],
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
                "Sensibilidad vertical",
                "Invertir arriba y abajo",
                "Cuándo apunta",
                "En la mira mueve la vista",
                "Giro de la cámara",
                "Granada rápida",
                "Arrojable",
                "Rueda con L (vista: arriba)",
                "Cruceta izquierda",
                "Cruceta derecha",
                "Cruceta abajo",
                "Tiempo lento con la rueda",
                "Correr manteniendo B",
                "Velocidad al correr",
                "Gasto de PA al correr",
                "Vibración en cada mano",
                "Estirar el brazo",
                "Sin sangre ni mutilaciones",
                "Ropa en lugar de lencería",
                "Brazos a la vista",
                "Fuerza al lanzar",
                "Cerrar la mano al agarrar",
                "Ver ir y volver el golpe",
                "Golpear donde pasa la hoja",
                "Mazo con los dos mandos",
                "Vibración según lo golpeado",
                "Peso de las armas",
                "Cubrirse cruzando el arma",
                "Culatazo al empujar",
                "Recargar con la izquierda",
                "Fundas: cadera y hombro",
                "Sujetar personas con ZL",
                "Apuñalar con la punta",
                "Luz del Pip-Boy en el brazo",
            ],
            no_si: ["No", "Sí"],
            esfuerzo: ["Poca", "Normal", "Mucha"],
            zl: ["Mantener", "Alternar"],
            brazos: ["Enteros", "Hasta el codo", "Sólo manos", "Hasta el Pip-Boy"],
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
            apuntar: ["No", "Simple", "Completo"],
            cuando: ["Siempre", "Con la mira", "Sin la mira"],
            giro: ["Lento", "Normal", "Rápido"],
            arrojable: ["El que más tenga", "El de antes"],
            lados: ["Acceso directo", "Estimulante", "Arma anterior", "Otro arrojable", "Pip-Boy", "Linterna", "Cambiar munición", "Guardar el arma", "Nada"],
            gasto: ["Nada", "Poco", "Normal", "Mucho"],
        },
        Some(Lengua::Frances) => &Frases {
            grupos: [
                "COMMANDES PAR MOUVEMENTS",
                "VISÉE SIMPLE PAR MOUVEMENT",
                "GESTES",
                "COMBAT",
                "BOUTONS SL ET SR",
                "GRENADE RAPIDE",
                "ROUE D'OBJETS",
                "DÉPLACEMENTS",
                "ACCESSIBILITÉ",
                "AFFICHAGE",
                "VIBRATIONS",
                "MODE FAMILIAL",
            ],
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
                "Sensibilité verticale",
                "Inverser haut et bas",
                "Quand viser",
                "En visée, bouger la vue",
                "Rotation de la caméra",
                "Grenade rapide",
                "Arme de jet",
                "Roue avec L (vue : haut)",
                "Croix gauche",
                "Croix droite",
                "Croix bas",
                "Ralenti avec la roue",
                "Courir en maintenant B",
                "Vitesse de course",
                "Coût en PA de la course",
                "Vibrations par main",
                "Tendre le bras",
                "Sans effusion de sang",
                "Tenues moins légères",
                "Bras visibles",
                "Force de lancer",
                "Fermer la main à la saisie",
                "Coups de poing fluides",
                "Frapper où passe la lame",
                "Masse à deux manettes",
                "Vibrations selon la cible",
                "Poids des armes",
                "Parer arme en travers",
                "Coup de crosse en poussant",
                "Recharger main gauche",
                "Étuis : hanche et épaule",
                "Retenir quelqu'un avec ZL",
                "Poignarder avec la pointe",
                "Lumière du Pip-Boy au bras",
            ],
            no_si: ["Non", "Oui"],
            esfuerzo: ["Faible", "Normale", "Élevée"],
            zl: ["Maintenir", "Alterner"],
            brazos: ["Entiers", "Au coude", "Mains seules", "Au Pip-Boy"],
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
            apuntar: ["Non", "Simple", "Complet"],
            cuando: ["Toujours", "En visée", "Hors visée"],
            giro: ["Lente", "Normale", "Rapide"],
            arrojable: ["La plus nombreuse", "La précédente"],
            lados: ["Raccourci", "Stimpak", "Arme précédente", "Autre arme de jet", "Pip-Boy", "Lampe", "Changer munitions", "Ranger l'arme", "Rien"],
            gasto: ["Aucun", "Faible", "Normal", "Élevé"],
        },
        Some(Lengua::Italiano) => &Frases {
            grupos: [
                "COMANDI DI MOVIMENTO",
                "MIRA SEMPLICE COL MOVIMENTO",
                "GESTI",
                "COMBATTIMENTO",
                "PULSANTI SL E SR",
                "GRANATA RAPIDA",
                "RUOTA DEGLI OGGETTI",
                "MOVIMENTI",
                "ACCESSIBILITÀ",
                "SCHERMO",
                "VIBRAZIONE",
                "MODALITÀ SICURA",
            ],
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
                "Sensibilità verticale",
                "Inverti su e giù",
                "Quando mirare",
                "In mira muovi la visuale",
                "Rotazione della visuale",
                "Granata rapida",
                "Arma da lancio",
                "Ruota con L (visuale: su)",
                "Croce sinistra",
                "Croce destra",
                "Croce giù",
                "Rallenta con la ruota",
                "Corri tenendo premuto B",
                "Velocità di corsa",
                "Costo in PA della corsa",
                "Vibrazione per mano",
                "Allungare il braccio",
                "Senza sangue",
                "Abiti al posto di lingerie",
                "Braccia visibili",
                "Forza di lancio",
                "Chiudi la mano se afferri",
                "Pugni fluidi",
                "Colpire dove passa la lama",
                "Mazza con due controller",
                "Vibrazione per materiale",
                "Peso delle armi",
                "Parare con l'arma di lato",
                "Colpo col calcio dell'arma",
                "Ricarica con la sinistra",
                "Fondine: fianco e spalla",
                "Trattieni persone con ZL",
                "Pugnalare di punta",
                "Luce Pip-Boy sul braccio",
            ],
            no_si: ["No", "Sì"],
            esfuerzo: ["Poca", "Normale", "Molta"],
            zl: ["Tieni premuto", "Alterna"],
            brazos: ["Intere", "Al gomito", "Solo mani", "Al Pip-Boy"],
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
            apuntar: ["No", "Semplice", "Completo"],
            cuando: ["Sempre", "In mira", "Fuori mira"],
            giro: ["Lenta", "Normale", "Veloce"],
            arrojable: ["La più numerosa", "La precedente"],
            lados: ["Scorciatoia", "Stimpak", "Arma precedente", "Altra da lancio", "Pip-Boy", "Torcia", "Cambia munizioni", "Riponi l'arma", "Niente"],
            gasto: ["Nessuno", "Basso", "Normale", "Alto"],
        },
        Some(Lengua::Aleman) => &Frases {
            grupos: [
                "BEWEGUNGSSTEUERUNG",
                "EINFACHES ZIELEN PER BEWEGUNG",
                "GESTEN",
                "KAMPF",
                "SL- UND SR-TASTEN",
                "SCHNELLE GRANATE",
                "OBJEKTRAD",
                "FORTBEWEGUNG",
                "BEDIENUNGSHILFEN",
                "ANZEIGE",
                "VIBRATION",
                "FAMILIENMODUS",
            ],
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
                "Vertikale Empfindlichkeit",
                "Oben und unten umkehren",
                "Wann gezielt wird",
                "Beim Zielen Sicht bewegen",
                "Kameradrehung",
                "Schnelle Granate",
                "Wurfwaffe",
                "Objektrad: L, Sicht: oben",
                "Steuerkreuz links",
                "Steuerkreuz rechts",
                "Steuerkreuz unten",
                "Zeitlupe beim Objektrad",
                "Sprinten mit B (halten)",
                "Sprinttempo",
                "AP-Kosten beim Sprinten",
                "Vibration je Hand",
                "Arm ausstrecken",
                "Ohne Blut",
                "Kleidung statt Dessous",
                "Sichtbare Arme",
                "Wurfkraft",
                "Hand beim Greifen schließen",
                "Flüssige Schläge",
                "Treffer entlang der Klinge",
                "Zweihänder beidhändig",
                "Vibration je nach Material",
                "Waffengewicht",
                "Mit Waffe quer blocken",
                "Kolbenstoß beim Vorstoßen",
                "Nachladen mit links",
                "Holster: Hüfte, Schulter",
                "Personen mit ZL festhalten",
                "Mit der Spitze zustechen",
                "Pip-Boy-Licht am Arm",
            ],
            no_si: ["Nein", "Ja"],
            esfuerzo: ["Wenig", "Normal", "Viel"],
            zl: ["Halten", "Umschalten"],
            brazos: ["Ganz", "Bis Ellbogen", "Nur Hände", "Bis Pip-Boy"],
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
            apuntar: ["Aus", "Einfach", "Vollständig"],
            cuando: ["Immer", "Beim Zielen", "Ohne Zielen"],
            giro: ["Langsam", "Normal", "Schnell"],
            arrojable: ["Die häufigste", "Die vorherige"],
            lados: ["Schnelltaste", "Stimpak", "Vorherige Waffe", "Andere Wurfwaffe", "Pip-Boy", "Licht", "Munition wechseln", "Waffe wegstecken", "Nichts"],
            gasto: ["Keine", "Wenig", "Normal", "Viel"],
        },
        _ => &Frases {
            grupos: [
                "MOTION CONTROLS",
                "SIMPLE MOTION AIMING",
                "GESTURES",
                "COMBAT",
                "SL AND SR BUTTONS",
                "QUICK THROW",
                "WEAPON WHEEL",
                "BETTER MOVEMENT",
                "ACCESSIBILITY",
                "DISPLAY",
                "VIBRATION",
                "SAFE MODE",
            ],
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
                "Vertical Sensitivity",
                "Invert Up and Down",
                "When to Aim",
                "Move View While Aiming",
                "Camera Turn Speed",
                "Quick Throw",
                "Throwable",
                "Item Wheel on L (View: Up)",
                "D-Pad Left",
                "D-Pad Right",
                "D-Pad Down",
                "Slow Time with Wheel",
                "Sprint by Holding B",
                "Sprint Speed",
                "Sprint AP Cost",
                "Per-Hand Vibration",
                "Stretch the Arm",
                "No Blood or Gore",
                "Modest Clothing",
                "Visible Arms",
                "Throw Strength",
                "Close Hand When Grabbing",
                "Smooth Punches",
                "Hit Where the Blade Passes",
                "Two-Handed Melee Grip",
                "Vibration by Material",
                "Weapon Weight",
                "Block by Crossing Weapon",
                "Gun Bash by Thrusting",
                "Reload with Left Hand",
                "Hip and Shoulder Holsters",
                "Hold people with ZL",
                "Stab with the point",
                "Pip-Boy light on the arm",
            ],
            no_si: ["No", "Yes"],
            esfuerzo: ["Low", "Normal", "High"],
            zl: ["Hold", "Toggle"],
            brazos: ["Full", "To the Elbow", "Hands Only", "To the Pip-Boy"],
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
            apuntar: ["Off", "Simple", "Full"],
            cuando: ["Always", "While aiming", "Not while aiming"],
            giro: ["Slow", "Normal", "Fast"],
            arrojable: ["Most carried", "Previous one"],
            lados: ["Hotkey", "Stimpak", "Previous Weapon", "Next Throwable", "Pip-Boy", "Light", "Switch Ammo", "Holster Weapon", "Nothing"],
            gasto: ["None", "Low", "Normal", "High"],
        },
    }
}

/// Las filas en orden. Sin sensor quedan sólo las que no lo usan.
pub fn filas_de_jugabilidad(con_sensor: bool) -> Vec<Fila> {
    filas(con_sensor, frases(idiomas::lengua()))
}

fn filas(con_sensor: bool, f: &'static Frases) -> Vec<Fila> {
    let fila = |grupo: usize, id: usize| Fila {
        id,
        grupo: Some(f.grupos[grupo]),
        texto: f.filas[id],
        valores: match id {
            APUNTAR => f.apuntar.to_vec(),
            SENSIBILIDAD => POR_CIENTO.to_vec(),
            VERTICAL => VERTICALES.to_vec(),
            CUANDO => f.cuando.to_vec(),
            GIRO => f.giro.to_vec(),
            ARROJABLE => {
                let (fichas, nombres) = arrojables(f.arrojable);
                debug_assert_eq!(fichas.len(), nombres.len());
                nombres
            }
            LADOS..=ULTIMO_LADO => f.lados.to_vec(),
            CORRER_VELOCIDAD => VELOCIDADES.to_vec(),
            CORRER_GASTO => f.gasto.to_vec(),
            ESFUERZO | TIRO => f.esfuerzo.to_vec(),
            BOTONES..=ULTIMO_BOTON => f.acciones[..Accion::elegibles(boton(id).1).len()].to_vec(),
            ALTERNAR => f.zl.to_vec(),
            RECORTAR => f.brazos.to_vec(),
            SUAVIZADO => f.suavizado.to_vec(),
            CAMPO => [f.del_juego].into_iter().chain(GRADOS).collect(),
            AL_APUNTAR => f.donde.to_vec(),
            _ => f.no_si.to_vec(),
        },
        explica: explicaciones::en(&explicaciones::TWEAKS[id], idiomas::lengua()),
    };
    let todas = GRUPOS.iter().enumerate().flat_map(|(grupo, ids)| ids.iter().map(move |&id| (grupo, id)));
    todas.filter(|(_, id)| con_sensor || SIN_SENSOR.contains(id)).map(|(grupo, id)| fila(grupo, id)).collect()
}

/// Los arrojables para elegir, con su ficha: el que más tenga, los que lleva y, si ya no lo lleva, el que
/// estaba elegido, para no perderlo por pasar por la página.
fn arrojables([automatico, el_de_antes]: [&'static str; 2]) -> (Vec<u32>, Vec<&'static str>) {
    let elegido = opciones::ajustes().arrojable;
    let mut lista = vec![(0, automatico)];
    lista.extend(mando_mano::atajos::arrojables().iter().map(|a| (a.ficha, a.nombre)));
    if lista.iter().all(|(ficha, _)| *ficha != elegido) {
        lista.push((elegido, el_de_antes));
    }
    lista.into_iter().unzip()
}

/// El botón de una fila y la forma de apretarlo.
fn boton(id: usize) -> (usize, usize) {
    ((id - BOTONES) / 2, (id - BOTONES) % 2)
}

/// El valor de una fila. Ninguna espera un reinicio.
pub fn estado_de_jugabilidad(id: usize) -> (usize, bool) {
    let a = opciones::ajustes();
    let valor = match id {
        APUNTAR if !opciones::apuntar() => 0,
        APUNTAR => 2 - usize::from(a.simple),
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
        VERTICAL => a.vertical.into(),
        INVERTIR => a.invertir.into(),
        CUANDO => a.cuando as usize,
        MIRA_VISTA => a.mira_vista.into(),
        GIRO => a.giro.into(),
        GRANADA => a.granada.into(),
        ARROJABLE => arrojables([""; 2]).0.iter().position(|&ficha| ficha == a.arrojable).unwrap_or(0),
        RUEDA => a.rueda.into(),
        LADOS..=ULTIMO_LADO => a.flechas[id - LADOS] as usize,
        RUEDA_LENTA => a.rueda_lenta.into(),
        CORRER => a.correr.into(),
        CORRER_VELOCIDAD => a.correr_velocidad.into(),
        CORRER_GASTO => a.correr_gasto.into(),
        VIBRACION => a.vibracion.into(),
        ESTIRAR => a.estirar.into(),
        SIN_SANGRE => a.sin_sangre.into(),
        ROPA => a.ropa.into(),
        RECORTAR => a.recortar.into(),
        TIRO => a.tiro.into(),
        CERRAR_MANO => a.cerrar_mano.into(),
        GOLPE_VISIBLE => a.golpe_visible.into(),
        HOJA => a.hoja.into(),
        APUNIALAR => a.apunialar.into(),
        LUZ_PIPBOY => a.luz_pipboy.into(),
        MAZO => a.mazo.into(),
        MATERIALES => a.materiales.into(),
        PESO => a.peso.into(),
        BLOQUEAR => a.bloquear.into(),
        CULATAZO => a.culatazo.into(),
        RECARGAR => a.recargar.into(),
        FUNDAS => a.fundas.into(),
        SUJETAR => a.sujetar.into(),
        _ => opciones::al_apuntar() as usize,
    };
    (valor, false)
}

pub fn elegir_jugabilidad(id: usize, valor: usize) {
    let (n, si) = (valor.min(255) as u8, valor != 0);
    let ajuste = |cambio: fn(&mut Ajustes, u8)| opciones::cambiar_ajustes(|a| cambio(a, n));
    match id {
        APUNTAR => {
            opciones::poner_apuntar(si);
            ajuste(|a, n| a.simple = n == 1);
        }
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
        VERTICAL => ajuste(|a, n| a.vertical = n.min(VERTICALES.len() as u8 - 1)),
        INVERTIR => ajuste(|a, n| a.invertir = n != 0),
        CUANDO => {
            if let Some(&cuando) = Cuando::TODOS.get(valor) {
                opciones::cambiar_ajustes(|a| a.cuando = cuando);
            }
        }
        MIRA_VISTA => ajuste(|a, n| a.mira_vista = n != 0),
        GIRO => ajuste(|a, n| a.giro = n.min(2)),
        GRANADA => ajuste(|a, n| a.granada = n != 0),
        ARROJABLE => {
            if let Some(&ficha) = arrojables([""; 2]).0.get(valor) {
                opciones::cambiar_ajustes(|a| a.arrojable = ficha);
            }
        }
        RUEDA => ajuste(|a, n| a.rueda = n != 0),
        LADOS..=ULTIMO_LADO => opciones::poner_flecha(id - LADOS, n),
        RUEDA_LENTA => ajuste(|a, n| a.rueda_lenta = n != 0),
        CORRER => ajuste(|a, n| a.correr = n != 0),
        CORRER_VELOCIDAD => ajuste(|a, n| a.correr_velocidad = n.min(VELOCIDADES.len() as u8 - 1)),
        CORRER_GASTO => ajuste(|a, n| a.correr_gasto = n.min(3)),
        VIBRACION => ajuste(|a, n| a.vibracion = n != 0),
        ESTIRAR => ajuste(|a, n| a.estirar = n != 0),
        SIN_SANGRE => ajuste(|a, n| a.sin_sangre = n != 0),
        ROPA => ajuste(|a, n| a.ropa = n != 0),
        RECORTAR => ajuste(|a, n| a.recortar = n.min(3)),
        TIRO => ajuste(|a, n| a.tiro = n.min(2)),
        CERRAR_MANO => ajuste(|a, n| a.cerrar_mano = n != 0),
        GOLPE_VISIBLE => ajuste(|a, n| a.golpe_visible = n != 0),
        HOJA => ajuste(|a, n| a.hoja = n != 0),
        APUNIALAR => ajuste(|a, n| a.apunialar = n != 0),
        LUZ_PIPBOY => ajuste(|a, n| a.luz_pipboy = n != 0),
        MAZO => ajuste(|a, n| a.mazo = n != 0),
        MATERIALES => ajuste(|a, n| a.materiales = n != 0),
        PESO => ajuste(|a, n| a.peso = n != 0),
        BLOQUEAR => ajuste(|a, n| a.bloquear = n != 0),
        CULATAZO => ajuste(|a, n| a.culatazo = n != 0),
        RECARGAR => ajuste(|a, n| a.recargar = n != 0),
        FUNDAS => ajuste(|a, n| a.fundas = n != 0),
        SUJETAR => ajuste(|a, n| a.sujetar = n != 0),
        _ => {}
    }
}

/// Lo que había al abrir la página.
static AL_ABRIR: Mutex<String> = Mutex::new(String::new());

pub fn recordar_jugabilidad() {
    mando_mano::comodidad::soltar_ordenes();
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
        // El arrojable se elige por su ficha, y no se pierde si ya no lo lleva.
        mando_mano::atajos::publicar_arrojables([(9, "Dinamita".to_owned(), 3), (5, "Granada".to_owned(), 1)]);
        elegir_jugabilidad(ARROJABLE, 2);
        assert_eq!(opciones::ajustes().arrojable, 5);
        mando_mano::atajos::publicar_arrojables([]);
        let fila = filas(false, frases(None)).into_iter().find(|f| f.id == ARROJABLE).unwrap();
        assert_eq!(fila.valores, ["Most carried", "Previous one"]);
        assert_eq!(estado_de_jugabilidad(ARROJABLE), (1, false));
        deshacer_jugabilidad();
        // Lo que dice la barra es lo que gira el arma.
        for (i, dice) in POR_CIENTO.iter().enumerate() {
            elegir_jugabilidad(SENSIBILIDAD, i);
            assert_eq!(*dice, format!("{:.0}%", opciones::por_grado() * 100.0));
        }
        deshacer_jugabilidad();
    }

    #[test]
    fn cada_fila_esta_una_vez_y_los_por_ciento_son_los_del_juego() {
        let mut ids: Vec<_> = GRUPOS.concat();
        ids.sort_unstable();
        assert_eq!(ids, (0..FILAS).collect::<Vec<_>>());
        for (dice, vale) in VERTICALES.iter().zip(opciones::VERTICALES) {
            assert_eq!(*dice, format!("{vale}%"));
        }
        for (dice, vale) in VELOCIDADES.iter().zip(opciones::VELOCIDADES) {
            assert_eq!(*dice, format!("+{}%", vale - 100));
        }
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
