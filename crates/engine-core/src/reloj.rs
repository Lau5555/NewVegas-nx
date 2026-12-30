//! El reloj del hilo principal (`NVSW_RELOJ=1`, apagado si no se pone): en qué se va cada cuadro. Que el hilo esté
//! ocupado todo el cuadro no dice si trabaja: puede dar vueltas esperando a otro. Separa cuatro partes:
//!
//! - **trabajo**: corriendo, sin contar las vueltas;
//! - **espera**: dormido en una espera que [`crate::hitch`] ya anota (candados, objetos, `Sleep`, render);
//! - **vueltas**: corriendo sin hacer nada: las colas de tareas vacías con la entrada de otro hilo abierta
//!   ([`Vacio`]) y lo que las esperas anotadas pasaron girando;
//! - **parado**: sin correr y sin espera anotada: otro hilo le sacó el núcleo, una espera que nadie anota o la
//!   consola suspendida.
//!
//! Las vueltas dentro de las esperas son un mínimo: salen de comparar lo esperado con lo que el hilo no corrió.
//! Necesita los contadores de `hitch` prendidos y el tiempo de procesador del hilo (en la consola, firmware 13 o
//! posterior); sin ese tiempo la línea lo dice y no reparte. Todo queda en memoria: una línea cada
//! [`CUADROS_POR_LINEA`] cuadros y una por cuadro lento, hasta [`LENTOS_MAXIMO`].

use crate::hitch::{self, Count};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::OnceLock;
use std::time::Instant;

/// Cada cuántos cuadros sale el resumen (medio minuto a 30 por segundo).
pub const CUADROS_POR_LINEA: u32 = 900;
/// Un cuadro más largo que esto llega tarde para 30 por segundo.
const TARDE_NS: u64 = 34_000_000;
/// Un cuadro de esta duración tiene su propia línea.
const LENTO_NS: u64 = 100_000_000;
/// Las líneas de cuadros lentos que se escriben como mucho en una partida.
const LENTOS_MAXIMO: u32 = 64;

const ESPERAS: [(Count, &str); 8] = [
    (Count::KernelWaitNs, "kernel"),
    (Count::DeviceWaitNs, "dispositivo"),
    (Count::SectionWaitNs, "sección"),
    (Count::ObjectWaitNs, "objeto"),
    (Count::SleepNs, "sleep"),
    (Count::PresentWaitNs, "present"),
    (Count::ReplyWaitNs, "respuesta"),
    (Count::QueueFullNs, "cola llena"),
];

static VACIO_NS: AtomicU64 = AtomicU64::new(0);
static VACIO_VUELTAS: AtomicU64 = AtomicU64::new(0);

/// Si el reloj está pedido.
#[inline]
pub fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("NVSW_RELOJ").is_ok_and(|v| v.trim() == "1"))
}

/// El tiempo de procesador del hilo del juego al terminar su último cuadro (ns); `u64::MAX`: no se sabe.
static CPU_JUEGO: AtomicU64 = AtomicU64::new(u64::MAX);

/// El hilo del juego terminó un cuadro: anota cuánto procesador lleva usado. La llama ese hilo justo antes de
/// devolverle el motor al anfitrión ([`crate::thread_host::end_main_frame`]). El hilo del anfitrión, que escribe las
/// líneas, sólo espera al juego: su propio tiempo no dice nada (en la b273 daba 0,11 ms por cuadro).
#[inline]
pub fn anotar_juego() {
    if on() || cfg!(test) {
        CPU_JUEGO.store(cpu_de_este_hilo().unwrap_or(u64::MAX), Relaxed);
    }
}

/// Lo que anotó [`anotar_juego`], para [`Reloj::cuadro`].
pub fn cpu_del_juego() -> Option<u64> {
    Some(CPU_JUEGO.load(Relaxed)).filter(|&n| n != u64::MAX)
}

/// El tiempo de procesador del hilo que llama (ns).
fn cpu_de_este_hilo() -> Option<u64> {
    #[cfg(all(target_os = "horizon", target_arch = "aarch64"))]
    {
        unsafe extern "C" {
            fn svcGetInfo(out: *mut u64, id: u32, handle: u32, id1: u64) -> u32;
        }
        /// `InfoType_ThreadTickCount` y `CUR_THREAD_HANDLE` de libnx; `u64::MAX`: en todos los núcleos.
        const THREAD_TICKS: u32 = 25;
        const CUR_THREAD: u32 = 0xffff_8000;
        let mut t = 0u64;
        // SAFETY: consulta la cuenta del propio hilo y la deja en una variable local.
        let ok = unsafe { svcGetInfo(&mut t, THREAD_TICKS, CUR_THREAD, u64::MAX) } == 0;
        ok.then(|| (u128::from(t) * 625 / 12) as u64)
    }
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        crate::thread_cpu::own_clock().map(|c| c.0)
    }
    #[cfg(not(any(
        all(target_os = "horizon", target_arch = "aarch64"),
        target_os = "linux",
        target_os = "macos"
    )))]
    {
        None
    }
}

