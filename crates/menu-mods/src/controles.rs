//! Lo que el port agrega a «Controls»: la fuerza de la vibración y apuntar con la mano.
//!
//! Son dos `UserOption` del mismo modo que «Invert Y» o «Vibration», así que el juego las dibuja,
//! las mueve y las vuelve a «Defaults» como a las suyas, en el menú principal y en la pausa. Los
//! valores son los del menú rápido: los da `host` con [`Mando`].

use super::*;
use idiomas::Lengua;

/// Las funciones de cambio de los dos renglones. No son del juego: quedan fuera de su imagen.
pub const CAMBIAR_VIBRACION: u32 = 0x7ff0_0da0;
pub const CAMBIAR_MANO: u32 = 0x7ff0_0db0;

const MODO_CONTROLES: u32 = 0x40;
/// «Off» y «On», del juego: salen en su idioma.
const AJUSTE_NO: u32 = 0x011d_4dec;
const AJUSTE_SI: u32 = 0x011d_258c;

/// Lo elegido y cómo cambiarlo. Las que guardan devuelven si quedó escrito.
pub struct Mando {
    /// 0 suave, 1 media, 2 fuerte. Vale en el momento.
    pub vibracion: fn() -> u8,
    pub poner_vibracion: fn(u8) -> bool,
    /// `None` si esta versión no la trae o si no se puede cambiar. Vale desde el próximo arranque.
    pub mano: fn() -> Option<bool>,
    pub poner_mano: fn(bool) -> bool,
}

struct Frases {
    vibracion: &'static str,
    fuerza: [&'static str; 3],
    mano: &'static str,
    reiniciar: &'static str,
    fallo: &'static str,
}

fn frases(lengua: Option<Lengua>) -> &'static Frases {
    match lengua {
        Some(Lengua::Espanol) => &Frases {
            vibracion: "Fuerza de la vibración",
            fuerza: ["Suave", "Media", "Fuerte"],
            mano: "Apuntar con el mando",
            reiniciar: "El apuntado con el mando cambiará la próxima vez que inicies el juego.",
            fallo: "No se pudo guardar la opción. Comprueba el espacio libre de la tarjeta SD.",
        },
        Some(Lengua::Frances) => &Frases {
            vibracion: "Force des vibrations",
            fuerza: ["Faible", "Moyenne", "Forte"],
            mano: "Visée par mouvements",
            reiniciar: "La visée par mouvements changera au prochain lancement du jeu.",
            fallo: "Impossible d'enregistrer l'option. Vérifiez l'espace libre de la carte SD.",
        },
        Some(Lengua::Italiano) => &Frases {
            vibracion: "Intensità vibrazione",
            fuerza: ["Bassa", "Media", "Alta"],
            mano: "Mira con movimento",
            reiniciar: "La mira con movimento cambierà al prossimo avvio del gioco.",
            fallo: "Impossibile salvare l'opzione. Controlla lo spazio libero sulla scheda SD.",
        },
        Some(Lengua::Aleman) => &Frases {
            vibracion: "Vibrationsstärke",
            fuerza: ["Schwach", "Mittel", "Stark"],
            mano: "Bewegungssteuerung",
            reiniciar: "Die Bewegungssteuerung ändert sich beim nächsten Spielstart.",
            fallo: "Die Option konnte nicht gespeichert werden. Prüfe den freien Platz auf der SD-Karte.",
        },
        _ => &Frases {
            vibracion: "Vibration Strength",
            fuerza: ["Low", "Medium", "High"],
            mano: "Motion Aiming",
            reiniciar: "Motion aiming will change the next time you start the game.",
            fallo: "The option could not be saved. Check the free space on the SD card.",
        },
    }
}

#[derive(Default)]
pub(super) struct Controles {
    /// Cómo arrancó el juego: volver a eso no pide reiniciar.
    arranque: Option<bool>,
    /// Se movió «Motion Aiming» y todavía no se dijo nada.
    movida: bool,
    fallo: bool,
}

