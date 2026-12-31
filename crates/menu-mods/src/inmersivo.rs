//! «Immersive Mode», arriba de todo en el menú principal: el mismo menú, con otras partidas y apuntando con el Joy-Con
//! derecho.
//!
//! La opción enciende y apaga el modo (`engine_core::inmersivo`, `mando_mano`) y el juego vuelve a leer su lista de
//! partidas, que pasa a ser la del modo elegido. Arranca siempre apagado.

use super::*;
use engine_core::inmersivo as modo;
use idiomas::Lengua;

/// La función de la opción. No es del juego: queda fuera de su imagen.
pub const ALTERNAR_INMERSIVO: u32 = 0x7ff0_0dc0;

const PARTIDAS: u32 = 0x011d_e134;
/// Escribe en un texto de 0x104 la carpeta de partidas.
const CARPETA_DE_PARTIDAS: u32 = 0x0084_ff30;
const LARGO_RUTA: u32 = 0x104;
/// Vuelve a leer la carpeta y arma la lista de nuevo.
const LEER_PARTIDAS: u32 = 0x0085_1330;
const OPERATOR_DELETE: u32 = 0x0040_1030;
/// Dentro de `PARTIDAS`: el nombre de la última partida usada.
const ULTIMA: u32 = 0x14;

// Dentro del menú: las filas que el juego apaga sin partidas y el rasgo con el que lo hace.
const FILA_CONTINUAR: u32 = 0x1c4;
const FILA_CARGAR: u32 = 0x1c0;
const RASGO_HABILITADA: u32 = 0x1d0;

/// Lo que pone el anfitrión.
pub struct Inmersion {
    /// Si esta versión lo trae: sólo la de la consola.
    pub disponible: fn() -> bool,
    /// Deja lista la carpeta de sus partidas. `false` si no se podrían guardar.
    pub preparar: fn() -> bool,
}

pub(super) struct Frases {
    opcion: [&'static str; 2],
    explica: &'static str,
    fallo: &'static str,
    suelto: &'static str,
}

fn frases(lengua: Option<Lengua>) -> &'static Frases {
    match lengua {
        Some(Lengua::Espanol) => &Frases {
            opcion: ["Modo inmersivo: No", "Modo inmersivo: Sí"],
            explica: "Modo inmersivo: en primera persona, apuntando con el Joy-Con derecho suelto. Pulsa el stick \
                      derecho para centrar la mira. Usa sus propias partidas y se apaga al cerrar el juego.",
            fallo: "No se pudo preparar la carpeta de partidas del modo inmersivo. Comprueba la tarjeta SD.",
            suelto: "Se desconectó un Joy-Con. Vuelve a conectarlo para seguir apuntando con la mano.",
        },
        Some(Lengua::Frances) => &Frases {
            opcion: ["Mode immersif : Non", "Mode immersif : Oui"],
            explica: "Mode immersif : à la première personne, en visant avec le Joy-Con droit détaché. Appuyez sur le \
                      stick droit pour recentrer. Il a ses propres sauvegardes et se désactive à la fermeture du jeu.",
            fallo: "Impossible de préparer le dossier de sauvegardes du mode immersif. Vérifiez la carte SD.",
            suelto: "Un Joy-Con s'est déconnecté. Reconnectez-le pour continuer à viser avec la main.",
        },
        Some(Lengua::Italiano) => &Frases {
            opcion: ["Modalità immersiva: No", "Modalità immersiva: Sì"],
            explica: "Modalità immersiva: in prima persona, mirando con il Joy-Con destro staccato. Premi la levetta \
                      destra per centrare. Usa i propri salvataggi e si disattiva alla chiusura del gioco.",
            fallo: "Impossibile preparare la cartella dei salvataggi della modalità immersiva. Controlla la scheda SD.",
            suelto: "Un Joy-Con si è scollegato. Ricollegalo per continuare a mirare con la mano.",
        },
        Some(Lengua::Aleman) => &Frases {
            opcion: ["Immersiver Modus: Aus", "Immersiver Modus: Ein"],
            explica: "Immersiver Modus: Egoperspektive, gezielt wird mit dem abgenommenen rechten Joy-Con. Rechten \
                      Stick drücken zum Zentrieren. Eigene Spielstände; beim Beenden schaltet er sich aus.",
            fallo: "Der Spielstandordner des immersiven Modus konnte nicht angelegt werden. Prüfe die SD-Karte.",
            suelto: "Ein Joy-Con wurde getrennt. Verbinde ihn wieder, um weiter mit der Hand zu zielen.",
        },
        _ => &Frases {
            opcion: ["Immersive Mode: Off", "Immersive Mode: On"],
            explica: "Immersive mode: first person, aiming with the detached right Joy-Con. Press the right stick to \
                      center your aim. It has its own saves and turns off when you close the game.",
            fallo: "The immersive mode's save folder could not be prepared. Check the SD card.",
            suelto: "A Joy-Con was disconnected. Reconnect it to keep aiming with your hand.",
        },
    }
}

