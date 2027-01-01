//! Partidas por personaje. Cada partida nueva empieza una ranura con su propia carpeta (`engine_core::inmersivo`), que
//! es donde se guardan y se buscan las suyas. En la página «Load» del menú principal, la primera fila dice de qué
//! personaje son las partidas: izquierda y derecha pasan de uno a otro, y con ella resaltada se ven la foto y los datos
//! de su partida más nueva. Al abrir el juego queda elegido el último que se guardó.
//!
//! Con un solo personaje la fila también está, sin quedar resaltada al abrir, y dice cómo tener otro. Su nombre se busca
//! en la tarjeta recién al abrir la página.

use super::inmersivo::{carpeta_de_partidas, habilitar_cargar, hay_partidas, leer_partidas};
use super::*;
use engine_core::inmersivo as modo;
use idiomas::Lengua;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const LISTA_PARTIDAS: u32 = 0x174;
/// La partida elegida en la página, que se carga o se borra.
const PARTIDA_ELEGIDA: u32 = 0x1b0;
const PARTIDAS_HABILITADAS: u32 = 0x007d_88a0;
const PARTIDAS_FILTRAR: u32 = 0x007d_8450;
const PRIMERA_FILA: u32 = 0x007d_6e90;
const TIENE_FILA: u32 = 0x0072_42f0;
const DATO_DE_FILA: u32 = 0x007e_1110;
/// Muestra los datos de la partida resaltada; sin ninguna, los esconde.
const MOSTRAR_RESALTADA: u32 = 0x007d_4df0;
/// Abre la página: con la lista vacía, el juego la llena solo unos cuadros después.
const PREPARAR_PAGINA: u32 = 0x007d_3b60;
const RESALTAR: u32 = 0;
const FILA_RESALTADA: u32 = 4;
const VACIAR: u32 = 0x1c;

/// En plena partida, y guardando en vez de cargando.
const EN_PARTIDA: u32 = 1;
const MODO_GUARDAR: u32 = 8;

const CLIC_BORRAR: i32 = 4;

/// Los botones de `DoGamepad`.
const DERECHA: i32 = 3;
const IZQUIERDA: i32 = 4;
const SONIDO: u32 = 0x00a0_b110;
const SONIDO_CLIC: u32 = 0xfcb;

/// Lo que pone el anfitrión. El `bool` es si se trata de las partidas inmersivas.
pub struct Partidas {
    /// Si esta versión lo trae: sólo la de la consola.
    pub disponible: fn() -> bool,
    /// Dónde están en la tarjeta, sin la parte del personaje.
    pub carpeta: fn(bool) -> Option<PathBuf>,
    /// Deja lista la carpeta de un personaje. `false` si no se podrían guardar.
    pub preparar: fn(bool, u32) -> bool,
    /// Pone los ajustes de «Tweaks» de un personaje. Con `true` es nuevo: empieza con los que están puestos.
    pub ajustes: fn(u32, bool),
}

struct Frases {
    nuevo: &'static str,
    de: &'static str,
    fallo: &'static str,
    unico: &'static str,
}

fn frases(lengua: Option<Lengua>) -> &'static Frases {
    match lengua {
        Some(Lengua::Espanol) => &Frases {
            nuevo: "Personaje nuevo",
            de: "de",
            fallo: "No se pudo preparar una carpeta para el personaje. Sus partidas se guardan con las del anterior. \
                    Comprueba la tarjeta SD.",
            unico: "Para tener otro personaje, empieza una partida nueva: sus partidas se guardan aparte y aquí se pasa de \
                    uno a otro con izquierda y derecha.",
        },
        Some(Lengua::Frances) => &Frases {
            nuevo: "Nouveau personnage",
            de: "sur",
            fallo: "Impossible de préparer un dossier pour ce personnage. Ses sauvegardes vont avec celles du précédent. \
                    Vérifiez la carte SD.",
            unico: "Pour avoir un autre personnage, commencez une nouvelle partie : ses sauvegardes sont séparées et vous \
                    changez de personnage ici avec gauche et droite.",
        },
        Some(Lengua::Italiano) => &Frases {
            nuevo: "Nuovo personaggio",
            de: "di",
            fallo: "Impossibile preparare una cartella per il personaggio. I suoi salvataggi vanno con quelli del \
                    precedente. Controlla la scheda SD.",
            unico: "Per avere un altro personaggio, inizia una nuova partita: i suoi salvataggi sono separati e qui si passa \
                    dall'uno all'altro con sinistra e destra.",
        },
        Some(Lengua::Aleman) => &Frases {
            nuevo: "Neuer Charakter",
            de: "von",
            fallo: "Für den Charakter konnte kein Ordner angelegt werden. Seine Spielstände liegen bei denen des \
                    vorigen. Prüfe die SD-Karte.",
            unico: "Für einen weiteren Charakter beginne ein neues Spiel: Seine Spielstände liegen getrennt, und hier \
                    wechselst du mit links und rechts.",
        },
        _ => &Frases {
            nuevo: "New character",
            de: "of",
            fallo: "A folder for this character could not be prepared. Its saves are kept with the previous \
                    character's. Check the SD card.",
            unico: "To have another character, start a new game: its saves are kept apart, and left and right switch \
                    between characters here.",
        },
    }
}

