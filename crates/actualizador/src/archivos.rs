//! El cambio de un NRO por otro, de modo que siempre quede uno que se pueda abrir.

use std::io;
use std::path::{Path, PathBuf};

const ANTERIOR: &str = "-anterior.nro";

/// Los tres archivos, uno al lado del otro.
#[derive(Clone, Debug, PartialEq)]
pub struct Rutas {
    /// El que se reemplaza y se vuelve a abrir.
    pub nro: PathBuf,
    /// Lo que se está bajando. Sin terminar en `.nro`, para que el hbmenu no lo muestre.
    pub nuevo: PathBuf,
    /// El de antes. Termina en `.nro`: si la versión nueva no arranca, se abre desde el hbmenu.
    pub anterior: PathBuf,
    /// Lo que corre ahora es el de antes, así que ése no se toca.
    desde_anterior: bool,
}

impl Rutas {
    /// De la ruta del NRO que corre, como la da el cargador. `None` si no es un `.nro`.
    pub fn de(corre: &str) -> Option<Rutas> {
        let base = corre.strip_suffix(ANTERIOR).or_else(|| corre.strip_suffix(".nro"))?;
        if base.is_empty() || base.ends_with(['/', '\\', ':']) {
            return None;
        }
        Some(Rutas {
            nro: format!("{base}.nro").into(),
            nuevo: format!("{base}.nro.nuevo").into(),
            anterior: format!("{base}{ANTERIOR}").into(),
            desde_anterior: corre.ends_with(ANTERIOR),
        })
    }

    /// Pone el nuevo en su lugar y guarda el que estaba. Si algo falla, deja el que estaba.
    ///
    /// El `rename` de la consola no reemplaza: el destino tiene que estar libre.
    pub fn cambiar(&self) -> io::Result<()> {
        self.cambiar_con(|a, b| std::fs::rename(a, b))
    }

    fn cambiar_con(&self, renombrar: impl Fn(&Path, &Path) -> io::Result<()>) -> io::Result<()> {
        if self.desde_anterior {
            // El que está en el lugar es el que no anduvo; se sigue pudiendo abrir el que corre.
            borrar(&self.nro)?;
            return renombrar(&self.nuevo, &self.nro);
        }
        let habia = self.nro.exists();
        if habia {
            borrar(&self.anterior)?;
            renombrar(&self.nro, &self.anterior)?;
        }
        renombrar(&self.nuevo, &self.nro).inspect_err(|_| {
            if habia {
                if let Err(e) = renombrar(&self.anterior, &self.nro) {
                    eprintln!("actualizador: el de antes quedó en {}: {e}", self.anterior.display());
                }
            }
        })
    }
}

/// Borra un archivo; que no esté también vale.
pub fn borrar(ruta: &Path) -> io::Result<()> {
    match std::fs::remove_file(ruta) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::pruebas::Carpeta;

    fn leer(p: &Path) -> Option<String> {
        std::fs::read_to_string(p).ok()
    }

    #[test]
    fn las_rutas_salen_de_la_que_corre() {
        let r = Rutas::de("sdmc:/switch/nvswitch.nro").unwrap();
        assert_eq!(r.nuevo, Path::new("sdmc:/switch/nvswitch.nro.nuevo"));
        assert_eq!(r.anterior, Path::new("sdmc:/switch/nvswitch-anterior.nro"));
        let a = Rutas::de("sdmc:/switch/nvswitch-anterior.nro").unwrap();
        assert_eq!((&a.nro, &a.anterior), (&r.nro, &r.anterior));
        assert!(a.desde_anterior && !r.desde_anterior);
        for mala in ["", "sdmc:/switch/.nro", "/exefs/main", "nvswitch"] {
            assert_eq!(Rutas::de(mala), None, "{mala}");
        }
    }

    #[test]
    fn el_que_estaba_queda_como_anterior() {
        let c = Carpeta::nueva("cambia");
        let r = c.rutas("nv.nro");
        for (p, t) in [(&r.nro, "b280"), (&r.nuevo, "b281"), (&r.anterior, "b279")] {
            std::fs::write(p, t).unwrap();
        }
        r.cambiar().unwrap();
        assert_eq!(leer(&r.nro).as_deref(), Some("b281"));
        assert_eq!(leer(&r.anterior).as_deref(), Some("b280"));
        assert!(!r.nuevo.exists());
    }

    #[test]
    fn si_falla_vuelve_el_que_estaba() {
        let c = Carpeta::nueva("falla");
        let r = c.rutas("nv.nro");
        std::fs::write(&r.nro, "b280").unwrap();
        std::fs::write(&r.nuevo, "b281").unwrap();
        let fallo = r.cambiar_con(|a, b| {
            if a == r.nuevo {
                return Err(io::Error::other("no"));
            }
            assert!(!b.exists(), "el rename de la consola no reemplaza");
            std::fs::rename(a, b)
        });
        assert!(fallo.is_err());
        assert_eq!(leer(&r.nro).as_deref(), Some("b280"));
    }

    #[test]
    fn desde_el_anterior_no_se_toca_el_que_corre() {
        let c = Carpeta::nueva("desde");
        let r = c.rutas("nv-anterior.nro");
        for (p, t) in [(&r.nro, "rota"), (&r.nuevo, "b282"), (&r.anterior, "b280")] {
            std::fs::write(p, t).unwrap();
        }
        r.cambiar().unwrap();
        assert_eq!(leer(&r.nro).as_deref(), Some("b282"));
        assert_eq!(leer(&r.anterior).as_deref(), Some("b280"));
    }
}
