//! Lo que el port agrega a «Controls»: la fuerza de la vibración. Lo del movimiento está en
//! [`jugabilidad`](super::jugabilidad).
//!
//! Es una `UserOption` del mismo modo que «Invert Y» o «Vibration», así que el juego la dibuja, la
//! mueve y la vuelve a «Defaults» como a las suyas, en el menú principal y en la pausa. Es la del menú
//! rápido y la da `host` con [`Mando`].

use super::*;
use idiomas::Lengua;

/// La función de cambio del renglón. No es del juego: queda fuera de su imagen.
pub const CAMBIAR_VIBRACION: u32 = 0x7ff0_0da0;

const MODO_CONTROLES: u32 = 0x40;

/// Lo elegido y cómo cambiarlo. La que guarda devuelve si quedó escrito.
pub struct Mando {
    /// 0 suave, 1 media, 2 fuerte. Vale en el momento.
    pub vibracion: fn() -> u8,
    pub poner_vibracion: fn(u8) -> bool,
}

struct Frases {
    vibracion: &'static str,
    fuerza: [&'static str; 3],
    fallo: &'static str,
}

fn frases(lengua: Option<Lengua>) -> &'static Frases {
    match lengua {
        Some(Lengua::Espanol) => &Frases {
            vibracion: "Fuerza de la vibración",
            fuerza: ["Suave", "Media", "Fuerte"],
            fallo: "No se pudo guardar la opción. Comprueba el espacio libre de la tarjeta SD.",
        },
        Some(Lengua::Frances) => &Frases {
            vibracion: "Force des vibrations",
            fuerza: ["Faible", "Moyenne", "Forte"],
            fallo: "Impossible d'enregistrer l'option. Vérifiez l'espace libre de la carte SD.",
        },
        Some(Lengua::Italiano) => &Frases {
            vibracion: "Intensità vibrazione",
            fuerza: ["Bassa", "Media", "Alta"],
            fallo: "Impossibile salvare l'opzione. Controlla lo spazio libero sulla scheda SD.",
        },
        Some(Lengua::Aleman) => &Frases {
            vibracion: "Vibrationsstärke",
            fuerza: ["Schwach", "Mittel", "Stark"],
            fallo: "Die Option konnte nicht gespeichert werden. Prüfe den freien Platz auf der SD-Karte.",
        },
        _ => &Frases {
            vibracion: "Vibration Strength",
            fuerza: ["Low", "Medium", "High"],
            fallo: "The option could not be saved. Check the free space on the SD card.",
        },
    }
}

#[derive(Default)]
pub(super) struct Controles {
    /// Algo no se pudo escribir y todavía no se dijo.
    fallo: bool,
}

impl Controles {
    pub(super) const fn nuevo() -> Controles {
        Controles { fallo: false }
    }
}

/// Después de `CreateMenuElements`.
pub fn agregar_controles(e: &mut Engine) {
    con_estado(|s| s.agregar_controles(e, frases(idiomas::lengua())));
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

/// En cada cuadro del menú: al salir de la página, dice si algo no se guardó.
pub fn cuadro_controles(e: &mut Engine) {
    con_estado(|s| s.cuadro_controles(e, frases(idiomas::lengua())));
}

impl Estado {
    fn agregar_controles(&mut self, e: &mut Engine, f: &Frases) {
        self.controles.fallo = false;
        let fuerza = f.fuerza.map(|t| self.texto(e, t));
        self.opcion_con_valor(e, f.vibracion, CAMBIAR_VIBRACION, MODO_CONTROLES, &fuerza);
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

    fn cuadro_controles(&mut self, e: &mut Engine, f: &Frases) {
        let menu = e.global::<u32>(START_MENU);
        if !self.controles.fallo
            || menu == 0
            || e.call(LISTA_HABILITADA, &args![menu + LISTA_OPCIONES]).bool()
            || e.call(MENU_FLAGS_TEST, &args![menu, OCUPADO]).bool()
        {
            return;
        }
        self.controles.fallo = false;
        self.mensaje(e, f.fallo);
    }
}

#[cfg(test)]
#[path = "pruebas_controles.rs"]
mod pruebas;
