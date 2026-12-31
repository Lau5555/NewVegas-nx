//! b236: bloques chicos de memoria guardados por hilo. El `malloc` de newlib tiene un solo candado para
//! todo el proceso; en el casino (perfil de b229) el hilo principal lo esperaba unos 2,2 ms por cuadro, el
//! de render 1,5 y otro 1,5. Acá cada hilo guarda los bloques que suelta y los vuelve a dar, y los que le
//! sobran pasan de a lotes a un depósito común, de donde los toma otro hilo (lo que pide el principal lo
//! suele soltar el de render).
//!
//! Cada bloque sigue siendo uno de `malloc`: se pide del tamaño entero que newlib le daría igual (16n+8), así
//! que guardarlo no gasta memoria de más y se puede devolver suelto. Si algo no está a mano (depósito vacío,
//! lleno u ocupado) se va a `malloc`: nadie espera acá, porque en Horizon girar esperando a un hilo de
//! menor prioridad del mismo núcleo no termina.
//!
//! b280: el depósito guarda hasta 128 lotes por clase (eran 16; `NVSW_BLOQUES_LOTES` lo cambia) y se mide cuánto
//! tarda lo que llega al sistema, por tamaño. `malloc` y `free` recorren de a uno los pedazos libres de 512 B o más
//! con el candado tomado: con el heap muy partido tardan más, y los demás hilos esperan.
//!
//! b285: también se guardan los de 2 a 4 KiB, en nueve tamaños de 256 en 256. En una partida de 22 minutos (b284) cada
//! ida al sistema de ese tamaño pasó de 38 a más de 500 µs, y eran unas 100 por cuadro. Tienen tope aparte de los
//! chicos: 14 MiB en el depósito y 217 KiB por hilo. `NVSW_BLOQUES_GRANDES=0` deja sólo los de hasta 2040 bytes.
//!
//! `NVSW_BLOQUES=0` no guarda nada (los tamaños son los mismos, así que se puede apagar en cualquier momento).

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::UnsafeCell;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

/// Clases chicas, de 16 en 16: la `n` guarda bloques de `16n+8` bytes (24, 40 … 2040).
const CHICAS: usize = 128;
const MAYOR_CHICO: usize = 16 * (CHICAS - 1) + 8;
/// Clases grandes, de 256 en 256: 2056, 2312 … 4104 (los pedidos justos de 2 y de 4 KiB entran sin que sobre).
const GRANDES: usize = 9;
const PASO: usize = 256;
const MENOR_GRANDE: usize = MAYOR_CHICO + 16;
const MAYOR: usize = MENOR_GRANDE + PASO * (GRANDES - 1);
const CLASES: usize = CHICAS + GRANDES;
/// Bloques por lote de una clase grande.
const POR_LOTE_GRANDE: u32 = 4;
/// Lotes que guarda como mucho el depósito de cada clase: 64 MiB entre las chicas y 14 entre las grandes.
const LOTES: usize = 128;
/// Lo que un hilo puede tener guardado de las clases chicas, en bytes. Las grandes no cuentan: dos lotes de cada una
/// son 217 KiB como mucho.
const TOPE: usize = 512 << 10;

/// La clase de un pedido, si es de los que se guardan.
#[inline(always)]
fn clase(layout: Layout) -> Option<usize> {
    let n = layout.size();
    if n > MAYOR || layout.align() > 16 {
        None
    } else if n <= MAYOR_CHICO {
        Some(((n + 7) / 16).max(1))
    } else {
        Some(CHICAS + (n + PASO - 1 - MENOR_GRANDE) / PASO)
    }
}

#[inline(always)]
const fn bytes(clase: usize) -> usize {
    if clase < CHICAS {
        16 * clase + 8
    } else {
        MENOR_GRANDE + PASO * (clase - CHICAS)
    }
}

/// Lo que un bloque suma a la cuenta del hilo ([`TOPE`]): los grandes, nada.
#[inline(always)]
const fn cuenta(clase: usize) -> usize {
    if clase < CHICAS {
        16 * clase + 8
    } else {
        0
    }
}

