//! Una marca de perf cada 120 presentaciones. Ninguna espera por las sondas.
use crate::{compat, log_al_archivo as log};
use std::fmt::Write;
use std::sync::{atomic::Ordering, mpsc, Mutex, OnceLock};

unsafe extern "C" {
    fn envGetMainThreadHandle() -> u32;
    fn svcGetSystemTick() -> u64;
    fn svcGetThreadId(out: *mut u64, handle: u32) -> u32;
    fn svcSetThreadCoreMask(handle: u32, preferred: i32, mask: u32) -> u32;
    fn svcGetThreadCoreMask(preferred: *mut i32, mask: *mut u64, handle: u32) -> u32;
    fn svcGetThreadPriority(out: *mut i32, handle: u32) -> u32;
    fn svcGetInfo(out: *mut u64, id: u32, handle: u32, sub: u64) -> u32;
}

const N: u64 = 120;
type Marca = (u64, u64, u64);
static CANALES: OnceLock<Vec<mpsc::SyncSender<Marca>>> = OnceLock::new();
static NOMBRES: Mutex<Vec<(u64, String)>> = Mutex::new(Vec::new());

fn nombre() {
    let id = compat::hilo_actual();
    let mut nombres = NOMBRES.lock().unwrap_or_else(|e| e.into_inner());
    if id != 0 && nombres.len() < 512 {
        nombres.push((id, std::thread::current().name().unwrap_or("?").into()));
    }
}

pub fn activar() {
    let _ = qos::OBSERVAR_HILO.set(nombre);
}

pub fn iniciar() {
    if qos::OBSERVAR_HILO.get().is_none() {
        return;
    }
    let mut canales = Vec::new();
    for c in 0..3 {
        let (tx, rx) = mpsc::sync_channel(1);
        let coordina = canales.is_empty();
        match std::thread::Builder::new()
            .name(format!("sonda{c}"))
            .stack_size(128 << 10)
            .spawn(move || medir(c, rx, coordina))
        {
            Ok(_) => canales.push(tx),
            Err(e) => log(&format!("[cpu] sin sonda {c} {e}")),
        }
    }
    let _ = CANALES.set(canales);
    let _ = d3d9_wgpu::latido::VENTANA_CPU.set(|f, d| {
        let t = reloj();
        for tx in CANALES.get().unwrap() {
            // Si falta una marca se invalida el intervalo al recibir la siguiente.
            let _ = tx.try_send((f, d, t));
        }
    });
}

fn reloj() -> u64 {
    unsafe { svcGetSystemTick() }
}

fn ms(t: u64) -> f64 {
    t as f64 / 19200.0
}

fn tramo(antes: (u64, u64), f: u64, t: u64) -> Option<u64> {
    (antes.0 != 0 && f.checked_sub(antes.0) == Some(N) && t > antes.1).then(|| t - antes.1)
}

fn delta(a: Option<u64>, b: Option<u64>) -> Option<u64> {
    b?.checked_sub(a?)
}

fn ocupacion(dt: Option<u64>, libre: Option<u64>) -> (Option<u64>, Option<u64>) {
    let idle = libre.filter(|&x| dt.is_some_and(|t| x <= t));
    (idle, dt.zip(idle).map(|(t, i)| t - i))
}

fn por_cuadro(t: Option<u64>) -> String {
    t.map_or_else(|| "-".into(), |x| format!("{:.3}", ms(x) / N as f64))
}

#[derive(Default)]
struct Avisos(u32);
impl Avisos {
    fn falla(&mut self, bit: u32, que: &str, rc: u32) -> bool {
        if rc != 0 && self.0 & (1 << bit) == 0 {
            self.0 |= 1 << bit;
            log(&format!("[cpu] {que} consulta={bit} rc={rc:#x}"));
        }
        rc != 0
    }
}

fn info(tipo: u32, h: u32, sub: u64) -> Result<u64, u32> {
    let mut t = 0;
    let rc = unsafe { svcGetInfo(&mut t, tipo, h, sub) };
    if rc == 0 {
        Ok(t)
    } else {
        Err(rc)
    }
}

