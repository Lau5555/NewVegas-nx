//! Mismo punto de conteo que Device::draws. Identificadores estables entre pasadas.
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Cuenta {
    pub(super) mezcla: Option<Mezcla>,
    pasadas: Option<std::collections::BTreeMap<Option<u16>, [u64; 3]>>,
    tipos: [[u64; 8]; 2],
    shaders: HashMap<(u64, u64), u64>,
}

// Sólo los dibujos del casillero DESTBLEND=ONE. Se conserva la operación
// D3D9 original incluso cuando SRCBLEND modifica los dos factores.
type Clave = (Option<u16>, u32, u32, (u64, u64));

#[derive(Default)]
pub(super) struct Mezcla {
    claves: HashMap<Clave, u64>,
    total: u64,
    nativas: u64,
    suma: u64,
}

impl Mezcla {
    pub(super) fn anotar(&mut self, pasada: Option<u16>, src: u32, op: u32, par: (u64, u64)) {
        self.total += 1;
        self.nativas += u64::from(pasada.is_some());
        let color = crate::state::component(src, 2, op);
        if color.operation == wgpu::BlendOperation::Add
            && color.dst_factor == wgpu::BlendFactor::One
        {
            self.suma += 1;
        }
        *self.claves.entry((pasada, src, op, par)).or_default() += 1;
    }

    fn presentar(&mut self, frame: u64) {
        let mut top: Vec<_> = self.claves.drain().map(|(k, n)| (n, k)).collect();
        top.sort_unstable_by(|a, b| b.cmp(a));
        let mut linea = format!(
            "[mezcla] fin={frame} one={} nativas={} add_one={}",
            self.total, self.nativas, self.suma
        );
        for (n, (pasada, src, op, (vs, ps))) in top.into_iter().take(6) {
            use std::fmt::Write;
            let id = pasada.map_or_else(|| "-".into(), |v| format!("{v:x}"));
            let _ = write!(linea, " {n}x[{id},{src},{op},{vs:x},{ps:x}]");
        }
        eprintln!("{linea}");
        self.total = 0;
        self.nativas = 0;
        self.suma = 0;
    }
}

impl Cuenta {
    pub(super) fn desde_entorno() -> Option<Box<Self>> {
        let pasadas = std::env::var("NVSW_PASADAS").as_deref() == Ok("1");
        let detalle = pasadas || std::env::var("NVSW_MEZCLA").as_deref() == Ok("1");
        (detalle || std::env::var("NVSW_TIPOS_DIBUJO").as_deref() == Ok("1")).then(|| {
            Box::new(Self {
                mezcla: detalle.then(Mezcla::default),
                pasadas: pasadas.then(Default::default),
                ..Self::default()
            })
        })
    }

    pub(super) fn sumar(
        &mut self,
        pasada: Option<u16>,
        par: (u64, u64),
        indices: bool,
        test: bool,
        mezcla: bool,
        destino: u32,
    ) {
        // Bits independientes. D3DBLEND_ONE sólo tiene sentido con mezcla habilitada.
        let i = test as usize + 2 * mezcla as usize + 4 * (mezcla && destino == 2) as usize;
        self.tipos[indices as usize][i] += 1;
        if let Some(pasadas) = &mut self.pasadas {
            // Tres clases excluyentes. ONE es el estado D3D9, no identifica una luz.
            let clase = usize::from(mezcla) + usize::from(mezcla && destino == 2);
            pasadas.entry(pasada).or_default()[clase] += 1;
        }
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
        if let Some(pasadas) = &mut self.pasadas {
            // Todas las claves, sin truncar al top de shaders. Una línea corta por parte.
            for linea in lineas_pasadas(frame, total, pasadas) {
                eprintln!("{linea}");
            }
            pasadas.clear();
        }
        self.tipos = Default::default();
        if let Some(m) = &mut self.mezcla {
            m.presentar(frame);
        }
    }
}

fn lineas_pasadas(
    frame: u64,
    total: u64,
    pasadas: &std::collections::BTreeMap<Option<u16>, [u64; 3]>,
) -> Vec<String> {
    use std::fmt::Write;
    let partes = pasadas.len().div_ceil(8).max(1);
    let mut it = pasadas.iter();
    (1..=partes)
        .map(|parte| {
            let mut linea = format!("[pasadas] fin={frame} total={total} parte={parte}/{partes}");
            for (id, [sin, otra, one]) in it.by_ref().take(8) {
                match id {
                    Some(id) => write!(linea, " {id:x}").unwrap(),
                    None => linea.push_str(" -"),
                }
                write!(linea, "={sin},{otra},{one}").unwrap();
            }
            linea
        })
        .collect()
}

#[test]
fn pasadas_separan_cero_ausente_y_mezclas_sin_perder_la_cola() {
    let mut c = Cuenta {
        pasadas: Some(Default::default()),
        ..Cuenta::default()
    };
    for id in [
        None,
        Some(0),
        Some(1),
        Some(2),
        Some(3),
        Some(4),
        Some(5),
        Some(6),
        Some(0xffff),
    ] {
        for (mezcla, dst) in [(false, 2), (true, 3), (true, 2)] {
            c.sumar(id, (1, 2), false, false, mezcla, dst);
        }
    }
    c.presentar(59);
    let m = c.pasadas.as_ref().unwrap();
    assert_eq!(m.len(), 9);
    assert!(m.values().all(|v| v == &[1, 1, 1]));
    let lines = lineas_pasadas(60, 27, m);
    assert_eq!(lines.len(), 2);
    assert!(lines[0].starts_with("[pasadas] fin=60 total=27 parte=1/2 -=1,1,1 0=1,1,1 "));
    assert_eq!(lines[1], "[pasadas] fin=60 total=27 parte=2/2 ffff=1,1,1");
    c.presentar(60);
    let m = c.pasadas.as_ref().unwrap();
    assert_eq!(
        lineas_pasadas(120, 0, m),
        ["[pasadas] fin=120 total=0 parte=1/1"]
    );
}

#[test]
fn una_categoria_por_dibujo_y_por_ventana() {
    let mut c = Cuenta::default();
    for i in 0..16 {
        c.sumar(
            None,
            (1, 2),
            i & 8 != 0,
            i & 1 != 0,
            i & 2 != 0,
            (i & 4) >> 1,
        );
    }
    c.presentar(59);
    assert_eq!(c.tipos, [[2, 2, 1, 1, 0, 0, 1, 1]; 2]);
    assert_eq!(c.shaders[&(1, 2)], 16);
    c.presentar(60);
    assert_eq!(c.tipos, [[0; 8]; 2]);
    assert!(c.shaders.is_empty());
}

#[test]
fn distingue_origen_y_operacion_efectiva() {
    let mut c = Cuenta {
        mezcla: Some(Mezcla::default()),
        ..Cuenta::default()
    };
    for (pasada, src, op) in [
        (None, 5, 1),
        (Some(0), 5, 1),
        (Some(7), 12, 1),
        (None, 13, 1),
        (None, 2, 2),
        (None, 2, 4),
    ] {
        c.sumar(None, (1, 2), false, false, true, 2);
        c.mezcla.as_mut().unwrap().anotar(pasada, src, op, (1, 2));
    }
    c.presentar(59);
    let m = c.mezcla.as_ref().unwrap();
    assert_eq!((m.total, m.nativas, m.suma, m.claves.len()), (6, 2, 2, 6));
    c.presentar(60);
    let m = c.mezcla.unwrap();
    assert_eq!((m.total, m.nativas, m.suma, m.claves.len()), (0, 0, 0, 0));
}
