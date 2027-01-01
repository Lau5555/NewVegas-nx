//! Inventario del Pip-Boy. Referencia de interfaz: schlangster/skyui (sin licencia
//! explícita localizada). Sólo la idea de combinar texto y orden, código propio.
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Orden {
    #[default]
    Normal,
    Peso,
    Valor,
    Rendimiento,
    Reciente,
}

impl Orden {
    pub fn siguiente(self) -> Self {
        use Orden::*;
        match self {
            Normal => Peso,
            Peso => Valor,
            Valor => Rendimiento,
            Rendimiento => Reciente,
            Reciente => Normal,
        }
    }
}

pub fn normal(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .filter_map(|c| {
            Some(match c {
                'á' | 'à' | 'ä' | 'â' => 'a',
                'é' | 'è' | 'ë' | 'ê' => 'e',
                'í' | 'ì' | 'ï' | 'î' => 'i',
                'ó' | 'ò' | 'ö' | 'ô' => 'o',
                'ú' | 'ù' | 'ü' | 'û' => 'u',
                'ñ' => 'n',
                '\u{300}'..='\u{36f}' => return None,
                _ => c,
            })
        })
        .collect()
}

#[derive(Default, Clone, Copy, Debug)]
pub struct Fila {
    pub fila: u32,
    pub dato: u32,
    pub forma: u32,
    pub extra: u32,
    pub peso: f32,
    pub valor: f32,
    pub reciente: u64,
}

impl Fila {
    fn clave(self, orden: Orden) -> f64 {
        let peso = f64::from(self.peso.max(0.0));
        let valor = f64::from(self.valor.max(0.0));
        match orden {
            Orden::Normal => 0.,
            Orden::Peso => peso,
            Orden::Valor => valor,
            Orden::Reciente => self.reciente as f64,
            // Gratis de llevar y con valor, primero. Sin valor, junto al resto de ceros.
            Orden::Rendimiento if peso > 0. => valor / peso,
            Orden::Rendimiento if valor > 0. => f64::INFINITY,
            Orden::Rendimiento => 0.,
        }
    }
}

pub fn ordenar(filas: &mut [Fila], orden: Orden) {
    filas.sort_by(|a, b| b.clave(orden).total_cmp(&a.clave(orden)));
}

// Las filas reconstruidas pueden cambiar de dirección. Primero la misma instancia,
// luego la pila más cercana de la misma forma y por último la vecina.
pub fn elegir(filas: &[Fila], antes: Fila, indice: usize) -> Option<usize> {
    filas
        .iter()
        .enumerate()
        .min_by_key(|(i, f)| {
            let clase = if f.forma != antes.forma {
                3
            } else if antes.extra != 0 && f.extra == antes.extra {
                0
            } else if f.dato == antes.dato {
                1
            } else {
                2
            };
            (clase, i.abs_diff(indice))
        })
        .map(|(i, _)| i)
}

#[derive(Default)]
pub struct Vista {
    pub orden: Orden,
    pub texto: String,
}
impl Vista {
    pub fn buscar(&mut self, respuesta: Option<String>) -> bool {
        let Some(s) = respuesta else { return false };
        let s = s.trim();
        if s == self.texto {
            return false;
        }
        self.texto = s.to_owned();
        true
    }
    pub fn cambiada(&self) -> bool {
        self.orden != Orden::Normal || !self.texto.is_empty()
    }
}

#[derive(Default)]
struct Sesion {
    reloj: u64,
    tiempos: Option<HashMap<u32, u64>>,
}
/// De todos los hilos: el menú de un contenedor puede pasar objetos en otro que el que ordena la lista.
static SESION: Mutex<Sesion> = Mutex::new(Sesion { reloj: 0, tiempos: None });
thread_local! {
    static POSICIONES:RefCell<HashMap<u32,usize>>=RefCell::default();
    static OCULTOS:RefCell<HashSet<u32>>=RefCell::default();
}
pub fn adquirido(id: u32) {
    let mut s = SESION.lock().unwrap_or_else(|p| p.into_inner());
    s.reloj += 1;
    let ahora = s.reloj;
    s.tiempos.get_or_insert_with(HashMap::new).insert(id, ahora);
}
pub fn reciente(id: u32) -> u64 {
    let s = SESION.lock().unwrap_or_else(|p| p.into_inner());
    s.tiempos.as_ref().and_then(|t| t.get(&id)).copied().unwrap_or(0)
}