fn medir(c: i32, rx: mpsc::Receiver<Marca>, coordina: bool) {
    nombre();
    let mut avisos = Avisos::default();
    let rc = unsafe { svcSetThreadCoreMask(0xffff8000, c, 1 << c) };
    let mut fijada = !avisos.falla(c as u32, "afinidad sonda", rc);
    let mut anterior = (0, 0);
    let mut libre = None;
    let mut cpu = Hilos::default();
    for (f, d, marca) in rx {
        let inicio = reloj();
        // El subtipo explícito falla si la sonda no está en ese núcleo.
        let dato = if fijada {
            info(10, 0, c as u64)
                .map_err(|rc| {
                    avisos.falla(c as u32, "IdleTickCount núcleo", rc);
                    fijada = false;
                })
                .ok()
        } else {
            None
        };
        let dt = tramo(anterior, f, inicio);
        let (idle, busy) = ocupacion(dt, delta(libre, dato));
        let mut s = format!(
            "[cpu] f={f} c={c} dibujos={:.1} ms={} libre={} uso={} demora={:.3}",
            d as f64 / N as f64,
            por_cuadro(dt),
            por_cuadro(idle),
            por_cuadro(busy),
            ms(inicio - marca)
        );
        if coordina {
            cpu.tomar(&mut s, dt.is_some(), &mut avisos);
        }
        let _ = write!(s, " muestreo={:.3}", ms(reloj() - inicio));
        log(&s);
        anterior = (f, inicio);
        libre = dato;
    }
}

#[derive(Default, Clone, Copy)]
struct Fila {
    id: u64,
    ticks: [Option<u64>; 4],
}

#[derive(Default)]
struct Hilos {
    filas: Vec<Fila>,
    tipo: Option<u32>,
    probado: bool,
}

fn diferencias(a: Fila, b: Fila) -> [Option<u64>; 4] {
    if a.id == 0 || a.id != b.id {
        return [None; 4];
    }
    let mut d = std::array::from_fn(|i| delta(a.ticks[i], b.ticks[i]));
    // Las cuatro lecturas no son atómicas. Si la diferencia supera 1 ms
    // por ventana, conservar sólo el total y señalar el reparto dudoso.
    if let [Some(t), Some(x), Some(y), Some(z)] = d {
        if t.abs_diff(x.saturating_add(y).saturating_add(z)) > 19200 {
            d[1..].fill(None);
        }
    }
    d
}

