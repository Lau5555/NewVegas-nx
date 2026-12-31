//! El modo inmersivo (pedido del 31/12/2026): si está encendido y dónde van sus partidas.
//!
//! Se enciende desde el menú principal (`menu-mods`) y arranca siempre apagado. Encendido, todo lo que el juego, xNVSE
//! y JIP nombran dentro de la carpeta de partidas pasa a su subcarpeta [`CARPETA`]: las normales no se listan, no se
//! cargan y no se pisan. Se hace en la capa de archivos, sin tocar el ajuste `sLocalSavePath`, que podría terminar
//! escrito en el INI del jugador.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{PoisonError, RwLock};

/// La subcarpeta de las partidas inmersivas.
pub const CARPETA: &str = "Inmersivo";

static ENCENDIDO: AtomicBool = AtomicBool::new(false);
/// La carpeta de partidas del juego, sin barra final. Vale sólo con [`ENCENDIDO`].
static PARTIDAS: RwLock<Vec<u8>> = RwLock::new(Vec::new());

pub fn encendido() -> bool {
    ENCENDIDO.load(Ordering::Acquire)
}

/// Enciende el modo con las partidas en `partidas`, la carpeta entera que arma el juego. `false`, sin encender, si no
/// es una ruta completa: sin saber cuál es, no se podrían separar.
pub fn encender(partidas: &[u8]) -> bool {
    let carpeta = sin_barra_final(partidas);
    if !matches!(carpeta, [d, b':', b'\\' | b'/', _, ..] if d.is_ascii_alphabetic()) {
        return false;
    }
    *PARTIDAS.write().unwrap_or_else(PoisonError::into_inner) = carpeta.to_vec();
    ENCENDIDO.store(true, Ordering::Release);
    true
}

pub fn apagar() {
    ENCENDIDO.store(false, Ordering::Release);
}

/// La ruta que corresponde a `ruta` (completa), si el modo la cambia.
pub fn desviar(ruta: &[u8]) -> Option<Vec<u8>> {
    if !encendido() {
        return None;
    }
    desviada(&PARTIDAS.read().unwrap_or_else(PoisonError::into_inner), ruta)
}

/// Si `clave` (una ruta en minúsculas) es de un archivo de [`CARPETA`]. No depende de si el modo sigue encendido: la
/// copia a la tarjeta puede hacerse después de apagarlo.
pub fn es_aparte(clave: &[u8]) -> bool {
    let mut partes = clave.rsplit(|&b| es_barra(b));
    partes.next();
    partes.next().is_some_and(|p| p.eq_ignore_ascii_case(CARPETA.as_bytes()))
}

static AVISO: AtomicBool = AtomicBool::new(false);

/// El hilo del mando: se soltó un Joy-Con en plena partida y se puso la pausa.
pub fn pedir_aviso() {
    AVISO.store(true, Ordering::Release);
}

/// El menú: si hay que avisarlo. Una vez por pedido.
pub fn tomar_aviso() -> bool {
    AVISO.load(Ordering::Relaxed) && AVISO.swap(false, Ordering::AcqRel)
}

fn es_barra(b: u8) -> bool {
    matches!(b, b'\\' | b'/')
}

fn sin_barra_final(ruta: &[u8]) -> &[u8] {
    let fin = ruta.iter().rposition(|&b| !es_barra(b)).map_or(0, |i| i + 1);
    &ruta[..fin]
}

/// Lo que queda de `ruta` después de `carpeta`, comparando como el juego: sin mayúsculas y con las barras repetidas como
/// una. `None` si no está adentro o si es la carpeta misma.
fn adentro<'a>(carpeta: &[u8], ruta: &'a [u8]) -> Option<&'a [u8]> {
    let (mut c, mut r) = (carpeta, ruta);
    while let Some((&a, resto)) = c.split_first() {
        let (&b, sigue) = r.split_first()?;
        if es_barra(a) {
            if !es_barra(b) {
                return None;
            }
            c = &c[c.iter().position(|&x| !es_barra(x)).unwrap_or(c.len())..];
            r = &r[r.iter().position(|&x| !es_barra(x)).unwrap_or(r.len())..];
        } else if a.eq_ignore_ascii_case(&b) {
            (c, r) = (resto, sigue);
        } else {
            return None;
        }
    }
    if !es_barra(*r.first()?) {
        return None;
    }
    let desde = r.iter().position(|&x| !es_barra(x))?;
    Some(&r[desde..])
}

