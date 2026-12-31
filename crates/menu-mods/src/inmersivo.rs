//! «Immersive Mode», arriba de todo en el menú principal: el mismo menú, con otras partidas. Apuntar con el Joy-Con
//! es aparte, en «Controls».
//!
//! La opción enciende y apaga el modo (`engine_core::inmersivo`) y el juego vuelve a leer su lista de
//! partidas, que pasa a ser la del modo elegido. Arranca siempre apagado.

use super::*;
use engine_core::inmersivo as modo;
use idiomas::Lengua;

/// La función de la opción. No es del juego: queda fuera de su imagen.
pub const ALTERNAR_INMERSIVO: u32 = 0x7ff0_0dc0;

pub(super) const PARTIDAS: u32 = 0x011d_e134;
/// Escribe en un texto de 0x104 la carpeta de partidas.
pub(super) const CARPETA_DE_PARTIDAS: u32 = 0x0084_ff30;
const LARGO_RUTA: u32 = 0x104;
/// Vuelve a leer la carpeta y arma la lista de nuevo.
pub(super) const LEER_PARTIDAS: u32 = 0x0085_1330;
const OPERATOR_DELETE: u32 = 0x0040_1030;
/// Dentro de `PARTIDAS`: el nombre de la última partida usada.
const ULTIMA: u32 = 0x14;

// Dentro del menú: las filas que el juego apaga sin partidas y el rasgo con el que lo hace.
const FILA_CONTINUAR: u32 = 0x1c4;
pub(super) const FILA_CARGAR: u32 = 0x1c0;
pub(super) const RASGO_HABILITADA: u32 = 0x1d0;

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
            explica: "Modo inmersivo: en primera persona y con sus propias partidas, para no arriesgar las tuyas. Se \
                      apaga al cerrar el juego. Cómo se apunta, simple o completo, se elige en Tweaks.",
            fallo: "No se pudo preparar la carpeta de partidas del modo inmersivo. Comprueba la tarjeta SD.",
            suelto: "Se desconectó un mando. Vuelve a conectarlo o usa otro para seguir jugando.",
        },
        Some(Lengua::Frances) => &Frases {
            opcion: ["Mode immersif : Non", "Mode immersif : Oui"],
            explica: "Mode immersif : à la première personne, avec ses propres sauvegardes pour protéger les vôtres. Il se \
                      désactive à la fermeture du jeu. La visée, simple ou complète, se choisit dans Tweaks.",
            fallo: "Impossible de préparer le dossier de sauvegardes du mode immersif. Vérifiez la carte SD.",
            suelto: "Une manette s'est déconnectée. Reconnectez-la ou utilisez-en une autre pour continuer à jouer.",
        },
        Some(Lengua::Italiano) => &Frases {
            opcion: ["Modalità immersiva: No", "Modalità immersiva: Sì"],
            explica: "Modalità immersiva: in prima persona e con salvataggi propri, per proteggere i tuoi. Si disattiva \
                      alla chiusura del gioco. La mira, semplice o completa, si sceglie in Tweaks.",
            fallo: "Impossibile preparare la cartella dei salvataggi della modalità immersiva. Controlla la scheda SD.",
            suelto: "Un controller si è scollegato. Ricollegalo o usane un altro per continuare a giocare.",
        },
        Some(Lengua::Aleman) => &Frases {
            opcion: ["Immersiver Modus: Aus", "Immersiver Modus: Ein"],
            explica: "Immersiver Modus: Egoperspektive mit eigenen Spielständen, damit deine sicher bleiben. Beim Beenden \
                      schaltet er sich aus. Einfaches oder volles Zielen wählst du unter Tweaks.",
            fallo: "Der Spielstandordner des immersiven Modus konnte nicht angelegt werden. Prüfe die SD-Karte.",
            suelto: "Ein Controller wurde getrennt. Verbinde ihn wieder oder nimm einen anderen, um weiterzuspielen.",
        },
        _ => &Frases {
            opcion: ["Immersive Mode: Off", "Immersive Mode: On"],
            explica: "Immersive mode: first person with its own saves, to keep yours safe. It turns off when you close \
                      the game. Choose simple or full motion aiming in Tweaks.",
            fallo: "The immersive mode's save folder could not be prepared. Check the SD card.",
            suelto: "A controller was disconnected. Reconnect it or use another one to keep playing.",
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
pub fn alternar_inmersivo(e: &mut Engine, inmersion: &Inmersion, partidas: &Partidas) {
    con_estado(|s| s.alternar_inmersivo(e, inmersion, partidas, frases(idiomas::lengua())));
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

    fn alternar_inmersivo(&mut self, e: &mut Engine, inmersion: &Inmersion, partidas: &Partidas, f: &Frases) {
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
            mando_mano::opciones::poner_inmersivo(quiere);
            self.revisar_personajes(e, partidas);
            leer_partidas(e);
            habilitar_segun_partidas(e, menu, self.personajes.varios());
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

/// La carpeta de partidas del juego, sin importar cuáles se estén usando.
pub(super) fn carpeta_de_partidas(e: &mut Engine) -> Vec<u8> {
    let partidas = e.global::<u32>(PARTIDAS);
    e.with_stack(LARGO_RUTA, |e, ruta| {
        e.mem.set_u8(ruta.addr(), 0);
        e.call(CARPETA_DE_PARTIDAS, &args![partidas, ruta]);
        e.mem.cstr(ruta.addr()).to_vec()
    })
}

fn encender(e: &mut Engine) -> bool {
    let carpeta = carpeta_de_partidas(e);
    modo::encender(&carpeta)
}

/// Vuelve a armar la lista de partidas del juego, con las del modo y el personaje que quedaron.
pub(super) fn leer_partidas(e: &mut Engine) {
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
}

/// Si la lista del juego tiene alguna.
pub(super) fn hay_partidas(e: &Engine) -> bool {
    let partidas = e.global::<u32>(PARTIDAS);
    let lista = if partidas == 0 { 0 } else { e.mem.u32(partidas) };
    lista != 0 && e.mem.u32(lista) != 0
}

/// «Continue» y «Load» según haya partidas; «Load», también si las hay de otro personaje (`otras`).
pub(super) fn habilitar_segun_partidas(e: &mut Engine, menu: u32, otras: bool) {
    let hay = hay_partidas(e);
    habilitar(e, menu, FILA_CONTINUAR, hay);
    habilitar(e, menu, FILA_CARGAR, hay || otras);
}

pub(super) fn habilitar_cargar(e: &mut Engine, menu: u32) {
    habilitar(e, menu, FILA_CARGAR, true);
}

fn habilitar(e: &mut Engine, menu: u32, donde: u32, si: bool) {
    let fila = e.mem.u32(menu + donde);
    if fila != 0 {
        let rasgo = e.mem.u32(menu + RASGO_HABILITADA);
        set_int(e, fila, rasgo, i32::from(si));
    }
}

#[cfg(test)]
#[path = "pruebas_inmersivo.rs"]
mod pruebas_inmersivo;