/// Bloques por lote: en las chicas hasta 4 KiB, entre 2 y 32.
#[inline(always)]
const fn por_lote(clase: usize) -> u32 {
    if clase >= CHICAS {
        return POR_LOTE_GRANDE;
    }
    let n = 4096 / bytes(clase);
    if n > 32 {
        32
    } else {
        n as u32
    }
}

#[inline(always)]
fn disposicion(clase: usize) -> Layout {
    // SAFETY: 16 es potencia de dos y el tamaño no pasa de `MAYOR`.
    unsafe { Layout::from_size_align_unchecked(bytes(clase), 16) }
}

/// Bloques libres enlazados por su primera palabra.
#[derive(Clone, Copy)]
struct Lista {
    primero: *mut u8,
    cuantos: u32,
}

const VACIA: Lista = Lista {
    primero: null_mut(),
    cuantos: 0,
};

impl Lista {
    #[inline(always)]
    unsafe fn poner(&mut self, p: *mut u8) {
        // SAFETY: `p` es un bloque libre de 24 bytes o más, alineado a 16.
        unsafe { p.cast::<*mut u8>().write(self.primero) };
        self.primero = p;
        self.cuantos += 1;
    }
    #[inline(always)]
    unsafe fn sacar(&mut self) -> *mut u8 {
        let p = self.primero;
        // SAFETY: la lista no está vacía y su primera palabra es el siguiente.
        self.primero = unsafe { p.cast::<*mut u8>().read() };
        self.cuantos -= 1;
        p
    }
}

/// Lo guardado por un hilo: por clase, el lote en uso y otro que está lleno o vacío (con uno solo, un hilo
/// que pide y suelta justo en el borde iría al depósito cada vez). `bytes` cuenta sólo las clases chicas.
struct Hilo {
    en_uso: [Lista; CLASES],
    otro: [Lista; CLASES],
    bytes: usize,
}

thread_local! {
    // Sin destructor: no registra nada, y anda también mientras el hilo se cierra.
    static HILO: UnsafeCell<Hilo> = const {
        UnsafeCell::new(Hilo { en_uso: [VACIA; CLASES], otro: [VACIA; CLASES], bytes: 0 })
    };
}

/// El depósito de una clase: lotes llenos.
#[repr(align(64))]
struct Deposito {
    ocupado: AtomicBool,
    lotes: UnsafeCell<([*mut u8; LOTES], usize)>,
}

// SAFETY: `lotes` sólo se toca con `ocupado` tomado.
unsafe impl Sync for Deposito {}

static DEPOSITOS: [Deposito; CLASES] = [const {
    Deposito {
        ocupado: AtomicBool::new(false),
        lotes: UnsafeCell::new(([null_mut(); LOTES], 0)),
    }
}; CLASES];

impl Deposito {
    #[inline]
    fn con<R>(&self, f: impl FnOnce(&mut ([*mut u8; LOTES], usize)) -> R) -> Option<R> {
        if self.ocupado.swap(true, Ordering::Acquire) {
            return None;
        }
        // SAFETY: `ocupado` es de este hilo hasta el `store`.
        let r = f(unsafe { &mut *self.lotes.get() });
        self.ocupado.store(false, Ordering::Release);
        Some(r)
    }
    fn dejar(&self, lote: *mut u8) -> bool {
        self.con(|(lotes, n)| {
            let entra = *n < TOPE_LOTES.load(Ordering::Relaxed).min(LOTES);
            if entra {
                lotes[*n] = lote;
                *n += 1;
            }
            entra
        })
        .unwrap_or(false)
    }
    fn llevar(&self) -> Option<*mut u8> {
        self.con(|(lotes, n)| {
            *n = n.checked_sub(1)?;
            Some(lotes[*n])
        })
        .flatten()
    }
}

