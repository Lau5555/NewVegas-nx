//! `NVSW_CUENTA_ESCENA=N`: a line for each `Entry::Scene` of `N` ms or more, saying whether it held too many
//! draws, draws that were all slow, or a few very slow ones. Unset, nothing is timed.

use d3d9_stream::hitch;

/// A draw this long is counted apart (ns).
const LENTO_NS: u64 = 1_000_000;
/// The lines a session writes at most (they go to the SD card).
const LINEAS: u32 = 200;

/// The least time of a `Scene` that is written (ns), from the variable's text; `None`: off.
fn umbral(texto: Option<&str>) -> Option<u64> {
    let ms: f64 = texto?.trim().parse().ok()?;
    (ms.is_finite() && ms > 0.0).then_some((ms * 1e6) as u64)
}

fn encendido() -> Option<u64> {
    static ON: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
    *ON.get_or_init(|| umbral(std::env::var("NVSW_CUENTA_ESCENA").ok().as_deref()))
}

/// The time of a whole operation, whatever it does: [`Cuenta`] only sees the draws' loop.
pub(super) struct Operacion {
    nombre: &'static str,
    umbral: u64,
    inicio: u64,
}

impl Operacion {
    /// `None` when the option is off.
    pub(super) fn nueva(nombre: &'static str) -> Option<Self> {
        let umbral = encendido()?;
        Some(Self {
            nombre,
            umbral,
            inicio: hitch::mark(),
        })
    }

    /// It is over: its line, when it took long enough, with the templates before and after.
    pub(super) fn terminar(self, antes: usize, quedan: usize) {
        static ESCRITAS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        if let Some(linea) = self.linea(hitch::mark(), antes, quedan) {
            if ESCRITAS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < LINEAS {
                eprintln!("{linea}");
            }
        }
    }

    fn linea(&self, ahora: u64, antes: usize, quedan: usize) -> Option<String> {
        let total = ahora.saturating_sub(self.inicio);
        (total >= self.umbral).then(|| {
            format!(
                "[escena] operación {}: {:.1} ms; plantillas {antes}, quedan {quedan}",
                self.nombre,
                total as f64 / 1e6
            )
        })
    }
}

/// What the thread's core did meanwhile: idle while the thread did not run, the thread was waiting for something;
/// busy, other threads had the core.
fn nucleo(antes: Option<(u32, u64)>, ahora: Option<(u32, u64)>) -> String {
    match (antes, ahora) {
        (Some((a, t0)), Some((b, t1))) if a == b => {
            format!("núcleo {a} libre {:.1} ms", t1.saturating_sub(t0) as f64 / 1e6)
        }
        (Some((a, _)), Some((b, _))) => format!("pasó del núcleo {a} al {b}"),
        _ => "núcleo sin dato".to_owned(),
    }
}

/// One `Scene`'s times.
pub(super) struct Cuenta {
    umbral: u64,
    inicio: u64,
    cpu: Option<u64>,
    /// The core it started on and that core's idle time ([`hitch::core_idle`]).
    nucleo: Option<(u32, u64)>,
    marca: u64,
    dibujos: u32,
    preparar: u64,
    dibujar: u64,
    lentos: (u32, u64),
    /// The longest draw: its time, its place in the scene and its template.
    mayor: (u64, usize, u32),
}

impl Cuenta {
    /// Starts a `Scene`'s count; `None` when the option is off.
    pub(super) fn nueva() -> Option<Self> {
        let umbral = encendido()?;
        let mut c = Self::desde(umbral, hitch::mark(), hitch::thread_cpu());
        c.nucleo = hitch::core_idle();
        Some(c)
    }

    fn desde(umbral: u64, inicio: u64, cpu: Option<u64>) -> Self {
        Self {
            umbral,
            inicio,
            cpu,
            nucleo: None,
            marca: inicio,
            dibujos: 0,
            preparar: 0,
            dibujar: 0,
            lentos: (0, 0),
            mayor: (0, 0, 0),
        }
    }

    /// The next draw's registers are ready.
    pub(super) fn preparado(&mut self) {
        self.preparado_en(hitch::mark());
    }

    /// Draw `idx`, of template `plantilla`, is done.
    pub(super) fn dibujado(&mut self, idx: usize, plantilla: u32) {
        self.dibujado_en(hitch::mark(), idx, plantilla);
    }

    fn preparado_en(&mut self, ahora: u64) {
        self.preparar += ahora.saturating_sub(self.marca);
        self.marca = ahora;
    }