// Sólo durante las llamadas síncronas al ListBox. Ningún préstamo cruza una llamada al motor.
pub fn aplicar(filas: &[Fila], ocultos: HashSet<u32>, accion: impl FnOnce()) {
    struct Limpiar;
    impl Drop for Limpiar {
        fn drop(&mut self) {
            POSICIONES.with(|p| p.borrow_mut().clear());
            OCULTOS.with(|o| o.borrow_mut().clear());
        }
    }
    let _limpiar = Limpiar;
    POSICIONES.with(|p| {
        p.borrow_mut()
            .extend(filas.iter().enumerate().map(|(i, f)| (f.fila, i)))
    });
    OCULTOS.with(|o| o.replace(ocultos));
    accion();
}
pub fn comparar(a: u32, b: u32) -> Option<i32> {
    POSICIONES.with(|p| {
        let p = p.borrow();
        Some(p.get(&a)?.cmp(p.get(&b)?) as i32)
    })
}
pub fn ocultar(dato: u32) -> bool {
    OCULTOS.with(|o| o.borrow().contains(&dato))
}

static CAMBIO: AtomicBool = AtomicBool::new(false);
pub fn nueva_lista() {
    CAMBIO.store(true, Relaxed)
}
pub fn cambio() -> bool {
    CAMBIO.swap(false, Relaxed)
}
static ABIERTO: AtomicBool = AtomicBool::new(false);
static PEDIDO: AtomicU8 = AtomicU8::new(0);
pub fn abierto() -> bool {
    ABIERTO.load(Relaxed)
}
pub fn activar(si: bool) {
    ABIERTO.store(si, Relaxed);
    if !si {
        PEDIDO.store(0, Relaxed);
        avisar(None)
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pedido {
    Ordenar = 1,
    Buscar,
    Borrar,
}
pub fn tomar() -> Option<Pedido> {
    match PEDIDO.swap(0, Relaxed) {
        1 => Some(Pedido::Ordenar),
        2 => Some(Pedido::Buscar),
        3 => Some(Pedido::Borrar),
        _ => None,
    }
}

static AYUDA: Mutex<Option<(Instant, Arc<str>)>> = Mutex::new(None);
pub fn avisar(texto: Option<String>) {
    *AYUDA.lock().unwrap_or_else(|p| p.into_inner()) = texto.map(|s| (Instant::now(), s.into()));
}
pub fn ayuda() -> Option<Arc<str>> {
    if !abierto() {
        return None;
    }
    let guarda = AYUDA.lock().unwrap_or_else(|p| p.into_inner());
    let (inicio, s) = guarda.as_ref()?;
    (inicio.elapsed() < Duration::from_secs(4)).then(|| s.clone())
}

#[derive(Default)]
pub struct Pulsacion {
    antes: bool,
    ms: f64,
    accion: Option<Pedido>,
}
impl Pulsacion {
    pub fn paso(&mut self, activo: bool, izq: bool, der: bool, ms: f64) -> Option<Pedido> {
        let pulsado = izq || der;
        if !activo {
            self.accion = None
        } else if pulsado && !self.antes {
            self.ms = 0.;
            self.accion = Some(if izq { Pedido::Ordenar } else { Pedido::Buscar });
        }
        self.antes = pulsado;
        if pulsado {
            self.ms += ms.min(50.);
            return None;
        }
        let accion = self.accion.take()?;
        Some(if accion == Pedido::Buscar && self.ms >= 550. {
            Pedido::Borrar
        } else {
            accion
        })
    }
    pub fn leer(&mut self, activo: bool, izq: bool, der: bool, ms: f64) -> bool {
        let consume = self.accion.is_some();
        if let Some(p) = self.paso(activo, izq, der, ms) {
            PEDIDO.store(p as u8, Relaxed)
        }
        consume || self.accion.is_some()
    }
}

/// Sólo toma un gesto si empezó en la esquina. No entrega el final al cursor
/// aunque el dedo haya salido de la zona o el menú haya cambiado.
#[derive(Default)]
pub struct Esquina {
    tocando: bool,
    lado: i8,
    pulsacion: Pulsacion,
}

impl Esquina {
    pub fn leer(&mut self, lista: bool, dedos: &[[f32; 2]], ms: f64) -> bool {
        if !self.tocando && lista {
            if let [[x, y]] = dedos {
                if *y < 96.0 {
                    self.lado = if *x < 180.0 {
                        -1
                    } else if *x >= 1100.0 {
                        1
                    } else {
                        0
                    };
                }
            }
        }
        self.tocando = !dedos.is_empty();
        if self.lado == 0 {
            return false;
        }
        if !self.tocando {
            self.lado = 0
        }
        self.pulsacion
            .leer(lista && dedos.len() <= 1, self.lado < 0, self.lado > 0, ms);
        true
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn fila(n: u32, peso: f32, valor: f32) -> Fila {
        Fila {
            fila: n,
            dato: n,
            forma: n,
            peso,
            valor,
            ..Fila::default()
        }
    }
    #[test]
    fn lo_juntado_en_otro_hilo_cuenta() {
        adquirido(0x9001);
        std::thread::spawn(|| adquirido(0x9002)).join().unwrap();
        assert!(reciente(0x9002) > reciente(0x9001) && reciente(0x9001) > 0);
        assert_eq!(reciente(0x9003), 0);
    }
    #[test]
    fn cero_y_empates() {
        let mut f = [fila(1, 2., 4.), fila(2, 0., 0.), fila(3, 1., 2.), fila(4, 0., 5.)];
        ordenar(&mut f, Orden::Rendimiento);
        assert_eq!(f.map(|x| x.fila), [4, 1, 3, 2]);
        ordenar(&mut f, Orden::Peso);
        assert_eq!(f.map(|x| x.fila), [1, 3, 4, 2]);
        ordenar(&mut f, Orden::Valor);
        assert_eq!(f.map(|x| x.fila), [4, 1, 3, 2]);
    }
    #[test]
    fn vacia_unica_y_recientes() {
        ordenar(&mut [], Orden::Peso);
        let mut f = [fila(1, 0., 0.)];
        ordenar(&mut f, Orden::Valor);
        assert_eq!(elegir(&[], f[0], 0), None);
        assert_eq!(elegir(&f, f[0], 4), Some(0));
        for n in [1, 2, 1] {
            adquirido(n)
        }
        let mut dos = [fila(2, 0., 0.), f[0]];
        for x in &mut dos {
            x.reciente = reciente(x.forma)
        }
        ordenar(&mut dos, Orden::Reciente);
        assert_eq!(dos[0].forma, 1);
    }
    #[test]
    fn conserva_instancia_y_desaparicion() {
        let a = Fila {
            extra: 6,
            ..fila(1, 1., 1.)
        };
        let b = Fila { extra: 7, ..a };
        let c = fila(3, 1., 1.);
        assert_eq!(elegir(&[b, c, a], a, 0), Some(2));
        assert_eq!(elegir(&[b, c], a, 1), Some(0));
        assert_eq!(elegir(&[c], a, 2), Some(0));
    }
    #[test]
    fn partes_tildes_y_cancelacion() {
        let mut v = Vista::default();
        assert!(!v.cambiada());
        assert!(v.buscar(Some("  CAÑÓ  ".into())));
        assert!(!v.buscar(None));
        assert!(normal("Minicañón").contains(&normal(&v.texto)));
        assert!(normal("CANON").contains(&normal(&v.texto)));
        assert!(!normal("Pistola").contains(&normal(&v.texto)));
        assert!(v.buscar(Some(String::new())));
        assert!(!v.cambiada());
    }
    #[test]
    fn aislado_y_apagado() {
        assert_eq!(comparar(1, 2), None);
        aplicar(&[fila(2, 1., 1.), fila(1, 1., 1.)], HashSet::from([2]), || {
            assert_eq!(comparar(1, 2), Some(1));
            assert!(ocultar(2));
        });
        assert!(!ocultar(2));
        assert_eq!(comparar(1, 2), None);
        let mut p = Pulsacion::default();
        assert!(!p.leer(false, true, false, 10.));
        assert_eq!(p.paso(true, false, false, 10.), None);
        for _ in 0..12 {
            p.paso(true, false, true, 50.);
        }
        assert_eq!(p.paso(true, false, false, 10.), Some(Pedido::Borrar));
    }

    #[test]
    fn esquinas_y_arrastres() {
        let mut d = Esquina::default();
        let izq = [[50., 50.]];
        let der = [[1170., 50.]];
        assert!(!d.leer(false, &izq, 16.));
        assert!(!d.leer(true, &izq, 16.));
        assert!(!d.leer(true, &[], 16.));
        assert!(!d.leer(true, &[[500., 500.]], 16.));
        assert!(!d.leer(true, &der, 16.));
        assert!(!d.leer(true, &[], 16.));
        assert_eq!(tomar(), None);
        for (lugar, n, pedido) in [
            (izq, 1, Pedido::Ordenar),
            (der, 1, Pedido::Buscar),
            (der, 12, Pedido::Borrar),
        ] {
            for _ in 0..n {
                assert!(d.leer(true, &lugar, 50.));
            }
            assert!(d.leer(true, &[], 16.));
            assert_eq!(tomar(), Some(pedido));
            assert_eq!(tomar(), None);
        }
    }
}
