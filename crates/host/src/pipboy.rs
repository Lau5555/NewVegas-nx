//! b279: las dos placas del Pip-Boy que dicen LT y RT pasan a decir ZL y ZR. No son íconos del menú:
//! están pintadas en la textura del modelo (`textures/pipboy3000/xbox/`), en el color y en el
//! relieve. Se vuelve a pintar sólo el interior de las dos placas, con las letras de [`simbolos`],
//! en los cuatro niveles donde se llegan a leer. Una textura que no es la del juego (un mod) queda
//! igual. Todo en memoria: no se escribe ningún archivo.
//!
//! [`simbolos`]: crate::simbolos

use crate::simbolos::texto;

const DDS: usize = 128;

/// Un nivel de una de las texturas: cuánto ocupa, su lado, bytes por bloque (8 el color en DXT1, 16
/// el relieve en DXT5) y las sumas que tienen las placas del juego.
struct Nivel {
    bytes: usize,
    lado: usize,
    bloque: usize,
    sumas: &'static [u64],
}

const fn nivel(lado: usize, bloque: usize, sumas: &'static [u64]) -> Nivel {
    Nivel {
        bytes: lado * lado / 16 * bloque,
        lado,
        bloque,
        sumas,
    }
}

/// Color (en inglés y en los otros idiomas) y relieve, de 1024 a 128.
const NIVELES: [Nivel; 8] = [
    nivel(1024, 8, &[0x93ee_0d33_9c7f_0950, 0xd88e_8cb4_d160_2934]),
    nivel(512, 8, &[0x376e_c5ad_10cc_9312, 0x0397_491a_1a63_125f]),
    nivel(256, 8, &[0x2e70_3d2d_fcd7_879a, 0xdb24_f0a6_13fd_4b89]),
    nivel(
        128,
        8,
        &[
            0x37e5_1183_08ca_885a,
            0x0ace_8145_5bcf_5fae,
            0xdb2a_f4c6_10a0_8b60,
            0xb9e0_f4cd_0ae8_f14a,
            0xe4cd_33e7_403c_9cd4,
        ],
    ),
    nivel(1024, 16, &[0xe40d_87e5_97cc_1cdf]),
    nivel(512, 16, &[0xf717_9add_0c3d_0a89]),
    nivel(256, 16, &[0xc004_40ce_61c2_fe64]),
    nivel(128, 16, &[0x3f91_b5dd_c111_65cc]),
];

/// Una placa, en puntos del nivel de 1024: el interior que se pinta y sus letras.
struct Placa {
    x: (f32, f32),
    y: (f32, f32),
    letras: &'static str,
}

const PLACAS: [Placa; 2] = [
    Placa {
        x: (709.0, 734.0),
        y: (153.5, 169.0),
        letras: "ZL",
    },
    Placa {
        x: (925.0, 951.0),
        y: (153.5, 169.0),
        letras: "ZR",
    },
];
/// Medio trazo de las letras.
const TRAZO: f32 = 1.5;

type Color = [f32; 4];

fn de_565(c: u16) -> Color {
    let (r, g, b) = (c >> 11, (c >> 5) & 63, c & 31);
    [
        f32::from(r) * 255.0 / 31.0,
        f32::from(g) * 255.0 / 63.0,
        f32::from(b) * 255.0 / 31.0,
        255.0,
    ]
}

fn a_565(c: Color) -> u16 {
    let en = |v: f32, m: f32| (v.clamp(0.0, 255.0) * m / 255.0).round() as u16;
    (en(c[0], 31.0) << 11) | (en(c[1], 63.0) << 5) | en(c[2], 31.0)
}

/// Los cuatro colores de un bloque; `siempre` es DXT5, que no tiene el modo de tres.
fn paleta(c0: u16, c1: u16, siempre: bool) -> [Color; 4] {
    let (a, b) = (de_565(c0), de_565(c1));
    let entre = |t: f32| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t);
    if siempre || c0 > c1 {
        [a, b, entre(1.0 / 3.0), entre(2.0 / 3.0)]
    } else {
        [a, b, entre(0.5), [0.0; 4]]
    }
}

