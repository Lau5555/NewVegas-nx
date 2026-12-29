//! Una carga que no avanza con la pantalla de carga viva. El 29/12, en la b271, `main` quedó 292 s en
//! el mismo cuadro mientras se seguía presentando a 20 FPS: el aviso de «sin cuadros presentados»
//! no salta ahí y no quedó dicho qué esperaba cada hilo.

/// Latidos de 5 s con `main` quieto y la pantalla viva en los que se anotan los hilos: 30 s, 60 s y
/// 3 min. Las cargas normales registradas llegan a 21 s. Más de una foto dice si siguen en lo mismo.
const FOTOS: [u32; 3] = [6, 12, 36];
/// Trabas anotadas por sesión: cada foto escribe en la SD.
const TRABAS: u32 = 4;

#[derive(Debug, PartialEq, Eq)]
pub enum Aviso {
    Nada,
    /// Anotar los hilos: segundos que lleva `main` quieto.
    Foto(u32),
    /// `main` volvió a avanzar después de una foto: segundos que estuvo quieto.
    Sigue(u32),
}

#[derive(Default)]
pub struct Carga {
    main: u64,
    presentados: u64,
    quietos: u32,
    trabas: u32,
}

impl Carga {
    /// Un latido. Cuenta latidos y no reloj: con el juego suspendido en HOME el reloj sigue. Sin
    /// cuadros presentados no cuenta (eso lo avisa el latido), y tampoco antes del primero de `main`.
    pub fn latido(&mut self, main: u64, presentados: u64) -> Aviso {
        let viva = presentados != self.presentados;
        self.presentados = presentados;
        if main != self.main {
            let quietos = std::mem::take(&mut self.quietos);
            self.main = main;
            return if quietos >= FOTOS[0] && self.trabas <= TRABAS {
                Aviso::Sigue(quietos * 5)
            } else {
                Aviso::Nada
            };
        }
        if main == 0 || !viva {
            return Aviso::Nada;
        }
        self.quietos += 1;
        if self.quietos == FOTOS[0] {
            self.trabas += 1;
        }
        if self.trabas <= TRABAS && FOTOS.contains(&self.quietos) {
            Aviso::Foto(self.quietos * 5)
        } else {
            Aviso::Nada
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Una carga de `n` latidos en el cuadro `main` y el cuadro siguiente; los avisos que dio.
    fn carga(c: &mut Carga, p: &mut u64, main: u64, n: u32) -> Vec<Aviso> {
        let mut v = Vec::new();
        for k in 0..=n + 1 {
            *p += 100;
            v.push(c.latido(if k == n + 1 { main + 1 } else { main }, *p));
        }
        v.retain(|a| *a != Aviso::Nada);
        v
    }

    #[test]
    fn la_del_29_12_deja_tres_fotos_y_el_final() {
        let (mut c, mut p) = (Carga::default(), 0);
        assert_eq!(
            carga(&mut c, &mut p, 7683, 58),
            [
                Aviso::Foto(30),
                Aviso::Foto(60),
                Aviso::Foto(180),
                Aviso::Sigue(290)
            ]
        );
    }

    #[test]
    fn una_carga_normal_no_anota() {
        let (mut c, mut p) = (Carga::default(), 0);
        assert_eq!(carga(&mut c, &mut p, 587, 5), []);
    }

    #[test]
    fn ni_el_arranque_ni_la_pantalla_quieta_cuentan() {
        let mut c = Carga::default();
        for p in 1..50 {
            assert_eq!(c.latido(0, p), Aviso::Nada);
        }
        for _ in 0..50 {
            assert_eq!(c.latido(9, 50), Aviso::Nada);
        }
    }

    #[test]
    fn hay_tope_de_trabas_por_sesion() {
        let (mut c, mut p) = (Carga::default(), 0);
        for k in 0..TRABAS {
            assert_eq!(carga(&mut c, &mut p, u64::from(k) * 10 + 5, 6).len(), 2);
        }
        assert_eq!(carga(&mut c, &mut p, 900, 40), []);
    }
}
