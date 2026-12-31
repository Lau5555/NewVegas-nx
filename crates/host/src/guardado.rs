//! b280: el paso final de cada partida que se copia a la SD: escribir el temporal, esperar a que esté en la tarjeta y
//! recién ahí darle el nombre. Antes se renombraba sin esperar: un corte justo después podía dejar con el nombre bueno
//! un archivo a medias. `NVSW_GUARDADO_RAPIDO=1` vuelve a lo de antes. Mide cada parte por separado.
//!
//! Sólo `std`: se prueba suelto con `rustc --test`.

use std::fs::File;
use std::io::{Error, ErrorKind, Result};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// Qué pasó con la espera a la tarjeta.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Espera {
    /// No se llegó a esperar (falló antes).
    #[default]
    No,
    /// Los datos están en la tarjeta.
    Hecha,
    /// Apagada a pedido (`NVSW_GUARDADO_RAPIDO=1`).
    Apagada,
    /// El sistema no la tiene: se sigue como antes, para no dejar al jugador sin guardar.
    SinSoporte,
}

/// Lo que tardó cada parte de un guardado.
#[derive(Clone, Copy, Debug, Default)]
pub struct Medida {
    pub escribir: Duration,
    /// La espera a la tarjeta y el cierre del archivo.
    pub esperar: Duration,
    pub nombrar: Duration,
    pub espera: Espera,
}

impl Medida {
    /// La línea del registro.
    pub fn linea(&self, nombre: &str, bytes: usize, bien: bool) -> String {
        let ms = |d: Duration| d.as_secs_f64() * 1e3;
        let espera = match self.espera {
            Espera::No => "no se llegó",
            Espera::Hecha => "hecha",
            Espera::Apagada => "apagada",
            Espera::SinSoporte => "el sistema no la tiene",
        };
        format!(
            "[guardado280] {nombre}: {} KB, escribir {:.1} ms, tarjeta {:.1} ms ({espera}), nombre {:.1} ms, {}",
            bytes.div_ceil(1024),
            ms(self.escribir),
            ms(self.esperar),
            ms(self.nombrar),
            if bien { "bien" } else { "FALLÓ" }
        )
    }
}

/// `NVSW_GUARDADO_RAPIDO=1`: sin esperar a la tarjeta, como hasta la b279.
pub fn rapido() -> bool {
    static RAPIDO: OnceLock<bool> = OnceLock::new();
    *RAPIDO.get_or_init(|| std::env::var("NVSW_GUARDADO_RAPIDO").as_deref() == Ok("1"))
}

/// Si el error dice que esa espera no existe acá, y no que la tarjeta falló.
fn sin_soporte(e: &Error) -> bool {
    if matches!(e.kind(), ErrorKind::Unsupported | ErrorKind::InvalidInput) {
        return true;
    }
    // ENOSYS y ENOTSUP de newlib.
    cfg!(target_os = "horizon") && matches!(e.raw_os_error(), Some(88 | 134))
}

/// `escribir` hace el temporal, `esperar` lo lleva a la tarjeta (no se llama si `rapido`) y `nombrar` le da el nombre
/// de la partida, con el archivo ya cerrado. Si algo falla no se llega a `nombrar`: la partida anterior queda intacta.
pub fn guardar(
    rapido: bool,
    escribir: impl FnOnce() -> Result<File>,
    esperar: impl FnOnce(&File) -> Result<()>,
    nombrar: impl FnOnce() -> Result<()>,
) -> (Medida, Result<()>) {
    let mut m = Medida::default();
    let hecho = (|| {
        let antes = Instant::now();
        let archivo = escribir();
        m.escribir = antes.elapsed();
        let archivo = archivo?;
        let antes = Instant::now();
        let espera = if rapido {
            Ok(Espera::Apagada)
        } else {
            match esperar(&archivo) {
                Ok(()) => Ok(Espera::Hecha),
                Err(e) if sin_soporte(&e) => Ok(Espera::SinSoporte),
                Err(e) => Err(e),
            }
        };
        drop(archivo);
        m.esperar = antes.elapsed();
        m.espera = espera?;
        let antes = Instant::now();
        let nombrado = nombrar();
        m.nombrar = antes.elapsed();
        nombrado
    })();
    (m, hecho)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::io::Write;
    use std::path::PathBuf;

    struct Carpeta(PathBuf);
    impl Carpeta {
        fn nueva(nombre: &str) -> Carpeta {
            let dir =
                std::env::temp_dir().join(format!("nv-guardado-{nombre}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("quick.fos"), b"la de antes").unwrap();
            Carpeta(dir)
        }
        fn escribir(&self) -> Result<File> {
            let mut f = File::create(self.0.join("quick.fos.part"))?;
            f.write_all(b"la nueva")?;
            Ok(f)
        }
        fn nombrar(&self) -> Result<()> {
            std::fs::rename(self.0.join("quick.fos.part"), self.0.join("quick.fos"))
        }
        fn partida(&self) -> Vec<u8> {
            std::fs::read(self.0.join("quick.fos")).unwrap()
        }
    }
    impl Drop for Carpeta {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn si_la_tarjeta_falla_queda_la_partida_de_antes() {
        let c = Carpeta::nueva("falla");
        let (m, r) = guardar(
            false,
            || c.escribir(),
            |_| Err(Error::other("sin tarjeta")),
            || c.nombrar(),
        );
        assert!(r.is_err());
        assert_eq!(m.espera, Espera::No);
        assert_eq!(c.partida(), b"la de antes");
        // El mismo guardado, cuando la tarjeta responde.
        let (m, r) = guardar(false, || c.escribir(), File::sync_all, || c.nombrar());
        assert!(r.is_ok());
        assert_eq!(m.espera, Espera::Hecha);
        assert_eq!(c.partida(), b"la nueva");
    }

    #[test]
    fn sin_lugar_no_se_espera_ni_se_toca_el_nombre() {
        let c = Carpeta::nueva("lleno");
        let llamadas = Cell::new(0);
        let suma = |r: Result<()>| {
            llamadas.set(llamadas.get() + 1);
            r
        };
        let (_, r) = guardar(
            false,
            || Err(Error::from(ErrorKind::StorageFull)),
            |_| suma(Ok(())),
            || suma(c.nombrar()),
        );
        assert_eq!(r.unwrap_err().kind(), ErrorKind::StorageFull);
        assert_eq!(llamadas.get(), 0);
        assert_eq!(c.partida(), b"la de antes");
    }

    #[test]
    fn donde_no_existe_la_espera_se_guarda_igual_y_se_dice() {
        let c = Carpeta::nueva("sinsoporte");
        let (m, r) = guardar(
            false,
            || c.escribir(),
            |_| Err(Error::from(ErrorKind::Unsupported)),
            || c.nombrar(),
        );
        assert!(r.is_ok());
        assert_eq!(m.espera, Espera::SinSoporte);
        assert_eq!(c.partida(), b"la nueva");
        assert!(
            m.linea("quick.fos", 8, true)
                .contains("el sistema no la tiene")
        );
    }

    #[test]
    fn el_guardado_anterior_no_espera() {
        let c = Carpeta::nueva("rapido");
        let esperas = Cell::new(0);
        let (m, r) = guardar(
            true,
            || c.escribir(),
            |_| {
                esperas.set(1);
                Ok(())
            },
            || c.nombrar(),
        );
        assert!(r.is_ok());
        assert_eq!((m.espera, esperas.get()), (Espera::Apagada, 0));
        assert_eq!(c.partida(), b"la nueva");
    }
}
