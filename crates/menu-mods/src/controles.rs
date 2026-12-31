//! Lo que el port agrega a «Controls»: la fuerza de la vibración, apuntar con el Joy-Con y su
//! sensibilidad, el campo de visión y la retícula.
//!
//! Son `UserOption` del mismo modo que «Invert Y» o «Vibration», así que el juego las dibuja,
//! las mueve y las vuelve a «Defaults» como a las suyas, en el menú principal y en la pausa. La
//! vibración es la del menú rápido y la da `host` con [`Mando`]; lo demás está en
//! `mando_mano::opciones` y vale en el momento.

use super::*;
use idiomas::Lengua;
use mando_mano::opciones;

/// Las funciones de cambio de los renglones. No son del juego: quedan fuera de su imagen.
pub const CAMBIAR_VIBRACION: u32 = 0x7ff0_0da0;
pub const CAMBIAR_MANO: u32 = 0x7ff0_0db0;
pub const CAMBIAR_SENSIBILIDAD: u32 = 0x7ff0_0e00;
pub const CAMBIAR_CAMPO: u32 = 0x7ff0_0dd0;
pub const CAMBIAR_RETICULA: u32 = 0x7ff0_0de0;
pub const CAMBIAR_AL_APUNTAR: u32 = 0x7ff0_0df0;

const MODO_CONTROLES: u32 = 0x40;
/// Lo que se espera sin que nada se mueva para escribir.
const QUIETA: Duration = Duration::from_millis(700);
/// «Off» y «On», del juego: salen en su idioma.
pub(super) const AJUSTE_NO: u32 = 0x011d_258c;
pub(super) const AJUSTE_SI: u32 = 0x011d_4dec;

/// Los de `mando_mano::opciones::CAMPOS`, después del 0.
const GRADOS: [&str; opciones::CAMPOS.len() - 1] = ["60", "65", "70", "75", "80", "85", "90", "95", "100"];

/// Lo elegido y cómo cambiarlo. Las que guardan devuelven si quedó escrito.
pub struct Mando {
    /// 0 suave, 1 media, 2 fuerte. Vale en el momento.
    pub vibracion: fn() -> u8,
    pub poner_vibracion: fn(u8) -> bool,
    /// Si hay sensor con qué apuntar.
    pub con_sensor: fn() -> bool,
    /// Escribe el texto de `mando_mano::opciones`.
    pub guardar: fn(&str) -> bool,
}

