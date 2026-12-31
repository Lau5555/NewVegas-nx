//! Saltear los logos del arranque con cualquier botón (pedido del 31/12/2026).
//!
//! El juego ya sabe pasar a la última pantalla (`0078aa90`), pero sólo se lo pide el menú principal, que existe recién
//! al terminar la carga (~30 s): un botón apretado mientras pasan los logos se perdía. Acá el hilo del mando deja el
//! pedido y el menú de carga lo cumple. La carga no se acorta: queda puesta la última pantalla hasta el menú.
//!
//! `NVSW_LOGOS_BOTON=0` lo apaga.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::Instant;

/// Sin noticias del menú de carga en este tiempo, los logos no están. Así un aviso viejo nunca le saca un botón al juego.
const VIGENCIA_MS: u64 = 2_000;

struct Logos {
    /// Hasta cuándo valen los logos en pantalla (ms); 0, no están.
    hasta: AtomicU64,
    pedido: AtomicBool,
}

impl Logos {
    const fn nuevo() -> Logos {
        Logos {
            hasta: AtomicU64::new(0),
            pedido: AtomicBool::new(false),
        }
    }

    fn vuelta(&self, en_pantalla: bool, ahora: u64) -> bool {
        if !en_pantalla {
            self.hasta.store(0, Ordering::Relaxed);
            self.pedido.store(false, Ordering::Relaxed);
            return false;
        }
        self.hasta.store(ahora + VIGENCIA_MS, Ordering::Relaxed);
        self.pedido.load(Ordering::Relaxed)
    }

    fn apretado(&self, ahora: u64) -> bool {
        let vale = ahora < self.hasta.load(Ordering::Relaxed);
        if vale {
            self.pedido.store(true, Ordering::Relaxed);
        }
        vale
    }
}

static LOGOS: Logos = Logos::nuevo();

fn encendido() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| !std::env::var("NVSW_LOGOS_BOTON").is_ok_and(|v| v.trim() == "0"))
}

fn ahora() -> u64 {
    static INICIO: OnceLock<Instant> = OnceLock::new();
    INICIO.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// El menú de carga, en cada vuelta: si los logos están en pantalla. Contesta si hay que saltearlos.
pub fn vuelta(en_pantalla: bool) -> bool {
    encendido() && LOGOS.vuelta(en_pantalla, ahora())
}

/// El salto ya se hizo.
pub fn hecho() {
    LOGOS.pedido.store(false, Ordering::Relaxed);
}

/// El mando: hay un botón recién apretado. `true` si fue para los logos; entonces el juego no lo tiene que recibir (si
/// no, quedaría guardado y elegiría algo al aparecer el menú principal).
pub fn apretado() -> bool {
    encendido() && LOGOS.apretado(ahora())
}

/// La pantalla propia, antes de «PLEASE STAND BY»: quiénes hicieron nv-rs y el port, y el aviso. Es el nombre que el
/// juego pone en la ruta, en `Data\\Textures\\Interface\\Loading`, sin tocar `Data`: el archivo está en la carpeta del port.
pub const PANTALLA: &[u8] = b"loading_screen_nvrs";

/// El archivo de la pantalla propia. Sin él, el arranque queda como el del juego.
static ARCHIVO: OnceLock<PathBuf> = OnceLock::new();

/// Deja `imagen` en `ruta` (sólo escribe si falta o es otra) y agrega la pantalla.
pub fn instalar(ruta: &Path, imagen: &[u8]) -> std::io::Result<()> {
    if !std::fs::read(ruta).is_ok_and(|esta| esta == imagen) {
        if let Some(carpeta) = ruta.parent() {
            std::fs::create_dir_all(carpeta)?;
        }
        std::fs::write(ruta, imagen)?;
    }
    let _ = ARCHIVO.set(ruta.to_path_buf());
    Ok(())
}

/// El menú de carga: si hay pantalla propia para poner.
pub fn con_pantalla() -> bool {
    ARCHIVO.get().is_some()
}

/// Los archivos: si la ruta del juego es la de la pantalla propia, dónde está de verdad.
pub fn archivo(ruta: &[u8]) -> Option<&'static Path> {
    let real = ARCHIVO.get()?;
    es_la_pantalla(ruta).then_some(real.as_path())
}

