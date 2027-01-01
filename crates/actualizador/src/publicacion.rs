//! Qué publicación conviene bajar y qué se cuenta de ella.

use crate::json::Json;

/// Sólo se baja de acá, lo diga quien lo diga.
const ORIGEN: &str = "https://github.com/Lau5555/NewVegas-nx/releases/download/";
/// El nombre exacto del recurso. Las variantes (`nvswitch-b.nro`) son pruebas viejas.
const RECURSO: &str = "nvswitch.nro";
/// Fuera de esto no es nuestro NRO (la b279 pesa 125 MB).
const TAMANOS: std::ops::RangeInclusive<u64> = 10_000_000..=1_000_000_000;

#[derive(Clone, Debug, PartialEq)]
pub struct Publicacion {
    pub version: u32,
    pub url: String,
    pub bytes: u64,
    pub sha256: String,
    pub notas: String,
}

/// La publicación más nueva que `actual` y la que va justo antes, de la lista que da GitHub. `None`
/// si no hay; `Err` si la respuesta no es una lista.
///
/// Se elige por número: las nuestras son «prerelease», y `releases/latest` no las mira.
pub fn elegir(respuesta: &str, actual: u32) -> Result<(Option<Publicacion>, Option<Publicacion>), ()> {
    match Json::leer(respuesta) {
        Some(Json::Lista(todas)) => {
            let sirven = || todas.iter().filter_map(publicacion);
            Ok((
                sirven().filter(|p| p.version > actual).max_by_key(|p| p.version),
                sirven().filter(|p| p.version < actual).max_by_key(|p| p.version),
            ))
        }
        _ => Err(()),
    }
}

/// `None` si le falta algo de lo que hace falta para bajarla y comprobarla.
fn publicacion(j: &Json) -> Option<Publicacion> {
    let version = j.texto("tag_name")?.strip_prefix("switch-b")?;
    if j.campo("draft") == Some(&Json::Otro(Some(true)))
        || !version.bytes().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let version = version.parse().ok()?;
    let recurso = j.campo("assets")?.lista().iter().find(|a| a.texto("name") == Some(RECURSO))?;
    let url = recurso.texto("browser_download_url")?;
    let sha256 = recurso.texto("digest")?.strip_prefix("sha256:")?.to_ascii_lowercase();
    let bytes = recurso.numero("size")? as u64;
    let sirve = url.starts_with(ORIGEN)
        && sha256.len() == 64
        && sha256.bytes().all(|c| c.is_ascii_hexdigit())
        && TAMANOS.contains(&bytes);
    sirve.then(|| Publicacion {
        version,
        url: url.to_owned(),
        bytes,
        sha256,
        notas: j.texto("body").unwrap_or_default().to_owned(),
    })
}

/// Las novedades en inglés, como el menú, en renglones de hasta `ancho` letras y sin las marcas de
/// Markdown. Si el texto no trae la parte en inglés, va entero.
pub fn novedades(notas: &str, ancho: usize, maximo: usize) -> Vec<String> {
    let parte = |texto: &str, marca: &str, titulo: &str| -> Option<String> {
        let mut dentro = false;
        let mut v = String::new();
        for l in texto.lines() {
            if let Some(t) = l.strip_prefix(marca) {
                if dentro {
                    break;
                }
                dentro = t.to_lowercase().contains(titulo);
            } else if dentro && l.trim() != "---" {
                v.push_str(l);
                v.push('\n');
            }
        }
        (!v.trim().is_empty()).then_some(v)
    };
    let ingles = parte(notas, "## ", "english").unwrap_or_else(|| notas.to_owned());
    let texto = parte(&ingles, "### ", "new").unwrap_or(ingles);

    let mut renglones: Vec<String> = Vec::new();
    let mut codigo = false;
    for l in texto.lines() {
        let l = l.trim();
        if l.starts_with("```") {
            codigo = !codigo;
            continue;
        }
        if codigo || l.is_empty() || l == "---" {
            continue;
        }
        let (sangria, l) = match l.strip_prefix("- ").or_else(|| l.strip_prefix("* ")) {
            Some(l) => ("- ", l),
            None => ("", l.trim_start_matches('#').trim_start()),
        };
        let mut renglon = sangria.to_owned();
        let mut vacio = true;
        for palabra in sin_marcas(l).split_whitespace() {
            if !vacio && renglon.chars().count() + 1 + palabra.chars().count() > ancho {
                renglones.push(std::mem::take(&mut renglon));
                renglon.push_str(if sangria.is_empty() { "" } else { "  " });
                vacio = true;
            }
            if !vacio {
                renglon.push(' ');
            }
            renglon.push_str(palabra);
            vacio = false;
        }
        if !vacio {
            renglones.push(renglon);
        }
    }
    if renglones.len() > maximo {
        renglones.truncate(maximo.saturating_sub(1));
        renglones.push("...".to_owned());
    }
    renglones
}