/// Se guardan las clases menores que ésta: todas, sólo las chicas (`NVSW_BLOQUES_GRANDES=0`) o ninguna.
static HASTA_CLASE: AtomicUsize = AtomicUsize::new(CLASES);
static TOPE_LOTES: AtomicUsize = AtomicUsize::new(LOTES);
/// Pedidos que fueron a `malloc`, bloques que fueron a `free` y lotes tomados del depósito: de las chicas y de las grandes.
static A_MALLOC: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
static A_FREE: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
static LLEVADOS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

#[inline(always)]
fn sumar(cual: &[AtomicU64; 2], clase: usize) {
    cual[(clase >= CHICAS) as usize].fetch_add(1, Ordering::Relaxed);
}

/// `NVSW_BLOQUES=0`: no guarda ni da más bloques guardados.
#[allow(dead_code)]
pub fn apagar() {
    HASTA_CLASE.store(0, Ordering::Relaxed);
}

/// `NVSW_BLOQUES_GRANDES=0`: guarda sólo los de hasta [`MAYOR_CHICO`] bytes, como antes de la b285.
#[allow(dead_code)]
pub fn sin_grandes() {
    HASTA_CLASE.fetch_min(CHICAS, Ordering::Relaxed);
}

/// `NVSW_BLOQUES_LOTES`: cuántos lotes guarda el depósito de cada clase (hasta [`LOTES`]; 16 era lo de la b236).
#[allow(dead_code)]
pub fn lotes(n: usize) -> usize {
    let n = n.min(LOTES);
    TOPE_LOTES.store(n, Ordering::Relaxed);
    n
}

/// Los tamaños en que se separa lo medido: hasta 2040 B (las clases chicas), 4 KiB (las grandes), 16 KiB, 64 KiB, 1 MiB y más.
const HASTA: [usize; 5] = [MAYOR_CHICO, MAYOR, 16 << 10, 64 << 10, 1 << 20];
/// Por tamaño, las veces que se fue al sistema y lo que tardó, en ticks del contador (19,2 MHz).
static VECES: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];
static TICKS: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];
/// Lo que más tardó uno solo, y cuántos pasaron de [`LENTO`].
static MAXIMO: AtomicU64 = AtomicU64::new(0);
static LENTOS: AtomicU64 = AtomicU64::new(0);
/// 100 µs.
const LENTO: u64 = 1920;

#[inline(always)]
fn reloj() -> u64 {
    #[cfg(target_os = "horizon")]
    {
        let t: u64;
        // SAFETY: sólo lee el contador.
        unsafe { core::arch::asm!("mrs {}, cntpct_el0", out(reg) t, options(nomem, nostack)) };
        t
    }
    #[cfg(not(target_os = "horizon"))]
    0
}

/// Qué se le pidió al sistema.
#[derive(Clone, Copy)]
enum Que {
    Pedir,
    Agrandar,
    Soltar,
}

/// b286: los tamaños justos que pasan de [`MAYOR`], para saber quién los pide: el tamaño de una lista que crece
/// delata lo que guarda. Lo que no encuentra lugar va a `SIN_LUGAR`.
struct Tamano {
    /// El tamaño por cuatro más [`Que`]; 0, libre.
    clave: AtomicUsize,
    veces: AtomicU64,
    ticks: AtomicU64,
}
const TAMANOS: usize = 256;
static POR_TAMANO: [Tamano; TAMANOS] = [const {
    Tamano {
        clave: AtomicUsize::new(0),
        veces: AtomicU64::new(0),
        ticks: AtomicU64::new(0),
    }
}; TAMANOS];
static SIN_LUGAR: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