fn alfas(a0: u8, a1: u8) -> [f32; 8] {
    let (a, b) = (f32::from(a0), f32::from(a1));
    std::array::from_fn(|i| match i {
        0 => a,
        1 => b,
        _ if a0 > a1 => a + (b - a) * (i as f32 - 1.0) / 7.0,
        6 => 0.0,
        7 => 255.0,
        _ => a + (b - a) * (i as f32 - 1.0) / 5.0,
    })
}

fn abrir(b: &[u8]) -> [Color; 16] {
    let c = &b[b.len() - 8..];
    let p = paleta(
        u16::from_le_bytes([c[0], c[1]]),
        u16::from_le_bytes([c[2], c[3]]),
        b.len() == 16,
    );
    let cuales = u32::from_le_bytes([c[4], c[5], c[6], c[7]]);
    let mut fuera: [Color; 16] = std::array::from_fn(|i| p[(cuales >> (2 * i)) as usize & 3]);
    if b.len() == 16 {
        let a = alfas(b[0], b[1]);
        let cuales = u64::from_le_bytes([b[2], b[3], b[4], b[5], b[6], b[7], 0, 0]);
        for (i, punto) in fuera.iter_mut().enumerate() {
            punto[3] = a[(cuales >> (3 * i)) as usize & 7];
        }
    }
    fuera
}

fn cerca(a: Color, b: Color) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum()
}

fn cerrar(puntos: &[Color; 16], b: &mut [u8]) {
    let n = b.len();
    // Los extremos: los dos puntos más distintos entre sí.
    let mut lejos = (0, 0, -1.0);
    for i in 0..16 {
        for j in i..16 {
            let d = cerca(puntos[i], puntos[j]);
            if d > lejos.2 {
                lejos = (i, j, d);
            }
        }
    }
    let (x, y) = (a_565(puntos[lejos.0]), a_565(puntos[lejos.1]));
    let (c0, c1) = (x.max(y), x.min(y));
    let p = paleta(c0, c1, n == 16);
    let usables = if c0 == c1 { 1 } else { 4 };
    let mut cuales = 0u32;
    for (i, punto) in puntos.iter().enumerate() {
        let k = (0..usables)
            .min_by(|&a, &b| cerca(p[a], *punto).total_cmp(&cerca(p[b], *punto)))
            .unwrap_or(0);
        cuales |= (k as u32) << (2 * i);
    }
    b[n - 8..n - 6].copy_from_slice(&c0.to_le_bytes());
    b[n - 6..n - 4].copy_from_slice(&c1.to_le_bytes());
    b[n - 4..].copy_from_slice(&cuales.to_le_bytes());
    if n == 16 {
        let alfa = |p: &Color| p[3].round().clamp(0.0, 255.0) as u8;
        let a0 = puntos.iter().map(alfa).max().unwrap_or(0);
        let a1 = puntos.iter().map(alfa).min().unwrap_or(0);
        let a = alfas(a0, a1);
        let usables = if a0 == a1 { 1 } else { 8 };
        let mut cuales = 0u64;
        for (i, punto) in puntos.iter().enumerate() {
            let k = (0..usables)
                .min_by(|&x: &usize, &y: &usize| {
                    (a[x] - punto[3]).abs().total_cmp(&(a[y] - punto[3]).abs())
                })
                .unwrap_or(0);
            cuales |= (k as u64) << (3 * i);
        }
        b[0] = a0;
        b[1] = a1;
        b[2..8].copy_from_slice(&cuales.to_le_bytes()[..6]);
    }
}

/// Dónde está cada bloque que toca la placa: (columna, fila, posición en el nivel).
fn bloques(n: &Nivel, p: &Placa) -> Vec<(usize, usize, usize)> {
    let paso = (1024 / n.lado * 4) as f32;
    let hasta = |v: f32| (v / paso).ceil() as usize;
    let (x0, x1) = ((p.x.0 / paso) as usize, hasta(p.x.1));
    let (y0, y1) = ((p.y.0 / paso) as usize, hasta(p.y.1));
    (y0..y1)
        .flat_map(|y| (x0..x1).map(move |x| (x, y)))
        .map(|(x, y)| (x, y, (y * (n.lado / 4) + x) * n.bloque))
        .collect()
}

