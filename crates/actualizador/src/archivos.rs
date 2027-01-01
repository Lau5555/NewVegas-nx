//! El cambio de un NRO por otro, de modo que siempre quede uno que se pueda abrir.

use std::io::{self, Read};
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
    /// Qué versión es [`Rutas::anterior`]: número y tamaño, para no creerle si se cambió a mano.
    nota: PathBuf,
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
            nota: format!("{base}-anterior.txt").into(),
            desde_anterior: corre.ends_with(ANTERIOR),
        })
    }

    /// La versión que queda si se vuelve atrás: 0 si no se sabe el número, `None` si no hay una
    /// entera. Corriendo la de antes, volver atrás es dejar ésa (`actual`) en el lugar de siempre.
    pub fn guardada(&self, actual: u32) -> Option<u32> {
        let bytes = nro_entero(&self.anterior)?;
        if self.desde_anterior {
            return Some(actual);
        }
        let nota = std::fs::read_to_string(&self.nota).unwrap_or_default();
        let mut partes = nota.split_whitespace();
        let version = partes.next().and_then(|v| v.parse().ok()).unwrap_or(0);
        let es = partes.next().and_then(|b| b.parse().ok()) == Some(bytes);
        Some(if es { version } else { 0 })
    }

    /// Anota que la que corre (`actual`) es la que quedó guardada. Si no se puede, no hay número.
    pub fn anotar(&self, actual: u32) {
        let hecho = std::fs::metadata(&self.anterior)
            .and_then(|m| std::fs::write(&self.nota, format!("{actual} {}", m.len())));
        if let Err(e) = hecho {
            eprintln!("actualizador: sin anotar la de antes: {e}");
            let _ = borrar(&self.nota);
        }
    }

    /// Cambia de lugar la que está y la de antes: no baja nada, y otra vez la misma cuenta deshace.
    pub fn volver(&self, actual: u32) -> io::Result<()> {
        self.volver_con(|a, b| std::fs::rename(a, b))?;
        if self.desde_anterior {
            // La que queda guardada es la que no anduvo: no se sabe cuál era.
            let _ = borrar(&self.nota);
        } else {
            self.anotar(actual);
        }
        Ok(())
    }

    fn volver_con(&self, renombrar: impl Fn(&Path, &Path) -> io::Result<()>) -> io::Result<()> {
        if !self.nro.exists() {
            return renombrar(&self.anterior, &self.nro);
        }
        borrar(&self.nuevo)?;
        renombrar(&self.nro, &self.nuevo)?;
        if let Err(e) = renombrar(&self.anterior, &self.nro) {
            renombrar(&self.nuevo, &self.nro)?;
            return Err(e);
        }
        // La de antes ya está en su lugar. Si esto falla, la otra se guarda en el próximo intento.
        renombrar(&self.nuevo, &self.anterior).or_else(|e| {
            renombrar(&self.nro, &self.anterior)?;
            renombrar(&self.nuevo, &self.nro)?;
            Err(e)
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

/// El tamaño de un NRO, si tiene su marca y no está cortado.
fn nro_entero(ruta: &Path) -> Option<u64> {
    let mut f = std::fs::File::open(ruta).ok()?;
    let bytes = f.metadata().ok()?.len();
    let mut b = [0u8; 0x1c];
    f.read_exact(&mut b).ok()?;
    let dice = u32::from_le_bytes([b[0x18], b[0x19], b[0x1a], b[0x1b]]);
    (b[0x10..0x14] == *b"NRO0" && dice != 0 && bytes >= u64::from(dice)).then_some(bytes)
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

    fn nro(letra: u8) -> Vec<u8> {
        let mut v = vec![letra; 100];
        v[0x10..0x14].copy_from_slice(b"NRO0");
        v[0x18..0x1c].copy_from_slice(&90u32.to_le_bytes());
        v
    }

    #[test]
    fn volver_atras_cambia_de_lugar_y_se_deshace() {
        let c = Carpeta::nueva("vuelve");
        let r = c.rutas("nv.nro");
        std::fs::write(&r.nro, nro(1)).unwrap();
        assert_eq!(r.guardada(288), None);
        std::fs::write(&r.anterior, nro(0)).unwrap();
        assert_eq!(r.guardada(288), Some(0), "hay una, sin número");
        r.anotar(287);
        assert_eq!(r.guardada(288), Some(287));
        r.volver(288).unwrap();
        assert_eq!((std::fs::read(&r.nro).unwrap()[0], std::fs::read(&r.anterior).unwrap()[0]), (0, 1));
        assert_eq!(r.guardada(287), Some(288));
        assert!(!r.nuevo.exists());
        r.volver(287).unwrap();
        assert_eq!((std::fs::read(&r.nro).unwrap()[0], r.guardada(288)), (1, Some(287)));
        // Otra puesta a mano, con otro tamaño: el número anotado ya no vale.
        let mut otra = nro(3);
        otra.push(0);
        std::fs::write(&r.anterior, otra).unwrap();
        assert_eq!(r.guardada(288), Some(0));
        std::fs::write(&r.anterior, &nro(3)[..80]).unwrap();
        assert_eq!(r.guardada(288), None, "cortada");
    }

    #[test]
    fn si_falla_volver_atras_queda_todo_como_estaba() {
        for falla in 1..=3 {
            let c = Carpeta::nueva(&format!("vuelve-falla-{falla}"));
            let r = c.rutas("nv.nro");
            std::fs::write(&r.nro, "b288").unwrap();
            std::fs::write(&r.anterior, "b287").unwrap();
            let n = std::cell::Cell::new(0);
            let hecho = r.volver_con(|a, b| {
                n.set(n.get() + 1);
                if n.get() == falla {
                    return Err(io::Error::other("no"));
                }
                assert!(!b.exists(), "el rename de la consola no reemplaza");
                std::fs::rename(a, b)
            });
            assert!(hecho.is_err());
            assert_eq!(leer(&r.nro).as_deref(), Some("b288"), "{falla}");
            assert_eq!(leer(&r.anterior).as_deref(), Some("b287"), "{falla}");
        }
    }

    #[test]
    fn desde_la_de_antes_volver_la_deja_en_su_lugar() {
        let c = Carpeta::nueva("vuelve-desde");
        let r = c.rutas("nv-anterior.nro");
        std::fs::write(&r.nro, nro(9)).unwrap();
        std::fs::write(&r.anterior, nro(7)).unwrap();
        assert_eq!(r.guardada(287), Some(287));
        r.volver(287).unwrap();
        assert_eq!(std::fs::read(&r.nro).unwrap()[0], 7);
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
