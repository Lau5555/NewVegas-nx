//! En qué idioma está un maestro del juego, por las palabras de sus diálogos: los archivos de todos
//! los idiomas se llaman igual.

use std::io::{Read, Seek, SeekFrom};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lengua {
    Ingles,
    Espanol,
    Frances,
    Italiano,
    Aleman,
}

impl Lengua {
    /// Los idiomas en que salió el juego.
    pub const TODAS: [Lengua; 5] =
        [Lengua::Ingles, Lengua::Espanol, Lengua::Frances, Lengua::Italiano, Lengua::Aleman];

    /// Como se llama a sí misma.
    pub fn nombre(self) -> &'static str {
        match self {
            Lengua::Ingles => "English",
            Lengua::Espanol => "Español",
            Lengua::Frances => "Français",
            Lengua::Italiano => "Italiano",
            Lengua::Aleman => "Deutsch",
        }
    }
}

/// Palabras muy comunes que las otras cuatro no usan.
const PALABRAS: [(Lengua, &[&str]); 5] = [
    (Lengua::Ingles, &["the", "you", "and", "of", "this", "that", "what", "have", "with"]),
    (Lengua::Espanol, &["los", "las", "el", "pero", "esto", "por", "muy", "para", "eso"]),
    (Lengua::Frances, &["les", "vous", "est", "et", "pas", "des", "pour", "dans", "une"]),
    (Lengua::Italiano, &["che", "di", "il", "sono", "gli", "della", "questo", "ma", "è"]),
    (Lengua::Aleman, &["und", "ich", "der", "das", "nicht", "sie", "ist", "ein", "wir"]),
];

const MUESTRA: u64 = 1 << 20;

/// La lengua de `maestro`; `None` si no es ninguna de las cinco o no se puede leer.
pub fn lengua(mut maestro: impl Read + Seek) -> Option<Lengua> {
    let muestra = dialogos(&mut maestro)?;
    let mut puntos = [0u32; PALABRAS.len()];
    for palabra in muestra.split(|&b| !(b.is_ascii_alphabetic() || b >= 0xc0)) {
        if palabra.len() > 8 {
            continue;
        }
        let palabra: String = palabra.iter().map(|&b| char::from(b).to_ascii_lowercase()).collect();
        for (p, (_, suyas)) in puntos.iter_mut().zip(PALABRAS) {
            *p += u32::from(suyas.contains(&palabra.as_str()));
        }
    }
    let mejor = (0..puntos.len()).max_by_key(|&i| puntos[i])?;
    let segundo = (0..puntos.len()).filter(|&i| i != mejor).map(|i| puntos[i]).max()?;
    // Uno desconocido (polaco, ruso) no gana por unas pocas palabras sueltas.
    (puntos[mejor] >= 100 && puntos[mejor] >= 3 * segundo).then_some(PALABRAS[mejor].0)
}

/// El principio del grupo de los diálogos.
fn dialogos(maestro: &mut (impl Read + Seek)) -> Option<Vec<u8>> {
    let mut en = 0u64;
    loop {
        let mut c = [0u8; 24];
        maestro.seek(SeekFrom::Start(en)).ok()?;
        maestro.read_exact(&mut c).ok()?;
        let largo = u64::from(u32::from_le_bytes([c[4], c[5], c[6], c[7]]));
        if &c[..4] != b"GRUP" {
            en += 24 + largo;
        } else if &c[8..12] == b"DIAL" {
            let mut muestra = Vec::new();
            maestro.take(largo.min(MUESTRA)).read_to_end(&mut muestra).ok()?;
            return Some(muestra);
        } else {
            en += largo.max(24);
        }
    }
}