/// Sin `**`, sin comillas de código y con el texto de los enlaces en lugar de su dirección.
fn sin_marcas(l: &str) -> String {
    let mut v = String::new();
    let mut resto = l;
    while let Some(i) = resto.find("](") {
        let Some(fin) = resto[i..].find(')') else { break };
        v.push_str(&resto[..i].replacen('[', "", 1));
        resto = &resto[i + fin + 1..];
    }
    v.push_str(resto);
    v.replace("**", "").replace('`', "")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn una(tag: &str, nombre: &str, url: &str, digest: &str, size: u64, draft: bool) -> String {
        format!(
            r##"{{"tag_name":"{tag}","draft":{draft},"prerelease":true,"body":"x","assets":[
            {{"name":"entorno.txt","size":214,"digest":"sha256:aa","browser_download_url":"{ORIGEN}e"}},
            {{"name":"{nombre}","size":{size},"digest":"{digest}","browser_download_url":"{url}"}}]}}"##
        )
    }

    fn buena(tag: &str) -> String {
        let sha = format!("sha256:{}", "Ab".repeat(32));
        una(tag, RECURSO, &format!("{ORIGEN}{tag}/{RECURSO}"), &sha, 125_502_442, false)
    }

    #[test]
    fn toma_la_mas_alta_aunque_no_venga_primera() {
        let lista = format!("[{},{},{}]", buena("switch-b279"), buena("switch-b1000"), buena("switch-b281"));
        let p = elegir(&lista, 280).unwrap().0.unwrap();
        assert_eq!((p.version, p.bytes), (1000, 125_502_442));
        assert_eq!(p.sha256, "ab".repeat(32));
        assert!(p.url.ends_with("switch-b1000/nvswitch.nro"));
    }

    #[test]
    fn nunca_baja_de_version_ni_repite_la_misma() {
        let lista = format!("[{},{}]", buena("switch-b279"), buena("switch-b280"));
        let (nueva, atras) = elegir(&lista, 280).unwrap();
        assert_eq!((nueva, atras.map(|p| p.version)), (None, Some(279)));
        assert_eq!(elegir("[]", 280), Ok((None, None)));
    }

    #[test]
    fn descarta_lo_que_no_se_puede_comprobar_o_no_es_nuestro() {
        let sha = format!("sha256:{}", "ab".repeat(32));
        let url = format!("{ORIGEN}switch-b300/{RECURSO}");
        let n = 125_502_442;
        let malas = [
            una("switch-b-2026-12-08", RECURSO, &url, &sha, n, false),
            una("switch-b", RECURSO, &url, &sha, n, false),
            una("deko3d-libs", RECURSO, &url, &sha, n, false),
            una("switch-b300", "nvswitch-b.nro", &url, &sha, n, false),
            una("switch-b300", RECURSO, "https://example.com/nvswitch.nro", &sha, n, false),
            una("switch-b300", RECURSO, &url, "sha256:abcd", n, false),
            una("switch-b300", RECURSO, &url, "md5:00", n, false),
            una("switch-b300", RECURSO, &url, &sha, 12, false),
            una("switch-b300", RECURSO, &url, &sha, n, true),
            r#"{"tag_name":"switch-b300","assets":null}"#.to_owned(),
        ];
        for m in malas {
            assert_eq!(elegir(&format!("[{m}]"), 1), Ok((None, None)), "{m}");
        }
    }

    #[test]
    fn una_respuesta_que_no_es_la_lista_es_un_error() {
        assert_eq!(elegir(r#"{"message":"API rate limit exceeded"}"#, 1), Err(()));
        assert_eq!(elegir("<html>", 1), Err(()));
    }

    const NOTAS: &str = "## Español · Prueba\n### Qué cambió\n- Uno\n\n---\n\n## English · Test\nBack up `a`.\n\
        ### Settings\n```ini\nX=1\n```\n### What's new since b269\n- **Memory.** The data for the GPU uses a \
        fixed pool, see [the notes](https://x.y/z).\n- Icon\n### Known issues\n- Bad\n";

    #[test]
    fn las_novedades_salen_en_ingles_y_sin_marcas() {
        assert_eq!(
            novedades(NOTAS, 30, 60),
            ["- Memory. The data for the GPU", "  uses a fixed pool, see the", "  notes.", "- Icon"]
        );
        assert_eq!(novedades(NOTAS, 30, 2), ["- Memory. The data for the GPU", "..."]);
        assert_eq!(novedades("Hola **mundo**\n```\nx\n```\n", 38, 60), ["Hola mundo"]);
        assert!(novedades("", 38, 60).is_empty());
    }
}