impl Hilos {
    fn tomar(&mut self, s: &mut String, valido: bool, avisos: &mut Avisos) {
        let base = unsafe { envGetMainThreadHandle() };
        if !self.probado {
            self.probado = true;
            for tipo in [25, 0xf0000002] {
                match info(tipo, base, u64::MAX) {
                    Ok(_) => {
                        self.tipo = Some(tipo);
                        let _ = write!(s, " tipo={tipo:#x}");
                        break;
                    }
                    Err(rc) => log(&format!("[cpu] ThreadTickCount {tipo:#x} rc={rc:#x}")),
                }
            }
        }
        let n = compat::HILOS_N.load(Ordering::Relaxed);
        let tope = n.min(compat::HILOS.len());
        self.filas.resize(tope + 1, Fila::default());
        let _ = write!(s, " registrados={tope}/{n}");
        for i in 0..=tope {
            let h = if i == 0 {
                base
            } else {
                compat::HILOS[i - 1].load(Ordering::Relaxed)
            };
            let anterior = std::mem::take(&mut self.filas[i]);
            let mut id = 0;
            if h == 0
                || avisos.falla(4, "id (puede haber terminado)", unsafe {
                    svcGetThreadId(&mut id, h)
                })
            {
                continue;
            }
            if self.filas[..i].iter().any(|a| a.id == id) {
                continue;
            }
            let mut fila = Fila {
                id,
                ..Fila::default()
            };
            if let Some(tipo) = self.tipo {
                for (j, sub) in [u64::MAX, 0, 1, 2].into_iter().enumerate() {
                    match info(tipo, h, sub) {
                        Ok(t) => fila.ticks[j] = Some(t),
                        Err(rc) => {
                            avisos.falla(8 + j as u32, "ticks total/0/1/2", rc);
                        }
                    }
                }
            }
            let mut pref = -1;
            let mut mask = 0;
            let mut prio = -1;
            let afin = unsafe { svcGetThreadCoreMask(&mut pref, &mut mask, h) };
            let prioridad = unsafe { svcGetThreadPriority(&mut prio, h) };
            let mut fin = 0;
            if avisos.falla(4, "id al final", unsafe { svcGetThreadId(&mut fin, h) }) || fin != id {
                continue;
            }
            self.filas[i] = fila;
            let _ = write!(s, " h{i}");
            if anterior.id != id {
                let nombres = NOMBRES.lock().unwrap_or_else(|e| e.into_inner());
                let nombre = nombres
                    .iter()
                    .find(|x| x.0 == id)
                    .map_or("?", |x| x.1.as_str());
                let _ = write!(s, "({id},{nombre})");
            }
            if !avisos.falla(5, "máscara", afin) {
                let _ = write!(s, "@{pref}/{mask:x}");
            }
            if !avisos.falla(6, "prioridad", prioridad) {
                let _ = write!(s, "p{prio}");
            }
            if valido {
                let valores = diferencias(anterior, fila);
                if valores[1..].iter().any(Option::is_none)
                    && anterior.id == id
                    && anterior
                        .ticks
                        .iter()
                        .chain(&fila.ticks)
                        .all(Option::is_some)
                    && avisos.0 & (1 << 12) == 0
                {
                    avisos.0 |= 1 << 12;
                    log("[cpu] reparto por núcleo inconsistente, se omite");
                }
                let datos = valores.map(por_cuadro);
                let _ = write!(s, "={}", datos.join("/"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ventanas() {
        assert_eq!(tramo((0, 0), 120, 99), None);
        assert_eq!(tramo((124, 10), 244, 99), Some(89));
        assert_eq!(tramo((124, 10), 364, 99), None);
        assert_eq!(tramo((124, 10), 244, 8), None);
    }
    #[test]
    fn ocupacion_parcial() {
        assert_eq!(ocupacion(Some(80), Some(20)), (Some(20), Some(60)));
        assert_eq!(ocupacion(Some(80), Some(85)), (None, None));
        assert_eq!(ocupacion(None, Some(20)), (None, None));
        assert_eq!(ocupacion(Some(80), None), (None, None));
    }
    #[test]
    fn unidad() {
        assert_eq!(por_cuadro(Some(19200 * 120 * 80)), "80.000");
        assert_eq!(por_cuadro(None), "-");
    }
    #[test]
    fn parciales() {
        let a = Fila {
            id: 9,
            ticks: [Some(99); 4],
        };
        let b = Fila {
            id: 9,
            ticks: [Some(100), None, Some(70), Some(99)],
        };
        assert_eq!(diferencias(a, b), [Some(1), None, None, Some(0)]);
        assert_eq!(diferencias(a, Fila { id: 8, ..b }), [None; 4]);
    }
    #[test]
    fn reparto_inconsistente() {
        let a = Fila {
            id: 1,
            ticks: [Some(0); 4],
        };
        let b = Fila {
            id: 1,
            ticks: [Some(50000), Some(0), Some(0), Some(0)],
        };
        assert_eq!(diferencias(a, b), [Some(50000), None, None, None]);
    }
    #[test]
    fn aviso_unico() {
        let mut a = Avisos::default();
        assert!(!a.falla(2, "ok", 0));
        assert!(a.falla(2, "error", 7));
        assert!(a.falla(2, "error", 7));
        assert_eq!(a.0, 4);
    }
}
