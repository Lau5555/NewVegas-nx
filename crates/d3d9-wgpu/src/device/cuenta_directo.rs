//! NVSW_CUENTA_DIRECTO=1. Observa la grabación actual, sin cambiar las órdenes.
//! Una racha sólo sigue si el anillo cambia de offsets y el dibujo indexado
//! usa el mismo estado que ya tiene la pasada.

#[derive(Default)]
pub(super) struct Cambios {
    pub pipeline: bool,
    pub anillo: bool,
    pub intermedia: bool,
    pub storage: bool,
    pub marca: bool,
}

#[derive(Default)]
pub(super) struct Cuenta {
    total: u64,
    plantillas: u64,
    inmediatos_idx: u64,
    pares: u64,
    aptos: u64,
    racha: u64,
    maximo: u64,
    tandas: [u64; 4],
    descartes: [u64; 9],
    escenas: u64,
    medidas: u64,
    cpu_ns: u64,
}

impl Cuenta {
    pub(super) fn desde_entorno() -> Option<Box<Self>> {
        (cfg!(target_os = "horizon")
            && std::env::var("NVSW_CUENTA_DIRECTO").is_ok_and(|v| v.trim() == "1"))
        .then(Box::default)
    }

    pub(super) fn escena(&mut self, inicio: Option<u64>, fin: Option<u64>) {
        self.escenas += 1;
        if let Some(ns) = inicio.zip(fin).and_then(|(a, b)| b.checked_sub(a)) {
            self.medidas += 1;
            self.cpu_ns += ns;
        }
    }

    pub(super) fn cortar(&mut self) {
        let n = std::mem::take(&mut self.racha);
        let casilla = match n {
            0 => return,
            1 => 0,
            2..=3 => 1,
            4..=7 => 2,
            _ => 3,
        };
        self.tandas[casilla] += 1;
        self.maximo = self.maximo.max(n);
    }

    // None representa hold/after. Una orden previa al anillo (pipeline o
    // timestamp) permite un par contiguo pero impide la candidatura estricta.
    pub(super) fn dibujo(
        &mut self,
        plantilla: bool,
        indexado: bool,
        sin_up_ni_copia: bool,
        sol: bool,
        cambios: Option<Cambios>,
    ) {
        self.total += 1;
        self.plantillas += u64::from(plantilla);
        if indexado && cambios.is_some() {
            self.inmediatos_idx += 1;
            if cambios.as_ref().is_some_and(|c| c.anillo && !c.intermedia) {
                self.pares += 1;
            }
        }
        // Un único motivo por dibujo, en el orden de la leyenda del resumen.
        let motivo = match cambios {
            None => 0,
            _ if !indexado => 1,
            _ if !plantilla => 2,
            _ if !sin_up_ni_copia || sol => 3,
            Some(c) if c.storage => 4,
            Some(c) if c.marca => 5,
            Some(c) if c.pipeline => 6,
            Some(c) if !c.anillo => 7,
            Some(c) if c.intermedia => 8,
            Some(_) => {
                self.aptos += 1;
                self.racha += 1;
                return;
            }
        };
        self.descartes[motivo] += 1;
        self.cortar();
    }

    // Sólo al final de una ventana de 600 presents o al destruir Device.
    pub(super) fn resumen(&mut self, hasta: u64) -> Option<String> {
        self.cortar();
        let c = std::mem::take(self);
        if c.total == 0 && c.escenas == 0 {
            return None;
        }
        Some(format!(
            "[directo] fin={hasta} total={} plantillas={} idx_inmediatos={} pares={} aptos={} agrupables={} tandas(1,2-3,4-7,8+)={:?} max={} descartes(diferido,sin_idx,sin_tpl,especial,storage,marca,pipeline,sin_g0,estado)={:?} cpu_escenas_ns={} medidas={}/{}",
            c.total, c.plantillas, c.inmediatos_idx, c.pares, c.aptos,
            c.aptos - c.tandas[0], c.tandas, c.maximo, c.descartes,
            c.cpu_ns, c.medidas, c.escenas
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn par() -> Cambios {
        Cambios {
            anillo: true,
            ..Default::default()
        }
    }

    #[test]
    fn histograma_y_ultimo_tramo() {
        let mut c = Cuenta::default();
        assert!(c.resumen(0).is_none());
        for n in [1, 2, 3, 4, 7, 8, 11] {
            c.cortar();
            c.cortar();
            for _ in 0..n {
                c.dibujo(true, true, true, false, Some(par()));
            }
        }
        let linea = c.resumen(600).unwrap();
        assert!(linea.contains("aptos=36 agrupables=35"));
        assert!(linea.contains("=[1, 2, 2, 2] max=11"));
        assert!(c.resumen(600).is_none());
    }

    #[test]
    fn exclusiones_cortan_y_no_se_duplican() {
        let mut c = Cuenta::default();
        for (tpl, idx, normal, sol, cambios) in [
            (true, true, true, false, None),
            (true, false, true, false, Some(par())),
            (false, true, true, false, Some(par())),
            (true, true, false, true, Some(par())),
            (
                true,
                true,
                true,
                false,
                Some(Cambios {
                    storage: true,
                    ..Default::default()
                }),
            ),
            (
                true,
                true,
                true,
                false,
                Some(Cambios {
                    marca: true,
                    ..par()
                }),
            ),
            (
                true,
                true,
                true,
                false,
                Some(Cambios {
                    pipeline: true,
                    ..par()
                }),
            ),
            (true, true, true, false, Some(Cambios::default())),
            (
                true,
                true,
                true,
                false,
                Some(Cambios {
                    intermedia: true,
                    ..par()
                }),
            ),
        ] {
            c.dibujo(true, true, true, false, Some(par()));
            c.dibujo(tpl, idx, normal, sol, cambios);
        }
        assert_eq!(c.descartes, [1; 9]);
        assert_eq!(c.tandas, [9, 0, 0, 0]);
        assert_eq!(
            (c.total, c.plantillas, c.inmediatos_idx, c.pares, c.aptos),
            (18, 17, 16, 13, 9)
        );
    }

    #[test]
    fn cpu_ausente_o_invalida_no_se_inventa() {
        let mut c = Cuenta::default();
        c.escena(None, Some(8));
        c.escena(Some(9), Some(8));
        c.escena(Some(9), Some(31));
        assert!(c
            .resumen(11)
            .unwrap()
            .ends_with("cpu_escenas_ns=22 medidas=1/3"));
    }
}
