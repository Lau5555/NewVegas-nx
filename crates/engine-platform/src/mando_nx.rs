//! Opciones de entrada de Switch. La navegación del panel siempre usa botones físicos.
#[derive(Default)]
pub(crate) struct Perfil {
    mapa: Option<[u8; 4]>,
    zona: [i32; 2],
    pub retorno: bool,
    anterior: Option<u32>,
    bloqueados: u64,
}

impl Perfil {
    pub fn nuevo(mapa: &str, zona: [i32; 2], retorno: bool) -> Self {
        // Posiciones virtuales de Xbox A,B,X,Y en ese orden. Sin perfil son B,A,Y,X.
        let mapa = <[u8; 4]>::try_from(mapa.as_bytes())
            .ok()
            .and_then(|letras| {
                let bits = letras.map(|b| b"ABXY".iter().position(|&v| v == b).unwrap_or(4) as u8);
                (bits.iter().fold(0u8, |m, &bit| m | (1 << bit)) == 15).then_some(bits)
            });
        Self {
            mapa,
            zona: zona.map(|n| if (0..=30).contains(&n) { n } else { 0 }),
            retorno,
            ..Self::default()
        }
    }

    pub fn entorno(retorno: bool) -> Self {
        let zona = |k| {
            std::env::var(k)
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0)
        };
        Self::nuevo(
            &std::env::var("NVSW_ABXY").unwrap_or_default(),
            [zona("NVSW_ZONA_L"), zona("NVSW_ZONA_R")],
            retorno,
        )
    }

    pub fn juego(&self, mut bits: u64, sticks: &mut [[i32; 2]; 2]) -> u64 {
        if let Some(mapa) = self.mapa {
            let originales = bits;
            bits &= !15;
            for (origen, destino) in mapa.into_iter().zip([1, 0, 3, 2]) {
                bits |= ((originales >> origen) & 1) << destino;
            }
        }
        for (v, zona) in sticks.iter_mut().zip(self.zona) {
            if zona > 0 {
                let [x, y] = v.map(|a| i64::from(a.clamp(-32768, 32767)));
                if x * x + y * y <= (i64::from(zona) * 32768 / 100).pow(2) {
                    *v = [0; 2];
                }
            }
        }
        bits
    }

    /// El botón físico que el juego recibe como «volver».
    pub fn volver(&self) -> u64 {
        self.mapa.map_or(1, |mapa| 1 << mapa[1])
    }

    // Al volver, una pulsación previa sólo se rearma al soltarla.
    pub fn filtrar(&mut self, origen: u32, pausa: bool, bits: u64) -> (bool, u64) {
        let cambio = self.anterior.replace(origen).is_some_and(|v| v != origen);
        let limpiar = origen == 0 || cambio || pausa;
        if limpiar {
            self.bloqueados = bits;
        }
        self.bloqueados &= bits;
        (limpiar, bits & !self.bloqueados)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn letras_y_atajos() {
        for (mapa, esperado) in [
            ("ABXY", [2, 1, 8, 4]),
            ("BAYX", [1, 2, 4, 8]),
            ("AAAA", [1, 2, 4, 8]),
            ("ABXZ", [1, 2, 4, 8]),
        ] {
            let p = Perfil::nuevo(mapa, [0; 2], false);
            for (i, bit) in esperado.into_iter().enumerate() {
                assert_eq!(p.juego(0xfff0 | (1 << i), &mut [[0; 2]; 2]), 0xfff0 | bit);
            }
        }
    }
    #[test]
    fn zonas_independientes() {
        let mut s = [[100, -100], [-32768, 32767]];
        Perfil::nuevo("", [10, 30], false).juego(0, &mut s);
        assert_eq!(s, [[0, 0], [-32768, 32767]]);
    }
    #[test]
    fn volver_con_zr() {
        let mut p = Perfil::nuevo("", [0; 2], true);
        let z = 1 << 9;
        assert_eq!(p.filtrar(1, false, z), (false, z));
        assert_eq!(p.filtrar(0, false, z), (true, 0));
        assert_eq!(p.filtrar(2, false, z), (true, 0));
        assert_eq!(p.filtrar(2, false, z | 1), (false, 1));
        p.filtrar(2, false, 0);
        assert_eq!(p.filtrar(2, false, z), (false, z));
        assert_eq!(p.filtrar(2, true, z), (true, 0));
    }
}