/// FNV-1a de los bloques de las dos placas.
fn suma(n: &Nivel, datos: &[u8]) -> u64 {
    PLACAS
        .iter()
        .flat_map(|p| bloques(n, p))
        .flat_map(|(_, _, en)| &datos[en..en + n.bloque])
        .fold(0xcbf2_9ce4_8422_2325, |h, &b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        })
}

fn promedio(puntos: &[Color]) -> Color {
    std::array::from_fn(|i| puntos.iter().map(|p| p[i]).sum::<f32>() / puntos.len().max(1) as f32)
}

fn mezclar(a: Color, b: Color, t: f32) -> Color {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

fn pintar(n: &Nivel, placa: &Placa, datos: &mut [u8]) {
    let escala = (1024 / n.lado) as f32;
    let relieve = n.bloque == 16;
    let centro = ((placa.x.0 + placa.x.1) / 2.0, (placa.y.0 + placa.y.1) / 2.0);
    let letras = |p: (f32, f32)| texto(p, placa.letras, centro) - TRAZO;
    let punto = |x: usize, y: usize, i: usize| {
        (
            ((x * 4 + i % 4) as f32 + 0.5) * escala,
            ((y * 4 + i / 4) as f32 + 0.5) * escala,
        )
    };
    // Adentro de la placa: 1; en el borde se funde con lo que había.
    let adentro = |p: (f32, f32)| {
        let d = (placa.x.0 - p.0)
            .max(p.0 - placa.x.1)
            .max(placa.y.0 - p.1)
            .max(p.1 - placa.y.1);
        (0.5 - d / escala).clamp(0.0, 1.0)
    };
    let cuales = bloques(n, placa);
    // Lo que hay ahora: la chapa es la mitad clara y las letras el cuarto oscuro.
    let mut ahora: Vec<Color> = Vec::new();
    for &(x, y, en) in &cuales {
        for (i, c) in abrir(&datos[en..en + n.bloque]).into_iter().enumerate() {
            if adentro(punto(x, y, i)) >= 0.5 {
                ahora.push(c);
            }
        }
    }
    if ahora.len() < 4 {
        return;
    }
    let claro = |c: &Color| if relieve { c[3] } else { c[0] + c[1] + c[2] };
    ahora.sort_by(|a, b| claro(a).total_cmp(&claro(b)));
    let mut letra = promedio(&ahora[..ahora.len() / 4]);
    let mut chapa = promedio(&ahora[ahora.len() / 2..]);
    if relieve {
        // Las inclinaciones de las letras viejas se cancelan entre todas.
        let plano = promedio(&ahora);
        for i in 0..3 {
            letra[i] = plano[i];
            chapa[i] = plano[i];
        }
    }
    for (x, y, en) in cuales {
        let bloque = &mut datos[en..en + n.bloque];
        let mut puntos = abrir(bloque);
        for (i, c) in puntos.iter_mut().enumerate() {
            let p = punto(x, y, i);
            let d = letras(p) / escala;
            let mut nuevo = mezclar(chapa, letra, (0.5 - d).clamp(0.0, 1.0));
            if relieve {
                // Letras hundidas: la pared del borde mira hacia adentro.
                let fuerza = (1.0 - d.abs()).max(0.0) * 45.0;
                nuevo[0] -= fuerza * (letras((p.0 + 0.5, p.1)) - letras((p.0 - 0.5, p.1)));
                nuevo[1] -= fuerza * (letras((p.0, p.1 + 0.5)) - letras((p.0, p.1 - 0.5)));
            } else {
                // Un poco de grano, como el resto de la chapa.
                let azar = ((x * 4 + i % 4) * 7919 + (y * 4 + i / 4) * 104_729) % 23;
                for v in &mut nuevo[..3] {
                    *v += azar as f32 - 11.0;
                }
            }
            *c = mezclar(*c, nuevo, adentro(p));
        }
        cerrar(&puntos, bloque);
    }
}

/// Un nivel suelto (sin encabezado) con las placas cambiadas, si es uno de los del juego.
pub fn cambiar_nivel(datos: &[u8]) -> Option<Vec<u8>> {
    let n = NIVELES.iter().find(|n| n.bytes == datos.len())?;
    n.sumas.contains(&suma(n, datos)).then_some(())?;
    let mut nuevo = datos.to_vec();
    for p in &PLACAS {
        pintar(n, p, &mut nuevo);
    }
    Some(nuevo)
}

/// El DDS entero, con las placas cambiadas en los niveles que las tienen.
pub fn cambiar_dds(dds: &[u8]) -> Option<Vec<u8>> {
    let bloque = match dds.get(84..88)? {
        b"DXT1" => 8,
        b"DXT5" => 16,
        _ => return None,
    };
    let lado = |en: usize| Some(u32::from_le_bytes(dds.get(en..en + 4)?.try_into().ok()?));
    (dds.starts_with(b"DDS ") && lado(12)? == 1024 && lado(16)? == 1024).then_some(())?;
    let mut nuevo = None;
    let mut en = DDS;
    for n in NIVELES.iter().filter(|n| n.bloque == bloque) {
        let Some(datos) = dds.get(en..en + n.bytes) else {
            break;
        };
        if let Some(otro) = cambiar_nivel(datos) {
            nuevo.get_or_insert_with(|| dds.to_vec())[en..en + n.bytes].copy_from_slice(&otro);
        }
        en += n.bytes;
    }
    nuevo
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lo_que_no_es_del_pipboy_queda_igual() {
        for n in &NIVELES {
            assert!(cambiar_nivel(&vec![0x5a; n.bytes]).is_none());
        }
        assert!(cambiar_nivel(&[]).is_none());
        assert!(cambiar_dds(b"DDS ").is_none());
    }

    #[test]
    fn cada_nivel_tiene_un_solo_tamano() {
        for (i, a) in NIVELES.iter().enumerate() {
            assert!(NIVELES[i + 1..].iter().all(|b| a.bytes != b.bytes));
        }
    }

    #[test]
    fn un_bloque_sale_como_entro() {
        let liso = [[132.0, 130.0, 132.0, 90.0]; 16];
        for n in [8, 16] {
            let mut b = vec![0; n];
            cerrar(&liso, &mut b);
            for p in abrir(&b) {
                assert!(cerca(p, liso[0]) < 60.0);
                assert!(n == 8 || p[3] == 90.0);
            }
        }
    }

    #[test]
    fn pinta_solo_las_placas() {
        for n in &NIVELES {
            let viejo: Vec<u8> = (0..n.bytes).map(|i| (i * 31 % 251) as u8).collect();
            let mut nuevo = viejo.clone();
            let mut tocados = std::collections::HashSet::new();
            for p in &PLACAS {
                pintar(n, p, &mut nuevo);
                tocados.extend(bloques(n, p).iter().map(|b| b.2));
            }
            assert_ne!(viejo, nuevo);
            for en in (0..n.bytes).step_by(n.bloque) {
                assert!(
                    tocados.contains(&en) || viejo[en..en + n.bloque] == nuevo[en..en + n.bloque]
                );
            }
        }
    }

    /// Con `PIPBOY_DE_PRUEBA=carpeta` (archivos del jugador): las sumas de cada `.dds` y, si es de
    /// los que se cambian, `nuevo-….dds` para mirarlo.
    #[test]
    fn pipboy_del_jugador() {
        let Ok(c) = std::env::var("PIPBOY_DE_PRUEBA") else {
            return;
        };
        for f in std::fs::read_dir(&c).unwrap() {
            let f = f.unwrap();
            let nombre = f.file_name().into_string().unwrap();
            if !nombre.ends_with(".dds") || nombre.starts_with("nuevo-") {
                continue;
            }
            let dds = std::fs::read(f.path()).unwrap();
            let bloque = if &dds[84..88] == b"DXT1" { 8 } else { 16 };
            let mut en = DDS;
            for n in NIVELES.iter().filter(|n| n.bloque == bloque) {
                if dds.len() < en + n.bytes {
                    break;
                }
                println!(
                    "{nombre} {} {bloque} {:#018x}",
                    n.lado,
                    suma(n, &dds[en..en + n.bytes])
                );
                en += n.bytes;
            }
            if let Some(nuevo) = cambiar_dds(&dds) {
                assert_eq!(nuevo.len(), dds.len());
                assert!(cambiar_dds(&nuevo).is_none(), "no se cambia dos veces");
                std::fs::write(format!("{c}/nuevo-{nombre}"), nuevo).unwrap();
                println!("CAMBIADO {nombre}");
            }
        }
    }
}
