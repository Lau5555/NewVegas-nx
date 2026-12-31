//! El juego en otro idioma, con los archivos del jugador y sin tocar los de `Data`.
//!
//! Cada carpeta de `idiomas` (al lado de `Data`) es un idioma: los archivos de esa edición, sueltos o
//! dentro de una carpeta `Data`. Textos y voces se eligen por separado:
//!
//! - **Textos**: los maestros, combinados una vez con los originales ([`textos`]) en
//!   `idiomas/<idioma>/preparado`, y los créditos.
//! - **Voces**: los `.bsa` de voces, los de sonidos de los DLC (las traen adentro) y los videos.
//!
//! Lo elegido queda en `idiomas/idioma.txt` y vale desde el próximo arranque: el juego lee los
//! maestros una sola vez. Los mods van encima.

pub mod reconocer;
pub mod textos;

pub use reconocer::Lengua;

use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Cambia cuando los maestros ya preparados no sirven más.
const VERSION: u32 = 1;
const MAESTRO: &str = "falloutnv.esm";

/// Un idioma que se puede elegir. El primero siempre es el de `Data`.
#[derive(Debug, Clone, PartialEq)]
pub struct Idioma {
    pub nombre: String,
    /// La carpeta dentro de `idiomas`; vacía, el de `Data`.
    pub carpeta: String,
    pub lengua: Option<Lengua>,
    /// Los archivos por su nombre dentro de `Data` ([`clave`]).
    maestros: Vec<(String, PathBuf)>,
    creditos: Vec<(String, PathBuf)>,
    voces: Vec<(String, PathBuf)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cual {
    Textos,
    Voces,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Etapa {
    Nada,
    /// De 0 a 100.
    Preparando(u32),
    Lista,
    Fallo(String),
}

/// Todo lo de una corrida.
pub struct Idiomas {
    base: PathBuf,
    data: PathBuf,
    /// Los archivos de `Data` por su nombre en minúsculas.
    en_data: HashMap<String, PathBuf>,
    todos: Vec<Idioma>,
    /// Con qué arrancó esta corrida (textos, voces): lugares en `todos`.
    en_uso: (usize, usize),
    /// Si quedó algún texto sin preparar.
    faltaba: bool,
    capa: Option<Capa>,
}

/// Lo que se le da al juego en lugar de lo de `Data`.
pub struct Capa {
    data: Vec<u8>,
    archivos: HashMap<Vec<u8>, PathBuf>,
    /// De quién es el lugar de cada uno: el juego ordena por fecha, y vale la del original.
    originales: HashMap<PathBuf, PathBuf>,
}

impl Capa {
    /// El archivo que le toca a `ruta` (completa, en minúsculas y con `\`); `None`: el de `Data`.
    pub fn real(&self, ruta: &[u8]) -> Option<PathBuf> {
        self.archivos.get(&mods_carpeta::dentro(&self.data, ruta)?).cloned()
    }

    /// Lo que el juego recibe cuando pide el archivo `real` de `Data`.
    pub fn servido(&self, real: &Path) -> Option<&Path> {
        let ruta = mods_carpeta::donde(real);
        let nombre = ruta.strip_prefix(&self.data[..])?.strip_prefix(b"\\")?;
        self.archivos.get(nombre).map(PathBuf::as_path)
    }

    /// El archivo de `Data` cuyo lugar ocupa `real`.
    pub fn original(&self, real: &Path) -> Option<&Path> {
        self.originales.get(real).map(PathBuf::as_path)
    }
}

/// Los archivos de `carpeta` y de su carpeta `Video`: nombre en minúsculas (`video\x.bik`) → ruta.
fn archivos(carpeta: &Path) -> HashMap<String, PathBuf> {
    let mut todos = HashMap::new();
    let mut ver = vec![(String::new(), carpeta.to_path_buf())];
    while let Some((antes, carpeta)) = ver.pop() {
        for e in std::fs::read_dir(&carpeta).into_iter().flatten().flatten() {
            let nombre = e.file_name().to_string_lossy().to_ascii_lowercase();
            let ruta = e.path();
            if !ruta.is_dir() {
                todos.insert(format!("{antes}{nombre}"), ruta);
            } else if antes.is_empty() && nombre == "video" {
                ver.push(("video\\".into(), ruta));
            }
        }
    }
    todos
}

/// Las expansiones del juego: traen sus voces en «… - Main.bsa».
const EXPANSIONES: [&str; 5] =
    ["deadmoney", "honesthearts", "oldworldblues", "lonesomeroad", "gunrunnersarsenal"];

/// Sólo los del juego: el archivo de un mod no se cambia, aunque el nombre termine igual.
fn es_de_voces(nombre: &str) -> bool {
    match nombre.rsplit_once('.') {
        Some((n, "bsa")) => {
            n.starts_with("fallout - voices")
                || n.split_once(" - ")
                    .is_some_and(|(de, que)| EXPANSIONES.contains(&de) && matches!(que, "sounds" | "main"))
        }
        Some((n, "bik")) => n.starts_with("video\\"),
        _ => false,
    }
}

/// `(nombre, ruta)` de los que el juego también tiene en `Data`, por orden.
fn los_que(
    suyos: &HashMap<String, PathBuf>,
    en_data: &HashMap<String, PathBuf>,
    si: impl Fn(&str) -> bool,
) -> Vec<(String, PathBuf)> {
    let mut v: Vec<_> = suyos
        .iter()
        .filter(|(n, _)| en_data.contains_key(*n) && si(n))
        .map(|(n, r)| (n.clone(), r.clone()))
        .collect();
    v.sort_unstable();
    v
}

fn lengua_de(maestro: Option<&PathBuf>) -> Option<Lengua> {
    reconocer::lengua(File::open(maestro?).ok()?)
}

/// `idiomas`, al lado de `Data`.
pub fn carpeta_idiomas(data: &Path) -> PathBuf {
    data.parent().unwrap_or(data).join("idiomas")
}

impl Idiomas {
    pub fn leer(data: &Path) -> Idiomas {
        let base = carpeta_idiomas(data);
        let en_data = archivos(data);
        let mut carpetas: Vec<(String, PathBuf)> = std::fs::read_dir(&base)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().is_dir())
            .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
            .collect();
        carpetas.sort_unstable();
        let mut todos = Vec::new();
        for (carpeta, ruta) in carpetas {
            let adentro = std::fs::read_dir(&ruta).into_iter().flatten().flatten().find(|e| {
                e.file_name().eq_ignore_ascii_case("data") && e.path().is_dir()
            });
            let suyos = archivos(&adentro.map_or(ruta, |e| e.path()));
            let i = Idioma {
                nombre: String::new(),
                lengua: lengua_de(suyos.get(MAESTRO)),
                maestros: los_que(&suyos, &en_data, |n| n.ends_with(".esm")),
                creditos: los_que(&suyos, &en_data, |n| matches!(n, "credits.txt" | "creditswacky.txt")),
                voces: los_que(&suyos, &en_data, es_de_voces),
                carpeta,
            };
            if !i.maestros.is_empty() || !i.voces.is_empty() {
                todos.push(i);
            }
        }
        let original = Idioma {
            nombre: String::new(),
            carpeta: String::new(),
            lengua: lengua_de(en_data.get(MAESTRO)),
            maestros: Vec::new(),
            creditos: Vec::new(),
            voces: Vec::new(),
        };
        todos.insert(0, original);
        for n in 0..todos.len() {
            let i = &todos[n];
            let repetida = i.lengua.is_some() && todos[..n].iter().any(|o| o.lengua == i.lengua);
            let nombre = match i.lengua {
                Some(l) if repetida => format!("{} ({})", l.nombre(), i.carpeta),
                Some(l) => l.nombre().to_string(),
                None if n == 0 => "Original".to_string(),
                None => i.carpeta.clone(),
            };
            todos[n].nombre = nombre;
        }
        let mut yo =
            Idiomas { base, data: data.to_path_buf(), en_data, todos, en_uso: (0, 0), faltaba: false, capa: None };
        yo.en_uso = yo.elegidos();
        yo.capa = yo.armar_capa();
        yo
    }

    fn eleccion(&self) -> PathBuf {
        self.base.join("idioma.txt")
    }

    /// Lo elegido en `idioma.txt`; lo que ya no está es el original.
    fn elegidos(&self) -> (usize, usize) {
        let texto = std::fs::read_to_string(self.eleccion()).unwrap_or_default();
        let lugar = |que: &str, cual| {
            let carpeta = texto.lines().find_map(|l| l.trim().strip_prefix(que)?.trim().strip_prefix('='));
            carpeta
                .map(str::trim)
                .and_then(|c| self.todos.iter().position(|i| i.carpeta.eq_ignore_ascii_case(c)))
                .filter(|n| self.lugares(cual).contains(n))
                .unwrap_or(0)
        };
        (lugar("textos", Cual::Textos), lugar("voces", Cual::Voces))
    }

    fn elegir(&self, textos: usize, voces: usize) -> Result<(), String> {
        let carpeta = |n: usize| self.todos.get(n).map_or("", |i| &i.carpeta);
        let texto = format!("textos={}\nvoces={}\n", carpeta(textos), carpeta(voces));
        mods_carpeta::escribir(&self.eleccion(), texto.as_bytes())
    }

    /// Los lugares en la lista de los que tienen textos o voces; el original, siempre.
    fn lugares(&self, cual: Cual) -> Vec<usize> {
        let tiene = |i: &Idioma| match cual {
            Cual::Textos => !i.maestros.is_empty(),
            Cual::Voces => !i.voces.is_empty(),
        };
        (0..self.todos.len()).filter(|&n| n == 0 || tiene(&self.todos[n])).collect()
    }

    /// Los idiomas en que salió el juego y que el jugador no tiene. El que sólo trae voces se conoce
    /// por el nombre de su carpeta.
    fn faltan(&self, cual: Cual) -> Vec<Lengua> {
        let estan = self.lugares(cual);
        let esta = |l: &Lengua| {
            estan.iter().any(|&n| {
                let i = &self.todos[n];
                i.lengua == Some(*l) || i.nombre.to_lowercase() == l.nombre().to_lowercase()
            })
        };
        Lengua::TODAS.into_iter().filter(|l| !esta(l)).collect()
    }

    fn preparado(&self, idioma: &Idioma, nombre: &str) -> PathBuf {
        self.base.join(&idioma.carpeta).join("preparado").join(nombre)
    }

    /// De qué archivos salió uno preparado. Si el jugador cambia uno, se prepara de nuevo.
    fn sello(&self, nombre: &str, suyo: &Path, listo: &Path) -> Option<String> {
        let ver = |r: &Path| {
            let m = std::fs::metadata(r).ok()?;
            let fecha = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok());
            Some((m.len(), fecha.map_or(0, |f| f.as_secs())))
        };
        let (a, b, c) = (ver(self.en_data.get(nombre)?)?, ver(suyo)?, ver(listo)?);
        Some(format!("{VERSION} {} {} {} {} {}\n", a.0, a.1, b.0, b.1, c.0))
    }

