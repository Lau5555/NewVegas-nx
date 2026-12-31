//! b280: qué búferes crea el juego en los cuadros que crean muchos. Al abrir un menú (saquear) hace 600 o más en un
//! cuadro de unos 250 ms; antes de reutilizarlos hay que saber cuántos vuelven iguales de una apertura a otra. Sólo
//! mide: no cambia ni guarda ningún búfer. No dice quién los pide, y lo que se escribe en otro cuadro no se cuenta.
//!
//! Sólo `std`: se prueba suelto con `rustc --test`.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Desde cuántos en un cuadro se da la línea.
const MINIMO: usize = 200;
/// Los que se siguen por cuadro; los demás sólo se cuentan.
const TOPE: usize = 4096;
/// Con cuántas aperturas anteriores se compara.
const ANTERIORES: usize = 4;
/// Las líneas de una sesión.
const LINEAS: u32 = 100;

static PRENDIDO: AtomicBool = AtomicBool::new(false);
/// Los creados en este cuadro: con cero, una escritura no toma el candado.
static CREADOS: AtomicU32 = AtomicU32::new(0);
static CUENTA: Mutex<Option<Cuenta>> = Mutex::new(None);

/// La forma de un búfer: lo que haría falta que coincida para reutilizar su memoria.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Forma {
    indices: bool,
    bytes: u32,
    uso: u32,
    formato: u32,
}

struct Pieza {
    forma: Forma,
    /// Lo escrito en este cuadro, mezclado en orden; `None`: nada todavía.
    huella: Option<u64>,
}

#[derive(Default)]
struct Cuenta {
    piezas: Vec<Pieza>,
    /// Dirección del búfer → su lugar en `piezas` (una dirección puede volver en el mismo cuadro).
    donde: HashMap<u32, usize>,
    de_mas: u32,
    crear: Duration,
    /// Lo que gastó este contador en leer lo escrito.
    propio: Duration,
    anteriores: VecDeque<(HashMap<Forma, u32>, HashSet<(Forma, u64)>)>,
    lineas: u32,
}

/// FNV-1a de a 8 bytes.
fn mezclar(mut h: u64, datos: &[u8]) -> u64 {
    let mut partes = datos.chunks_exact(8);
    for p in &mut partes {
        h = (h ^ u64::from_le_bytes(p.try_into().unwrap())).wrapping_mul(0x100_0000_01b3);
        h ^= h >> 29;
    }
    for &b in partes.remainder() {
        h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
    }
    h
}

impl Cuenta {
    fn creado(&mut self, bufer: u32, forma: Forma, tardo: Duration) {
        self.crear += tardo;
        if self.piezas.len() >= TOPE {
            self.de_mas += 1;
            self.donde.remove(&bufer);
            return;
        }
        self.donde.insert(bufer, self.piezas.len());
        self.piezas.push(Pieza {
            forma,
            huella: None,
        });
    }

    fn escrito(&mut self, bufer: u32, desde: u32, bytes: u32, leer: &dyn Fn(u32, &mut [u8])) {
        let Some(pieza) = self.donde.get(&bufer).and_then(|&i| self.piezas.get_mut(i)) else {
            return;
        };
        let antes = Instant::now();
        let mut h = pieza.huella.unwrap_or(0xcbf2_9ce4_8422_2325);
        h = mezclar(
            h,
            &(u64::from(desde) << 32 | u64::from(bytes)).to_le_bytes(),
        );
        let mut trozo = [0u8; 4096];
        let mut hechos = 0;
        while hechos < bytes {
            let n = (bytes - hechos).min(trozo.len() as u32);
            leer(hechos, &mut trozo[..n as usize]);
            h = mezclar(h, &trozo[..n as usize]);
            hechos += n;
        }
        pieza.huella = Some(h);
        self.propio += antes.elapsed();
    }