impl Controles {
    pub(super) const fn nuevo() -> Controles {
        Controles { arranque: None, movida: false, fallo: false }
    }
}

/// Después de `CreateMenuElements`.
pub fn agregar_controles(e: &mut Engine, mando: &Mando) {
    con_estado(|s| s.agregar_controles(e, mando, frases(idiomas::lengua())));
}

/// La función de cambio de [`CAMBIAR_VIBRACION`].
pub fn cambiar_vibracion(e: &mut Engine, opcion: u32, mando: &Mando) {
    con_estado(|s| {
        let ahora = u32::from((mando.vibracion)());
        if let Some(n) = s.elegido(e, opcion, ahora, 1) {
            s.controles.fallo |= !(mando.poner_vibracion)(n.min(2) as u8);
        }
    });
}

/// La función de cambio de [`CAMBIAR_MANO`].
pub fn cambiar_mano(e: &mut Engine, opcion: u32, mando: &Mando) {
    con_estado(|s| {
        let ahora = u32::from((mando.mano)() == Some(true));
        if let Some(n) = s.elegido(e, opcion, ahora, 0) {
            if (mando.poner_mano)(n != 0) {
                s.controles.movida = true;
            } else {
                s.controles.fallo = true;
            }
        }
    });
}

/// En cada cuadro del menú: lo que haya que decir, al salir de la página.
pub fn cuadro_controles(e: &mut Engine, mando: &Mando) {
    con_estado(|s| s.cuadro_controles(e, mando, frases(idiomas::lengua())));
}

impl Estado {
    fn agregar_controles(&mut self, e: &mut Engine, mando: &Mando, f: &Frases) {
        self.controles.movida = false;
        self.controles.fallo = false;
        let fuerza = f.fuerza.map(|t| self.texto(e, t));
        self.opcion_con_valor(e, f.vibracion, CAMBIAR_VIBRACION, MODO_CONTROLES, &fuerza);
        if let Some(mano) = (mando.mano)() {
            self.controles.arranque.get_or_insert(mano);
            let valores = [AJUSTE_NO, AJUSTE_SI].map(|a| e.call(TEXTO_DE_AJUSTE, &args![a]).u32());
            self.opcion_con_valor(e, f.mano, CAMBIAR_MANO, MODO_CONTROLES, &valores);
        }
    }

    /// Lo que el jugador eligió, si es distinto de lo que hay. Si el juego está llenando la página,
    /// le da el valor y el de fábrica.
    fn elegido(&mut self, e: &mut Engine, opcion: u32, ahora: u32, de_fabrica: u32) -> Option<u32> {
        let menu = e.global::<u32>(START_MENU);
        if menu != 0 && e.call(MENU_FLAGS_TEST, &args![menu, GUARDANDO]).bool() {
            Some(e.mem.u32(opcion + VALOR)).filter(|&n| n != ahora)
        } else {
            e.mem.set_u32(opcion + VALOR, ahora);
            e.mem.set_u32(opcion + VALOR_DE_FABRICA, de_fabrica);
            None
        }
    }

    fn cuadro_controles(&mut self, e: &mut Engine, mando: &Mando, f: &Frases) {
        if !self.controles.movida && !self.controles.fallo {
            return;
        }
        let menu = e.global::<u32>(START_MENU);
        if menu == 0
            || e.call(LISTA_HABILITADA, &args![menu + LISTA_OPCIONES]).bool()
            || e.call(MENU_FLAGS_TEST, &args![menu, OCUPADO]).bool()
        {
            return;
        }
        let movida = std::mem::take(&mut self.controles.movida);
        if std::mem::take(&mut self.controles.fallo) {
            self.mensaje(e, f.fallo);
        } else if movida && (mando.mano)() != self.controles.arranque {
            self.mensaje(e, f.reiniciar);
        }
    }
}

#[cfg(test)]
#[path = "pruebas_controles.rs"]
mod pruebas;