    fn esta_listo(&self, idioma: &Idioma, nombre: &str, suyo: &Path) -> bool {
        let listo = self.preparado(idioma, nombre);
        let sello = std::fs::read_to_string(listo.with_extension("sello")).ok();
        sello.is_some() && sello == self.sello(nombre, suyo, &listo)
    }

    fn armar_capa(&mut self) -> Option<Capa> {
        let mut puestos: Vec<(String, PathBuf)> = Vec::new();
        let textos = &self.todos[self.en_uso.0];
        for (nombre, suyo) in &textos.maestros {
            if self.esta_listo(textos, nombre, suyo) {
                puestos.push((nombre.clone(), self.preparado(textos, nombre)));
            } else {
                self.faltaba = true;
            }
        }
        if !puestos.is_empty() {
            puestos.extend(textos.creditos.iter().cloned());
        }
        puestos.extend(self.todos[self.en_uso.1].voces.iter().cloned());
        if puestos.is_empty() {
            return None;
        }
        let originales = puestos.iter().map(|(n, r)| (r.clone(), self.en_data[n].clone())).collect();
        let archivos = puestos.into_iter().map(|(n, r)| (n.into_bytes(), r)).collect();
        Some(Capa { data: mods_carpeta::donde(&self.data), archivos, originales })
    }

