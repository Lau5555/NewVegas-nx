//! Intermedios de escrituras de cola. No se cuentan los búferes del juego.
//! Nunca tomar el candado de las estadísticas durante una operación de deko3d.
use std::sync::{Mutex, OnceLock};

pub fn activo() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("NVSW_SUBIDAS_CUENTA").is_ok_and(|s| s.trim() == "1"))
}

#[cfg(target_os = "horizon")]
pub(crate) fn reciclar(bytes: u64) -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    bytes > (1 << 20) && bytes <= (2 << 20)
        && *ON.get_or_init(|| std::env::var("NVSW_SUBIDAS_2M").is_ok_and(|s| s.trim() == "1"))
}

#[derive(Default)]
struct Cuenta {
    hist: [u64; 6],
    origen: [u64; 4],
    bytes: u64,
    mayor: u64,
    vivos: u64,
    pendientes: u64,
    pico: u64,
    pico_bytes: u64,
    liberados: u64,
    destruidos: u64,
}

impl Cuenta {
    fn pedir(&mut self, bytes: u64, origen: u32) {
        let clase = [1, 2, 4, 8, 32].partition_point(|&m| bytes > m * 1048576u64);
        self.hist[clase] += 1;
        self.origen[origen as usize] += 1;
        self.bytes += bytes;
        self.mayor = self.mayor.max(bytes);
        if origen != 0 {
            self.vivos += 1;
            self.pendientes += bytes;
            self.pico = self.pico.max(self.vivos);
            self.pico_bytes = self.pico_bytes.max(self.pendientes);
        }
    }

    fn soltar(&mut self, bytes: u64, destruido: bool) {
        self.vivos -= 1;
        self.pendientes -= bytes;
        self.liberados += 1;
        self.destruidos += u64::from(destruido);
    }

    fn corte(&mut self) -> Self {
        let siguiente = Self {
            vivos: self.vivos,
            pendientes: self.pendientes,
            pico: self.vivos,
            pico_bytes: self.pendientes,
            ..Self::default()
        };
        std::mem::replace(self, siguiente)
    }
}

fn cuenta() -> std::sync::MutexGuard<'static, Cuenta> {
    static C: OnceLock<Mutex<Cuenta>> = OnceLock::new();
    C.get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

#[cfg(target_os = "horizon")]
pub(crate) fn reservar(bytes: u64, reciclar: bool, medir: bool) -> Option<(usize, u64, usize)> {
    use crate::{ffi, nativo};
    let ctx = nativo::ctx()?;
    let mut origen = 0;
    // SAFETY: mismo contexto y vida que nativo::buffer. El puente escribe el origen antes de volver.
    let b = unsafe { ffi::dkp_upload_buffer(nativo::ptr(ctx), bytes, reciclar, &mut origen) };
    if medir {
        cuenta().pedir(bytes, origen);
    }
    if b.is_null() {
        crate::marca(&format!("[subidas] fallo de reserva {bytes} B"));
        return None;
    }
    // SAFETY: el búfer sigue vivo hasta retirar Basura::Subida o Basura::Buffer.
    unsafe {
        Some((
            b as usize,
            ffi::dkp_buffer_address(b),
            ffi::dkp_buffer_data(b) as usize,
        ))
    }
}

#[cfg(target_os = "horizon")]
pub(crate) fn liberar(bytes: u64, destruido: bool) {
    cuenta().soltar(bytes, destruido);
}

pub fn informar(fin: u64) {
    let c = cuenta().corte();
    let [fallos, ranuras, pozo, nuevos] = c.origen;
    crate::marca(&format!(
        "[subidas] fin={fin} hist={:?} bytes={} mayor={} fallos={fallos} ranuras={ranuras} pozo={pozo} nuevos={nuevos} vivos={} pendientes={} pico={} pico_bytes={} liberados={} destruidos={}",
        c.hist,
        c.bytes,
        c.mayor,
        c.vivos,
        c.pendientes,
        c.pico,
        c.pico_bytes,
        c.liberados,
        c.destruidos
    ));
}

#[cfg(test)]
mod tests {
    use super::Cuenta;
    const M: u64 = 1 << 20;

    #[test]
    fn limites_y_reserva_fallida() {
        let mut c = Cuenta::default();
        for n in [1, 2, 4, 8, 32] {
            c.pedir(n * M, if n == 1 { 1 } else { 3 });
            c.pedir(n * M + 1, 2);
        }
        c.pedir(33 * M, 0);
        assert_eq!(c.hist, [1, 2, 2, 2, 2, 2]);
        assert_eq!(c.origen, [1, 1, 5, 4]);
        assert_eq!(c.mayor, 33 * M);
        assert_eq!(c.pico, 10);
        assert_eq!(c.pico_bytes, c.bytes - 33 * M);
    }

    #[test]
    fn soltar_despues_del_corte() {
        let mut c = Cuenta::default();
        c.pedir(M, 1);
        c.pedir(2 * M, 3);
        c.soltar(M, false);
        let a = c.corte();
        assert_eq!((a.pico, a.pico_bytes, a.vivos), (2, 3 * M, 1));
        c.soltar(2 * M, true);
        let b = c.corte();
        assert_eq!(
            (b.pico, b.pico_bytes, b.vivos, b.pendientes),
            (1, 2 * M, 0, 0)
        );
        assert_eq!((b.liberados, b.destruidos, b.bytes), (1, 1, 0));
        assert_eq!(c.pico, 0);
    }
}
