//! El modo inmersivo (pedido del 31/12/2026): si está encendido y dónde van sus partidas.
//!
//! Se enciende desde el menú principal (`menu-mods`) y arranca siempre apagado. Encendido, todo lo que el juego, xNVSE
//! y JIP nombran dentro de la carpeta de partidas pasa a su subcarpeta [`CARPETA`]: las normales no se listan, no se
//! cargan y no se pisan. Se hace en la capa de archivos, sin tocar el ajuste `sLocalSavePath`, que podría terminar
//! escrito en el INI del jugador.
//!
//! De la misma manera se separan las partidas por personaje: el 0 es la carpeta de siempre y los demás tienen la suya,
//! `Personaje N`, dentro de las normales o de las inmersivas.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{PoisonError, RwLock};

/// La subcarpeta de las partidas inmersivas.
pub const CARPETA: &str = "Inmersivo";

/// Con lo que empiezan las carpetas de los personajes; sigue el número.
const DE_PERSONAJE: &str = "Personaje ";
pub const ULTIMO_PERSONAJE: u32 = 999;

static ENCENDIDO: AtomicBool = AtomicBool::new(false);
/// El personaje en uso; 0, el de la carpeta de siempre.
static PERSONAJE: AtomicU32 = AtomicU32::new(0);
/// La carpeta de partidas del juego, sin barra final. Vale sólo con [`ENCENDIDO`] o con un [`PERSONAJE`].
static PARTIDAS: RwLock<Vec<u8>> = RwLock::new(Vec::new());

pub fn encendido() -> bool {
    ENCENDIDO.load(Ordering::Acquire)
}

/// Enciende el modo con las partidas en `partidas`, la carpeta entera que arma el juego. `false`, sin encender, si no
/// es una ruta completa: sin saber cuál es, no se podrían separar.
pub fn encender(partidas: &[u8]) -> bool {
    let bien = recordar(partidas);
    if bien {
        ENCENDIDO.store(true, Ordering::Release);
    }
    bien
}

pub fn apagar() {
    ENCENDIDO.store(false, Ordering::Release);
}

fn recordar(partidas: &[u8]) -> bool {
    let carpeta = sin_barra_final(partidas);
    if !matches!(carpeta, [d, b':', b'\\' | b'/', _, ..] if d.is_ascii_alphabetic()) {
        return false;
    }
    *PARTIDAS.write().unwrap_or_else(PoisonError::into_inner) = carpeta.to_vec();
    true
}

pub fn personaje() -> u32 {
    PERSONAJE.load(Ordering::Acquire)
}

/// Pasa a las partidas del personaje `n`, con `partidas` como en [`encender`]. `false`, sin cambiar, si no se puede.
pub fn elegir_personaje(n: u32, partidas: &[u8]) -> bool {
    let bien = n <= ULTIMO_PERSONAJE && recordar(partidas);
    if bien {
        PERSONAJE.store(n, Ordering::Release);
    }
    bien
}

/// La carpeta del personaje `n` dentro de la de su modo; vacía para el 0.
pub fn carpeta_de_personaje(n: u32) -> String {
    if n == 0 {
        String::new()
    } else {
        format!("{DE_PERSONAJE}{n}")
    }
}

/// El número de una carpeta `Personaje N`, sin importar las mayúsculas. Sólo como la escribe
/// [`carpeta_de_personaje`]: ni ceros adelante ni signos.
pub fn personaje_de_carpeta(nombre: &[u8]) -> Option<u32> {
    let (prefijo, numero) = nombre.split_at_checked(DE_PERSONAJE.len())?;
    if !prefijo.eq_ignore_ascii_case(DE_PERSONAJE.as_bytes()) || !matches!(numero.first(), Some(b'1'..=b'9')) {
        return None;
    }
    let n = std::str::from_utf8(numero).ok()?;
    let n: u32 = n.bytes().all(|b| b.is_ascii_digit()).then(|| n.parse().ok())??;
    (n <= ULTIMO_PERSONAJE).then_some(n)
}

/// La ruta que corresponde a `ruta` (completa), si el modo o el personaje la cambian.
pub fn desviar(ruta: &[u8]) -> Option<Vec<u8>> {
    let (inmersivo, n) = (encendido(), personaje());
    if !inmersivo && n == 0 {
        return None;
    }
    desviada(&PARTIDAS.read().unwrap_or_else(PoisonError::into_inner), ruta, inmersivo, n)
}