struct Frases {
    vibracion: &'static str,
    fuerza: [&'static str; 3],
    mano: &'static str,
    sensibilidad: &'static str,
    campo: &'static str,
    del_juego: &'static str,
    reticula: &'static str,
    al_apuntar: &'static str,
    /// En el orden de `mando_mano::opciones::AlApuntar`.
    donde: [&'static str; 3],
    fallo: &'static str,
}

fn frases(lengua: Option<Lengua>) -> &'static Frases {
    match lengua {
        Some(Lengua::Espanol) => &Frases {
            vibracion: "Fuerza de la vibración",
            fuerza: ["Suave", "Media", "Fuerte"],
            mano: "Apuntar con el mando",
            sensibilidad: "Sensibilidad del Joy-Con",
            campo: "Campo de visión",
            del_juego: "Del juego",
            reticula: "Retícula adaptable",
            al_apuntar: "Retícula al apuntar",
            donde: ["Sigue al mando", "Apagada", "Estándar"],
            fallo: "No se pudo guardar la opción. Comprueba el espacio libre de la tarjeta SD.",
        },
        Some(Lengua::Frances) => &Frases {
            vibracion: "Force des vibrations",
            fuerza: ["Faible", "Moyenne", "Forte"],
            mano: "Visée par mouvements",
            sensibilidad: "Sensibilité du Joy-Con",
            campo: "Champ de vision",
            del_juego: "Du jeu",
            reticula: "Réticule adaptatif",
            al_apuntar: "Réticule en visée",
            donde: ["Suit la manette", "Masqué", "Standard"],
            fallo: "Impossible d'enregistrer l'option. Vérifiez l'espace libre de la carte SD.",
        },
        Some(Lengua::Italiano) => &Frases {
            vibracion: "Intensità vibrazione",
            fuerza: ["Bassa", "Media", "Alta"],
            mano: "Mira con movimento",
            sensibilidad: "Sensibilità Joy-Con",
            campo: "Campo visivo",
            del_juego: "Del gioco",
            reticula: "Mirino adattivo",
            al_apuntar: "Mirino in movimento",
            donde: ["Segue il Joy-Con", "Spento", "Standard"],
            fallo: "Impossibile salvare l'opzione. Controlla lo spazio libero sulla scheda SD.",
        },
        Some(Lengua::Aleman) => &Frases {
            vibracion: "Vibrationsstärke",
            fuerza: ["Schwach", "Mittel", "Stark"],
            mano: "Bewegungssteuerung",
            sensibilidad: "Joy-Con-Empfindlichkeit",
            campo: "Sichtfeld",
            del_juego: "Vom Spiel",
            reticula: "Adaptives Fadenkreuz",
            al_apuntar: "Fadenkreuz beim Zielen",
            donde: ["Folgt dem Joy-Con", "Aus", "Standard"],
            fallo: "Die Option konnte nicht gespeichert werden. Prüfe den freien Platz auf der SD-Karte.",
        },
        _ => &Frases {
            vibracion: "Vibration Strength",
            fuerza: ["Low", "Medium", "High"],
            mano: "Motion Aiming",
            sensibilidad: "Joy-Con Sensitivity",
            campo: "Field of View",
            del_juego: "Game default",
            reticula: "Adaptive Reticle",
            al_apuntar: "Motion Aiming Reticle",
            donde: ["Follows Joy-Con", "Off", "Standard"],
            fallo: "The option could not be saved. Check the free space on the SD card.",
        },
    }
}

#[derive(Default)]
pub(super) struct Controles {
    /// Algo no se pudo escribir y todavía no se dijo.
    fallo: bool,
    /// Cuándo se movió algo que todavía no se escribió.
    movido: Option<Instant>,
}

impl Controles {
    pub(super) const fn nuevo() -> Controles {
        Controles { fallo: false, movido: None }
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

/// La función de cambio de [`CAMBIAR_MANO`]. En inmersivo se apunta con el mando sin importar lo guardado.
pub fn cambiar_mano(e: &mut Engine, opcion: u32) {
    let ahora = u32::from(opciones::apuntar() || opciones::inmersivo());
    con_estado(|s| s.cambiar(e, opcion, ahora, 0, |n| opciones::poner_apuntar(n != 0)));
}

/// La función de cambio de [`CAMBIAR_SENSIBILIDAD`].
pub fn cambiar_sensibilidad(e: &mut Engine, opcion: u32) {
    let ahora = u32::from(opciones::sensibilidad());
    let de_fabrica = u32::from(opciones::SENSIBILIDAD_DE_FABRICA);
    con_estado(|s| s.cambiar(e, opcion, ahora, de_fabrica, |n| opciones::poner_sensibilidad(n as u8)));
}

/// La función de cambio de [`CAMBIAR_CAMPO`].
pub fn cambiar_campo(e: &mut Engine, opcion: u32) {
    let ahora = u32::from(opciones::campo());
    con_estado(|s| s.cambiar(e, opcion, ahora, 0, |n| opciones::poner_campo(n as u8)));
}

/// La función de cambio de [`CAMBIAR_RETICULA`].
pub fn cambiar_reticula(e: &mut Engine, opcion: u32) {
    let ahora = u32::from(opciones::adaptable());
    con_estado(|s| s.cambiar(e, opcion, ahora, 0, |n| opciones::poner_adaptable(n != 0)));
}

/// La función de cambio de [`CAMBIAR_AL_APUNTAR`].
pub fn cambiar_al_apuntar(e: &mut Engine, opcion: u32) {
    let ahora = opciones::al_apuntar() as u32;
    con_estado(|s| s.cambiar(e, opcion, ahora, 0, |n| opciones::poner_al_apuntar(n as u8)));
}

/// Lo guardado, al arrancar.
pub fn leer_controles(texto: &str) {
    opciones::leer(texto);
}

/// En cada cuadro del menú: escribe lo que se movió y, al salir de la página, dice lo que haya que decir.
pub fn cuadro_controles(e: &mut Engine, mando: &Mando) {
    con_estado(|s| s.cuadro_controles(e, mando, Instant::now(), frases(idiomas::lengua())));
}

impl Estado {
    fn agregar_controles(&mut self, e: &mut Engine, mando: &Mando, f: &Frases) {
        self.controles.fallo = false;
        let fuerza = f.fuerza.map(|t| self.texto(e, t));
        self.opcion_con_valor(e, f.vibracion, CAMBIAR_VIBRACION, MODO_CONTROLES, &fuerza);
        let no_si = [AJUSTE_NO, AJUSTE_SI].map(|a| e.call(TEXTO_DE_AJUSTE, &args![a]).u32());
        let con_sensor = (mando.con_sensor)();
        if con_sensor {
            self.opcion_con_valor(e, f.mano, CAMBIAR_MANO, MODO_CONTROLES, &no_si);
            let pasos = u32::from(opciones::SENSIBILIDADES);
            self.opcion_con_barra(e, f.sensibilidad, CAMBIAR_SENSIBILIDAD, MODO_CONTROLES, pasos);
        }
        let mut grados = [0; opciones::CAMPOS.len()];
        for (texto, nombre) in grados.iter_mut().zip([f.del_juego].iter().chain(&GRADOS)) {
            *texto = self.texto(e, nombre);
        }
        self.opcion_con_valor(e, f.campo, CAMBIAR_CAMPO, MODO_CONTROLES, &grados);
        self.opcion_con_valor(e, f.reticula, CAMBIAR_RETICULA, MODO_CONTROLES, &no_si);
        if con_sensor {
            let donde = f.donde.map(|t| self.texto(e, t));
            self.opcion_con_valor(e, f.al_apuntar, CAMBIAR_AL_APUNTAR, MODO_CONTROLES, &donde);
        }
    }

    /// Lo común a las de `mando_mano::opciones`. Vale en el momento; se escribe después, porque con el botón
    /// apretado el juego avisa en cada posición de la barra.
    fn cambiar(&mut self, e: &mut Engine, opcion: u32, ahora: u32, de_fabrica: u32, poner: impl Fn(u32)) {
        if let Some(n) = self.elegido(e, opcion, ahora, de_fabrica) {
            poner(n);
            self.controles.movido = Some(Instant::now());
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

    fn cuadro_controles(&mut self, e: &mut Engine, mando: &Mando, ahora: Instant, f: &Frases) {
        if !self.controles.fallo && self.controles.movido.is_none() {
            return;
        }
        let menu = e.global::<u32>(START_MENU);
        let en_pagina = menu != 0 && e.call(LISTA_HABILITADA, &args![menu + LISTA_OPCIONES]).bool();
        let toca = |movido: Instant| !en_pagina || ahora.saturating_duration_since(movido) >= QUIETA;
        if self.controles.movido.is_some_and(toca) {
            self.controles.movido = None;
            self.controles.fallo |= !(mando.guardar)(&opciones::escribir());
        }
        if !self.controles.fallo
            || menu == 0
            || en_pagina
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
