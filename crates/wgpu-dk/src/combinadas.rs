//! Una instancia por Estado. Sólo recuerda lo resuelto dentro de la misma pasada.
//! Las combinaciones y los grupos son inmutables.
use crate::shaders::Combinada;

#[derive(Default)]
pub(crate) struct Resueltas<'a> {
    previas: [&'a [Combinada]; 3],
    cambios: [u8; 3],
}

impl<'a> Resueltas<'a> {
    pub fn nueva() -> Option<Self> {
        static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        ON.get_or_init(|| std::env::var("NVSW_COMBINADAS").is_ok_and(|v| v.trim() == "1"))
            .then(Self::default)
    }

    // También al quitar un grupo. Cada etapa consume sus propios cambios.
    pub fn grupo(&mut self, indice: usize) {
        for cambios in &mut self.cambios {
            *cambios |= 1 << indice;
        }
    }

    pub fn repetida(&mut self, etapa: usize, actual: &'a [Combinada]) -> bool {
        let anterior = std::mem::replace(&mut self.previas[etapa], actual);
        let cambios = std::mem::take(&mut self.cambios[etapa]);
        if actual.is_empty() || (!std::ptr::eq(anterior, actual) && anterior != actual) {
            return false;
        }
        let cambio =
            |b: naga::ResourceBinding| (cambios as u32).checked_shr(b.group).unwrap_or(0) & 1 != 0;
        cambios == 0
            || !actual
                .iter()
                .any(|c| cambio(c.textura) || c.muestreador.is_some_and(cambio))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn par() -> Combinada {
        Combinada {
            ranura: 2,
            textura: naga::ResourceBinding {
                group: 1,
                binding: 0,
            },
            muestreador: Some(naga::ResourceBinding {
                group: 3,
                binding: 7,
            }),
        }
    }

    #[test]
    fn etapas_independientes_y_cambios_pendientes() {
        let a = [par()];
        let b = a;
        let mut r = Resueltas::default();
        for etapa in 0..3 {
            assert!(!r.repetida(etapa, &a));
            assert!(r.repetida(etapa, &b));
        }
        r.grupo(0);
        assert!(r.repetida(0, &b));
        r.grupo(3);
        assert!(!r.repetida(0, &a));
        assert!(r.repetida(0, &a));
        assert!(!r.repetida(1, &a));
        assert!(!r.repetida(2, &b));
        r.grupo(1);
        r.grupo(7);
        assert!(!r.repetida(0, &a));
    }

    #[test]
    fn misma_ranura_no_implica_mismos_recursos() {
        let a = par();
        let mut distinto = a;
        distinto.textura.binding += 1;
        let listas = [
            [a],
            [distinto],
            [Combinada {
                muestreador: None,
                ..a
            }],
            [Combinada {
                ranura: 1,
                muestreador: None,
                ..a
            }],
        ];
        let mut r = Resueltas::default();
        for lista in &listas {
            assert!(!r.repetida(1, lista));
            assert!(r.repetida(1, lista));
        }
        r.grupo(3);
        assert!(r.repetida(1, &listas[3]));
        assert!(!r.repetida(1, &[]));
        assert!(!r.repetida(1, &listas[3]));
    }

    #[test]
    fn secuencias_con_grupos_reemplazados_y_ausentes() {
        let a = par();
        let mut b = a;
        b.ranura = 0;
        b.textura.group = 7;
        b.muestreador = None;
        let listas = [vec![a, b], vec![b, a], vec![a], vec![], vec![b], vec![a, b]];
        let mut r = Resueltas::default();
        let mut grupos = [None; 8];
        let mut base = [[0u32; 3]; 3];
        let mut nuevo = base;
        let mut semilla = 271u32;
        let mut azar = || {
            semilla = semilla.wrapping_mul(1664525).wrapping_add(1013904223);
            (semilla >> 12) as usize
        };
        let mut omitidas = 0;
        for _ in 0..16384 {
            for _ in 0..azar() % 4 {
                let g = azar() % 8;
                grupos[g] = (azar() % 3 != 0).then(|| (azar() as u32 & 1023) + 1);
                r.grupo(g);
            }
            let etapa = azar() % 3;
            let lista = &listas[azar() % listas.len()];
            let mut asas = [0; 3];
            for c in lista {
                if let Some(t) = grupos[c.textura.group as usize] {
                    let m = c
                        .muestreador
                        .and_then(|x| grupos[x.group as usize])
                        .unwrap_or(0);
                    asas[c.ranura as usize] = t | (m << 20);
                }
            }
            if asas != [0; 3] {
                base[etapa] = asas;
            }
            if r.repetida(etapa, lista) {
                omitidas += 1;
            } else if asas != [0; 3] {
                nuevo[etapa] = asas;
            }
            assert_eq!(nuevo, base);
        }
        assert!(omitidas > 0);
    }
}
