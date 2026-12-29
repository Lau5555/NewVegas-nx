//! Dos desplazamientos por etapa. El anillo sólo crece hasta enviar el lote.
use super::{HEADER, write_block};

#[derive(Default)]
pub(super) struct Recientes {
    anteriores: [[Option<u32>; 2]; 2],
    intentos: u64,
    aciertos: [u64; 2],
}

impl Recientes {
    pub(super) fn nueva() -> Option<Self> {
        (cfg!(target_os = "horizon")
            && std::env::var("NVSW_CABECERAS").is_ok_and(|v| v.trim() == "1"))
        .then(Self::default)
    }

    pub(super) fn informar(&mut self, fin: u64) {
        if self.intentos != 0 {
            eprintln!(
                "[cabeceras] fin={fin} intentos={} ultima={} penultima={} bytes_omitidos={}",
                self.intentos,
                self.aciertos[0],
                self.aciertos[1],
                self.aciertos.iter().sum::<u64>() * (HEADER.div_ceil(256) * 256) as u64
            );
            self.intentos = 0;
            self.aciertos = [0; 2];
        }
    }
}

#[inline]
pub(super) fn escribir(
    estado: Option<&mut Recientes>,
    etapa: usize,
    nuevo: bool,
    anillo: &mut Vec<u8>,
    datos: &[u8; HEADER],
) -> u32 {
    let Some(c) = estado else {
        return write_block(anillo, datos, &[]);
    };
    let prev = &mut c.anteriores[etapa];
    // Ambas etapas reciben el mismo indicador, incluso si VS ya escribió su bloque.
    if nuevo {
        *prev = [None; 2];
    }
    if prev[0].is_some() {
        c.intentos += 1;
        for i in 0..2 {
            if let Some(offset) = prev[i] {
                let inicio = offset as usize;
                if anillo.get(inicio..inicio + HEADER) == Some(datos.as_slice()) {
                    c.aciertos[i] += 1;
                    prev.swap(0, i);
                    return offset;
                }
            }
        }
    }
    let offset = write_block(anillo, datos, &[]);
    *prev = [Some(offset), prev[0]];
    offset
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alterna_dos_estados_y_respeta_el_ultimo_byte() {
        let mut c = Recientes::default();
        let mut ring = Vec::new();
        let a = [0; HEADER];
        let mut b = a;
        b[HEADER - 1] = 0x80;
        for (i, datos) in [&a, &b, &a, &a, &b].into_iter().enumerate() {
            let pos = escribir(Some(&mut c), 0, i == 0, &mut ring, datos) as usize;
            assert_eq!(&ring[pos..pos + HEADER], datos);
        }
        assert_eq!(ring.len(), 2 * HEADER.div_ceil(256) * 256);
        assert_eq!(c.aciertos, [1, 2]);
    }

    #[test]
    fn dos_etapas_con_prefijos_y_reinicio_de_lote() {
        let mut c = Recientes::default();
        let (mut base, mut opt) = (Vec::new(), Vec::new());
        let mut seed = 13u32;
        for i in 0..4096 {
            let nuevo = i % 31 == 0;
            if nuevo {
                base.clear();
                opt.clear();
            }
            for etapa in 0..2 {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let mut h = [0; HEADER];
                h[..4].copy_from_slice(&0x7fc00001u32.to_le_bytes());
                h[HEADER - 1] = (seed >> 30) as u8;
                let antes = opt.len();
                let a = escribir(None, etapa, nuevo, &mut base, &h) as usize;
                let b = escribir(Some(&mut c), etapa, nuevo, &mut opt, &h) as usize;
                if nuevo {
                    assert_eq!(b, antes);
                }
                assert_eq!(b % 256, 0);
                assert_eq!(&base[a..a + HEADER], &opt[b..b + HEADER]);
                let f = &h[..16 * (i % 9)];
                write_block(&mut base, &[], f);
                write_block(&mut opt, &[], f);
                assert!(opt.len() <= base.len());
            }
        }
        assert!(c.aciertos.iter().all(|&n| n > 0));
    }
}