fn por_tamano(n: usize, que: Que, t: u64) {
    let clave = n * 4 + que as usize;
    let desde = clave.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 56;
    for i in 0..8 {
        let l = &POR_TAMANO[(desde + i) % TAMANOS];
        let k = l.clave.load(Ordering::Relaxed);
        if k == clave
            || (k == 0
                && match l.clave.compare_exchange(0, clave, Ordering::Relaxed, Ordering::Relaxed) {
                    Ok(_) => true,
                    Err(otra) => otra == clave,
                })
        {
            l.veces.fetch_add(1, Ordering::Relaxed);
            l.ticks.fetch_add(t, Ordering::Relaxed);
            return;
        }
    }
    SIN_LUGAR[0].fetch_add(1, Ordering::Relaxed);
    SIN_LUGAR[1].fetch_add(t, Ordering::Relaxed);
}

/// Los ocho tamaños que más tardaron desde la última vez, para una línea del registro. Vacía la tabla: lo que otro
/// hilo anote justo en ese momento puede quedar en el tamaño de al lado.
#[allow(dead_code)]
pub fn tamanos() -> String {
    use std::fmt::Write as _;
    let us = |t: u64| t * 10 / 192;
    let mut filas = [(0u64, 0u64, 0usize); TAMANOS];
    for (f, l) in filas.iter_mut().zip(&POR_TAMANO) {
        let clave = l.clave.swap(0, Ordering::Relaxed);
        *f = (l.ticks.swap(0, Ordering::Relaxed), l.veces.swap(0, Ordering::Relaxed), clave);
    }
    filas.sort_unstable_by(|a, b| b.cmp(a));
    let mut s = String::new();
    for (t, veces, clave) in filas.iter().take(8).filter(|f| f.1 != 0) {
        let que = ["pedir", "agrandar", "soltar"].get(clave % 4).unwrap_or(&"?");
        let _ = write!(s, "{que} {} B: {veces} en {} us; ", clave / 4, us(*t));
    }
    let [n, t] = [0, 1].map(|i: usize| SIN_LUGAR[i].swap(0, Ordering::Relaxed));
    let _ = write!(s, "sin lugar en la tabla: {n} en {} us", us(t));
    s
}

/// Una ida al sistema (`malloc`, `free` o `realloc`) de `n` bytes, medida.
#[inline(always)]
fn medido<R>(n: usize, que: Que, f: impl FnOnce() -> R) -> R {
    let antes = reloj();
    let r = f();
    let t = reloj().wrapping_sub(antes);
    if n > MAYOR {
        por_tamano(n, que, t);
    }
    let i = HASTA.iter().position(|&h| n <= h).unwrap_or(HASTA.len());
    VECES[i].fetch_add(1, Ordering::Relaxed);
    TICKS[i].fetch_add(t, Ordering::Relaxed);
    if t > LENTO {
        LENTOS.fetch_add(1, Ordering::Relaxed);
        MAXIMO.fetch_max(t, Ordering::Relaxed);
    }
    r
}

/// Lo medido desde la última vez, para una línea del registro.
#[allow(dead_code)]
pub fn tiempos() -> String {
    use std::fmt::Write as _;
    let c = |x: &AtomicU64| x.swap(0, Ordering::Relaxed);
    let us = |t: u64| t * 10 / 192;
    let mut s = String::new();
    let mut total = 0;
    for (i, nombre) in ["2040 B", "4 KiB", "16 KiB", "64 KiB", "1 MiB", "mas"]
        .iter()
        .enumerate()
    {
        let (n, t) = (c(&VECES[i]), us(c(&TICKS[i])));
        total += t;
        let _ = write!(s, "; {nombre}: {n} en {t} us");
    }
    let (lentos, maximo) = (c(&LENTOS), us(c(&MAXIMO)));
    format!("{total} us entre todos los hilos, {lentos} de mas de 100 us (el mayor {maximo} us){s}")
}

/// Los pedidos a `malloc`, los `free` y los lotes tomados desde la última vez, de las clases chicas o de las grandes.
#[allow(dead_code)]
pub fn cuentas(grandes: bool) -> (u64, u64, u64) {
    let c = |x: &[AtomicU64; 2]| x[grandes as usize].swap(0, Ordering::Relaxed);
    (c(&A_MALLOC), c(&A_FREE), c(&LLEVADOS))
}

