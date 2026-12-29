//! Entregas de geometría con esqueleto, incluyendo pasadas secundarias.
//! La identidad dura un cuadro. Una malla no equivale a un actor.
use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};

static CUENTA: OnceLock<Mutex<Cuenta>> = OnceLock::new();

#[derive(Default)]
struct Cuenta {
    mallas: HashSet<u32>,
    particiones: u64,
    tiras: u64,
    cuadros: u32,
    distintas: u64,
}

impl Cuenta {
    fn entrega(&mut self, geometria: u32, directa: bool) {
        self.mallas.insert(geometria);
        if directa {
            self.tiras += 1;
        } else {
            self.particiones += 1;
        }
    }

    fn cerrar(&mut self, fin: u64) -> Option<String> {
        self.distintas += self.mallas.len() as u64;
        self.mallas.clear();
        self.cuadros += 1;
        if self.cuadros < 60 {
            return None;
        }
        let linea = format!(
            "[mallas] fin={fin} cuadros=60 distintas={} particiones={} tiras_directas={}",
            self.distintas, self.particiones, self.tiras
        );
        self.cuadros = 0;
        self.distintas = 0;
        self.particiones = 0;
        self.tiras = 0;
        Some(linea)
    }
}

pub fn iniciar() {
    CUENTA.get_or_init(Default::default);
}

/// Una partición entregada al renderer o una tira enviada por draw_shape.
#[inline]
pub fn entrega(geometria: u32, directa: bool) {
    if let Some(cuenta) = CUENTA.get() {
        if let Ok(mut c) = cuenta.lock() {
            c.entrega(geometria, directa);
        }
    }
}

pub fn cuadro(fin: u64) -> Option<String> {
    CUENTA.get()?.lock().ok()?.cerrar(fin)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suma_por_cuadro_y_separa_las_rutas() {
        let mut c = Cuenta::default();
        c.entrega(1, false);
        c.entrega(1, false);
        c.entrega(1, true);
        c.entrega(2, true);
        assert_eq!(c.cerrar(1), None);
        c.entrega(1, false);
        for fin in 2..60 {
            assert_eq!(c.cerrar(fin), None);
        }
        assert_eq!(
            c.cerrar(60).unwrap(),
            "[mallas] fin=60 cuadros=60 distintas=3 particiones=3 tiras_directas=2"
        );
        for fin in 61..120 {
            assert_eq!(c.cerrar(fin), None);
        }
        assert_eq!(
            c.cerrar(120).unwrap(),
            "[mallas] fin=120 cuadros=60 distintas=0 particiones=0 tiras_directas=0"
        );
    }
}
