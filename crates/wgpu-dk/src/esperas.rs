//! `NVSW_ESPERAS=1`: a line in `perf.txt` for each window of frames, with what the queue thread waited for in its
//! presents and submits, and how much of the frame the render and queue threads really ran.

use crate::Esperas;

/// The line, in ms per frame. `render`: the render thread's processor time in the window (ns).
pub fn linea(e: &Esperas, render: Option<u64>, cuadros: f64) -> String {
    let ms = |n: u64| n as f64 / 1e6 / cuadros;
    let render = render.map_or("sin dato".to_owned(), |n| format!("{:.1}", ms(n)));
    format!(
        "  esperas279 (ms por frame): procesador render {render} cola {:.1}; presentar: candado {:.1} imagen {:.1} valla \
         {:.1} (mayor {:.1}; {} de {} esperaron, {} sin pasar) procesador {:.1}; enviar: {:.1} [lugar {:.1} (mayor \
         {:.1}) candado {:.1} procesador {:.1}] en {} envios\n",
        ms(e.hilo_cpu),
        ms(e.presente_candado),
        ms(e.presente_imagen),
        ms(e.presente_valla),
        e.presente_valla_max as f64 / 1e6,
        e.presente_vallas,
        e.presentes,
        e.presente_sin_pasar,
        ms(e.presente_cpu),
        ms(e.envio_total),
        ms(e.envio_lugar),
        e.envio_lugar_max as f64 / 1e6,
        ms(e.envio_candado),
        ms(e.envio_cpu),
        e.envios,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_times_are_per_frame_and_the_longest_are_not() {
        let e = Esperas {
            presentes: 2,
            presente_valla: 80_000_000,
            presente_valla_max: 50_000_000,
            presente_vallas: 2,
            envios: 2,
            envio_total: 20_000_000,
            hilo_cpu: 10_000_000,
            ..Esperas::default()
        };
        let l = linea(&e, Some(60_000_000), 2.0);
        assert!(l.contains("procesador render 30.0 cola 5.0;"), "{l}");
        assert!(l.contains("valla 40.0 (mayor 50.0; 2 de 2 esperaron, 0 sin pasar)"), "{l}");
        assert!(l.contains("enviar: 10.0 ["), "{l}");
        assert!(linea(&e, None, 2.0).contains("render sin dato cola"));
    }
}
