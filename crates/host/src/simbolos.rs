//! b275: los botones que no son letras, dibujados como en la Switch (L, R, ZL, ZR, + y −, y las
//! palancas apretadas). Los dibujos son propios; de los archivos del juego sólo sale en qué celda
//! del atlas va cada uno (`interfaceshared.tai`). Todo en memoria: no se escribe ningún archivo.

/// Lado de un ícono y bytes que ocupa en DXT5 (16 por bloque de 4x4).
const LADO: usize = 64;
pub const BYTES: usize = LADO * LADO;
/// Encabezado de un DDS.
const DDS: usize = 128;

#[derive(Clone, Copy)]
enum Forma {
    Lado(&'static str, bool),
    Gatillo(&'static str, bool),
    Palanca(&'static str),
    Mas,
    Menos,
}

/// Nombre del ícono del juego (sin `general_button_`) y su dibujo.
const FORMAS: [(&str, Forma); 8] = [
    ("lb", Forma::Lado("L", false)),
    ("rb", Forma::Lado("R", true)),
    ("lt", Forma::Gatillo("ZL", false)),
    ("rt", Forma::Gatillo("ZR", true)),
    ("ls", Forma::Palanca("L")),
    ("rs", Forma::Palanca("R")),
    ("start", Forma::Mas),
    ("back", Forma::Menos),
];

/// Los mismos nombres, para buscar los archivos sueltos.
pub const NOMBRES: [&str; 8] = ["lb", "rb", "lt", "rt", "ls", "rs", "start", "back"];

type Punto = (f32, f32);

/// Distancia de `p` al tramo `a`-`b`.
fn tramo(p: Punto, a: Punto, b: Punto) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let (px, py) = (p.0 - a.0, p.1 - a.1);
    let t = ((px * dx + py * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (px - t * dx).hypot(py - t * dy)
}

/// Distancia al borde (negativa adentro) de una caja con la esquina de arriba a la izquierda, o a la
/// derecha, muy redondeada.
fn caja(p: Punto, centro: Punto, medio: Punto, radio: f32, derecha: bool) -> f32 {
    let (mut x, y) = (p.0 - centro.0, p.1 - centro.1);
    if derecha {
        x = -x;
    }
    let r = if x < 0.0 && y < 0.0 { radio } else { 4.0 };
    let (qx, qy) = (x.abs() - medio.0 + r, y.abs() - medio.1 + r);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

/// Distancia a los trazos de una letra de 9 x 13 con el centro en `centro`.
fn letra(p: Punto, c: char, centro: Punto) -> f32 {
    let q = (p.0 - centro.0, p.1 - centro.1);
    let tramos: &[(Punto, Punto)] = match c {
        'L' => &[((-3.5, -5.5), (-3.5, 5.5)), ((-3.5, 5.5), (3.5, 5.5))],
        'Z' => &[
            ((-3.5, -5.5), (3.5, -5.5)),
            ((3.5, -5.5), (-3.5, 5.5)),
            ((-3.5, 5.5), (3.5, 5.5)),
        ],
        _ => &[
            ((-3.5, -5.5), (-3.5, 5.5)),
            ((-3.5, -5.5), (1.0, -5.5)),
            ((1.0, -5.5), (3.3, -3.6)),
            ((3.3, -3.6), (3.3, -1.8)),
            ((3.3, -1.8), (1.0, 0.3)),
            ((1.0, 0.3), (-3.5, 0.3)),
            ((0.4, 0.3), (3.7, 5.5)),
        ],
    };
    tramos
        .iter()
        .map(|&(a, b)| tramo(q, a, b))
        .fold(f32::MAX, f32::min)
}

pub(crate) fn texto(p: Punto, s: &str, centro: Punto) -> f32 {
    let n = s.chars().count() as f32;
    let en = |i: usize| (centro.0 + (i as f32 - (n - 1.0) / 2.0) * 11.0, centro.1);
    s.chars()
        .enumerate()
        .map(|(i, c)| letra(p, c, en(i)))
        .fold(f32::MAX, f32::min)
}

/// Distancia de `p` a lo blanco del dibujo (negativa adentro).
fn distancia(forma: Forma, p: Punto) -> f32 {
    const TRAZO: f32 = 1.5;
    const LETRA: f32 = 1.35;
    let circulo = |c: Punto, r: f32| ((p.0 - c.0).hypot(p.1 - c.1) - r).abs() - TRAZO;
    match forma {
        Forma::Lado(s, derecha) => {
            let borde = caja(p, (32.0, 32.0), (16.0, 12.0), 12.0, derecha).abs() - TRAZO;
            borde.min(texto(p, s, (32.0, 32.5)) - LETRA)
        }
        Forma::Gatillo(s, derecha) => {
            let borde = caja(p, (32.0, 32.0), (17.0, 15.5), 15.5, derecha).abs() - TRAZO;
            borde.min(texto(p, s, (32.0, 34.0)) - LETRA)
        }
        Forma::Palanca(s) => {
            // La flecha de arriba dice que se aprieta.
            let (x, y) = ((p.0 - 32.0).abs(), p.1);
            let flecha = (10.0 - y).max((y - 17.0 + x) * std::f32::consts::FRAC_1_SQRT_2);
            circulo((32.0, 36.0), 14.5)
                .min(flecha)
                .min(texto(p, s, (32.0, 36.0)) - LETRA)
        }
        Forma::Mas => circulo((32.0, 32.0), 16.0)
            .min(tramo(p, (24.5, 32.0), (39.5, 32.0)) - 2.0)
            .min(tramo(p, (32.0, 24.5), (32.0, 39.5)) - 2.0),
        Forma::Menos => circulo((32.0, 32.0), 16.0).min(tramo(p, (24.5, 32.0), (39.5, 32.0)) - 2.0),
    }
}

/// Gris y alfa de cada punto; con `brillo`, el halo gris que llevan los `glow_` del juego.
fn dibujar(forma: Forma, brillo: bool) -> Vec<(u8, u8)> {
    (0..LADO * LADO)
        .map(|i| {
            let p = ((i % LADO) as f32 + 0.5, (i / LADO) as f32 + 0.5);
            let d = distancia(forma, p);
            let blanco = (0.5 - d).clamp(0.0, 1.0);
            let halo = if brillo {
                (1.0 - d.max(0.0) / 6.0).max(0.0)
            } else {
                0.0
            };
            let gris = if brillo { blanco.max(halo * 0.38) } else { 1.0 };
            (
                (gris * 255.0) as u8,
                (blanco.max(halo * 0.45) * 255.0) as u8,
            )
        })
        .collect()
}

/// Un bloque de 4x4 en DXT5.
fn bloque(puntos: [(u8, u8); 16]) -> [u8; 16] {
    let mut fuera = [0u8; 16];
    if puntos.iter().all(|p| p.1 == 0) {
        return fuera;
    }
    // Alfa: los dos extremos y seis valores entre ellos.
    let a0 = puntos.iter().map(|p| p.1).max().unwrap_or(0);
    let a1 = puntos.iter().map(|p| p.1).min().unwrap_or(0);
    fuera[0] = a0;
    fuera[1] = a1;
    if a0 > a1 {
        let mut indices = 0u64;
        for (i, p) in puntos.iter().enumerate() {
            let paso = (u32::from(a0 - p.1) * 7 + u32::from(a0 - a1) / 2) / u32::from(a0 - a1);
            let k = match paso {
                0 => 0,
                7 => 1,
                n => u64::from(n) + 1,
            };
            indices |= k << (3 * i);
        }
        fuera[2..8].copy_from_slice(&indices.to_le_bytes()[..6]);
    }
    // Color: gris en 565, con dos valores entre los extremos.
    let c0 = puntos.iter().map(|p| p.0).max().unwrap_or(0);
    let c1 = puntos.iter().map(|p| p.0).min().unwrap_or(0);
    let en_565 = |v: u8| {
        let (r, g) = (u16::from(v >> 3), u16::from(v >> 2));
        (r << 11) | (g << 5) | r
    };
    fuera[8..10].copy_from_slice(&en_565(c0).to_le_bytes());
    fuera[10..12].copy_from_slice(&en_565(c1).to_le_bytes());
    if c0 > c1 {
        let mut indices = 0u32;
        for (i, p) in puntos.iter().enumerate() {
            let paso = (u32::from(c0 - p.0) * 3 + u32::from(c0 - c1) / 2) / u32::from(c0 - c1);
            indices |= [0, 2, 3, 1][paso as usize] << (2 * i);
        }
        fuera[12..16].copy_from_slice(&indices.to_le_bytes());
    }
    fuera
}

/// El dibujo de `nombre` (`general_button_lb`, `glow_general_button_start`…) en DXT5 de 64x64.
pub fn icono(nombre: &str) -> Option<Vec<u8>> {
    let sin_brillo = nombre.strip_prefix("glow_");
    let cual = sin_brillo
        .unwrap_or(nombre)
        .strip_prefix("general_button_")?;
    let forma = FORMAS.iter().find(|f| f.0 == cual)?.1;
    let puntos = dibujar(forma, sin_brillo.is_some());
    let mut fuera = Vec::with_capacity(BYTES);
    for by in 0..LADO / 4 {
        for bx in 0..LADO / 4 {
            fuera.extend(bloque(std::array::from_fn(|i| {
                puntos[(by * 4 + i / 4) * LADO + bx * 4 + i % 4]
            })));
        }
    }
    Some(fuera)
}

fn numero(b: &[u8], en: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(en..en + 4)?.try_into().ok()?) as usize)
}

/// Un DDS en DXT5 con un solo nivel: ancho y alto.
fn medidas(dds: &[u8]) -> Option<(usize, usize)> {
    let (alto, ancho) = (numero(dds, 12)?, numero(dds, 16)?);
    (dds.starts_with(b"DDS ")
        && dds.get(84..88)? == b"DXT5"
        && ancho % 4 == 0
        && dds.len() == DDS + ancho.checked_mul(alto)?)
    .then_some((ancho, alto))
}

/// El DDS suelto de un ícono con el dibujo cambiado, si es de los que se cambian.
pub fn suelto(nombre: &str, dds: &[u8]) -> Option<Vec<u8>> {
    (medidas(dds)? == (LADO, LADO)).then_some(())?;
    let mut nuevo = dds[..DDS].to_vec();
    nuevo.extend(icono(nombre)?);
    Some(nuevo)
}

/// El atlas `archivo` con los íconos cambiados en las celdas que dice `tai`, y cuántos fueron.
pub fn atlas(archivo: &str, dds: &[u8], tai: &str) -> Option<(Vec<u8>, usize)> {
    let (ancho, alto) = medidas(dds)?;
    let mut nuevo = dds.to_vec();
    let mut cuantos = 0;
    for linea in tai.lines() {
        let mut partes = linea.split([',', '\t', ' ']).filter(|p| !p.is_empty());
        let (Some(nombre), Some(en)) = (partes.next(), partes.next()) else {
            continue;
        };
        if !en.eq_ignore_ascii_case(archivo) {
            continue;
        }
        let nombre = nombre.to_ascii_lowercase();
        let Some(dibujo) = nombre.strip_suffix(".dds").and_then(icono) else {
            continue;
        };
        let mut numeros = partes.skip(2).map(|p| p.parse::<f32>().ok());
        let (Some(Some(u)), Some(Some(v))) = (numeros.next(), numeros.next()) else {
            continue;
        };
        let (x, y) = ((u * ancho as f32) as usize, (v * alto as f32) as usize);
        if x % 4 != 0 || y % 4 != 0 || x + LADO > ancho || y + LADO > alto {
            continue;
        }
        for fila in 0..LADO / 4 {
            let a = DDS + ((y / 4 + fila) * (ancho / 4) + x / 4) * 16;
            nuevo[a..a + LADO * 4].copy_from_slice(&dibujo[fila * LADO * 4..][..LADO * 4]);
        }
        cuantos += 1;
    }
    (cuantos > 0).then_some((nuevo, cuantos))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dds(ancho: u32, alto: u32, relleno: u8) -> Vec<u8> {
        let mut b = vec![0; DDS];
        b[..4].copy_from_slice(b"DDS ");
        b[12..16].copy_from_slice(&alto.to_le_bytes());
        b[16..20].copy_from_slice(&ancho.to_le_bytes());
        b[84..88].copy_from_slice(b"DXT5");
        b.resize(DDS + (ancho * alto) as usize, relleno);
        b
    }

    #[test]
    fn dibuja_los_ocho_y_deja_las_letras() {
        assert_eq!(FORMAS.map(|f| f.0), NOMBRES);
        for n in NOMBRES {
            let normal = icono(&format!("general_button_{n}")).unwrap();
            let brillo = icono(&format!("glow_general_button_{n}")).unwrap();
            assert_eq!((normal.len(), brillo.len()), (BYTES, BYTES));
            assert_ne!(normal, brillo);
            // El borde de la celda queda vacío: no se mancha la de al lado.
            assert!(
                [&normal, &brillo]
                    .iter()
                    .all(|b| b[..256].iter().all(|&v| v == 0))
            );
            assert!(normal.iter().any(|&v| v == 255));
        }
        for n in [
            "general_button_a",
            "glow_general_button_x",
            "general_button_up",
            "lb",
        ] {
            assert!(icono(n).is_none());
        }
    }

    #[test]
    fn cambia_solo_su_celda() {
        let antes = dds(256, 128, 7);
        let tai = "# x\ngeneral_button_lb.dds\t\tA0.dds, 0, 2D, 0.251953, 0.503906, 0.0, 0.2, 0.2\n\
                   general_button_a.dds A0.dds, 0, 2D, 0.0, 0.0, 0.0, 0.2, 0.2\n\
                   general_button_rb.dds A1.dds, 0, 2D, 0.0, 0.0, 0.0, 0.2, 0.2\n\
                   general_button_rt.dds A0.dds, 0, 2D, 0.9, 0.9, 0.0, 0.2, 0.2\n";
        let (nuevo, n) = atlas("a0.dds", &antes, tai).unwrap();
        assert_eq!((n, nuevo.len()), (1, antes.len()));
        let dibujo = icono("general_button_lb").unwrap();
        for (i, (a, b)) in antes[DDS..].iter().zip(&nuevo[DDS..]).enumerate() {
            let (bx, by) = (i / 16 % 64, i / 16 / 64);
            if (16..32).contains(&bx) && by >= 16 {
                assert_eq!(*b, dibujo[((by - 16) * 16 + bx - 16) * 16 + i % 16]);
            } else {
                assert_eq!(a, b);
            }
        }
        assert!(atlas("a0.dds", &antes[..500], tai).is_none());
        assert!(atlas("otro.dds", &antes, tai).is_none());
    }

    #[test]
    fn el_suelto_guarda_el_encabezado() {
        let antes = dds(64, 64, 7);
        let nuevo = suelto("general_button_rt", &antes).unwrap();
        assert_eq!(nuevo[..DDS], antes[..DDS]);
        assert_eq!(nuevo.len(), antes.len());
        assert!(suelto("general_button_y", &antes).is_none());
        assert!(suelto("general_button_rt", &dds(128, 128, 0)).is_none());
    }

    /// Con `ATLAS_DE_PRUEBA=carpeta` (archivos del jugador) deja `nuevo.dds` ahí para mirarlo.
    #[test]
    fn atlas_del_jugador() {
        let Ok(c) = std::env::var("ATLAS_DE_PRUEBA") else {
            return;
        };
        let dds = std::fs::read(format!("{c}/interfaceshared0.dds")).unwrap();
        let tai = std::fs::read(format!("{c}/interfaceshared.tai")).unwrap();
        let (nuevo, n) =
            atlas("InterfaceShared0.dds", &dds, &String::from_utf8_lossy(&tai)).unwrap();
        assert_eq!(n, 14);
        std::fs::write(format!("{c}/nuevo.dds"), nuevo).unwrap();
    }
}