/// La subcarpeta de las partidas donde va `clave` (una ruta en minúsculas), si no es la de siempre. No depende de lo
/// que esté elegido ahora: la copia a la tarjeta puede hacerse después de cambiarlo.
pub fn aparte(clave: &[u8]) -> Option<PathBuf> {
    let mut partes = clave.rsplit(|&b| es_barra(b)).skip(1);
    let es_inmersiva = |p: Option<&[u8]>| p.is_some_and(|p| p.eq_ignore_ascii_case(CARPETA.as_bytes()));
    let ultima = partes.next()?;
    match personaje_de_carpeta(ultima) {
        Some(n) => {
            let suya = carpeta_de_personaje(n);
            Some(if es_inmersiva(partes.next()) { [CARPETA, &suya].iter().collect() } else { suya.into() })
        }
        None => es_inmersiva(Some(ultima)).then(|| CARPETA.into()),
    }
}

static AVISO: AtomicBool = AtomicBool::new(false);

/// El hilo del mando: se desconectó el mando en plena partida y se puso la pausa.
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

fn desviada(carpeta: &[u8], ruta: &[u8], inmersivo: bool, n: u32) -> Option<Vec<u8>> {
    let resto = adentro(carpeta, ruta)?;
    let primera = resto.split(|&b| es_barra(b)).next().unwrap_or(resto);
    if primera.eq_ignore_ascii_case(CARPETA.as_bytes()) || personaje_de_carpeta(primera).is_some() {
        return None;
    }
    let suya = carpeta_de_personaje(n);
    let mut nueva = carpeta.to_vec();
    for parte in [if inmersivo { CARPETA } else { "" }, &suya] {
        if !parte.is_empty() {
            nueva.push(b'\\');
            nueva.extend(parte.as_bytes());
        }
    }
    nueva.push(b'\\');
    nueva.extend(resto);
    Some(nueva)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const SAVES: &[u8] = br"C:\users\a\Documents\My Games\FalloutNV\Saves";

    fn de(ruta: &[u8]) -> Option<String> {
        desviada(SAVES, ruta, true, 0).map(|r| String::from_utf8(r).unwrap())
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
    fn cada_personaje_va_a_la_suya() {
        let en = |inmersivo, n| {
            let r = desviada(SAVES, &[SAVES, br"\a.fos"].concat(), inmersivo, n).unwrap();
            String::from_utf8(r[SAVES.len()..].to_vec()).unwrap()
        };
        assert_eq!(en(false, 2), r"\Personaje 2\a.fos");
        assert_eq!(en(true, 13), r"\Inmersivo\Personaje 13\a.fos");
        for ya in [br"\personaje 2\a.fos".as_slice(), br"\Inmersivo\Personaje 2\a.fos", br"\Personaje 7"] {
            assert_eq!(desviada(SAVES, &[SAVES, ya].concat(), true, 3), None);
        }
    }

    #[test]
    fn se_reconoce_la_copia_aparte() {
        for (clave, donde) in [
            (br"c:\x\saves\inmersivo\quicksave.fos".as_slice(), Some("Inmersivo")),
            (br"c:\x\saves\personaje 2\quicksave.fos", Some("Personaje 2")),
            (br"c:\x\saves\inmersivo\personaje 31\quicksave.fos", Some("Inmersivo/Personaje 31")),
            (br"c:\x\saves\quicksave.fos", None),
            (br"c:\x\saves\inmersivo.fos", None),
            (br"c:\x\saves\personaje 02\a.fos", None),
            (br"c:\x\saves\personaje +2\a.fos", None),
            (br"c:\x\saves\personaje 1000\a.fos", None),
            (br"c:\x\saves\personaje \a.fos", None),
            (b"inmersivo", None),
            (b"", None),
        ] {
            assert_eq!(aparte(clave), donde.map(PathBuf::from), "{}", String::from_utf8_lossy(clave));
        }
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
        assert!(aparte(&una).is_some() && desviar(&una).is_none());
        apagar();
        assert_eq!(desviar(&partida), None);

        assert!(!elegir_personaje(2, b"Saves") && !elegir_personaje(ULTIMO_PERSONAJE + 1, SAVES));
        assert_eq!(personaje(), 0);
        assert!(elegir_personaje(2, SAVES));
        assert_eq!(aparte(&desviar(&partida).unwrap()), Some("Personaje 2".into()));
        assert!(elegir_personaje(0, SAVES));
        assert_eq!(desviar(&partida), None);
    }
}
