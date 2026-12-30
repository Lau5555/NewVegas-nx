//! NVSW_ORIGEN_DIBUJO=1. Intervalos de 120 presentaciones. Al cerrar el
//! intervalo, la cola toma su propio acumulado después de enviar las listas.
//! No equiparar el número de envío de deko3d con el número de cuadro.

#[derive(Clone, Copy, Default)]
struct Shader {
    ps: u64,
    n: u64,
}

#[derive(Default)]
pub(super) struct Cuenta {
    pedidos: [u64; 2],
    aceptados: [u64; 2],
    plantillas: u64,
    capturas_pedidas: u64,
    clases: [u64; 6],
    shaders: Vec<Shader>,
    sin_casilla: u64,
    cpu_inicio: Option<u64>,
}

impl Cuenta {
    pub(super) fn nueva() -> Self {
        Self {
            shaders: vec![Shader::default(); 512],
            ..Self::default()
        }
    }

    // Antes de resolver el paquete. CaptureNext arma un dibujo normal que
    // además intenta construir una plantilla para usos posteriores.
    pub(super) fn pedido(&mut self, nativo: bool, captura: bool) {
        self.pedidos[nativo as usize] += 1;
        self.capturas_pedidas += u64::from(captura);
    }

    // Sólo dibujos que llegaron al mismo punto que Device::draws.
    pub(super) fn dibujo(
        &mut self,
        plantilla: bool,
        nativo: bool,
        ps: u64,
        huesos: bool,
        mezcla: bool,
        uno: bool,
    ) {
        if plantilla {
            self.plantillas += 1;
            return;
        }
        self.aceptados[nativo as usize] += 1;
        let clase = 3 * huesos as usize + mezcla as usize + (mezcla && uno) as usize;
        self.clases[clase] += 1;
        // Ocho intentos acotados. Un choque no atribuye el dibujo a otro shader.
        let base = (ps ^ (ps >> 32)) as usize;
        let mask = self.shaders.len() - 1;
        for i in 0..8 {
            let s = &mut self.shaders[base.wrapping_add(i) & mask];
            if s.n == 0 || s.ps == ps {
                s.ps = ps;
                s.n += 1;
                return;
            }
        }
        self.sin_casilla += 1;
    }

    pub(super) fn cerrar(&mut self, fin: u64, acumulado: u64, cpu: Option<u64>) -> String {
        use std::fmt::Write;
        let mut top = [Shader::default(); 4];
        for s in &mut self.shaders {
            if s.n > top[3].n {
                top[3] = *s;
                top.sort_unstable_by_key(|x| std::cmp::Reverse(x.n));
            }
            s.n = 0;
        }
        let mut linea = format!(
            "[origen] fin={fin} d3d_acum={acumulado} tpl={} pedidos(cmd,nativo)={:?} captura_pedida={} sin_tpl(cmd,nativo)={:?} clases={:?} sin_casilla={}",
            self.plantillas, self.pedidos, self.capturas_pedidas, self.aceptados, self.clases, self.sin_casilla
        );
        if let Some(ns) = self.cpu_inicio.zip(cpu).and_then(|(a, b)| b.checked_sub(a)) {
            let _ = write!(linea, " cpu_hilo_ns={ns}");
        }
        for s in top.iter().filter(|s| s.n != 0) {
            let _ = write!(linea, " ps={:016x}/{}", s.ps, s.n);
        }
        self.cpu_inicio = cpu;
        self.plantillas = 0;
        self.pedidos = [0; 2];
        self.aceptados = [0; 2];
        self.clases = [0; 6];
        self.sin_casilla = 0;
        linea
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn separa_pedidos_omitidos_y_plantillas() {
        let mut c = Cuenta::nueva();
        c.pedido(true, true);
        c.pedido(true, false);
        c.pedido(false, false);
        c.dibujo(true, false, 10, false, false, false);
        c.dibujo(false, true, 15, true, true, true);
        c.dibujo(false, false, 15, false, false, true);
        let s = c.cerrar(120, 3, Some(150));
        assert!(s.contains(
            "tpl=1 pedidos(cmd,nativo)=[1, 2] captura_pedida=1 sin_tpl(cmd,nativo)=[1, 1]"
        ));
        assert!(s.contains("clases=[1, 0, 0, 0, 0, 1]"));
        assert!(s.ends_with("ps=000000000000000f/2"));
        assert!(!s.contains("cpu_hilo"));
        let s = c.cerrar(240, 3, Some(250));
        assert!(s.contains("tpl=0 pedidos(cmd,nativo)=[0, 0]"));
        assert!(s.ends_with("cpu_hilo_ns=100"));
    }
    #[test]
    fn colisiones_y_reinicio() {
        let mut c = Cuenta::nueva();
        let ptr = c.shaders.as_ptr();
        for i in 0..10 {
            c.dibujo(false, true, i * 512, false, true, false);
        }
        c.dibujo(false, true, 0, false, true, false);
        let s = c.cerrar(120, 11, None);
        assert!(s.contains("clases=[0, 11, 0, 0, 0, 0] sin_casilla=2"));
        assert!(s.contains("ps=0000000000000000/2"));
        assert_eq!(s.matches(" ps=").count(), 4);
        assert_eq!(ptr, c.shaders.as_ptr());
        let s = c.cerrar(240, 11, Some(100));
        assert!(!s.contains(" ps=") && s.ends_with("sin_casilla=0"));
    }
}
