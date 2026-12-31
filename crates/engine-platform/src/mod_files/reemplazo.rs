//! b287: reemplazar un archivo de los mods en la SD. Horizon no renombra sobre un archivo que ya existe, así que el
//! anterior se aparta hasta que el nuevo tiene su nombre. Un corte en el medio lo arregla [`recuperar`] al arrancar.
//! Es la misma forma de guardar que usan las partidas (`host::save_out`).

use std::path::{Path, PathBuf};

/// La terminación del archivo apartado: propia, para no tomar por uno de éstos nada del jugador.
const APARTADO: &str = ".nvsw-old";

fn nombre_apartado(destino: &Path) -> PathBuf {
    let mut nombre = destino.as_os_str().to_owned();
    nombre.push(APARTADO);
    PathBuf::from(nombre)
}

/// `nuevo`, ya completo, toma el nombre `destino`. Si falla, el anterior vuelve a su lugar.
pub(super) fn poner(nuevo: &Path, destino: &Path) -> std::io::Result<()> {
    if std::fs::metadata(destino).is_err() {
        return std::fs::rename(nuevo, destino);
    }
    let apartado = nombre_apartado(destino);
    if std::fs::metadata(&apartado).is_ok() {
        std::fs::remove_file(&apartado)?;
    }
    std::fs::rename(destino, &apartado)?;
    if let Err(error) = std::fs::rename(nuevo, destino) {
        let _ = std::fs::rename(&apartado, destino);
        return Err(error);
    }
    let _ = std::fs::remove_file(&apartado);
    Ok(())
}

/// Al arrancar, en `carpeta` y las de adentro: lo apartado vuelve a su nombre si el nuevo no llegó a tomarlo, y se
/// borra si llegó. Devuelve cuántos volvieron.
pub(super) fn recuperar(carpeta: &Path) -> usize {
    let Ok(entradas) = std::fs::read_dir(carpeta) else {
        return 0;
    };
    // La lista entera antes de tocar nada: no se renombra en una carpeta que se está leyendo.
    let entradas: Vec<_> = entradas.flatten().collect();
    let mut vueltos = 0;
    for entrada in entradas {
        let camino = entrada.path();
        if entrada.file_type().is_ok_and(|tipo| tipo.is_dir()) {
            vueltos += recuperar(&camino);
            continue;
        }
        let nombre = entrada.file_name().to_string_lossy().into_owned();
        let Some(propio) = nombre.strip_suffix(APARTADO).filter(|propio| !propio.is_empty()) else {
            continue;
        };
        let destino = carpeta.join(propio);
        if std::fs::metadata(&destino).is_ok() {
            let _ = std::fs::remove_file(&camino);
        } else if std::fs::rename(&camino, &destino).is_ok() {
            vueltos += 1;
        }
    }
    vueltos
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Prueba(PathBuf);
    impl Prueba {
        fn nueva(nombre: &str) -> Self {
            let carpeta = std::env::temp_dir().join(format!("nv-reemplazo-{nombre}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&carpeta);
            std::fs::create_dir_all(carpeta.join("Config")).unwrap();
            Prueba(carpeta)
        }
    }
    impl Drop for Prueba {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn el_nuevo_toma_el_lugar_del_anterior_y_no_queda_nada_mas() {
        let p = Prueba::nueva("poner");
        let (nuevo, destino) = (p.0.join("a.ini.part"), p.0.join("a.ini"));
        for texto in ["uno", "dos", "tres"] {
            std::fs::write(&nuevo, texto).unwrap();
            poner(&nuevo, &destino).unwrap();
            assert_eq!(std::fs::read_to_string(&destino).unwrap(), texto);
        }
        assert!(!nuevo.exists() && !nombre_apartado(&destino).exists());
    }

    #[test]
    fn si_falta_el_nuevo_el_anterior_queda_como_estaba() {
        let p = Prueba::nueva("falla");
        let destino = p.0.join("a.ini");
        std::fs::write(&destino, "uno").unwrap();
        assert!(poner(&p.0.join("no-esta"), &destino).is_err());
        assert_eq!(std::fs::read_to_string(&destino).unwrap(), "uno");
    }

    #[test]
    fn un_corte_en_el_medio_se_recupera_al_arrancar() {
        let p = Prueba::nueva("corte");
        let (cortado, terminado) = (p.0.join("Config/a.ini"), p.0.join("b.ini"));
        std::fs::write(nombre_apartado(&cortado), "viejo").unwrap();
        std::fs::write(nombre_apartado(&terminado), "viejo").unwrap();
        std::fs::write(&terminado, "nuevo").unwrap();
        assert_eq!(recuperar(&p.0), 1);
        assert_eq!(std::fs::read_to_string(&cortado).unwrap(), "viejo");
        assert_eq!(std::fs::read_to_string(&terminado).unwrap(), "nuevo");
        assert!(!nombre_apartado(&terminado).exists());
    }
}