fn es_la_pantalla(ruta: &[u8]) -> bool {
    let nombre = ruta
        .rsplit(|&b| b == b'\\' || b == b'/')
        .next()
        .unwrap_or(ruta);
    nombre.len() == PANTALLA.len() + 4
        && nombre[..PANTALLA.len()].eq_ignore_ascii_case(PANTALLA)
        && nombre[PANTALLA.len()..].eq_ignore_ascii_case(b".dds")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_pantalla_propia_por_su_nombre() {
        assert!(es_la_pantalla(
            b"C:\\Data\\Textures\\Interface\\Loading\\Loading_Screen_NVRS.dds"
        ));
        assert!(es_la_pantalla(
            b"data/textures/interface/loading/loading_screen_nvrs.dds"
        ));
        assert!(!es_la_pantalla(
            b"Data\\Textures\\Interface\\Loading\\loading_screen01.dds"
        ));
        assert!(!es_la_pantalla(b"Data\\otra_loading_screen_nvrs.dds"));
        assert!(!es_la_pantalla(b"Data\\loading_screen_nvrs.dds\\algo"));
        assert!(!es_la_pantalla(b""));
    }

    #[test]
    fn instalar_escribe_una_vez_y_corrige() {
        let ruta = std::env::temp_dir().join(format!("nvrs-logo-{}.dds", std::process::id()));
        let _ = std::fs::remove_file(&ruta);
        assert!(!con_pantalla() && archivo(b"loading_screen_nvrs.dds").is_none());
        // Si no se puede escribir, no hay pantalla.
        assert!(instalar(&std::env::current_exe().unwrap().join("no"), b"uno").is_err());
        assert!(!con_pantalla());
        instalar(&ruta, b"uno").unwrap();
        let fecha = std::fs::metadata(&ruta).unwrap().modified().unwrap();
        instalar(&ruta, b"uno").unwrap();
        assert_eq!(std::fs::metadata(&ruta).unwrap().modified().unwrap(), fecha);
        instalar(&ruta, b"dos").unwrap();
        assert_eq!(std::fs::read(&ruta).unwrap(), b"dos");
        assert_eq!(archivo(b"X\\loading_screen_nvrs.dds"), Some(ruta.as_path()));
        assert!(archivo(b"X\\loading_screen01.dds").is_none());
        std::fs::remove_file(&ruta).unwrap();
    }

    #[test]
    fn un_boton_con_los_logos_los_saltea() {
        let l = Logos::nuevo();
        assert!(!l.vuelta(true, 100));
        assert!(l.apretado(150));
        // Sigue pedido hasta que el juego pueda cumplirlo.
        assert!(l.vuelta(true, 200));
        assert!(l.vuelta(true, 250));
    }

    #[test]
    fn sin_logos_el_boton_es_del_juego() {
        let l = Logos::nuevo();
        assert!(!l.apretado(10), "antes de los logos");
        l.vuelta(true, 100);
        l.vuelta(false, 150);
        assert!(!l.apretado(160), "después de los logos");
        assert!(!l.vuelta(true, 200), "no queda un pedido viejo");
    }

    #[test]
    fn un_aviso_viejo_no_saca_botones() {
        let l = Logos::nuevo();
        l.vuelta(true, 100);
        assert!(l.apretado(100 + VIGENCIA_MS - 1));
        assert!(!l.apretado(100 + VIGENCIA_MS));
    }

    #[test]
    fn terminar_los_logos_borra_el_pedido() {
        let l = Logos::nuevo();
        l.vuelta(true, 100);
        l.apretado(110);
        assert!(!l.vuelta(false, 150));
        assert!(!l.vuelta(true, 200));
    }
}