/// Un personaje con partidas.
#[derive(Clone, Debug, PartialEq)]
struct Ranura {
    numero: u32,
    /// Como lo escribe el juego; vacío si no se pudo leer.
    nombre: Vec<u8>,
    /// La de su partida más nueva.
    fecha: SystemTime,
}

pub(super) struct Personajes {
    /// El último usado en las partidas normales y en las inmersivas.
    usado: [Option<u32>; 2],
    ranuras: Vec<Ranura>,
    /// Hacia dónde cambiar en el próximo cuadro, fuera de `DoClick` y `DoGamepad`: 1 al siguiente, -1 al anterior.
    pasar: i32,
    avisar: bool,
}

impl Personajes {
    pub(super) const fn nuevo() -> Personajes {
        Personajes { usado: [None; 2], ranuras: Vec::new(), pasar: 0, avisar: false }
    }

    /// Los números en orden, con el que está en uso aunque todavía no tenga partidas.
    fn numeros(&self) -> Vec<u32> {
        let mut todos: Vec<u32> = self.ranuras.iter().map(|r| r.numero).collect();
        todos.push(modo::personaje());
        todos.sort_unstable();
        todos.dedup();
        todos
    }

    pub(super) fn varios(&self) -> bool {
        let activo = modo::personaje();
        self.ranuras.iter().any(|r| r.numero != activo)
    }

    /// Si la fila está puesta o puede estarlo: hay de quién decir el nombre.
    fn a_la_vista(&self) -> bool {
        !self.ranuras.is_empty()
    }

    /// «< Nombre (2 de 3) >», en la letra del juego.
    fn fila(&self, f: &Frases) -> Vec<u8> {
        let (todos, activo) = (self.numeros(), modo::personaje());
        let lugar = todos.iter().position(|&n| n == activo).map_or(1, |i| i + 1);
        let nombre = self.ranuras.iter().find(|r| r.numero == activo).map(|r| r.nombre.as_slice());
        let nombre = nombre.filter(|n| !n.is_empty()).map_or_else(|| latin(f.nuevo), <[u8]>::to_vec);
        let mut fila = b"< ".to_vec();
        let cuenta = latin(&format!(" ({lugar} {} {}) >", f.de, todos.len()));
        let entra = LARGO.saturating_sub(fila.len() + cuenta.len());
        if nombre.len() > entra {
            fila.extend(&nombre[..entra.saturating_sub(3)]);
            fila.extend(b"...");
        } else {
            fila.extend(nombre);
        }
        fila.extend(cuenta);
        fila
    }
}

/// Los personajes con partidas de `carpeta`. Vacío, y sin mirar ninguna partida, si no hay más que el de siempre.
fn listar(carpeta: Option<PathBuf>) -> Vec<Ranura> {
    let Some(carpeta) = carpeta else { return Vec::new() };
    let entradas = std::fs::read_dir(&carpeta).into_iter().flatten().flatten();
    let mut numeros: Vec<u32> =
        entradas.filter_map(|x| modo::personaje_de_carpeta(x.file_name().as_encoded_bytes())).collect();
    if numeros.is_empty() {
        return Vec::new();
    }
    numeros.push(0);
    numeros.sort_unstable();
    numeros.dedup();
    numeros.into_iter().filter_map(|n| ranura(n, &carpeta.join(modo::carpeta_de_personaje(n)))).collect()
}