    /// Combina los maestros que falten del idioma `n`. `avisar` recibe de 0 a 100; con `false` corta.
    fn preparar(&self, n: usize, mut avisar: impl FnMut(u32) -> bool) -> Result<(), textos::Error> {
        let idioma = &self.todos[n];
        let largo = |r: &Path| std::fs::metadata(r).map_or(0, |m| m.len());
        let faltan: Vec<_> =
            idioma.maestros.iter().filter(|(nombre, suyo)| !self.esta_listo(idioma, nombre, suyo)).collect();
        let total: u64 = faltan.iter().map(|(_, r)| largo(r)).sum::<u64>().max(1);
        let mut antes = 0;
        for (nombre, suyo) in faltan {
            let listo = self.preparado(idioma, nombre);
            let sello = listo.with_extension("sello");
            let nuevo = listo.with_extension("nuevo");
            if let Some(carpeta) = listo.parent() {
                std::fs::create_dir_all(carpeta)?;
            }
            let _ = std::fs::remove_file(&sello);
            let parte = largo(suyo);
            let hecho = textos::combinar(
                File::open(&self.en_data[nombre])?,
                File::open(suyo)?,
                File::create(&nuevo)?,
                |hecho, de| avisar(((antes + parte * hecho / de.max(1)) * 100 / total) as u32),
            );
            let cuenta = match hecho {
                Ok(c) => c,
                Err(e) => {
                    let _ = std::fs::remove_file(&nuevo);
                    return Err(e);
                }
            };
            // En la SD un cambio de nombre no pisa el que ya está.
            let _ = std::fs::remove_file(&listo);
            std::fs::rename(&nuevo, &listo)?;
            let texto = self.sello(nombre, suyo, &listo).ok_or(textos::Error::Forma("se fue"))?;
            mods_carpeta::escribir(&sello, texto.as_bytes())
                .map_err(|e| textos::Error::Archivo(std::io::Error::other(e)))?;
            eprintln!(
                "[idiomas] {nombre} en {}: {} registros, {} textos agregados, {} distintos",
                idioma.nombre, cuenta.registros, cuenta.agregados, cuenta.distintos
            );
            antes += parte;
        }
        Ok(())
    }
}

