//! b280: el reparto de las ranuras de `_reent` (`compat::newlib_reent`), sin tocar memoria ni candados.
//!
//! Una ranura es de una región de TLS. Las regiones se repiten sólo mientras el kernel vuelve a dar las
//! mismas: en una partida del 31/12 (b279) desde la media hora cada hilo nuevo trajo una región distinta, las 512
//! ranuras se gastaron y 78 hilos corrieron sin `_reent`, que es como se muere en `_write_r`. Ahora el hilo
//! que termina suelta la suya, y cuando no quedan sin usar se da la que se soltó hace más tiempo.

pub struct Ranuras<const N: usize> {
    regiones: [usize; N],
    /// 0 si la ranura está en uso; si no, el turno en que se soltó.
    sueltas: [u64; N],
    usadas: usize,
    turno: u64,
}

impl<const N: usize> Ranuras<N> {
    pub const fn new() -> Self {
        Ranuras {
            regiones: [0; N],
            sueltas: [0; N],
            usadas: 0,
            turno: 0,
        }
    }

    fn de(&self, region: usize) -> Option<usize> {
        self.regiones[..self.usadas]
            .iter()
            .position(|&r| r == region)
    }

    /// La ranura para el hilo de esta región, y si ya tuvo dueño. `None` si las `N` son de hilos vivos.
    pub fn tomar(&mut self, region: usize) -> Option<(usize, bool)> {
        let (i, reciclada) = if let Some(i) = self.de(region) {
            (i, true)
        } else if self.usadas < N {
            self.usadas += 1;
            (self.usadas - 1, false)
        } else {
            // La más vieja: su hilo terminó hace rato y ya no toca su `_reent`.
            let i = (0..N)
                .filter(|&i| self.sueltas[i] != 0)
                .min_by_key(|&i| self.sueltas[i])?;
            (i, true)
        };
        self.regiones[i] = region;
        self.sueltas[i] = 0;
        Some((i, reciclada))
    }

    /// El hilo de esta región termina.
    pub fn soltar(&mut self, region: usize) {
        if let Some(i) = self.de(region) {
            self.turno += 1;
            self.sueltas[i] = self.turno;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_misma_region_conserva_su_ranura() {
        let mut r = Ranuras::<4>::new();
        assert_eq!(r.tomar(0x200), Some((0, false)));
        assert_eq!(r.tomar(0x400), Some((1, false)));
        r.soltar(0x200);
        assert_eq!(r.tomar(0x200), Some((0, true)));
        assert_eq!(r.tomar(0x600), Some((2, false)));
    }

    /// Lleno, da la soltada hace más tiempo y nunca la de un hilo vivo.
    #[test]
    fn lleno_recicla_la_mas_vieja() {
        let mut r = Ranuras::<3>::new();
        for region in 1..=3 {
            r.tomar(region);
        }
        assert_eq!(r.tomar(4), None);
        r.soltar(3);
        r.soltar(1);
        assert_eq!(r.tomar(4), Some((2, true)));
        assert_eq!(r.tomar(5), Some((0, true)));
        assert_eq!(r.tomar(6), None);
        // La región 3 ya no es dueña de nada: soltarla de nuevo no toca la ranura de otro.
        r.soltar(3);
        assert_eq!(r.tomar(6), None);
    }

    /// Lo de la partida: hilos cortos, siempre con regiones nuevas, con unos pocos que duran.
    #[test]
    fn miles_de_regiones_no_lo_agotan() {
        let mut r = Ranuras::<32>::new();
        let fijas: Vec<_> = (1..=20).map(|k| r.tomar(k).unwrap().0).collect();
        for region in 100..10_000 {
            let (i, _) = r.tomar(region).unwrap();
            assert!(!fijas.contains(&i));
            r.soltar(region);
        }
    }
}
