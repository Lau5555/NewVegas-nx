//! El actualizador del port: busca en GitHub una versión más nueva, la baja, la comprueba y la
//! pone en lugar de la que corre, sin pasar por la PC.
//!
//! No usa la red hasta que alguien llama a [`buscar`]. Todo corre en un hilo aparte y la pantalla
//! (`menu-mods`) sólo mira [`etapa`]. No toca partidas, INI, mods ni `entorno.txt`.
//!
//! El orden cuida que siempre quede un NRO que se pueda abrir: se baja a otro archivo, se
//! comprueban el tamaño, el SHA-256 que publica GitHub y la marca del NRO, y recién entonces el
//! que estaba pasa a `…-anterior.nro` y entra el nuevo.

mod archivos;
mod json;
mod publicacion;
mod red;
mod sha256;

pub use archivos::Rutas;
pub use publicacion::{novedades, Publicacion};
pub use sha256::Sha256;

use std::io::{BufWriter, Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

const LISTA: &str = "https://api.github.com/repos/Lau5555/NewVegas-nx/releases?per_page=20";
/// Tope de la respuesta de GitHub: la lista de hoy pesa unas decenas de KB.
const LISTA_MAX: usize = 4 << 20;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Falla {
    SinRed,
    /// El servidor contestó con este código, o con algo que no es la lista (0).
    GitHub(u32),
    SinEspacio,
    /// Lo que se bajó no es lo publicado.
    Danada,
    /// No se pudo escribir o renombrar.
    Archivo,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Etapa {
    /// Todavía no se buscó.
    Nada,
    Buscando,
    AlDia,
    /// Hay una versión nueva: [`encontrada`].
    Hay,
    /// Bajando, en por ciento.
    Bajando(u32),
    Comprobando,
    /// Ya está en su lugar; falta volver a abrir.
    Puesta,
    Falla(Falla),
}

struct Puesto {
    version: u32,
    rutas: Rutas,
}

/// A qué versión se puede volver.
#[derive(Clone, Debug, PartialEq)]
pub enum Atras {
    /// La que quedó guardada al actualizar: no hace falta red. 0 si no se sabe el número.
    Guardada(u32),
    /// No hay guardada: la publicada justo antes de ésta, que hay que bajar.
    Publicada(Publicacion),
}

struct Marcha {
    etapa: Etapa,
    encontrada: Option<Publicacion>,
    atras: Option<Atras>,
    /// Versión y tamaño de la que se está poniendo, o de la última que se intentó.
    poniendo: Option<(u32, u64)>,
}

static PUESTO: OnceLock<Puesto> = OnceLock::new();
static MARCHA: Mutex<Marcha> = 
    Mutex::new(Marcha { etapa: Etapa::Nada, encontrada: None, atras: None, poniendo: None });
static CANCELAR: AtomicBool = AtomicBool::new(false);

fn marcha() -> MutexGuard<'static, Marcha> {
    MARCHA.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Prepara el actualizador con el número de esta versión y la ruta del NRO que corre. Sin esto, o
/// si la ruta no es de un NRO, el menú no lo muestra.
pub fn instalar(version: u32, corre: &str) -> bool {
    Rutas::de(corre).is_some_and(|rutas| PUESTO.set(Puesto { version, rutas }).is_ok())
}

pub fn con_pagina() -> bool {
    PUESTO.get().is_some()
}

/// El número de esta versión.
pub fn version() -> u32 {
    PUESTO.get().map_or(0, |p| p.version)
}

pub fn etapa() -> Etapa {
    marcha().etapa
}

pub fn encontrada() -> Option<Publicacion> {
    marcha().encontrada.clone()
}

pub fn atras() -> Option<Atras> {
    marcha().atras.clone()
}

/// Versión (0 si no se sabe) y tamaño de la que se está poniendo o se puso.
pub fn poniendo() -> Option<(u32, u64)> {
    marcha().poniendo
}

/// Pregunta a GitHub si hay una versión nueva. No hace nada si ya hay algo en marcha o puesto.
pub fn buscar() {
    empezar(&[Etapa::Nada, Etapa::AlDia, Etapa::Hay], Etapa::Buscando, |puesto| {
        // Lo guardado se mira antes que la red: volver atrás anda también sin conexión.
        let guardada = puesto.rutas.guardada(puesto.version).map(Atras::Guardada);
        marcha().atras.clone_from(&guardada);
        let (hallada, previa) = preguntar(puesto.version, &mut red::traer)?;
        let mut m = marcha();
        m.encontrada = hallada;
        m.atras = guardada.or(previa.map(Atras::Publicada));
        Ok(if m.encontrada.is_some() { Etapa::Hay } else { Etapa::AlDia })
    });
}

/// Baja la que se encontró y la pone en su lugar.
pub fn bajar() {
    let Some(p) = encontrada() else { return };
    empezar(&[Etapa::Hay], Etapa::Bajando(0), move |puesto| bajar_y_poner(&p, puesto));
}

fn bajar_y_poner(p: &Publicacion, puesto: &Puesto) -> Result<Etapa, Falla> {
    marcha().poniendo = Some((p.version, p.bytes));
    poner(p, &puesto.rutas, &mut red::traer, &|e| marcha().etapa = e)?;
    puesto.rutas.anotar(puesto.version);
    Ok(Etapa::Puesta)
}

/// Vuelve a la versión de [`atras`]: la guardada se cambia de lugar; la publicada se baja. Las
/// partidas y las opciones no se tocan.
pub fn volver() {
    let Some(a) = atras() else { return };
    let desde = [Etapa::Nada, Etapa::AlDia, Etapa::Hay];
    match a {
        Atras::Guardada(version) => empezar(&desde, Etapa::Comprobando, move |puesto| {
            marcha().poniendo = Some((version, 0));
            if puesto.rutas.guardada(puesto.version).is_none() {
                return Err(Falla::Danada);
            }
            puesto.rutas.volver(puesto.version).map_err(|e| archivo("volver atrás", &e))?;
            Ok(Etapa::Puesta)
        }),
        Atras::Publicada(p) => empezar(&desde, Etapa::Bajando(0), move |puesto| bajar_y_poner(&p, puesto)),
    }
}

/// Corta lo que esté en marcha. Lo ya puesto queda puesto.
pub fn cancelar() {
    CANCELAR.store(true, Ordering::Relaxed);
}

fn seguir() -> bool {
    !CANCELAR.load(Ordering::Relaxed)
}

/// Corre `f` en su hilo si la etapa es una de `desde` o una falla. Lo cancelado vuelve a como
/// estaba, sin mostrar una falla.
fn empezar(
    desde: &[Etapa],
    primera: Etapa,
    f: impl FnOnce(&'static Puesto) -> Result<Etapa, Falla> + Send + 'static,
) {
    let Some(puesto) = PUESTO.get() else { return };
    let mut m = marcha();
    if !matches!(m.etapa, Etapa::Falla(_)) && !desde.contains(&m.etapa) {
        return;
    }
    m.etapa = primera;
    CANCELAR.store(false, Ordering::Relaxed);
    let hilo = std::thread::Builder::new().name("nv-actualizar".into()).stack_size(512 << 10);
    let hecho = hilo.spawn(move || {
        let fin = f(puesto);
        let mut m = marcha();
        m.etapa = match fin {
            Ok(etapa) => etapa,
            Err(_) if !seguir() && m.encontrada.is_some() => Etapa::Hay,
            Err(_) if !seguir() => Etapa::Nada,
            Err(falla) => Etapa::Falla(falla),
        };
        eprintln!("actualizador: {:?}", m.etapa);
    });
    if let Err(e) = hecho {
        eprintln!("actualizador: sin hilo: {e}");
        m.etapa = Etapa::Falla(Falla::Archivo);
    }
}

type Traer<'a> =
    &'a mut dyn FnMut(&str, &mut dyn FnMut(&[u8]) -> bool, &dyn Fn() -> bool) -> Result<(), Falla>;

fn preguntar(actual: u32, traer: Traer) -> Result<(Option<Publicacion>, Option<Publicacion>), Falla> {
    let mut v = Vec::new();
    traer(
        LISTA,
        &mut |b| {
            v.extend_from_slice(b);
            v.len() <= LISTA_MAX
        },
        &seguir,
    )?;
    let texto = std::str::from_utf8(&v).map_err(|_| Falla::GitHub(0))?;
    publicacion::elegir(texto, actual).map_err(|()| Falla::GitHub(0))
}

/// Baja `p` al lado del que corre, lo comprueba y los cambia. Si algo falla no queda nada a medias.
fn poner(p: &Publicacion, rutas: &Rutas, traer: Traer, avisar: &dyn Fn(Etapa)) -> Result<(), Falla> {
    let hecho = guardar(p, &rutas.nuevo, traer, avisar)
        .and_then(|()| {
            avisar(Etapa::Comprobando);
            comprobar(p, &rutas.nuevo)
        })
        .and_then(|()| rutas.cambiar().map_err(|e| archivo("cambiar", &e)));
    if hecho.is_err() {
        let _ = archivos::borrar(&rutas.nuevo);
    }
    hecho
}

fn archivo(que: &str, e: &std::io::Error) -> Falla {
    eprintln!("actualizador: {que}: {e}");
    Falla::Archivo
}

fn guardar(
    p: &Publicacion,
    nuevo: &Path,
    traer: Traer,
    avisar: &dyn Fn(Etapa),
) -> Result<(), Falla> {
    archivos::borrar(nuevo).map_err(|e| archivo("borrar lo anterior", &e))?;
    let f = std::fs::File::create(nuevo).map_err(|e| archivo("crear", &e))?;
    // El lugar se pide entero antes de bajar: si no entra, se sabe ahora.
    f.set_len(p.bytes).map_err(|e| {
        archivo("reservar el lugar", &e);
        Falla::SinEspacio
    })?;
    let mut f = BufWriter::with_capacity(512 << 10, f);
    let (mut hechos, mut dicho) = (0u64, 0);
    let mut falla = None;
    let r = traer(
        &p.url,
        &mut |b| {
            hechos += b.len() as u64;
            if hechos > p.bytes {
                falla = Some(Falla::Danada);
            } else if let Err(e) = f.write_all(b) {
                falla = Some(archivo("escribir", &e));
            }
            let ahora = (hechos * 100 / p.bytes) as u32;
            if ahora != dicho {
                dicho = ahora;
                avisar(Etapa::Bajando(ahora.min(100)));
            }
            falla.is_none() && seguir()
        },
        &seguir,
    );
    if let Some(falla) = falla {
        return Err(falla);
    }
    r?;
    if hechos != p.bytes {
        return Err(Falla::Danada);
    }
    f.flush().map_err(|e| archivo("escribir", &e))
}

/// Lee de vuelta lo guardado: así también se nota una tarjeta que escribió mal.
fn comprobar(p: &Publicacion, nuevo: &Path) -> Result<(), Falla> {
    let mut f = std::fs::File::open(nuevo).map_err(|e| archivo("abrir lo bajado", &e))?;
    let mut h = Sha256::new();
    let mut b = vec![0u8; 256 << 10];
    let mut marca = Vec::new();
    loop {
        if !seguir() {
            return Err(Falla::SinRed);
        }
        let n = f.read(&mut b).map_err(|e| archivo("leer lo bajado", &e))?;
        if n == 0 {
            break;
        }
        if marca.len() < 0x14 {
            marca.extend_from_slice(&b[..n.min(0x14)]);
        }
        h.update(&b[..n]);
    }
    if marca.get(0x10..0x14) != Some(b"NRO0") || h.hex() != p.sha256 {
        eprintln!("actualizador: lo bajado no es la b{}", p.version);
        return Err(Falla::Danada);
    }
    Ok(())
}

/// Le pide al cargador que al salir abra la versión nueva. `false` si no sabe hacerlo: entonces se
/// abre a mano.
pub fn reabrir_al_salir() -> bool {
    let Some(puesto) = PUESTO.get() else { return false };
    let ruta = puesto.rutas.nro.to_string_lossy();
    let hecho = cargador::abrir_despues(&ruta);
    eprintln!("actualizador: al salir {} {ruta}", if hecho { "se abre" } else { "hay que abrir" });
    hecho
}

/// La ruta del NRO que corre, como la dio el cargador.
pub fn ruta_que_corre() -> Option<String> {
    cargador::ruta()
}

#[cfg(target_os = "horizon")]
mod cargador {
    use std::ffi::{c_char, c_int, CStr, CString};

    // De libnx (`switch/runtime/env.h` y `argv.c`).
    unsafe extern "C" {
        static __system_argc: c_int;
        static __system_argv: *const *const c_char;
        fn envHasNextLoad() -> bool;
        fn envSetNextLoad(ruta: *const c_char, argumentos: *const c_char) -> u32;
    }

    pub fn ruta() -> Option<String> {
        // SAFETY: libnx los llena antes de `main` y no los cambia más.
        unsafe {
            if __system_argc < 1 || __system_argv.is_null() || (*__system_argv).is_null() {
                return None;
            }
            CStr::from_ptr(*__system_argv).to_str().ok().map(str::to_owned)
        }
    }

    pub fn abrir_despues(ruta: &str) -> bool {
        // El primer argumento es la propia ruta; con espacios va entre comillas.
        let argumentos = if ruta.contains(' ') { format!("\"{ruta}\"") } else { ruta.to_owned() };
        let (Ok(ruta), Ok(argumentos)) = (CString::new(ruta), CString::new(argumentos)) else {
            return false;
        };
        // SAFETY: el cargador copia los dos textos.
        unsafe { envHasNextLoad() && envSetNextLoad(ruta.as_ptr(), argumentos.as_ptr()) == 0 }
    }
}

#[cfg(not(target_os = "horizon"))]
mod cargador {
    pub fn ruta() -> Option<String> {
        None
    }

    pub fn abrir_despues(_ruta: &str) -> bool {
        false
    }
}

#[cfg(test)]
mod pruebas;
