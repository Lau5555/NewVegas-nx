//! b285: un log por partida jugada, con el día y la hora en el nombre (`log 31.12.26.0927hs.txt`, pedido del
//! 31/12/2026), y la partida guardada que se cargó. El nombre se elige una vez, al arrancar, y no se crean carpetas. Quedan
//! los últimos [`QUEDAN`]: al empezar uno se borra el más viejo, y sólo archivos con ese nombre exacto.

use std::ffi::{CStr, CString};
use std::sync::OnceLock;

const CARPETA: &str = "sdmc:/switch/nv-rs-switch/";
/// Donde se escribe mientras no haya nombre: lo que pase antes de `main`, o si el reloj no contesta.
const SIN_NOMBRE: &CStr = c"sdmc:/switch/nv-rs-switch/log.txt";
/// Cuántos arranques del mismo minuto tienen archivo propio; los demás siguen en el último.
const DEL_MISMO_MINUTO: u32 = 99;

/// Cuántos logs quedan en la tarjeta, contando el de esta partida.
const QUEDAN: usize = 10;

static RUTA: OnceLock<CString> = OnceLock::new();
static ESCRITOR: OnceLock<fn(&str)> = OnceLock::new();

/// El día y la hora de la consola, en su zona horaria.
#[derive(Debug, Clone, Copy)]
pub struct Momento {
    pub anio: u16,
    pub mes: u8,
    pub dia: u8,
    pub hora: u8,
    pub minuto: u8,
}

/// El archivo de esta partida. Sin reservar memoria: lo usa también lo que escribe con la libc.
pub fn ruta() -> &'static CStr {
    RUTA.get().map_or(SIN_NOMBRE, CString::as_c_str)
}

/// [`ruta`], para `std::fs`.
pub fn ruta_str() -> &'static str {
    ruta().to_str().unwrap_or("sdmc:/switch/nv-rs-switch/log.txt")
}

/// Le pone nombre al log de esta partida. Se llama una vez, antes de la primera línea.
pub fn empezar(ahora: Momento) {
    let nombre = elegir(ahora, |n| std::fs::metadata(format!("{CARPETA}{n}")).is_ok());
    if let Ok(ruta) = CString::new(format!("{CARPETA}{nombre}")) {
        let _ = RUTA.set(ruta);
    }
    let Ok(carpeta) = std::fs::read_dir(CARPETA) else { return };
    let todos = carpeta.flatten().filter_map(|a| a.file_name().into_string().ok());
    for viejo in sobran(todos, &nombre) {
        let _ = std::fs::remove_file(format!("{CARPETA}{viejo}"));
    }
}

/// Los que hay que borrar para que queden [`QUEDAN`] con el `actual`: los más viejos, por la fecha del nombre. Lo que no
/// se llama como estos logs no cuenta y no se toca.
fn sobran(nombres: impl Iterator<Item = String>, actual: &str) -> Vec<String> {
    let mut logs: Vec<_> = nombres.filter(|n| n != actual).filter_map(|n| Some((fecha(&n)?, n))).collect();
    logs.sort();
    let cuantos = (logs.len() + 1).saturating_sub(QUEDAN);
    logs.into_iter().take(cuantos).map(|(_, n)| n).collect()
}

/// Año, mes, día y hora con minutos, y el número de orden, de un nombre que haya hecho [`elegir`]; `None` para otro.
fn fecha(nombre: &str) -> Option<([u16; 4], u32)> {
    let resto = nombre.strip_prefix("log ")?.strip_suffix(".txt")?;
    let (cuando, orden) = resto.split_once("hs")?;
    let orden = match orden {
        "" => 1,
        o => o.strip_prefix(" (")?.strip_suffix(')')?.parse().ok()?,
    };
    let mut partes = cuando.split('.');
    let mut dos = |largo: usize| {
        let p = partes.next()?;
        (p.len() == largo && p.bytes().all(|b| b.is_ascii_digit())).then(|| p.parse::<u16>().ok())?
    };
    let (dia, mes, anio, hora) = (dos(2)?, dos(2)?, dos(2)?, dos(4)?);
    if partes.next().is_some() {
        return None;
    }
    let m = Momento { anio, mes: mes as u8, dia: dia as u8, hora: (hora / 100) as u8, minuto: (hora % 100) as u8 };
    // Sólo vale si es exactamente lo que se escribiría.
    (nombre_de(m, orden) == nombre).then_some(([anio, mes, dia, hora], orden))
}

/// `log DD.MM.AA.HHMMhs.txt`, y con ` (2)`, ` (3)`… si ya hay uno de ese minuto.
fn elegir(m: Momento, existe: impl Fn(&str) -> bool) -> String {
    let libre = (1..DEL_MISMO_MINUTO).find(|&n| !existe(&nombre_de(m, n)));
    nombre_de(m, libre.unwrap_or(DEL_MISMO_MINUTO))
}

fn nombre_de(m: Momento, orden: u32) -> String {
    let base = format!("log {:02}.{:02}.{:02}.{:02}{:02}hs", m.dia, m.mes, m.anio % 100, m.hora, m.minuto);
    if orden == 1 {
        format!("{base}.txt")
    } else {
        format!("{base} ({orden}).txt")
    }
}

/// Quién escribe las líneas en el log (`nvhost`). La primera vez es la que vale.
pub fn instalar(escritor: fn(&str)) {
    let _ = ESCRITOR.set(escritor);
}

fn decir(linea: &str) {
    if let Some(escribir) = ESCRITOR.get() {
        escribir(linea);
    }
}