    /// Cierra el cuadro; la línea, si se crearon muchos.
    fn cuadro(&mut self, ms: Option<f64>) -> Option<String> {
        let piezas = std::mem::take(&mut self.piezas);
        self.donde.clear();
        let de_mas = std::mem::take(&mut self.de_mas);
        let crear = std::mem::take(&mut self.crear);
        let propio = std::mem::take(&mut self.propio);
        if piezas.len() < MINIMO {
            return None;
        }
        let mut formas: HashMap<Forma, u32> = HashMap::new();
        for p in &piezas {
            *formas.entry(p.forma).or_default() += 1;
        }
        let completas: HashSet<(Forma, u64)> = piezas
            .iter()
            .filter_map(|p| Some((p.forma, p.huella?)))
            .collect();
        let iguales = piezas
            .iter()
            .filter(|p| {
                p.huella.is_some_and(|h| {
                    self.anteriores
                        .iter()
                        .any(|(_, a)| a.contains(&(p.forma, h)))
                })
            })
            .count();
        // La mejor de las anteriores: cuántos de ahora entrarían, uno por uno, en los suyos.
        let entran = self
            .anteriores
            .iter()
            .map(|(a, _)| {
                formas
                    .iter()
                    .map(|(f, n)| *n.min(a.get(f).unwrap_or(&0)))
                    .sum::<u32>()
            })
            .max()
            .unwrap_or(0);
        let contra = self.anteriores.len();
        let linea = (self.lineas < LINEAS).then(|| {
            let indices = piezas.iter().filter(|p| p.forma.indices).count();
            let total: u64 = piezas.iter().map(|p| u64::from(p.forma.bytes)).sum();
            let mut veces: Vec<(Forma, u32)> = formas.iter().map(|(f, n)| (*f, *n)).collect();
            veces.sort_by_key(|(f, n)| (std::cmp::Reverse(*n), *f));
            let repetidos: Vec<String> = veces
                .iter()
                .take(5)
                .map(|(f, n)| format!("{n}×{}{} B", if f.indices { "i" } else { "v" }, f.bytes))
                .collect();
            let sin = piezas.iter().filter(|p| p.huella.is_none()).count();
            format!(
                "[pieza280] cuadro {} ms: {} búferes ({} de vértices, {indices} de índices, {} sin seguir), {} KB, \
                 {} formas ({}); {} contenidos distintos, {sin} sin escribir; contra {contra} aperturas: {iguales} \
                 iguales, {entran} de la misma forma; crear {:.1} ms en el principal, este contador {:.1} ms",
                ms.map_or("?".to_owned(), |m| format!("{m:.1}")),
                piezas.len() + de_mas as usize,
                piezas.len() - indices,
                de_mas,
                total.div_ceil(1024),
                formas.len(),
                repetidos.join(", "),
                completas.len(),
                crear.as_secs_f64() * 1e3,
                propio.as_secs_f64() * 1e3,
            )
        });
        self.lineas = self.lineas.saturating_add(1);
        if self.anteriores.len() == ANTERIORES {
            self.anteriores.pop_front();
        }
        self.anteriores.push_back((formas, completas));
        linea
    }
}

fn con<R>(f: impl FnOnce(&mut Cuenta) -> R) -> R {
    f(CUENTA
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_with(Cuenta::default))
}

/// Lo prende el registro de tirones al empezar.
pub fn prender(si: bool) {
    PRENDIDO.store(si, Ordering::Relaxed);
}

/// La hora, si se está midiendo.
pub fn empezar() -> Option<Instant> {
    PRENDIDO.load(Ordering::Relaxed).then(Instant::now)
}

/// Se creó `bufer`; `desde` es lo que dio [`empezar`].
pub fn creado(
    desde: Option<Instant>,
    bufer: u32,
    indices: bool,
    bytes: u32,
    uso: u32,
    formato: u32,
) {
    let Some(desde) = desde else { return };
    let tardo = desde.elapsed();
    let forma = Forma {
        indices,
        bytes,
        uso,
        formato,
    };
    con(|c| c.creado(bufer, forma, tardo));
    CREADOS.fetch_add(1, Ordering::Relaxed);
}

/// Se escribieron `bytes` de `bufer` desde `desde`: `leer` los da. No hace nada si no se creó ninguno en este cuadro.
pub fn escrito(bufer: u32, desde: u32, bytes: u32, leer: &dyn Fn(u32, &mut [u8])) {
    if CREADOS.load(Ordering::Relaxed) != 0 {
        con(|c| c.escrito(bufer, desde, bytes, leer));
    }
}