/// El que está en uso, cuando no hay otro. Sin nombre si no se pudo leer.
fn el_unico(carpeta: Option<PathBuf>) -> Ranura {
    let numero = modo::personaje();
    let leida = carpeta.and_then(|c| ranura(numero, &c.join(modo::carpeta_de_personaje(numero))));
    leida.unwrap_or(Ranura { numero, nombre: Vec::new(), fecha: SystemTime::UNIX_EPOCH })
}

fn ranura(numero: u32, carpeta: &Path) -> Option<Ranura> {
    let partidas = std::fs::read_dir(carpeta).ok()?.flatten().map(|x| x.path());
    let partidas = partidas.filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("fos")));
    let (fecha, nueva) = partidas
        .map(|p| (p.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH), p))
        .max()?;
    let mut cabecera = Vec::new();
    let leida = std::fs::File::open(nueva).and_then(|a| a.take(0x200).read_to_end(&mut cabecera));
    let nombre = leida.ok().and_then(|_| nombre_de(&cabecera)).unwrap_or_default();
    Some(Ranura { numero, nombre, fecha })
}

/// El nombre del personaje en el principio de un `.fos`.
fn nombre_de(cabecera: &[u8]) -> Option<Vec<u8>> {
    // La firma, el largo y la versión; el idioma, de 64; el ancho, el alto y el número, de 4: cada uno con su `|`.
    const LARGO_NOMBRE: usize = 11 + 8 + 1 + 64 + 1 + 3 * 5;
    if !cabecera.starts_with(b"FO3SAVEGAME") {
        return None;
    }
    let resto = cabecera.get(LARGO_NOMBRE..)?;
    let &[a, b, b'|', ref resto @ ..] = resto else { return None };
    let nombre = resto.get(..usize::from(u16::from_le_bytes([a, b])))?;
    let fin = nombre.iter().position(|&x| x == 0).unwrap_or(nombre.len());
    Some(nombre[..fin].iter().map(|&x| if x < 0x20 { b' ' } else { x }).collect())
}

/// Antes de `StartMenu::Create`: en el menú principal, deja elegido al último personaje usado.
pub fn elegir_personaje(e: &mut Engine, principal: bool, p: &Partidas) {
    if principal && (p.disponible)() {
        con_estado(|s| {
            if s.revisar_personajes(e, p) {
                leer_partidas(e);
            }
        });
    }
}

/// Después de `StartMenu::Create`: «Load» también sirve para llegar a los otros personajes.
pub fn habilitar_personajes(e: &mut Engine, menu: u32, principal: bool) {
    if principal {
        con_estado(|s| {
            if s.personajes.varios() {
                habilitar_cargar(e, menu);
            }
        });
    }
}

/// Después de `DoIdle`, en cada cuadro del menú.
pub fn cuadro_personajes(e: &mut Engine, p: &Partidas) {
    con_estado(|s| s.cuadro_personajes(e, p, frases(idiomas::lengua())));
}

/// Antes de `DoGamepad`: `true` si era para cambiar de personaje.
pub fn mando_personajes(e: &mut Engine, menu: u32, boton: i32) -> bool {
    con_estado(|s| s.mando_personajes(e, menu, boton))
}

/// Alrededor de lo que muestra la partida resaltada: con la fila del personaje, `mostrar` ve la más nueva de las suyas.
pub fn con_la_ultima<R>(e: &mut Engine, menu: u32, mostrar: impl FnOnce(&mut Engine) -> R) -> R {
    let Some((fila, partida)) = la_ultima(e, menu) else { return mostrar(e) };
    e.mem.set_u32(fila + DATO, partida);
    let r = mostrar(e);
    e.mem.set_u32(fila + DATO, 0);
    // «Borrar» es para las partidas, no para la fila.
    let borrar = e.mem.u32(menu + BOTON_SUBIR);
    set_int(e, borrar, TARGET, 0);
    r
}

/// Lo que guarda la lista por cada fila: su tile y su dato.
const DATO: u32 = 4;