/// Lo que hay ahora en el depósito de las clases grandes, en KiB (el de una clase ocupada no se cuenta).
#[allow(dead_code)]
pub fn grandes_guardados() -> usize {
    let de =
        |c: usize| DEPOSITOS[c].con(|(_, n)| *n).unwrap_or(0) * por_lote(c) as usize * bytes(c);
    (CHICAS..CLASES).map(de).sum::<usize>() >> 10
}

/// El asignador: el del sistema con lo guardado adelante.
pub struct Bloques;

#[cold]
#[inline(never)]
fn a_malloc(clase: usize) -> *mut u8 {
    sumar(&A_MALLOC, clase);
    // SAFETY: una disposición válida y no vacía.
    medido(bytes(clase), Que::Pedir, || unsafe {
        System.alloc(disposicion(clase))
    })
}

#[cold]
#[inline(never)]
unsafe fn a_free(p: *mut u8, clase: usize) {
    sumar(&A_FREE, clase);
    // SAFETY: `p` lo dio `a_malloc` con esta misma clase.
    medido(bytes(clase), Que::Soltar, || unsafe {
        System.dealloc(p, disposicion(clase))
    });
}

/// Suelta una lista entera.
unsafe fn soltar(mut lista: Lista, clase: usize) {
    while lista.cuantos != 0 {
        // SAFETY: bloques libres de esa clase, que nadie más tiene.
        unsafe { a_free(lista.sacar(), clase) };
    }
}

/// El lote en uso está vacío: el otro, uno del depósito, o `malloc`.
#[cold]
#[inline(never)]
fn reponer(h: &mut Hilo, clase: usize) -> *mut u8 {
    if h.otro[clase].cuantos != 0 {
        h.en_uso[clase] = std::mem::replace(&mut h.otro[clase], VACIA);
    } else if let Some(primero) = DEPOSITOS[clase].llevar() {
        sumar(&LLEVADOS, clase);
        let cuantos = por_lote(clase);
        h.en_uso[clase] = Lista { primero, cuantos };
        h.bytes += cuenta(clase) * cuantos as usize;
    } else {
        return a_malloc(clase);
    }
    h.bytes -= cuenta(clase);
    // SAFETY: la lista recién puesta no está vacía.
    unsafe { h.en_uso[clase].sacar() }
}

/// El lote en uso está lleno: pasa a ser el otro, y el otro (si estaba lleno) va al depósito.
#[cold]
#[inline(never)]
unsafe fn correr(h: &mut Hilo, clase: usize) {
    let sobra = std::mem::replace(&mut h.otro[clase], h.en_uso[clase]);
    h.en_uso[clase] = VACIA;
    if sobra.cuantos != 0 {
        h.bytes -= cuenta(clase) * sobra.cuantos as usize;
        if !DEPOSITOS[clase].dejar(sobra.primero) {
            // SAFETY: el lote ya no es del hilo ni del depósito.
            unsafe { soltar(sobra, clase) };
        }
    }
}

/// Lo guardado por el hilo que termina vuelve al sistema.
#[allow(dead_code)]
#[inline(never)]
pub fn fin_de_hilo() {
    HILO.with(|h| {
        // SAFETY: sólo este hilo toca lo suyo, y `soltar` no vuelve a entrar acá.
        let h = unsafe { &mut *h.get() };
        for clase in 1..CLASES {
            for lista in [&mut h.en_uso[clase], &mut h.otro[clase]] {
                // SAFETY: la lista deja de ser del hilo antes de soltarse.
                unsafe { soltar(std::mem::replace(lista, VACIA), clase) };
            }
        }
        h.bytes = 0;
    });
}