/// Terminó un cuadro del principal, de `ms`: la línea, si creó muchos.
pub fn cuadro(ms: Option<f64>) -> Option<String> {
    if CREADOS.swap(0, Ordering::Relaxed) == 0 {
        return None;
    }
    con(|c| c.cuadro(ms))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn abrir(c: &mut Cuenta, cuantos: u32, dato: impl Fn(u32) -> u8) -> Option<String> {
        for i in 0..cuantos {
            let forma = Forma {
                indices: i % 2 == 1,
                bytes: 5000 + i % 4,
                uso: 8,
                formato: 0,
            };
            // Otra dirección cada vez: sólo cuentan la forma y lo escrito.
            let bufer = 0x1000 * (c.lineas + 1) + i;
            c.creado(bufer, forma, Duration::from_micros(10));
            c.escrito(bufer, 0, forma.bytes, &|_, b| b.fill(dato(i)));
        }
        c.cuadro(Some(250.0))
    }

    #[test]
    fn pocos_no_dan_linea() {
        let mut c = Cuenta::default();
        assert_eq!(abrir(&mut c, MINIMO as u32 - 1, |_| 1), None);
        assert!(c.anteriores.is_empty() && c.piezas.is_empty());
    }

    #[test]
    fn la_segunda_apertura_igual_se_reconoce_y_una_distinta_no() {
        let mut c = Cuenta::default();
        let l = abrir(&mut c, 600, |i| i as u8).unwrap();
        assert!(
            l.contains("600 búferes (300 de vértices, 300 de índices, 0 sin seguir)"),
            "{l}"
        );
        assert!(
            l.contains("contra 0 aperturas: 0 iguales, 0 de la misma forma"),
            "{l}"
        );
        let l = abrir(&mut c, 600, |i| i as u8).unwrap();
        assert!(
            l.contains("contra 1 aperturas: 600 iguales, 600 de la misma forma"),
            "{l}"
        );
        // Mismos tamaños y otro contenido en la mitad.
        let l = abrir(&mut c, 600, |i| {
            if i < 300 {
                i as u8
            } else {
                255 - (i % 4) as u8
            }
        })
        .unwrap();
        assert!(l.contains("600 de la misma forma"), "{l}");
        assert!(!l.contains(": 600 iguales"), "{l}");
    }

    #[test]
    fn un_byte_o_el_lugar_cambian_la_huella() {
        let huella = |desde: u32, distinto: Option<usize>| {
            let mut c = Cuenta::default();
            c.creado(
                1,
                Forma {
                    indices: false,
                    bytes: 9003,
                    uso: 0,
                    formato: 0,
                },
                Duration::ZERO,
            );
            c.escrito(1, desde, 9003, &|en, b| {
                for (i, x) in b.iter_mut().enumerate() {
                    let i = en as usize + i;
                    *x = if Some(i) == distinto { 77 } else { i as u8 };
                }
            });
            c.piezas[0].huella.unwrap()
        };
        assert_eq!(huella(0, None), huella(0, None));
        for i in [0, 4095, 4096, 9002] {
            assert_ne!(huella(0, None), huella(0, Some(i)), "{i}");
        }
        assert_ne!(huella(0, None), huella(16, None));
    }

    #[test]
    fn hay_tope_y_se_dice() {
        let mut c = Cuenta::default();
        let l = abrir(&mut c, TOPE as u32 + 5, |_| 0).unwrap();
        assert!(
            l.contains(&format!("{} búferes", TOPE + 5)) && l.contains("5 sin seguir"),
            "{l}"
        );
        for _ in 0..10 {
            abrir(&mut c, 300, |_| 0);
        }
        assert_eq!(c.anteriores.len(), ANTERIORES);
        c.lineas = LINEAS;
        assert_eq!(abrir(&mut c, 300, |_| 0), None);
    }

    #[test]
    fn apagado_no_cuenta() {
        prender(false);
        creado(empezar(), 1, false, 10, 0, 0);
        assert_eq!(CREADOS.load(Ordering::Relaxed), 0);
        escrito(1, 0, 10, &|_, _| panic!("no debía leer"));
        assert_eq!(cuadro(None), None);
    }
}