/// La fila del personaje, si es la resaltada, y su partida más nueva: la primera, como las ordena el juego.
fn la_ultima(e: &mut Engine, menu: u32) -> Option<(u32, u32)> {
    let lista = pagina(e, menu)?;
    let resaltada = fila_resaltada(e, lista)?;
    let (mut nodo, mut fila) = (lista + 4, None);
    while nodo != 0 {
        let x = e.mem.u32(nodo);
        if x == 0 {
            break;
        }
        let dato = e.mem.u32(x + DATO);
        if e.mem.u32(x) == resaltada {
            fila = Some(x);
        } else if let (Some(fila), true) = (fila, dato != 0) {
            return Some((fila, dato));
        }
        nodo = e.mem.u32(nodo + 4);
    }
    None
}

/// La fila del personaje, si es la resaltada.
fn fila_resaltada(e: &mut Engine, lista: u32) -> Option<u32> {
    let fila = e.call(PRIMERA_FILA, &args![lista]).u32();
    let suya = fila != 0
        && e.vcall(lista, FILA_RESALTADA, &args![]).u32() == fila
        && e.call(DATO_DE_FILA, &args![lista, fila]).u32() == 0;
    suya.then_some(fila)
}

/// Antes de empezar una partida nueva: le busca un lugar propio.
pub fn personaje_nuevo(e: &mut Engine, p: &Partidas) {
    if (p.disponible)() {
        con_estado(|s| s.personaje_nuevo(e, p));
    }
}

/// La lista de partidas, si se ve la página para cargar del menú principal y ya está llena.
fn pagina(e: &mut Engine, menu: u32) -> Option<u32> {
    for bandera in [EN_PARTIDA, MODO_GUARDAR, OCUPADO, SIN_CERRAR] {
        if e.call(MENU_FLAGS_TEST, &args![menu, bandera]).bool() {
            return None;
        }
    }
    let lista = menu + LISTA_PARTIDAS;
    e.call(PARTIDAS_HABILITADAS, &args![lista]).bool().then_some(lista)
}

impl Estado {
    /// Vuelve a mirar los personajes del modo y deja uno elegido: el que se venía usando, salvo que no tenga partidas y
    /// otro sí. `true` si cambió.
    pub(super) fn revisar_personajes(&mut self, e: &mut Engine, p: &Partidas) -> bool {
        let inmersivo = modo::encendido();
        self.personajes.pasar = 0;
        self.personajes.ranuras = listar((p.carpeta)(inmersivo));
        let (ranuras, activo) = (&self.personajes.ranuras, modo::personaje());
        let usado = self.personajes.usado[usize::from(inmersivo)];
        let sirve = |&n: &u32| ranuras.iter().any(|r| r.numero == n) || (n == activo && hay_partidas(e));
        let nuevo = usado.filter(sirve).or_else(|| ranuras.iter().max_by_key(|r| r.fecha).map(|r| r.numero));
        let nuevo = nuevo.unwrap_or(0);
        nuevo != activo && self.usar_personaje(e, p, nuevo, false)
    }

    fn usar_personaje(&mut self, e: &mut Engine, p: &Partidas, n: u32, nuevo: bool) -> bool {
        let carpeta = carpeta_de_partidas(e);
        let bien = modo::elegir_personaje(n, &carpeta);
        if bien {
            self.personajes.usado[usize::from(modo::encendido())] = Some(n);
            (p.ajustes)(n, nuevo);
        }
        bien
    }

    fn personaje_nuevo(&mut self, e: &mut Engine, p: &Partidas) {
        // Sin partidas, el que está en uso ya es un lugar libre.
        if !hay_partidas(e) {
            return;
        }
        let inmersivo = modo::encendido();
        self.personajes.ranuras = listar((p.carpeta)(inmersivo));
        let ocupados = self.personajes.numeros();
        let libre = (0..=modo::ULTIMO_PERSONAJE).find(|n| !ocupados.contains(n));
        let hecho = libre.is_some_and(|n| (p.preparar)(inmersivo, n) && self.usar_personaje(e, p, n, true));
        if hecho {
            // Si muere antes de guardar, el juego no tiene que volver a una partida del otro.
            leer_partidas(e);
        } else {
            self.personajes.avisar = true;
        }
    }

