//! Mismo punto de conteo que Device::draws. Identificadores estables entre pasadas.
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Cuenta {
    tipos: [[u64; 8]; 2],
    shaders: HashMap<(u64, u64), u64>,
}

impl Cuenta {
    pub(super) fn sumar(
        &mut self,
        par: (u64, u64),
        indices: bool,
        test: bool,
        mezcla: bool,
        destino: u32,
    ) {
        // Bits independientes. D3DBLEND_ONE sólo tiene sentido con mezcla habilitada.
        let i = test as usize + 2 * mezcla as usize + 4 * (mezcla && destino == 2) as usize;
        self.tipos[indices as usize][i] += 1;
        *self.shaders.entry(par).or_default() += 1;
    }

    pub(super) fn presentar(&mut self, frame: u64) {
        if frame % 60 != 0 {
            return;
        }
        let mut top: Vec<_> = self.shaders.drain().map(|(par, n)| (n, par)).collect();
        top.sort_unstable_by(|a, b| b.cmp(a));
        let total: u64 = self.tipos.iter().flatten().sum();
        top.truncate(6);
        eprintln!(
            "[tipos] fin={frame} cuadros=60 total={total} sin={:?} indices={:?} top={top:x?}",
            self.tipos[0], self.tipos[1]
        );
        self.tipos = Default::default();
    }
}

#[test]
fn una_categoria_por_dibujo_y_por_ventana() {
    let mut c = Cuenta::default();
    for i in 0..16 {
        c.sumar((1, 2), i & 8 != 0, i & 1 != 0, i & 2 != 0, (i & 4) >> 1);
    }
    c.presentar(59);
    assert_eq!(c.tipos, [[2, 2, 1, 1, 0, 0, 1, 1]; 2]);
    assert_eq!(c.shaders[&(1, 2)], 16);
    c.presentar(60);
    assert_eq!(c.tipos, [[0; 8]; 2]);
    assert!(c.shaders.is_empty());
}
