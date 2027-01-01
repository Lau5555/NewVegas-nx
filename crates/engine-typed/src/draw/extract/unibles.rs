//! Cuántos dibujos del mundo son de objetos fijos y podrían ir juntos (`NVSW_CUENTA_UNIBLES=1`; apagado cuesta una
//! lectura). Sólo mide: no cambia qué se dibuja ni en qué orden. Cada 120 escenas deja dos renglones con el promedio
//! por escena. Lo que «se ahorra» es un techo: no cuenta la memoria ni lo que se dibujaría fuera de la vista.
#![allow(clippy::cast_possible_truncation)]

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

pub(super) fn encendida() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("NVSW_CUENTA_UNIBLES").is_ok_and(|v| v.trim() == "1"))
}

/// Escenas seguidas sin moverse para dar a un objeto por fijo.
const QUIETO: u32 = 30;
const CADA: u32 = 120;
/// Lado del bloque de mapa para juntar sólo lo cercano, en unidades del juego (media celda).
const BLOQUE: f32 = 2048.0;

pub(super) fn bloque(lugar: f32) -> i32 {
    (lugar / BLOQUE).floor() as i32
}

/// Mezcla para firmas (FNV-1a por palabra).
pub(super) fn firma(palabras: impl IntoIterator<Item = u32>) -> u64 {
    palabras.into_iter().fold(0xcbf2_9ce4_8422_2325, |h, p| {
        (h ^ u64::from(p)).wrapping_mul(0x0100_0000_01b3)
    })
}

#[derive(Clone, Copy, Default)]
pub(super) struct Dibujo {
    pub geometria: u32,
    pub malla: u32,
    pub vertices: u32,
    pub con_piel: bool,
    /// Se mezcla con lo de atrás: el orden importa.
    pub mezcla: bool,
    /// Él, un padre o una de sus propiedades tiene un controlador de animación.
    pub animado: bool,
    /// Sombreador, pasada, estados y texturas.
    pub material: u64,
    pub luces: u64,
    pub mundo: u64,
    pub bloque: (i32, i32),
}

#[derive(Clone, Copy)]
struct Visto {
    mundo: u64,
    quieto: u32,
    escena: u32,
}

/// Todos, con piel, mezcla, movidos o recién vistos, animados, fijos, vértices de los fijos.
const CLASES: usize = 7;
/// Fijos de igual material; y luces; y bloque; de igual malla, material y luces.
const NIVELES: usize = 4;

#[derive(Default)]
pub(super) struct Cuenta {
    escena: u32,
    desde: u32,
    vistos: HashMap<u32, Visto>,
    grupos: HashSet<(u8, u64)>,
    clases: [u64; CLASES],
    distintos: [u64; NIVELES],
}

impl Cuenta {
    /// Empieza una escena; cada [`CADA`] devuelve los renglones de las anteriores.
    pub fn empezar(&mut self) -> Option<[String; 2]> {
        for &(nivel, _) in &self.grupos {
            self.distintos[usize::from(nivel)] += 1;
        }
        self.grupos.clear();
        self.escena += 1;
        self.desde += 1;
        if self.desde <= CADA {
            return None;
        }
        self.desde = 1;
        let por = |n: u64| n as f64 / f64::from(CADA);
        let c = self.clases.map(por);
        let fijos = self.clases[5];
        let a = self.distintos.map(|d| por(fijos.saturating_sub(d)));
        let lineas = [
            format!(
                "[unibles] dibujos {:.0}: con piel {:.0}, mezcla {:.0}, movidos {:.0}, animados {:.0}, fijos {:.0} \
                 ({:.0} vertices)",
                c[0], c[1], c[2], c[3], c[4], c[5], c[6]
            ),
            format!(
                "[unibles] se ahorran como mucho: igual material {:.0}, y luces {:.0}, y bloque {:.0}; misma malla, \
                 material y luces {:.0}",
                a[0], a[1], a[2], a[3]
            ),
        ];
        self.clases = [0; CLASES];
        self.distintos = [0; NIVELES];
        let ahora = self.escena;
        self.vistos.retain(|_, v| ahora - v.escena <= CADA);
        Some(lineas)
    }

