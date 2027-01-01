//! Los videos que ya se vieron, para «Saltear videos ya vistos». Se anotan siempre; saltearlos es la opción.
use crate::comodidad::{puesta, Opcion};
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, PoisonError};

/// Dónde se guardan, en la carpeta del port.
pub const ARCHIVO: &str = "videos-vistos.txt";
/// Más que los que trae el juego con sus cuatro agregados.
const TOPE: usize = 200;

static VISTOS: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
static CAMBIO: AtomicBool = AtomicBool::new(false);

/// El nombre del archivo, sin la carpeta y en minúsculas.
fn nombre(ruta: &[u8]) -> Option<String> {
    let solo = ruta.rsplit(|&c| c == b'\\' || c == b'/').next()?.trim_ascii();
    let bien = !solo.is_empty() && solo.len() <= 64 && solo.iter().all(|c| matches!(c, 0x20..=0x7e));
    bien.then(|| String::from_utf8_lossy(solo).to_ascii_lowercase())
}

pub fn leer(texto: &str) {
    let mut vistos = VISTOS.lock().unwrap_or_else(PoisonError::into_inner);
    for n in texto.lines().filter_map(|l| nombre(l.as_bytes())) {
        if vistos.len() < TOPE {
            vistos.insert(n);
        }
    }
}

pub fn anotar(ruta: &[u8]) {
    let Some(n) = nombre(ruta) else { return };
    let mut vistos = VISTOS.lock().unwrap_or_else(PoisonError::into_inner);
    if vistos.len() < TOPE && vistos.insert(n) {
        CAMBIO.store(true, Relaxed);
    }
}

pub fn saltear(ruta: &[u8]) -> bool {
    puesta(Opcion::SaltearVistos)
        && nombre(ruta)
            .map_or(false, |n| VISTOS.lock().unwrap_or_else(PoisonError::into_inner).contains(&n))
}

/// Lo que hay que escribir, si se vio alguno nuevo desde la vez anterior.
pub fn por_guardar() -> Option<String> {
    if !CAMBIO.swap(false, Relaxed) {
        return None;
    }
    let vistos = VISTOS.lock().unwrap_or_else(PoisonError::into_inner);
    Some(vistos.iter().map(|n| format!("{n}\n")).collect())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::comodidad::{de_fabrica, elegir, una_sola};

    #[test]
    fn saltea_solo_lo_visto_y_con_la_opcion() {
        let _solo = una_sola();
        de_fabrica();
        leer("uno.bik\r\n\r\n");
        assert_eq!(por_guardar(), None, "lo leído ya está guardado");
        anotar(b"Data\\Video\\FNVIntro.bik");
        anotar(b"");
        assert_eq!(por_guardar().as_deref(), Some("fnvintro.bik\nuno.bik\n"));
        anotar(b"fnvintro.BIK");
        assert_eq!(por_guardar(), None);
        assert!(!saltear(b"fnvintro.bik"), "apagada");
        elegir(Opcion::SaltearVistos as usize, 1);
        assert!(saltear(b"video/FNVINTRO.bik") && saltear(b"uno.bik") && !saltear(b"dos.bik"));
        de_fabrica();
    }
}