fn ahora() -> u64 {
    static INICIO: OnceLock<Instant> = OnceLock::new();
    INICIO.get_or_init(Instant::now).elapsed().as_nanos() as u64
}

fn esperas() -> [u64; 8] {
    ESPERAS.map(|(c, _)| hitch::read(c))
}

/// Las vueltas del hilo principal sobre una cola vacía, mientras se vacía. Lee el reloj al empezar y al terminar cada
/// racha, no en cada vuelta. Lo que una racha pasó en esperas anotadas no se cuenta otra vez.
pub struct Vacio {
    on: bool,
    /// El comienzo de la racha y lo esperado hasta ahí.
    racha: Option<(u64, u64)>,
    vueltas: u64,
}

impl Vacio {
    /// `principal`: es el vaciado del hilo principal; el de otro hilo no se cuenta.
    #[inline]
    pub fn new(principal: bool) -> Vacio {
        Vacio {
            on: principal && on(),
            racha: None,
            vueltas: 0,
        }
    }

    /// Otra vuelta con la cola vacía.
    #[inline]
    pub fn vuelta(&mut self) {
        if self.on {
            self.vueltas += 1;
            if self.racha.is_none() {
                self.racha = Some((ahora(), esperas().iter().sum()));
            }
        }
    }

    /// Salió una tarea: termina la racha.
    #[inline]
    pub fn tarea(&mut self) {
        if let Some((desde, antes)) = self.racha.take() {
            let esperado = esperas().iter().sum::<u64>().saturating_sub(antes);
            let ns = ahora().saturating_sub(desde).saturating_sub(esperado);
            VACIO_NS.fetch_add(ns, Relaxed);
        }
    }
}

impl Drop for Vacio {
    fn drop(&mut self) {
        self.tarea();
        if self.vueltas != 0 {
            VACIO_VUELTAS.fetch_add(self.vueltas, Relaxed);
        }
    }
}

/// Los contadores acumulados en un momento.
#[derive(Clone, Copy, Debug, Default)]
struct Lectura {
    pared: u64,
    cpu: Option<u64>,
    esperas: [u64; 8],
    vacio: u64,
    vueltas: u64,
}

/// Un cuadro, o la suma de varios (ns).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Partes {
    cuadros: u64,
    /// Los que no tuvieron tiempo de procesador: su pared no está repartida.
    sin_cpu: u64,
    pared: u64,
    trabajo: u64,
    espera: u64,
    vueltas_cola: u64,
    vueltas_espera: u64,
    parado: u64,
    veces: u64,
    por_espera: [u64; 8],
}

impl Partes {
    fn entre(a: &Lectura, b: &Lectura) -> Partes {
        let pared = b.pared.saturating_sub(a.pared);
        let por_espera: [u64; 8] =
            std::array::from_fn(|i| b.esperas[i].saturating_sub(a.esperas[i]));
        let mut p = Partes {
            cuadros: 1,
            pared,
            veces: b.vueltas.saturating_sub(a.vueltas),
            por_espera,
            ..Partes::default()
        };
        let (Some(antes), Some(despues)) = (a.cpu, b.cpu) else {
            p.sin_cpu = 1;
            return p;
        };
        // Los dos relojes no se leen en el mismo instante, y una espera puede estar dentro de otra.
        let cpu = despues.saturating_sub(antes).min(pared);
        let quieto = pared - cpu;
        let esperado = por_espera.iter().sum::<u64>().min(pared);
        p.espera = esperado.min(quieto);
        p.parado = quieto - p.espera;
        p.vueltas_espera = esperado - p.espera;
        p.vueltas_cola = b.vacio.saturating_sub(a.vacio).min(cpu - p.vueltas_espera);
        p.trabajo = cpu - p.vueltas_espera - p.vueltas_cola;
        p
    }

    fn sumar(&mut self, o: &Partes) {
        self.cuadros += o.cuadros;
        self.sin_cpu += o.sin_cpu;
        self.pared += o.pared;
        self.trabajo += o.trabajo;
        self.espera += o.espera;
        self.vueltas_cola += o.vueltas_cola;
        self.vueltas_espera += o.vueltas_espera;
        self.parado += o.parado;
        self.veces += o.veces;
        for (s, n) in self.por_espera.iter_mut().zip(o.por_espera) {
            *s += n;
        }
    }