pub(super) struct Inmersivo {
    /// La fila elegida en el último clic: durante [`alternar_inmersivo`] es la de la opción.
    fila: u32,
    /// El menú es nuevo y todavía no se vio qué quedó resaltado.
    reciente: bool,
    explicado: bool,
}

impl Inmersivo {
    pub(super) const fn nuevo() -> Inmersivo {
        Inmersivo { fila: 0, reciente: false, explicado: false }
    }
    pub(super) fn elegida(&mut self, fila: u32) {
        self.fila = fila;
    }
}

/// Después de `CreateMenuElements` y de las demás opciones: va primera.
pub fn agregar_inmersivo(e: &mut Engine, inmersion: &Inmersion) {
    if (inmersion.disponible)() {
        con_estado(|s| s.agregar_inmersivo(e, frases(idiomas::lengua())));
    }
}

/// La opción ([`ALTERNAR_INMERSIVO`]).
pub fn alternar_inmersivo(e: &mut Engine, inmersion: &Inmersion) {
    con_estado(|s| s.alternar_inmersivo(e, inmersion, frases(idiomas::lengua())));
}

/// Después de `DoIdle`, en cada cuadro del menú.
pub fn cuadro_inmersivo(e: &mut Engine) {
    con_estado(|s| s.cuadro_inmersivo(e, frases(idiomas::lengua())));
}

/// Los bloques de las opciones del menú principal.
fn opciones(e: &Engine) -> (u32, Vec<u32>) {
    let datos = e.mem.u32(OPCIONES + 4);
    let cantidad = e.mem.u32(OPCIONES + 8);
    (datos, (0..cantidad).map(|i| e.mem.u32(datos + 4 * i)).collect())
}

fn resaltar_principal(e: &mut Engine, menu: u32, fila: u32) -> bool {
    fila != 0 && e.vcall(menu + LISTA_PRINCIPAL, 0, &args![fila]).bool()
}

impl Estado {
    fn agregar_inmersivo(&mut self, e: &mut Engine, f: &Frases) {
        self.inmersivo.fila = 0;
        self.inmersivo.reciente = true;
        let texto = f.opcion[usize::from(modo::encendido())];
        let bloque = self.opcion_nueva(e, texto, ALTERNAR_INMERSIVO, 1);
        let (datos, mut todas) = opciones(e);
        if bloque == 0 || todas.last() != Some(&bloque) {
            return;
        }
        todas.rotate_right(1);
        for (i, o) in (0u32..).zip(todas) {
            e.mem.set_u32(datos + 4 * i, o);
        }
    }