    pub fn anotar(&mut self, d: &Dibujo) {
        // Lo de antes de la primera escena no es de ninguna.
        if self.escena == 0 {
            return;
        }
        let escena = self.escena;
        let v = self.vistos.entry(d.geometria).or_insert(Visto {
            mundo: d.mundo,
            quieto: 0,
            escena,
        });
        if v.mundo != d.mundo {
            *v = Visto {
                mundo: d.mundo,
                quieto: 0,
                escena,
            };
        } else if v.escena != escena {
            v.quieto += 1;
            v.escena = escena;
        }
        let quieto = v.quieto >= QUIETO;
        let clase = if d.con_piel {
            1
        } else if d.mezcla {
            2
        } else if !quieto {
            3
        } else if d.animado {
            4
        } else {
            5
        };
        self.clases[0] += 1;
        self.clases[clase] += 1;
        if clase != 5 {
            return;
        }
        self.clases[6] += u64::from(d.vertices);
        let junta = |x: u64, y: u64| firma([x as u32, (x >> 32) as u32, y as u32, (y >> 32) as u32]);
        let con_luces = junta(d.material, d.luces);
        let lugar = firma([d.bloque.0 as u32, d.bloque.1 as u32]);
        let claves = [
            d.material,
            con_luces,
            junta(con_luces, lugar),
            junta(con_luces, u64::from(d.malla)),
        ];
        for (nivel, clave) in claves.into_iter().enumerate() {
            self.grupos.insert((nivel as u8, clave));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fijo(geometria: u32) -> Dibujo {
        Dibujo {
            geometria,
            malla: geometria,
            vertices: 10,
            ..Dibujo::default()
        }
    }

    /// Las mismas piezas en cada escena: el segundo informe ya las tiene a todas quietas.
    fn segundo(piezas: &[Dibujo]) -> (Cuenta, [String; 2]) {
        let mut c = Cuenta::default();
        let mut informes = Vec::new();
        for _ in 0..=2 * CADA {
            informes.extend(c.empezar());
            piezas.iter().for_each(|d| c.anotar(d));
        }
        assert_eq!(informes.len(), 2);
        (c, informes.pop().unwrap())
    }

    #[test]
    fn cuenta_lo_que_cada_nivel_junta() {
        let otra_luz = Dibujo { luces: 1, ..fijo(2) };
        let lejos = Dibujo { bloque: (5, 0), ..fijo(3) };
        let copia = Dibujo { malla: 1, ..fijo(4) };
        let otro = Dibujo { material: 9, ..fijo(5) };
        let (_, [clases, ahorro]) = segundo(&[fijo(1), otra_luz, lejos, copia, otro]);
        assert!(clases.contains("dibujos 5: con piel 0, mezcla 0, movidos 0, animados 0, fijos 5 (50 vertices)"));
        let espera = "igual material 3, y luces 2, y bloque 1; misma malla, material y luces 1";
        assert!(ahorro.contains(espera), "{ahorro}");
    }

    #[test]
    fn aparta_lo_que_no_se_puede_unir() {
        let piel = Dibujo { con_piel: true, ..fijo(1) };
        let mezcla = Dibujo { mezcla: true, ..fijo(2) };
        let animado = Dibujo { animado: true, ..fijo(3) };
        let (_, [clases, _]) = segundo(&[piel, mezcla, animado, fijo(4)]);
        assert!(clases.contains("con piel 1, mezcla 1, movidos 0, animados 1, fijos 1 "), "{clases}");
    }

    #[test]
    fn moverse_lo_saca_de_los_fijos_y_dos_pasadas_no_apuran() {
        let mut c = Cuenta::default();
        c.anotar(&fijo(1));
        assert_eq!(c.clases[0], 0);
        for _ in 0..QUIETO {
            c.empezar();
            c.anotar(&fijo(1));
            c.anotar(&fijo(1));
        }
        assert_eq!((c.clases[3], c.clases[5]), (u64::from(2 * QUIETO), 0));
        c.empezar();
        c.anotar(&fijo(1));
        assert_eq!(c.clases[5], 1);
        c.anotar(&Dibujo { mundo: 7, ..fijo(1) });
        assert_eq!(c.clases[5], 1);
        assert_eq!(c.vistos[&1].quieto, 0);
    }

    #[test]
    fn olvida_lo_que_ya_no_se_ve() {
        let mut c = Cuenta::default();
        c.empezar();
        c.anotar(&fijo(1));
        for _ in 0..3 * CADA {
            c.empezar();
        }
        assert!(c.vistos.is_empty());
    }

    #[test]
    fn el_bloque_no_junta_los_dos_lados_del_cero() {
        assert_eq!((bloque(-1.0), bloque(1.0), bloque(2048.0)), (-1, 0, 1));
    }
}