    /// El reparto, en ms por cuadro.
    fn texto(&self) -> String {
        let ms = |ns: u64| ns as f64 / 1e6 / self.cuadros.max(1) as f64;
        let mut t = format!("{:.2} ms", ms(self.pared));
        if self.sin_cpu == 0 {
            t += &format!(
                " = trabajo {:.2} + espera {:.2} + vueltas {:.2} (colas {:.2}, en esperas {:.2}) + parado {:.2}",
                ms(self.trabajo),
                ms(self.espera),
                ms(self.vueltas_cola + self.vueltas_espera),
                ms(self.vueltas_cola),
                ms(self.vueltas_espera),
                ms(self.parado),
            );
        } else {
            t += &format!(", sin repartir ({} sin tiempo de procesador)", self.sin_cpu);
        }
        t += &format!("; {} vueltas de cola", self.veces);
        // Sólo las esperas que pesan: 0,01 ms por cuadro o más.
        for ((_, nombre), ns) in ESPERAS.iter().zip(self.por_espera) {
            if ms(ns) >= 0.01 {
                t += &format!("; {nombre} {:.2}", ms(ns));
            }
        }
        t
    }
}

/// El reloj de una partida: lo lleva el bucle del anfitrión.
#[derive(Default)]
pub struct Reloj {
    antes: Option<Lectura>,
    todos: Partes,
    tarde: Partes,
    lentos: u32,
}

impl Reloj {
    /// El reloj, si está pedido.
    pub fn from_env() -> Option<Reloj> {
        on().then(Reloj::default)
    }

    /// Terminó el cuadro `numero`: `cpu` es el tiempo de procesador del hilo del juego hasta ahora (ns, [`cpu_del_juego`]). Devuelve lo que haya
    /// para escribir, casi siempre nada.
    pub fn cuadro(&mut self, numero: u64, cpu: Option<u64>) -> Option<String> {
        self.con(
            numero,
            Lectura {
                pared: ahora(),
                cpu,
                esperas: esperas(),
                vacio: VACIO_NS.load(Relaxed),
                vueltas: VACIO_VUELTAS.load(Relaxed),
            },
        )
    }