    fn alternar_inmersivo(&mut self, e: &mut Engine, inmersion: &Inmersion, f: &Frases) {
        let menu = e.global::<u32>(START_MENU);
        if menu == 0 {
            return;
        }
        let quiere = !modo::encendido();
        let hecho = if quiere {
            (inmersion.preparar)() && encender(e)
        } else {
            modo::apagar();
            true
        };
        let fila = self.inmersivo.fila;
        if hecho {
            mando_mano::encender(quiere);
            leer_partidas(e, menu);
            let texto = self.texto(e, f.opcion[usize::from(quiere)]);
            let nuestra = |e: &Engine, o: u32| o != 0 && e.mem.u32(o + 8) == ALTERNAR_INMERSIVO;
            if let Some(o) = opciones(e).1.into_iter().find(|&o| nuestra(e, o)) {
                e.mem.set_u32(o + 4, texto);
            }
            if fila != 0 {
                set_string(e, fila, texto);
            }
        }
        // `DoClick` deja la lista apagada antes de llamar a la opción.
        e.call(LISTA_HABILITAR, &args![menu + LISTA_PRINCIPAL, 1u32]);
        e.call(LISTA_DESMARCAR, &args![menu + LISTA_PRINCIPAL, 1u32]);
        resaltar_principal(e, menu, fila);
        if !hecho {
            self.mensaje(e, f.fallo);
        } else if quiere && !std::mem::replace(&mut self.inmersivo.explicado, true) {
            self.mensaje(e, f.explica);
        }
    }

    fn cuadro_inmersivo(&mut self, e: &mut Engine, f: &Frases) {
        let menu = e.global::<u32>(START_MENU);
        if menu == 0 || e.call(MENU_FLAGS_TEST, &args![menu, OCUPADO]).bool() {
            return;
        }
        if self.inmersivo.reciente {
            // Se sigue empezando en «Continue», como antes de que hubiera una opción arriba.
            let elegida = e.call(LISTA_RESALTADA, &args![menu + LISTA_PRINCIPAL]).u32();
            if elegida != 0 {
                self.inmersivo.reciente = false;
                if e.mem.u32(elegida + 8) == ALTERNAR_INMERSIVO {
                    let continuar = e.mem.u32(menu + FILA_CONTINUAR);
                    resaltar_principal(e, menu, continuar);
                }
            }
        }
        if modo::tomar_aviso() {
            self.mensaje(e, f.suelto);
        }
    }
}

/// Le pregunta al juego cuál es su carpeta de partidas y enciende el modo con ella.
fn encender(e: &mut Engine) -> bool {
    let partidas = e.global::<u32>(PARTIDAS);
    let carpeta = e.with_stack(LARGO_RUTA, |e, ruta| {
        e.mem.set_u8(ruta.addr(), 0);
        e.call(CARPETA_DE_PARTIDAS, &args![partidas, ruta]);
        e.mem.cstr(ruta.addr()).to_vec()
    });
    modo::encender(&carpeta)
}

/// La lista de partidas del modo que quedó, y «Continue» y «Load» según haya alguna.
fn leer_partidas(e: &mut Engine, menu: u32) {
    let partidas = e.global::<u32>(PARTIDAS);
    if partidas == 0 {
        return;
    }
    let ultima = e.mem.u32(partidas + ULTIMA);
    if ultima != 0 {
        e.mem.set_u32(partidas + ULTIMA, 0);
        e.call(OPERATOR_DELETE, &args![ultima]);
    }
    e.call(LEER_PARTIDAS, &args![partidas]);
    let lista = e.mem.u32(partidas);
    let hay = lista != 0 && e.mem.u32(lista) != 0;
    let rasgo = e.mem.u32(menu + RASGO_HABILITADA);
    for donde in [FILA_CONTINUAR, FILA_CARGAR] {
        let fila = e.mem.u32(menu + donde);
        if fila != 0 {
            set_int(e, fila, rasgo, i32::from(hay));
        }
    }
}

#[cfg(test)]
#[path = "pruebas_inmersivo.rs"]
mod pruebas_inmersivo;