fn desviada(carpeta: &[u8], ruta: &[u8]) -> Option<Vec<u8>> {
    let resto = adentro(carpeta, ruta)?;
    let primera = resto.split(|&b| es_barra(b)).next().unwrap_or(resto);
    if primera.eq_ignore_ascii_case(CARPETA.as_bytes()) {
        return None;
    }
    Some([carpeta, b"\\", CARPETA.as_bytes(), b"\\", resto].concat())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const SAVES: &[u8] = br"C:\users\a\Documents\My Games\FalloutNV\Saves";

    fn de(ruta: &[u8]) -> Option<String> {
        desviada(SAVES, ruta).map(|r| String::from_utf8(r).unwrap())
    }

    #[test]
    fn todo_lo_de_la_carpeta_va_a_la_aparte() {
        let en = |n: &str| Some(format!(r"{}\Inmersivo\{n}", std::str::from_utf8(SAVES).unwrap()));
        for (ruta, nombre) in [
            (r"C:\users\a\Documents\My Games\FalloutNV\Saves\quicksave.fos", "quicksave.fos"),
            (r"c:\USERS\a\documents\my games\falloutnv\SAVES\Save 1.nvse", "Save 1.nvse"),
            (r"C:\users\a\Documents\My Games\FalloutNV\Saves\\*.fos", "*.fos"),
            (r"C:\users\a\Documents\My Games\FalloutNV\\Saves/autosave.fos", "autosave.fos"),
        ] {
            assert_eq!(de(ruta.as_bytes()), en(nombre), "{ruta}");
        }
    }

    #[test]
    fn lo_de_afuera_y_lo_ya_desviado_quedan_igual() {
        for ruta in [
            r"C:\users\a\Documents\My Games\FalloutNV\Saves",
            r"C:\users\a\Documents\My Games\FalloutNV\Saves\",
            r"C:\users\a\Documents\My Games\FalloutNV\Saves2\a.fos",
            r"C:\users\a\Documents\My Games\FalloutNV\FalloutPrefs.ini",
            r"C:\users\a\Documents\My Games\FalloutNV\Saves\inmersivo\quicksave.fos",
            r"C:\users\a\Documents\My Games\FalloutNV\Saves\Inmersivo",
            r"D:\juego\Data\FalloutNV.esm",
            "",
        ] {
            assert_eq!(de(ruta.as_bytes()), None, "{ruta}");
        }
    }

    #[test]
    fn se_reconoce_la_copia_aparte() {
        assert!(es_aparte(br"c:\x\saves\inmersivo\quicksave.fos"));
        assert!(!es_aparte(br"c:\x\saves\quicksave.fos"));
        assert!(!es_aparte(br"c:\x\saves\inmersivo.fos"));
        assert!(!es_aparte(b"inmersivo"));
    }

    /// La única prueba que toca el estado compartido.
    #[test]
    fn apagado_no_cambia_ninguna_ruta() {
        let partida = [SAVES, br"\a.fos"].concat();
        assert_eq!(desviar(&partida), None);
        assert!(!encender(br"Saves\") && !encender(b"") && !encender(br"C:\"));
        assert!(!encendido());
        assert!(encender(&[SAVES, b"\\"].concat()));
        let una = desviar(&partida).unwrap();
        assert!(es_aparte(&una) && desviar(&una).is_none());
        apagar();
        assert_eq!(desviar(&partida), None);
    }
}