/// Antes de leer la partida `nombre`: si el juego se cierra cargándola, el log ya dice cuál era.
pub fn cargando(nombre: &[u8]) {
    decir(&linea_de_carga("cargando", nombre, crate::inmersivo::encendido(), crate::inmersivo::personaje()));
}

/// Cómo terminó la carga de `nombre`.
pub fn cargada(nombre: &[u8], bien: bool) {
    let que = if bien { "cargada" } else { "NO se pudo cargar" };
    decir(&linea_de_carga(que, nombre, crate::inmersivo::encendido(), crate::inmersivo::personaje()));
}

/// Empieza una partida nueva desde el menú.
pub fn nueva() {
    let donde = de_donde(crate::inmersivo::encendido(), crate::inmersivo::personaje());
    decir(&format!("[partida] nueva ({donde})"));
}

/// El juego guarda los nombres en un byte por letra: se pasan de a uno, sin perder los acentos.
fn linea_de_carga(que: &str, nombre: &[u8], inmersivo: bool, personaje: u32) -> String {
    let nombre: String = nombre.iter().map(|&b| char::from(b)).filter(|c| !c.is_control()).collect();
    let nombre = if nombre.is_empty() { "(sin nombre)" } else { &nombre };
    format!("[partida] {que}: {nombre} ({})", de_donde(inmersivo, personaje))
}

fn de_donde(inmersivo: bool, personaje: u32) -> String {
    let modo = if inmersivo { "inmersiva" } else { "normal" };
    if personaje == 0 {
        modo.to_string()
    } else {
        format!("{modo}, personaje {personaje}")
    }
}

#[cfg(test)]
mod tests {
    use super::{elegir, fecha, linea_de_carga, sobran, Momento, QUEDAN};

    const M: Momento = Momento { anio: 2026, mes: 1, dia: 5, hora: 9, minuto: 7 };

    #[test]
    fn el_nombre_lleva_dia_y_hora() {
        assert_eq!(elegir(M, |_| false), "log 05.01.26.0907hs.txt");
        let m = Momento { anio: 2026, mes: 12, dia: 31, hora: 21, minuto: 40 };
        assert_eq!(elegir(m, |_| false), "log 31.12.26.2140hs.txt");
    }

    #[test]
    fn dos_partidas_del_mismo_minuto_no_comparten_archivo() {
        assert_eq!(elegir(M, |n| !n.contains('(')), "log 05.01.26.0907hs (2).txt");
        assert_eq!(elegir(M, |n| !n.contains("(3)")), "log 05.01.26.0907hs (3).txt");
        // Todos ocupados: sigue en el último, sin quedarse buscando.
        assert_eq!(elegir(M, |_| true), "log 05.01.26.0907hs (99).txt");
    }

    #[test]
    fn quedan_diez_y_se_borran_los_mas_viejos() {
        // Del 1 al 9 de enero y el de hoy: diez, no sobra ninguno.
        let dias = |hasta: u8| (1..=hasta).map(|d| format!("log {d:02}.01.27.2000hs.txt"));
        let hoy = "log 15.01.27.1000hs.txt";
        assert!(sobran(dias(9).chain([hoy.to_string()]), hoy).is_empty());
        // Con uno más se va uno solo, el más viejo: el de diciembre, aunque su día sea mayor.
        let viejo = "log 31.12.26.2359hs.txt".to_string();
        assert_eq!(sobran(dias(9).chain([viejo.clone(), hoy.to_string()]), hoy), [viejo]);
        // El de hoy cuenta aunque todavía no esté en la tarjeta.
        assert_eq!(sobran(dias(10), hoy), ["log 01.01.27.2000hs.txt"]);
        assert_eq!(sobran(dias(12), hoy).len(), 13 - QUEDAN);
        // El de esta partida no se borra ni con el reloj atrasado.
        let atrasado = "log 01.01.20.0000hs.txt";
        assert_eq!(sobran(dias(10).chain([atrasado.to_string()]), atrasado), ["log 01.01.27.2000hs.txt"]);
    }

    #[test]
    fn lo_que_no_es_un_log_de_estos_no_se_toca() {
        for otro in ["log.txt", "perf.txt", "entorno.txt", "log 1.1.27.2000hs.txt", "log 01.01.27.2000hs - copia.txt",
            "log 01.01.27.2000hs (1).txt", "log 01.01.27.2000hs (02).txt", "log 01.01.27.2000hs.txt.bak",
            "log 01.01.27.05.2000hs.txt", "log 01.01.2027.2000hs.txt", "Log 01.01.27.2000hs.txt", "log 01.01.27.+200hs.txt"] {
            assert_eq!(fecha(otro), None, "{otro}");
        }
        assert!(fecha("log 01.01.27.2000hs (2).txt") > fecha("log 01.01.27.2000hs.txt"));
        let ajenos = (0..40).map(|n| format!("notas {n}.txt"));
        assert!(sobran(ajenos, "log 15.01.27.1000hs.txt").is_empty());
    }

    #[test]
    fn la_linea_dice_que_partida_y_de_que_lista() {
        assert_eq!(linea_de_carga("cargada", b"Save 12", false, 0), "[partida] cargada: Save 12 (normal)");
        assert_eq!(
            linea_de_carga("cargando", b"Jos\xe9\n", true, 2),
            "[partida] cargando: José (inmersiva, personaje 2)"
        );
        assert_eq!(linea_de_carga("cargada", b"", false, 0), "[partida] cargada: (sin nombre) (normal)");
    }
}
