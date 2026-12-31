//! b285: los ajustes del port en `log.txt`: todos al arrancar y, después, cada cambio que el panel guarda.
use std::collections::BTreeMap;
use std::path::Path;

/// Las claves de un INI en orden, con su sección. La primera de cada nombre es la que vale, como en el juego.
fn claves(text: &str) -> Vec<(String, String, String)> {
    let mut seccion = String::new();
    let mut lista = Vec::new();
    for linea in text.lines() {
        let linea = linea.trim_start_matches('\u{feff}').trim();
        if linea.is_empty() || linea.starts_with([';', '#']) {
            continue;
        }
        if let Some(nombre) = linea.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            seccion = nombre.trim().to_string();
            continue;
        }
        // Los archivos de una palabra (`vibracion.txt`) y las listas (`experimentos.txt`): la línea es la clave.
        let (clave, valor) = linea.split_once('=').unwrap_or((linea, ""));
        lista.push((seccion.clone(), clave.trim().to_string(), valor.trim().trim_matches('"').to_string()));
    }
    lista
}

fn junta(clave: &str, valor: &str) -> String {
    if valor.is_empty() { clave.to_string() } else { format!("{clave}={valor}") }
}

/// Una línea por sección con todo lo que dice `text`. `solo` deja las secciones que empiezan así («» es todas).
pub(super) fn todo(archivo: &str, text: &str, solo: &str) -> Vec<String> {
    let mut lineas: Vec<(String, String)> = Vec::new();
    for (seccion, clave, valor) in claves(text) {
        if !seccion.starts_with(solo) {
            continue;
        }
        let dato = junta(&clave, &valor);
        match lineas.last_mut() {
            Some((ultima, linea)) if *ultima == seccion => {
                linea.push_str(", ");
                linea.push_str(&dato);
            }
            _ => lineas.push((seccion, dato)),
        }
    }
    if lineas.is_empty() {
        return vec![format!("[ajustes] {archivo}: sin nada elegido")];
    }
    lineas
        .into_iter()
        .map(|(seccion, linea)| match seccion.as_str() {
            "" => format!("[ajustes] {archivo}: {linea}"),
            s => format!("[ajustes] {archivo} [{s}]: {linea}"),
        })
        .collect()
}

/// Una línea por clave que cambió, apareció o se fue entre los dos textos.
pub(super) fn cambios(archivo: &str, antes: &str, despues: &str) -> Vec<String> {
    let mapa = |text: &str| {
        let mut m = BTreeMap::new();
        for (seccion, clave, valor) in claves(text) {
            m.entry((seccion.to_ascii_lowercase(), clave.to_ascii_lowercase())).or_insert((seccion, clave, valor));
        }
        m
    };
    let (antes, despues) = (mapa(antes), mapa(despues));
    let nombre = |seccion: &str, clave: &str| match seccion {
        "" => clave.to_string(),
        s => format!("[{s}] {clave}"),
    };
    let mut lineas = Vec::new();
    for (id, (seccion, clave, valor)) in &antes {
        match despues.get(id) {
            None => lineas.push(format!("[ajustes] cambio en {archivo}: {} quitado (era {valor:?})", nombre(seccion, clave))),
            Some((_, _, nuevo)) if nuevo != valor => {
                lineas.push(format!("[ajustes] cambio en {archivo}: {} {valor} -> {nuevo}", nombre(seccion, clave)));
            }
            Some(_) => {}
        }
    }
    for (id, (seccion, clave, valor)) in &despues {
        if !antes.contains_key(id) {
            lineas.push(format!("[ajustes] cambio en {archivo}: {} puesto", nombre(seccion, &junta(clave, valor))));
        }
    }
    lineas
}

/// El nombre del archivo, sin la carpeta. `debug.txt` no es un ajuste: es la lista de comandos de la pestaña depuración.
pub(super) fn nombre(path: &Path) -> Option<&str> {
    path.file_name().and_then(|n| n.to_str()).filter(|n| *n != "debug.txt")
}

#[cfg(test)]
mod tests {
    use super::*;

    const INI: &str = "\u{feff}; nota\r\n[Display]\r\niSize W=1280\r\n[nv-rs Display]\r\niFrameLimit=30\r\nbSunShadows=0\r\n\
        [nv-rs General]\r\nsProfile=\"30 FPS Stock Clocks\"\r\niframelimit=9\r\n";

    #[test]
    fn todo_junta_por_seccion() {
        assert_eq!(
            todo("a.ini", INI, "nv-rs"),
            [
                "[ajustes] a.ini [nv-rs Display]: iFrameLimit=30, bSunShadows=0",
                "[ajustes] a.ini [nv-rs General]: sProfile=30 FPS Stock Clocks, iframelimit=9",
            ]
        );
        assert_eq!(todo("a.ini", INI, "").len(), 3);
        assert_eq!(todo("vibracion.txt", "media\n", ""), ["[ajustes] vibracion.txt: media"]);
        assert_eq!(todo("controles.txt", "", ""), ["[ajustes] controles.txt: sin nada elegido"]);
    }

    #[test]
    fn cambios_solo_lo_distinto() {
        assert!(cambios("a.ini", INI, INI).is_empty());
        // Otro final de línea u otro orden no es un cambio.
        assert!(cambios("a.ini", INI, &INI.replace("\r\n", "\n")).is_empty());
        let nuevo = INI.replace("iFrameLimit=30", "iFrameLimit=60").replace("bSunShadows=0", "bUncap=1");
        assert_eq!(
            cambios("a.ini", INI, &nuevo),
            [
                "[ajustes] cambio en a.ini: [nv-rs Display] bSunShadows quitado (era \"0\")",
                "[ajustes] cambio en a.ini: [nv-rs Display] iFrameLimit 30 -> 60",
                "[ajustes] cambio en a.ini: [nv-rs Display] bUncap=1 puesto",
            ]
        );
    }

    #[test]
    fn la_primera_clave_repetida_es_la_que_vale() {
        assert!(cambios("a", "[A]\nx=1\nX=2\n", "[a]\nx=1\nx=3\n").is_empty());
    }

    #[test]
    fn los_comandos_de_depuracion_no_van() {
        assert_eq!(nombre(Path::new("/a/debug.txt")), None);
        assert_eq!(nombre(Path::new("/a/settings.ini")), Some("settings.ini"));
    }
}
