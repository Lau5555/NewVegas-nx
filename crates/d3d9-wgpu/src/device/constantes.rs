//! Reutilización opcional del último bloque de constantes de cada etapa.
//! Sólo se comparan bytes del lote actual, sin leer memoria de la GPU.
#[derive(Default)]
pub(super) struct Cuenta {
    intentos: [u64; 2],
    iguales: [u64; 2],
    omitidos: [u64; 2],
}

impl Cuenta {
    pub(super) fn nueva() -> Option<Self> {
        (cfg!(target_os = "horizon")
            && std::env::var("NVSW_CONSTANTES").is_ok_and(|v| v.trim() == "1"))
        .then(Self::default)
    }

    pub(super) fn coincide(
        &mut self,
        etapa: usize,
        anillo: &[u8],
        anterior: u32,
        registros: u32,
        datos: &[u8],
    ) -> bool {
        // No incluir el relleno ni bytes de otro bloque al crecer la lectura.
        if datos.is_empty() || datos.len() > registros as usize * 16 {
            return false;
        }
        self.intentos[etapa] += 1;
        let inicio = anterior as usize;
        if anillo.get(inicio..inicio + datos.len()) != Some(datos) {
            return false;
        }
        self.iguales[etapa] += 1;
        self.omitidos[etapa] += (datos.len().div_ceil(256) * 256) as u64;
        true
    }

    pub(super) fn informar(&mut self, fin: u64) {
        if self.intentos != [0; 2] {
            eprintln!(
                "[constantes] fin={fin} comparados={:?} iguales={:?} bytes_omitidos={:?}",
                self.intentos, self.iguales, self.omitidos
            );
            *self = Self::default();
        }
    }
}

#[inline]
pub(super) fn escribir(
    cuenta: Option<&mut Cuenta>,
    etapa: usize,
    anillo: &mut Vec<u8>,
    nuevo_lote: bool,
    anterior: u32,
    registros: u32,
    datos: &[u8],
) -> u32 {
    if !nuevo_lote && cuenta.is_some_and(|c| c.coincide(etapa, anillo, anterior, registros, datos))
    {
        return anterior;
    }
    super::write_block(anillo, &[], datos)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefijo_relleno_y_lote_nuevo() {
        let mut c = Cuenta::default();
        let mut anillo = vec![0; 256];
        let datos = [0; 32];
        let previo = escribir(Some(&mut c), 0, &mut anillo, true, 0, 2, &datos);
        assert_eq!(previo, 256);
        assert_eq!(
            escribir(Some(&mut c), 0, &mut anillo, false, previo, 2, &datos[..16]),
            previo
        );
        assert_eq!(
            escribir(Some(&mut c), 0, &mut anillo, false, previo, 1, &datos),
            512
        );
        assert_eq!(
            escribir(None, 0, &mut anillo, false, previo, 2, &datos),
            768
        );
        assert_eq!(c.omitidos, [256, 0]);
    }

    #[test]
    fn compara_bits_de_nan_y_ceros_con_signo() {
        let mut c = Cuenta::default();
        let mut datos = [0u8; 16];
        datos[..4].copy_from_slice(&0x7fc00001u32.to_le_bytes());
        let original = datos;
        assert!(c.coincide(1, &original, 0, 1, &datos));
        datos[0] ^= 1;
        assert!(!c.coincide(1, &original, 0, 1, &datos));
        datos = original;
        datos[7] = 0x80;
        assert!(!c.coincide(1, &original, 0, 1, &datos));
        assert!(!c.coincide(1, &original, 256, 1, &datos));
    }

    #[test]
    fn secuencias_de_dos_etapas_y_cambios_de_lote() {
        let mut c = Cuenta::default();
        let mut semilla = 271u32;
        let mut azar = || {
            semilla = semilla.wrapping_mul(1664525).wrapping_add(1013904223);
            semilla >> 10
        };
        let mut datos = [[0u8; 4096]; 2];
        let mut previo = [0; 2];
        let mut cantidad = [0; 2];
        let mut a = Vec::new();
        let mut b = Vec::new();
        for i in 0..4096 {
            let nuevo = i % 53 == 0;
            if nuevo {
                a.clear();
                b.clear();
            }
            for etapa in 0..2 {
                let n = azar() % 257;
                if azar() % 3 == 0 {
                    datos[etapa][azar() as usize % 4096] ^= 1;
                }
                let actual = &datos[etapa][..n as usize * 16];
                super::super::write_block(&mut a, &[1; 256], &[]);
                super::super::write_block(&mut b, &[1; 256], &[]);
                let x = super::super::write_block(&mut a, &[], actual) as usize;
                let y = escribir(
                    Some(&mut c),
                    etapa,
                    &mut b,
                    nuevo,
                    previo[etapa],
                    cantidad[etapa],
                    actual,
                );
                previo[etapa] = y;
                cantidad[etapa] = n;
                let y = y as usize;
                assert_eq!(y % 256, 0);
                assert_eq!(&a[x..x + actual.len()], &b[y..y + actual.len()]);
                assert!(b.len() <= a.len());
            }
        }
        assert!(c.iguales.iter().all(|&x| x > 0));
    }
}
