//! Simulación sin E/S adicional. Una ventana por descriptor y tamaño, sin conservar datos.
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

const NOMBRES: [&[u8]; 4] = [
    b"fallout - textures2.bsa",
    b"fallout - textures.bsa",
    b"fallout - meshes.bsa",
    b"honesthearts - main.bsa",
];
const GRUPOS: [&str; 5] = ["tex2", "tex", "mesh", "hh", "otro"];
const TAM: [u64; 2] = [128 * 1024, 512 * 1024];

fn grupo(path: &[u8]) -> Option<usize> {
    let name = path.rsplit(|&b| b == b'/' || b == b'\\').next()?;
    if !name
        .get(name.len().checked_sub(4)?..)?
        .eq_ignore_ascii_case(b".bsa")
    {
        return None;
    }
    Some(
        NOMBRES
            .iter()
            .position(|n| name.eq_ignore_ascii_case(n))
            .unwrap_or(NOMBRES.len()),
    )
}

pub(super) fn es_bsa(path: &[u8]) -> bool {
    grupo(path).is_some()
}

pub(super) struct Inicio(usize, usize, Instant);

pub(super) fn iniciar(path: &[u8]) -> Option<Inicio> {
    static ON: OnceLock<bool> = OnceLock::new();
    if !*ON.get_or_init(|| std::env::var("NVSW_BSA_CUENTA").is_ok_and(|v| v.trim() == "1")) {
        return None;
    }
    let g = grupo(path)?;
    let hilo = usize::from(engine_core::real_threads::on_other_game_thread());
    Some(Inicio(g, hilo, Instant::now()))
}

#[derive(Debug, Default)]
pub(super) struct Ventanas([Option<u64>; 2]);

#[derive(Clone, Copy, Default)]
struct Cuenta {
    lecturas: u64,
    bytes: u64,
    us: u64,
    aciertos: [u64; 2],
    us_aciertos: [u64; 2],
    extra: [u64; 2],
}

const VACIO: Cuenta = Cuenta {
    lecturas: 0,
    bytes: 0,
    us: 0,
    aciertos: [0; 2],
    us_aciertos: [0; 2],
    extra: [0; 2],
};
static DATOS: Mutex<[[Cuenta; 2]; 5]> = Mutex::new([[VACIO; 2]; 5]);

impl Ventanas {
    fn sumar(&mut self, c: &mut Cuenta, inicio: u64, n: u64, us: u64) {
        c.lecturas += 1;
        c.bytes += n;
        c.us += us;
        for (i, tam) in TAM.into_iter().enumerate() {
            // Pedidos mayores pasan directo sin desalojar la ventana anterior.
            if n > tam {
                continue;
            }
            if self.0[i].is_some_and(|base| inicio >= base && inicio - base <= tam - n) {
                c.aciertos[i] += 1;
                c.us_aciertos[i] += us;
            } else {
                self.0[i] = Some(inicio);
                c.extra[i] += tam - n;
            }
        }
    }
}

// Antes de hand_over, para respetar el orden por descriptor. Sin registrar nombres ni posiciones.
pub(super) fn terminar(io: &super::HandleIo, t: Inicio, inicio: u64, n: u32) {
    let us = t.2.elapsed().as_micros() as u64;
    let mut s = io.state();
    let ventanas = s.bsa.get_or_insert_with(Default::default);
    let mut datos = DATOS.lock().unwrap_or_else(|e| e.into_inner());
    ventanas.sumar(&mut datos[t.0][t.1], inicio, u64::from(n), us);
}

pub(super) fn sacar() -> Vec<String> {
    let datos = std::mem::take(&mut *DATOS.lock().unwrap_or_else(|e| e.into_inner()));
    let mut salida = Vec::new();
    for (nombre, filas) in GRUPOS.iter().zip(datos) {
        for (hilo, c) in ["principal", "otros"].iter().zip(filas) {
            if c.lecturas != 0 {
                salida.push(format!(
                    "[bsa] {nombre} {hilo} n={} bytes={} us={} hit128={},{},{} hit512={},{},{}",
                    c.lecturas,
                    c.bytes,
                    c.us,
                    c.aciertos[0],
                    c.us_aciertos[0],
                    c.extra[0],
                    c.aciertos[1],
                    c.us_aciertos[1],
                    c.extra[1]
                ));
            }
        }
    }
    salida
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solo_archivos_y_sin_rutas_en_el_registro() {
        assert_eq!(grupo(br"Data\Fallout - Textures2.BSA"), Some(0));
        assert_eq!(grupo(b"Data/HonestHearts - Main.bsa"), Some(3));
        assert_eq!(grupo(b"otro.bsa"), Some(4));
        assert_eq!(grupo(b"a"), None);
        assert_eq!(grupo(b"otro.bsa.bak"), None);
    }

    #[test]
    fn extremos_saltos_y_descriptores() {
        let mut a = Ventanas::default();
        let mut c = Cuenta::default();
        a.sumar(&mut c, 100, 1, 4);
        a.sumar(&mut c, 100 + TAM[0] - 1, 1, 5);
        a.sumar(&mut c, 100 + TAM[0], 1, 7);
        assert_eq!(c.aciertos, [1, 2]);
        assert_eq!(c.us_aciertos, [5, 12]);
        assert_eq!(c.extra, [2 * (TAM[0] - 1), TAM[1] - 1]);
        a.sumar(&mut c, 0, TAM[1] + 1, 9);
        a.sumar(&mut c, 100, TAM[0], 11);
        assert_eq!(c.aciertos, [1, 3]);
        Ventanas::default().sumar(&mut c, 100, 1, 3);
        assert_eq!(c.aciertos, [1, 3]);
        assert_eq!((c.lecturas, c.us), (6, 39));
    }
}
