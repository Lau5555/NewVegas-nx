//! Lo que se anota cuando una asignación no entra, sin pedir memoria para contarlo.
//!
//! La partida del 27/12 (b264) se cerró por falta de memoria y no quedó ni el tamaño pedido: esa línea iba sólo a
//! `stderr.txt`, que perdió su final. Con el pedazo libre más grande al lado del total libre se distingue un heap
//! agotado (poco libre) de uno partido (mucho libre, sin un pedazo que alcance).

/// Cada cuántos informes de 30 s recorrer el heap; de fábrica, nunca (b286): recorrerlo frena a los demás
/// hilos, 25-44 ms al empezar y unos 55 a los 20 minutos (b284). `NVSW_HEAP_CADA=10` vuelve a cada 5 minutos.
/// Ante una reserva fallida siempre se mide, independientemente de esto.
pub fn intervalo_heap(valor: Option<&str>) -> u32 {
    valor.and_then(|s| s.trim().parse().ok()).unwrap_or(0)
}

pub fn muestra_heap(cada: u32, informe: u32, medir: impl FnOnce() -> String) -> String {
    if cada != 0 && informe % cada == 0 {
        medir()
    } else {
        String::new()
    }
}

/// Una línea en la pila; lo que no entra se corta.
pub struct Linea {
    buf: [u8; 320],
    n: usize,
}

impl Linea {
    pub fn new() -> Self {
        Self {
            buf: [0; 320],
            n: 0,
        }
    }

    pub fn texto(&mut self, t: &str) -> &mut Self {
        let n = t.len().min(self.buf.len() - self.n);
        self.buf[self.n..self.n + n].copy_from_slice(&t.as_bytes()[..n]);
        self.n += n;
        self
    }

    pub fn numero(&mut self, mut v: u64) -> &mut Self {
        let mut tmp = [0u8; 20];
        let mut i = tmp.len();
        loop {
            i -= 1;
            tmp[i] = b'0' + (v % 10) as u8;
            v /= 10;
            if v == 0 {
                break;
            }
        }
        let n = (tmp.len() - i).min(self.buf.len() - self.n);
        self.buf[self.n..self.n + n].copy_from_slice(&tmp[i..i + n]);
        self.n += n;
        self
    }

    pub fn bytes(&self) -> &[u8] {
        &self.buf[..self.n]
    }
}

/// La precisión de [`mayor_bloque`].
pub const PASO: usize = 64 << 10;

/// El pedido más grande, en múltiplos de [`PASO`] y hasta `techo`, para el que `entra` dice que sí: por mitades, unas
/// 16 pruebas para 3 GiB. 0 si no entra ni uno de [`PASO`].
pub fn mayor_bloque(techo: usize, mut entra: impl FnMut(usize) -> bool) -> usize {
    let (mut si, mut no) = (0, techo / PASO + 1);
    while no - si > 1 {
        let medio = si + (no - si) / 2;
        if entra(medio * PASO) {
            si = medio;
        } else {
            no = medio;
        }
    }
    si * PASO
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn de_fabrica_no_recorre_el_heap() {
        for valor in [None, Some(""), Some("-1"), Some("abc"), Some("4294967296")] {
            let cada = intervalo_heap(valor);
            assert_eq!(cada, 0);
            assert!((1..=20).all(|i| muestra_heap(cada, i, || panic!("heap apagado")).is_empty()));
        }
        assert_eq!(muestra_heap(intervalo_heap(Some("10")), 10, || "medido".into()), "medido");
        assert_eq!(intervalo_heap(Some("1")), 1);
    }

    #[test]
    fn no_llama_al_contador_en_informes_omitidos() {
        let cada = intervalo_heap(Some(" 4 "));
        for i in 1..=12 {
            assert!(muestra_heap(intervalo_heap(Some("0")), i, || panic!("heap apagado")).is_empty());
            let texto = muestra_heap(cada, i, || {
                assert!(matches!(i, 4 | 8 | 12));
                "medido".into()
            });
            assert_eq!(!texto.is_empty(), matches!(i, 4 | 8 | 12));
        }
    }

    #[test]
    fn la_linea_junta_texto_y_numeros() {
        let mut l = Linea::new();
        l.texto("pedi ").numero(0).texto(" B, ").numero(u64::MAX);
        assert_eq!(l.bytes(), b"pedi 0 B, 18446744073709551615");
    }

    #[test]
    fn la_linea_se_corta_sin_panico() {
        let mut l = Linea::new();
        for _ in 0..100 {
            l.texto("abcdefg").numero(1234567);
        }
        assert_eq!(l.bytes().len(), 320);
    }

    #[test]
    fn el_mayor_bloque_es_exacto() {
        for techo in [0, 1, PASO - 1, PASO, 10 * PASO, 3064 << 20] {
            for real in [0, 1, PASO - 1, PASO, 7 * PASO + 5, 700 << 20, usize::MAX] {
                let mut pruebas = 0;
                let da = mayor_bloque(techo, |n| {
                    assert!(n >= PASO && n <= techo);
                    pruebas += 1;
                    n <= real
                });
                assert_eq!(da, real.min(techo) / PASO * PASO);
                assert!(pruebas <= 16);
            }
        }
    }
}
