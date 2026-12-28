//! Diagnóstico optativo de llamadas entre dos finales de main_frame.
//! Una dirección repetida no demuestra que se pueda omitir la operación.
use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};

static ESTADO: OnceLock<Mutex<Cuenta>> = OnceLock::new();

#[derive(Default)]
struct Cuenta {
    actores: HashSet<u32>,
    luces: HashSet<u32>,
    pieles: HashSet<u32>,
    totales: Totales,
}

#[derive(Default)]
struct Totales {
    cuadros: u64,
    visitas: u64,
    actores_rep: u64,
    animaciones: u64,
    luces: u64,
    luces_rep: u64,
    aciertos: u64,
    calculos: u64,
    recalculos: u64,
    huesos: u64,
}

pub enum Evento {
    Serial(u32, bool),
    Luz(u32),
    Acierto,
    Calculo(u32, u32),
}

impl Cuenta {
    fn sumar(&mut self, evento: Evento) {
        let t = &mut self.totales;
        match evento {
            Evento::Serial(actor, animacion) => {
                t.visitas += 1;
                t.actores_rep += u64::from(!self.actores.insert(actor));
                t.animaciones += u64::from(animacion);
            }
            Evento::Luz(actor) => {
                t.luces += 1;
                t.luces_rep += u64::from(!self.luces.insert(actor));
            }
            Evento::Acierto => t.aciertos += 1,
            Evento::Calculo(piel, huesos) => {
                t.calculos += 1;
                t.recalculos += u64::from(!self.pieles.insert(piel));
                t.huesos += u64::from(huesos);
            }
        }
    }

    fn cerrar(&mut self) -> Option<Totales> {
        {
            self.actores.clear();
            self.luces.clear();
            self.pieles.clear();
            self.totales.cuadros += 1;
        }
        if self.totales.cuadros == 60 {
            Some(std::mem::take(&mut self.totales))
        } else {
            None
        }
    }
}

pub fn iniciar() {
    ESTADO.get_or_init(Mutex::default);
}

#[inline]
pub fn contar(evento: Evento) {
    if let Some(estado) = ESTADO.get() {
        estado
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .sumar(evento);
    }
}

pub fn cuadro(fin: u64) -> Option<String> {
    let t = ESTADO
        .get()?
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .cerrar()?;
    Some(format!(
        "[personajes] fin={fin} cuadros={} serial={} serial_rep={} con_anim={} luces={} luces_rep={} aciertos={} calculos={} recalculos={} huesos={}",
        t.cuadros,
        t.visitas,
        t.actores_rep,
        t.animaciones,
        t.luces,
        t.luces_rep,
        t.aciertos,
        t.calculos,
        t.recalculos,
        t.huesos
    ))
}

#[cfg(test)]
mod tests {
    use super::{Cuenta, Evento::*};

    #[test]
    fn repeticiones_solo_dentro_del_cuadro() {
        let mut c = Cuenta::default();
        for _ in 0..60 {
            for e in [
                Serial(1, true),
                Serial(1, false),
                Luz(1),
                Luz(1),
                Luz(2),
                Acierto,
                Calculo(1, 15),
                Calculo(1, 16),
                Calculo(2, 0),
            ] {
                c.sumar(e);
            }
            if c.totales.cuadros < 59 {
                assert!(c.cerrar().is_none());
            }
        }
        let t = c.cerrar().unwrap();
        assert_eq!(
            (t.cuadros, t.visitas, t.actores_rep, t.animaciones),
            (60, 120, 60, 60)
        );
        assert_eq!((t.luces, t.luces_rep), (180, 60));
        assert_eq!(
            (t.aciertos, t.calculos, t.recalculos, t.huesos),
            (60, 180, 60, 1860)
        );
        assert_eq!(c.totales.cuadros, 0);
    }
}