static PUESTO: OnceLock<Idiomas> = OnceLock::new();

/// Lo que hace el hilo que prepara.
struct Marcha {
    corre: bool,
    /// El idioma de los textos que se quiere preparado.
    pedido: Option<usize>,
    etapa: Etapa,
    /// La última señal del menú: sin ella el jugador ya está jugando.
    menu: Option<Instant>,
}

static MARCHA: Mutex<Marcha> = Mutex::new(Marcha { corre: false, pedido: None, etapa: Etapa::Nada, menu: None });
static PORCENTAJE: AtomicU32 = AtomicU32::new(0);
const SIN_MENU: Duration = Duration::from_secs(2);

fn marcha() -> std::sync::MutexGuard<'static, Marcha> {
    MARCHA.lock().unwrap_or_else(|e| e.into_inner())
}

/// Lee los idiomas de esta corrida; va antes de que el juego abra su primer archivo.
pub fn instalar(data: &Path) -> String {
    let i = PUESTO.get_or_init(|| Idiomas::leer(data));
    let nombres: Vec<&str> = i.todos.iter().map(|i| i.nombre.as_str()).collect();
    format!(
        "hay {}; textos: {}{}, voces: {}, {} archivos",
        nombres.join(", "),
        nombres[i.en_uso.0],
        if i.faltaba { " (falta preparar)" } else { "" },
        nombres[i.en_uso.1],
        i.capa.as_ref().map_or(0, |c| c.archivos.len())
    )
}

/// La capa de esta corrida, si hay.
#[inline]
pub fn capa() -> Option<&'static Capa> {
    PUESTO.get()?.capa.as_ref()
}

/// La fecha que se le dice al juego de `real`, si ocupa el lugar de uno de `Data`: la de ése.
pub fn fecha(real: &Path) -> Option<SystemTime> {
    let original = capa()?.original(real)?;
    mods_carpeta::capa()
        .and_then(|m| m.fecha(original))
        .or_else(|| std::fs::metadata(original).ok()?.modified().ok())
}

/// Si «Language» está. Con un solo idioma también: muestra los que faltan.
pub fn con_pagina() -> bool {
    PUESTO.get().is_some()
}

/// La lengua de los textos de esta corrida.
pub fn lengua() -> Option<Lengua> {
    let i = PUESTO.get()?;
    // Sin preparar, lo que se ve es el original.
    i.todos[if i.faltaba { 0 } else { i.en_uso.0 }].lengua
}

/// Los nombres para elegir.
pub fn nombres(cual: Cual) -> Vec<&'static str> {
    PUESTO.get().map_or_else(Vec::new, |i| {
        i.lugares(cual).into_iter().map(|n| i.todos[n].nombre.as_str()).collect()
    })
}