    pub(super) fn clic_personajes(&mut self, e: &mut Engine, menu: u32, codigo: i32, tile: u32) -> bool {
        if !matches!(codigo, CLIC_CERRAR | CLIC_BORRAR) || !self.personajes.a_la_vista() {
            return false;
        }
        let Some(lista) = pagina(e, menu) else { return false };
        if codigo == CLIC_BORRAR {
            // La fila no es una partida: no hay nada que borrar.
            return e.call(LISTA_RESALTADA, &args![lista]).u32() == 0;
        }
        let nuestra = tile != 0
            && e.call(TIENE_FILA, &args![lista, tile]).bool()
            && e.call(DATO_DE_FILA, &args![lista, tile]).u32() == 0;
        if nuestra {
            self.personajes.pasar = 1;
        }
        nuestra
    }

    fn mando_personajes(&mut self, e: &mut Engine, menu: u32, boton: i32) -> bool {
        let hacia = match boton {
            DERECHA => 1,
            IZQUIERDA => -1,
            _ => return false,
        };
        if !self.personajes.a_la_vista() {
            return false;
        }
        let Some(fila) = pagina(e, menu).and_then(|lista| fila_resaltada(e, lista)) else { return false };
        self.personajes.pasar = hacia;
        e.call(SONIDO, &args![fila, SONIDO_CLIC]);
        true
    }

    fn cuadro_personajes(&mut self, e: &mut Engine, p: &Partidas, f: &Frases) {
        let pasar = std::mem::take(&mut self.personajes.pasar);
        if !(p.disponible)() {
            return;
        }
        let menu = e.global::<u32>(START_MENU);
        if menu == 0 {
            return;
        }
        if self.personajes.avisar && !e.call(MENU_FLAGS_TEST, &args![menu, OCUPADO]).bool() {
            self.personajes.avisar = false;
            self.mensaje(e, f.fallo);
            return;
        }
        let Some(lista) = pagina(e, menu) else { return };
        if pasar != 0 && !self.personajes.varios() {
            self.mensaje(e, f.unico);
            return;
        }
        if pasar != 0 {
            self.pasar_de_personaje(e, p, menu, lista, pasar);
            return;
        }
        let fila = e.call(PRIMERA_FILA, &args![lista]).u32();
        let rasgo = e.mem.u32(menu + inmersivo::RASGO_HABILITADA);
        // El juego la usa para guardar: al cargar la apaga y la esconde cada vez que arma la página.
        if fila != 0
            && e.call(DATO_DE_FILA, &args![lista, fila]).u32() == 0
            && e.call(TILE_GET_FLOAT, &args![fila, rasgo]).f32() == 0.0
        {
            if !self.personajes.a_la_vista() {
                self.personajes.ranuras.push(el_unico((p.carpeta)(modo::encendido())));
            }
            let texto = self.personajes.fila(f);
            con_texto(e, &texto, |e, texto| set_string(e, fila, texto));
            set_int(e, fila, rasgo, 1);
            e.call(PARTIDAS_FILTRAR, &args![lista, 0u32]);
            if !self.personajes.varios() {
                // El mando queda en la partida más nueva, como siempre: A la carga.
                return;
            }
            // El juego ya dejó el mando en la primera fila: que se vea, con su última partida arriba.
            e.vcall(lista, RESALTAR, &args![fila]);
            e.call(MOSTRAR_RESALTADA, &args![menu]);
        }
    }

    fn pasar_de_personaje(&mut self, e: &mut Engine, p: &Partidas, menu: u32, lista: u32, hacia: i32) {
        self.personajes.ranuras = listar((p.carpeta)(modo::encendido()));
        let (todos, activo) = (self.personajes.numeros(), modo::personaje());
        let siguiente = if hacia > 0 {
            todos.iter().find(|&&n| n > activo).or(todos.first())
        } else {
            todos.iter().rfind(|&&n| n < activo).or(todos.last())
        };
        let siguiente = siguiente.copied().unwrap_or(0);
        if siguiente == activo || !self.usar_personaje(e, p, siguiente, false) {
            return;
        }
        // Como al salir de la página: las filas nombran partidas que dejan de existir al leer las otras.
        e.mem.set_u32(menu + PARTIDA_ELEGIDA, 0);
        e.vcall(lista, RESALTAR, &args![0u32]);
        e.call(MOSTRAR_RESALTADA, &args![menu]);
        e.vcall(lista, VACIAR, &args![]);
        leer_partidas(e);
        inmersivo::habilitar_segun_partidas(e, menu, true);
        e.call(PREPARAR_PAGINA, &args![menu]);
    }
}

#[cfg(test)]
#[path = "pruebas_personajes.rs"]
mod pruebas_personajes;