    fn con(&mut self, numero: u64, l: Lectura) -> Option<String> {
        let antes = self.antes.replace(l)?;
        let p = Partes::entre(&antes, &l);
        self.todos.sumar(&p);
        if p.pared > TARDE_NS {
            self.tarde.sumar(&p);
        }
        let mut lineas = Vec::new();
        if p.pared >= LENTO_NS && self.lentos < LENTOS_MAXIMO {
            self.lentos += 1;
            lineas.push(format!("[reloj] cuadro lento {numero}: {}", p.texto()));
        }
        if self.todos.cuadros >= u64::from(CUADROS_POR_LINEA) {
            lineas.push(format!(
                "[reloj] hasta el {numero}, {} cuadros, por cuadro: {}",
                self.todos.cuadros,
                self.todos.texto()
            ));
            if self.tarde.cuadros != 0 {
                lineas.push(format!(
                    "[reloj] de esos, {} de más de 34 ms: {}",
                    self.tarde.cuadros,
                    self.tarde.texto()
                ));
            }
            self.todos = Partes::default();
            self.tarde = Partes::default();
        }
        (!lineas.is_empty()).then(|| lineas.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    const MS: u64 = 1_000_000;

    fn lectura(pared: u64, cpu: Option<u64>, objeto: u64, vacio: u64) -> Lectura {
        let mut esperas = [0; 8];
        esperas[3] = objeto * MS;
        Lectura {
            pared: pared * MS,
            cpu: cpu.map(|c| c * MS),
            esperas,
            vacio: vacio * MS,
            vueltas: vacio,
        }
    }

    fn partes(pared: u64, cpu: Option<u64>, objeto: u64, vacio: u64) -> Partes {
        Partes::entre(
            &lectura(0, Some(0), 0, 0),
            &lectura(pared, cpu, objeto, vacio),
        )
    }

    /// (trabajo, espera, vueltas de cola, vueltas en esperas, parado), en ms.
    fn reparto(p: &Partes) -> [u64; 5] {
        [
            p.trabajo,
            p.espera,
            p.vueltas_cola,
            p.vueltas_espera,
            p.parado,
        ]
        .map(|n| n / MS)
    }

    #[test]
    fn cada_parte_va_a_su_lugar() {
        assert_eq!(reparto(&partes(30, Some(30), 0, 0)), [30, 0, 0, 0, 0]);
        // Dormido en la espera; girando en la espera; mitad y mitad.
        assert_eq!(reparto(&partes(30, Some(20), 10, 0)), [20, 10, 0, 0, 0]);
        assert_eq!(reparto(&partes(30, Some(30), 10, 0)), [20, 0, 0, 10, 0]);
        assert_eq!(reparto(&partes(30, Some(25), 10, 0)), [20, 5, 0, 5, 0]);
        assert_eq!(reparto(&partes(30, Some(30), 0, 12)), [18, 0, 12, 0, 0]);
        // Sin correr y sin espera anotada.
        assert_eq!(reparto(&partes(30, Some(18), 4, 3)), [15, 4, 3, 0, 8]);
    }

    /// Las partes suman la pared aunque los contadores no cierren entre sí.
    #[test]
    fn las_partes_siempre_suman_la_pared() {
        for pared in [0, 1, 30, 400] {
            for cpu in [0, 1, 17, 30, 500] {
                for objeto in [0, 5, 30, 900] {
                    for vacio in [0, 5, 30, 900] {
                        let p = partes(pared, Some(cpu), objeto, vacio);
                        assert_eq!(reparto(&p).iter().sum::<u64>(), pared, "{p:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn sin_tiempo_de_procesador_no_reparte() {
        let p = partes(30, None, 10, 2);
        assert_eq!((p.sin_cpu, reparto(&p)), (1, [0; 5]));
        assert!(p.texto().contains("sin repartir"), "{}", p.texto());
    }

    #[test]
    fn escribe_el_resumen_y_los_lentos_y_nada_mas() {
        let mut r = Reloj::default();
        assert_eq!(r.con(0, lectura(0, Some(0), 0, 0)), None);
        let mut t = 0;
        for n in 1..u64::from(CUADROS_POR_LINEA) {
            t += 30;
            assert_eq!(r.con(n, lectura(t, Some(t), 0, 0)), None);
        }
        t += 120;
        let s = r.con(900, lectura(t, Some(t - 90), 0, 0)).unwrap();
        let l: Vec<_> = s.lines().collect();
        assert_eq!(l.len(), 3, "{s}");
        assert!(l[0].contains("cuadro lento 900: 120.00 ms = trabajo 30.00"));
        assert!(l[0].contains("parado 90.00"), "{s}");
        assert!(l[1].contains("900 cuadros"), "{s}");
        assert!(l[2].contains("1 de más de 34 ms"), "{s}");
        assert_eq!(r.todos, Partes::default());
        // Los lentos tienen tope.
        let mut escritos = 1;
        for n in 901..1100 {
            t += 200;
            escritos += u32::from(r.con(n, lectura(t, Some(t), 0, 0)).is_some());
        }
        assert_eq!(escritos, LENTOS_MAXIMO);
    }

    /// Con los relojes de verdad: trabajar, girar en una cola vacía y dormir se distinguen.
    #[cfg(target_os = "linux")]
    #[test]
    fn con_relojes_de_verdad() {
        let leer = || Lectura {
            pared: ahora(),
            cpu: crate::thread_cpu::own_clock().map(|c| c.0),
            esperas: [0; 8],
            vacio: VACIO_NS.load(Relaxed),
            vueltas: VACIO_VUELTAS.load(Relaxed),
        };
        let girar = |ms| {
            let t = Instant::now();
            while t.elapsed() < Duration::from_millis(ms) {
                std::hint::spin_loop();
            }
        };
        let a = leer();
        girar(40);
        let mut v = Vacio {
            on: true,
            racha: None,
            vueltas: 0,
        };
        let t = Instant::now();
        while t.elapsed() < Duration::from_millis(30) {
            v.vuelta();
        }
        v.tarea();
        drop(v);
        std::thread::sleep(Duration::from_millis(50));
        let p = Partes::entre(&a, &leer());
        println!("{}", p.texto());
        assert!(p.veces > 100);
        // Con la PC cargada algo de lo corrido pasa a «parado»: sólo cotas que eso no rompe.
        assert!(p.vueltas_cola <= 60 * MS, "{p:?}");
        assert!(p.parado >= 49 * MS, "{p:?}");
        assert!(p.trabajo + p.vueltas_cola >= 20 * MS, "{p:?}");
    }

    #[test]
    fn apagado_o_en_otro_hilo_no_cuenta() {
        assert!(Reloj::from_env().is_none());
        let mut v = Vacio::new(true);
        v.vuelta();
        assert_eq!((v.vueltas, v.racha), (0, None));
        assert!(!Vacio::new(false).on);
    }
}