// SAFETY: cada bloque es de `System`, del tamaño de su clase (al menos el pedido) y alineado a 16; está en
// una sola lista o en manos de quien lo pidió. Lo que no es de una clase va a `System` tal cual.
unsafe impl GlobalAlloc for Bloques {
    #[inline]
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let Some(clase) = clase(layout) else {
            // SAFETY: el contrato de `alloc`.
            return medido(layout.size(), Que::Pedir, || unsafe { System.alloc(layout) });
        };
        if clase >= HASTA_CLASE.load(Ordering::Relaxed) {
            return a_malloc(clase);
        }
        HILO.with(|h| {
            // SAFETY: sólo este hilo, y nada de acá adentro vuelve a pedir memoria por este asignador.
            let h = unsafe { &mut *h.get() };
            if h.en_uso[clase].cuantos == 0 {
                return reponer(h, clase);
            }
            h.bytes -= cuenta(clase);
            // SAFETY: no está vacía.
            unsafe { h.en_uso[clase].sacar() }
        })
    }

    #[inline]
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if clase(layout).is_none() {
            // SAFETY: el contrato de `alloc_zeroed`.
            return medido(layout.size(), Que::Pedir, || unsafe {
                System.alloc_zeroed(layout)
            });
        }
        // SAFETY: el contrato de `alloc`; el bloque tiene al menos `size` bytes.
        unsafe {
            let p = self.alloc(layout);
            if !p.is_null() {
                p.write_bytes(0, layout.size());
            }
            p
        }
    }

    #[inline]
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        let Some(clase) = clase(layout) else {
            // SAFETY: el contrato de `dealloc`: lo dio `System` con esta disposición.
            return medido(layout.size(), Que::Soltar, || unsafe {
                System.dealloc(p, layout)
            });
        };
        HILO.with(|h| {
            // SAFETY: como en `alloc`.
            let h = unsafe { &mut *h.get() };
            if h.bytes + cuenta(clase) > TOPE || clase >= HASTA_CLASE.load(Ordering::Relaxed) {
                // SAFETY: el bloque es de esta clase.
                return unsafe { a_free(p, clase) };
            }
            // SAFETY: el bloque está libre y es de esta clase.
            unsafe {
                if h.en_uso[clase].cuantos == por_lote(clase) {
                    correr(h, clase);
                }
                h.en_uso[clase].poner(p);
            }
            h.bytes += cuenta(clase);
        });
    }

    #[inline]
    unsafe fn realloc(&self, p: *mut u8, layout: Layout, nuevo: usize) -> *mut u8 {
        // SAFETY: el llamador garantiza que `nuevo` con esta alineación es una disposición válida.
        let otra = unsafe { Layout::from_size_align_unchecked(nuevo, layout.align()) };
        match (clase(layout), clase(otra)) {
            // SAFETY: el contrato de `realloc`.
            (None, None) => medido(nuevo, Que::Agrandar, || unsafe {
                System.realloc(p, layout, nuevo)
            }),
            (Some(a), Some(b)) if a == b => p,
            // SAFETY: el bloque nuevo es otro; se copia lo que entra en los dos.
            _ => unsafe {
                let q = self.alloc(otra);
                if !q.is_null() {
                    q.copy_from_nonoverlapping(p, layout.size().min(nuevo));
                    self.dealloc(p, layout);
                }
                q
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[global_allocator]
    static A: Bloques = Bloques;

    fn azar(x: &mut u64) -> usize {
        *x ^= *x << 13;
        *x ^= *x >> 7;
        *x ^= *x << 17;
        (*x >> 20) as usize
    }

    /// Un bloque con su marca en cada byte.
    struct Marcado(*mut u8, Layout, u8);
    // SAFETY: un bloque de memoria de un solo dueño.
    unsafe impl Send for Marcado {}
    impl Marcado {
        fn nuevo(x: &mut u64) -> Self {
            let n = azar(x) % if azar(x) % 4 == 0 { 5000 } else { 600 } + 1;
            let l = Layout::from_size_align(n, 1 << (azar(x) % 7)).unwrap();
            let ceros = azar(x) % 4 == 0;
            // SAFETY: `n` no es 0.
            let p = unsafe {
                if ceros {
                    A.alloc_zeroed(l)
                } else {
                    A.alloc(l)
                }
            };
            assert!(!p.is_null() && p as usize % l.align() == 0);
            let m = azar(x) as u8;
            // SAFETY: el bloque tiene `n` bytes.
            unsafe {
                assert!(!ceros || (0..n).all(|i| *p.add(i) == 0));
                p.write_bytes(m, n);
            }
            Marcado(p, l, m)
        }
        fn mirar(&self, n: usize) {
            // SAFETY: los primeros `n` bytes son del bloque y están escritos.
            assert!(
                unsafe { (0..n).all(|i| *self.0.add(i) == self.2) },
                "pisado"
            );
        }
        fn cambiar(&mut self, x: &mut u64) {
            let n = azar(x) % 5000 + 1;
            self.mirar(self.1.size());
            // SAFETY: el bloque es de este asignador con esa disposición.
            self.0 = unsafe { A.realloc(self.0, self.1, n) };
            self.mirar(n.min(self.1.size()));
            self.1 = Layout::from_size_align(n, self.1.align()).unwrap();
            unsafe { self.0.write_bytes(self.2, n) };
        }
    }
    impl Drop for Marcado {
        fn drop(&mut self) {
            self.mirar(self.1.size());
            // SAFETY: como en `cambiar`.
            unsafe { A.dealloc(self.0, self.1) };
        }
    }

    /// Ocho hilos piden, agrandan, se pasan bloques en ronda y los sueltan: ninguno se pisa.
    #[test]
    fn nadie_pisa_el_bloque_de_otro() {
        let (tx, mut rx): (Vec<_>, Vec<_>) = (0..8).map(|_| mpsc::channel::<Marcado>()).unzip();
        let hilos: Vec<_> = (0..8usize)
            .map(|k| {
                let (otro, mio) = (tx[(k + 1) % 8].clone(), rx.remove(0));
                std::thread::spawn(move || {
                    let mut x = 0x9e37_79b9_7f4a_7c15u64.wrapping_mul(k as u64 + 1);
                    let mut vivos: Vec<Marcado> = Vec::new();
                    for vuelta in 0..300_000 {
                        match azar(&mut x) % 8 {
                            0..=3 => vivos.push(Marcado::nuevo(&mut x)),
                            4 if !vivos.is_empty() => {
                                let i = azar(&mut x) % vivos.len();
                                vivos[i].cambiar(&mut x);
                            }
                            5 if !vivos.is_empty() => {
                                let i = azar(&mut x) % vivos.len();
                                let _ = otro.send(vivos.swap_remove(i));
                            }
                            _ => {
                                if !vivos.is_empty() {
                                    let i = azar(&mut x) % vivos.len();
                                    drop(vivos.swap_remove(i));
                                }
                            }
                        }
                        while let Ok(b) = mio.try_recv() {
                            drop(b);
                        }
                        if vuelta % 1000 == 0 {
                            vivos.truncate(200);
                        }
                    }
                    drop(vivos);
                    let guardado = HILO.with(|h| unsafe {
                        let h = &*h.get();
                        let suma: usize = (1..CLASES)
                            .map(|c| (h.en_uso[c].cuantos + h.otro[c].cuantos) as usize * cuenta(c))
                            .sum();
                        assert_eq!(suma, h.bytes);
                        h.bytes
                    });
                    assert!(guardado <= TOPE + 8192);
                    fin_de_hilo();
                })
            })
            .collect();
        drop(tx);
        for h in hilos {
            h.join().unwrap();
        }
    }

    /// Uno pide y otro suelta, como el principal y el de render: los lotes vuelven por el depósito.
    #[test]
    fn lo_que_suelta_otro_hilo_vuelve() {
        let (tx, rx) = mpsc::sync_channel::<Vec<Marcado>>(1);
        let suelta = std::thread::spawn(move || rx.into_iter().for_each(drop));
        let l = Layout::from_size_align(100, 8).unwrap();
        for _ in 0..2000 {
            let lote = (0..200)
                .map(|_| {
                    // SAFETY: 100 bytes, escritos enteros.
                    let p = unsafe { A.alloc(l) };
                    unsafe { p.write_bytes(7, 100) };
                    Marcado(p, l, 7)
                })
                .collect();
            tx.send(lote).unwrap();
        }
        drop(tx);
        suelta.join().unwrap();
        let llevados = LLEVADOS[0].load(Ordering::Relaxed);
        println!(
            "lotes tomados del depósito: {llevados} (400000 pedidos en lotes de {})",
            por_lote(6)
        );
        assert!(llevados > 3000);
    }

    /// Lo mismo con los de 2 a 4 KiB, y apagándolos: entonces van todos al sistema y los chicos siguen guardados.
    #[test]
    fn los_grandes_vuelven_y_se_apagan() {
        let ronda = |cuadros: usize| {
            let (tx, rx) = mpsc::sync_channel::<Vec<Marcado>>(1);
            let suelta = std::thread::spawn(move || rx.into_iter().for_each(drop));
            for _ in 0..cuadros {
                let lote = (0..100)
                    .map(|i| {
                        let l = Layout::from_size_align(2048 + i % 8 * 256, 8).unwrap();
                        // SAFETY: un bloque de ese tamaño, escrito entero.
                        let p = unsafe { A.alloc(l) };
                        unsafe { p.write_bytes(9, l.size()) };
                        Marcado(p, l, 9)
                    })
                    .collect();
                tx.send(lote).unwrap();
            }
            drop(tx);
            suelta.join().unwrap();
        };
        let _ = cuentas(true);
        ronda(1000);
        let (pedidos, sueltos, lotes) = cuentas(true);
        println!(
            "grandes: {pedidos} a malloc, {sueltos} a free, {lotes} lotes, {} KiB",
            grandes_guardados()
        );
        assert!(lotes > 10_000);
        assert!(
            grandes_guardados() << 10 <= LOTES * 4 * (CHICAS..CLASES).map(bytes).sum::<usize>()
        );
        sin_grandes();
        let antes = A_MALLOC[1].load(Ordering::Relaxed);
        ronda(100);
        let despues = A_MALLOC[1].load(Ordering::Relaxed);
        HASTA_CLASE.store(CLASES, Ordering::Relaxed);
        assert!(despues - antes >= 10_000);
    }

    #[test]
    fn dice_que_tamanos_van_al_sistema() {
        // Tamaños que ninguna otra prueba pide.
        let (a, b) = (77_712, 155_424);
        for _ in 0..3 {
            por_tamano(a, Que::Pedir, 19_200_000);
        }
        por_tamano(b, Que::Agrandar, 192_000_000);
        por_tamano(a, Que::Soltar, 1_920_000);
        let s = tamanos();
        assert!(s.starts_with("agrandar 155424 B: 1 en 10000000 us; pedir 77712 B: 3 en 3000000 us; soltar 77712 B: 1 en 100000 us; "), "{s}");
        assert!(!tamanos().contains("77712"));
        // Con la tabla llena se cuenta aparte, sin perderlo.
        for n in 0..4 * TAMANOS {
            por_tamano(200_000 + n, Que::Pedir, 0);
        }
        assert!(!tamanos().contains("tabla: 0 en"));
    }

    #[test]
    fn las_clases_cubren_su_tamano() {
        assert_eq!((MAYOR_CHICO, MENOR_GRANDE, MAYOR), (2040, 2056, 4104));
        for n in 0..=MAYOR {
            let c = clase(Layout::from_size_align(n, 8).unwrap()).unwrap();
            assert!(c < CLASES && bytes(c) >= n && (n <= 24 || bytes(c - 1) < n));
            assert!(por_lote(c) >= 2);
        }
        assert!(clase(Layout::from_size_align(MAYOR + 1, 8).unwrap()).is_none());
        assert!(clase(Layout::from_size_align(64, 32).unwrap()).is_none());
    }
}