/// Los idiomas del juego que no están entre [`nombres`]: se muestran, pero no se pueden usar.
pub fn faltan(cual: Cual) -> Vec<&'static str> {
    PUESTO.get().map_or_else(Vec::new, |i| i.faltan(cual).into_iter().map(Lengua::nombre).collect())
}

/// Cuál de [`nombres`] está elegido para el próximo arranque.
pub fn elegido(cual: Cual) -> usize {
    PUESTO.get().map_or(0, |i| {
        let (textos, voces) = i.elegidos();
        let n = if cual == Cual::Textos { textos } else { voces };
        i.lugares(cual).iter().position(|&l| l == n).unwrap_or(0)
    })
}

/// Guarda lo elegido (lugares en [`nombres`]) y prepara los textos si hace falta. `Ok(true)`: cambia
/// algo respecto de lo que se está usando.
pub fn elegir(textos: usize, voces: usize) -> Result<bool, String> {
    let Some(i) = PUESTO.get() else { return Ok(false) };
    let lugar = |cual, n: usize| i.lugares(cual).get(n).copied().unwrap_or(0);
    let nuevo = (lugar(Cual::Textos, textos), lugar(Cual::Voces, voces));
    if nuevo != i.elegidos() {
        i.elegir(nuevo.0, nuevo.1)?;
    }
    pedir(i, nuevo.0);
    Ok(nuevo != i.en_uso || (i.faltaba && nuevo.0 != 0))
}

/// Retoma en el menú principal lo que quedó sin preparar.
pub fn seguir() {
    if let Some(i) = PUESTO.get().filter(|i| i.todos.len() > 1) {
        pedir(i, i.elegidos().0);
    }
}

/// El menú principal sigue en pantalla: va en cada cuadro.
pub fn latido() {
    if con_pagina() {
        marcha().menu = Some(Instant::now());
    }
}

pub fn etapa() -> Etapa {
    match &marcha().etapa {
        Etapa::Preparando(_) => Etapa::Preparando(PORCENTAJE.load(Ordering::Relaxed)),
        otra => otra.clone(),
    }
}

fn pedir(i: &'static Idiomas, n: usize) {
    let idioma = &i.todos[n];
    let falta = idioma.maestros.iter().any(|(nombre, suyo)| !i.esta_listo(idioma, nombre, suyo));
    let mut m = marcha();
    m.menu = Some(Instant::now());
    if m.corre {
        // El hilo mira esto entre megas y cambia de idioma o termina.
        m.pedido = falta.then_some(n);
        return;
    }
    if !falta {
        m.etapa = Etapa::Nada;
        return;
    }
    m.pedido = Some(n);
    m.etapa = Etapa::Preparando(0);
    PORCENTAJE.store(0, Ordering::Relaxed);
    let hilo = std::thread::Builder::new().name("nv-idioma".into()).stack_size(512 << 10);
    match hilo.spawn(move || trabajar(i)) {
        Ok(_) => m.corre = true,
        Err(e) => m.etapa = Etapa::Fallo(e.to_string()),
    }
}

fn trabajar(i: &'static Idiomas) {
    loop {
        let Some(n) = marcha().pedido else { return terminar(Etapa::Nada) };
        PORCENTAJE.store(0, Ordering::Relaxed);
        let hecho = i.preparar(n, |p| {
            PORCENTAJE.store(p, Ordering::Relaxed);
            let m = marcha();
            m.pedido == Some(n) && m.menu.is_some_and(|t| t.elapsed() < SIN_MENU)
        });
        let otro = marcha().pedido != Some(n);
        match hecho {
            _ if otro => {}
            Ok(()) => return terminar(Etapa::Lista),
            Err(textos::Error::Cancelado) => {
                eprintln!("[idiomas] cortado: empezó una partida; sigue en el menú principal");
                return terminar(Etapa::Nada);
            }
            Err(e) => {
                eprintln!("[idiomas] no se pudo preparar {}: {e}", i.todos[n].nombre);
                return terminar(Etapa::Fallo(e.to_string()));
            }
        }
    }
}

fn terminar(etapa: Etapa) {
    let mut m = marcha();
    m.corre = false;
    m.pedido = None;
    m.etapa = etapa;
}

#[cfg(test)]
mod pruebas;