    fn dibujado_en(&mut self, ahora: u64, idx: usize, plantilla: u32) {
        let ns = ahora.saturating_sub(self.marca);
        self.marca = ahora;
        self.dibujos += 1;
        self.dibujar += ns;
        if ns >= LENTO_NS {
            self.lentos.0 += 1;
            self.lentos.1 += ns;
        }
        if ns > self.mayor.0 {
            self.mayor = (ns, idx, plantilla);
        }
    }

    /// The `Scene` of frame `cuadro` is over: its line, when it took long enough.
    pub(super) fn terminar(self, cuadro: u64) {
        static ESCRITAS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let ahora = hitch::mark();
        if ahora.saturating_sub(self.inicio) < self.umbral
            || ESCRITAS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) >= LINEAS
        {
            return;
        }
        let cpu = self
            .cpu
            .and_then(|c| Some(hitch::thread_cpu()?.saturating_sub(c)));
        if let Some(linea) = self.linea(ahora, cpu) {
            let nucleo = nucleo(self.nucleo, hitch::core_idle());
            eprintln!("{linea}; cuadro {cuadro}, {nucleo}");
        }
    }

    fn linea(&self, ahora: u64, cpu: Option<u64>) -> Option<String> {
        let total = ahora.saturating_sub(self.inicio);
        if total < self.umbral {
            return None;
        }
        let ms = |n: u64| n as f64 / 1e6;
        let cpu = cpu.map_or("sin dato".to_owned(), |c| format!("{:.1} ms", ms(c)));
        Some(format!(
            "[escena] {:.1} ms, en el procesador {cpu}; {} dibujos, {:.1} us cada uno; preparar {:.1} ms, dibujar \
             {:.1} ms; {} de 1 ms o más suman {:.1} ms; el mayor {:.2} ms (dibujo {}, plantilla {})",
            ms(total),
            self.dibujos,
            total as f64 / 1e3 / f64::from(self.dibujos.max(1)),
            ms(self.preparar),
            ms(self.dibujar),
            self.lentos.0,
            ms(self.lentos.1),
            ms(self.mayor.0),
            self.mayor.1,
            self.mayor.2,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_positive_number_turns_it_on() {
        for t in [
            None,
            Some(""),
            Some("0"),
            Some("-5"),
            Some("si"),
            Some("inf"),
            Some("NaN"),
        ] {
            assert_eq!(umbral(t), None, "{t:?}");
        }
        assert_eq!(umbral(Some(" 100 ")), Some(100_000_000));
    }

    #[test]
    fn the_core_is_only_compared_with_itself() {
        assert_eq!(nucleo(Some((1, 5_000_000)), Some((1, 105_000_000))), "núcleo 1 libre 100.0 ms");
        assert_eq!(nucleo(Some((1, 5)), Some((2, 9))), "pasó del núcleo 1 al 2");
        assert_eq!(nucleo(None, Some((2, 9))), "núcleo sin dato");
    }

    #[test]
    fn a_long_operation_is_named() {
        let o = Operacion {
            nombre: "borrar todas",
            umbral: 100_000_000,
            inicio: 1_000,
        };
        assert_eq!(o.linea(50_000_000, 9, 0), None);
        let l = o.linea(760_001_000, 8193, 0).unwrap();
        assert_eq!(
            l,
            "[escena] operación borrar todas: 760.0 ms; plantillas 8193, quedan 0"
        );
    }

    #[test]
    fn the_line_tells_a_slow_draw_from_many() {
        let mut c = Cuenta::desde(100_000_000, 1_000, Some(0));
        let mut t = 1_000;
        for idx in 0..4 {
            t += 1_000_000;
            c.preparado_en(t);
            t += if idx == 2 { 120_000_000 } else { 500_000 };
            c.dibujado_en(t, idx, 70 + idx as u32);
        }
        assert_eq!(
            c.linea(t, Some(110_000_000)).unwrap(),
            "[escena] 125.5 ms, en el procesador 110.0 ms; 4 dibujos, 31375.0 us cada uno; preparar 4.0 ms, dibujar \
             121.5 ms; 1 de 1 ms o más suman 120.0 ms; el mayor 120.00 ms (dibujo 2, plantilla 72)"
        );
        assert_eq!(c.linea(100_000_999, None), None);
        assert!(c.linea(t, None).unwrap().contains("procesador sin dato;"));
    }
}
