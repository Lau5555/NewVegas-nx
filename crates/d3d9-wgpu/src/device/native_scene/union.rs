//! Triangulos adyacentes. Nunca ordenar, soldar vertices ni cambiar pesos o indices de huesos.
use std::sync::OnceLock;

pub(crate) const MAX: usize = 64 * 1024;

#[derive(Clone, Copy)]
pub(crate) struct Modo {
    pub contar: bool,
    pub comparar: bool,
}

pub(crate) fn modo() -> Option<Modo> {
    static MODO: OnceLock<Option<Modo>> = OnceLock::new();
    *MODO.get_or_init(|| {
        let si = |k| std::env::var(k).is_ok_and(|s| s.trim() == "1");
        si("NVSW_UNIR_PIEL").then(|| Modo {
            contar: si("NVSW_UNIR_CUENTA"),
            comparar: si("NVSW_UNIR_COMPARA"),
        })
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Motivo {
    SinPar,
    Estado,
    Texturas,
    Constantes,
    Sombra,
    Fuentes,
    Limite,
    Indices,
    Diferencia(usize),
}

#[derive(Default)]
pub(crate) struct Cuenta {
    desde: u64,
    fallos: [u64; 9],
    unidas: u64,
    iguales: u64,
    primera: bool,
}

impl Cuenta {
    pub fn anotar(&mut self, modo: Modo, r: Result<(), Motivo>) -> Option<String> {
        use Motivo::*;
        if let Err(Diferencia(byte)) = r {
            if !self.primera {
                self.primera = true;
                return Some(format!("[unir-piel] DIF byte={byte}"));
            }
        }
        if modo.contar {
            match r {
                Ok(()) if modo.comparar => self.iguales += 1,
                Ok(()) => self.unidas += 1,
                Err(m) => {
                    let i = match m {
                        SinPar => 0, Estado => 1, Texturas => 2, Constantes => 3, Sombra => 4,
                        Fuentes => 5, Limite => 6, Indices => 7, Diferencia(_) => 8,
                    };
                    self.fallos[i] += 1;
                }
            }
        }
        None
    }

    pub fn linea(&mut self, cuadro: u64) -> Option<String> {
        if cuadro.wrapping_sub(self.desde) < 120 {
            return None;
        }
        self.desde = cuadro;
        let [p, e, t, c, s, f, l, i, d] = std::mem::take(&mut self.fallos);
        let (u, v) = (std::mem::take(&mut self.unidas), std::mem::take(&mut self.iguales));
        let n = p + e + t + c + s + f + l + i + d;
        Some(format!(
            "[unir-piel] pares={u} iguales={v} normal={n} sin_par={p} estado={e} textura={t} luces_o_filas={c} \
             sombra={s} fuente={f} limite={l} indices={i} dif={d}"
        ))
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Parte<'a> {
    pub vertices: &'a [u8],
    pub indices: &'a [u8],
    pub base: i32,
    pub inicio: u32,
    pub n: u32,
    pub paso: usize,
}

// Indices u16 little endian. El corte de vertices empieza en el offset real del stream.
fn agregar(p: Parte<'_>, salida: &mut Vec<u8>) -> Option<()> {
    let inicio = (p.inicio as usize).checked_mul(2)?;
    let largo = (p.n as usize).checked_mul(2)?;
    for par in p.indices.get(inicio..)?.get(..largo)?.chunks_exact(2) {
        let indice = i32::from(u16::from_le_bytes([par[0], par[1]])).checked_add(p.base)?;
        let at = usize::try_from(indice).ok()?.checked_mul(p.paso)?;
        salida.extend_from_slice(p.vertices.get(at..)?.get(..p.paso)?);
    }
    Some(())
}

// Camino de control independiente: resolver una referencia por vertice con aritmetica de 64 bits.
fn comprobar(p: Parte<'_>, salida: &[u8], mut pos: usize) -> Result<(), Motivo> {
    for i in 0..p.n {
        let at = (u64::from(p.inicio) + u64::from(i)) * 2;
        let at = usize::try_from(at).map_err(|_| Motivo::Indices)?;
        let a = p.indices.get(at..).and_then(|s| s.get(..2)).ok_or(Motivo::Indices)?;
        let indice = i64::from(p.base) + i64::from(a[0]) + 256 * i64::from(a[1]);
        let offset = usize::try_from(indice).map_err(|_| Motivo::Indices)? * p.paso;
        for j in 0..p.paso {
            if p.vertices.get(offset + j).ok_or(Motivo::Indices)? != salida.get(pos).ok_or(Motivo::Indices)? {
                return Err(Motivo::Diferencia(pos));
            }
            pos += 1;
        }
    }
    Ok(())
}

pub(crate) fn unir(a: Parte<'_>, b: Parte<'_>, salida: &mut Vec<u8>, verificar: bool) -> Result<(), Motivo> {
    salida.clear();
    if a.paso == 0 || a.paso != b.paso || a.paso % 4 != 0 || a.n == 0 || b.n == 0 || a.n % 3 != 0 || b.n % 3 != 0 {
        return Err(Motivo::Fuentes);
    }
    let bytes = a.n.checked_add(b.n).and_then(|n| (n as usize).checked_mul(a.paso)).ok_or(Motivo::Limite)?;
    if bytes > MAX {
        return Err(Motivo::Limite);
    }
    salida.reserve_exact(bytes);
    agregar(a, salida).and_then(|_| agregar(b, salida)).ok_or(Motivo::Indices)?;
    if verificar {
        comprobar(a, salida, 0)?;
        comprobar(b, salida, a.paso * a.n as usize)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parte() -> Parte<'static> {
        Parte {
            vertices: b"abcdEFGH1234", indices: &[99, 0, 3, 0, 1, 0, 2, 0],
            base: -1, inicio: 1, n: 3, paso: 4,
        }
    }

    #[test]
    fn orden_y_ultimo_byte() {
        let mut v = Vec::new();
        let a = parte();
        let b = Parte { indices: &[1, 0, 2, 0, 1, 0], inicio: 0, ..a };
        unir(a, b, &mut v, true).unwrap();
        assert_eq!(&v, b"1234abcdEFGHabcdEFGHabcd");
        v[23] ^= 1;
        assert_eq!(comprobar(b, &v, 12), Err(Motivo::Diferencia(23)));
    }

    #[test]
    fn limites_y_fuentes_no_validas() {
        let a = parte();
        let mut v = Vec::new();
        for b in [
            Parte { base: -2, ..a }, Parte { base: i32::MAX, ..a }, Parte { inicio: u32::MAX, ..a },
            Parte { indices: &[], ..a }, Parte { vertices: b"abcdEFGH123", ..a },
        ] {
            assert_eq!(unir(a, b, &mut v, false), Err(Motivo::Indices));
        }
        for b in [Parte { n: 4, ..a }, Parte { paso: 8, ..a }, Parte { n: 0, ..a }] {
            assert_eq!(unir(a, b, &mut v, false), Err(Motivo::Fuentes));
        }
        for n in [u32::MAX, 16383] {
            assert_eq!(unir(a, Parte { n, ..a }, &mut v, false), Err(Motivo::Limite));
        }
        assert!(v.capacity() <= MAX);
    }

    #[test]
    fn control_no_envia_pares_y_solo_avisa_una_vez() {
        let m = Modo { contar: true, comparar: true };
        let mut c = Cuenta::default();
        for motivo in [Motivo::SinPar, Motivo::Estado, Motivo::Texturas, Motivo::Constantes, Motivo::Sombra] {
            assert!(c.anotar(m, Err(motivo)).is_none());
        }
        assert!(c.anotar(m, Ok(())).is_none());
        assert!(c.anotar(m, Err(Motivo::Diferencia(7))).unwrap().contains("byte=7"));
        assert!(c.anotar(m, Err(Motivo::Diferencia(8))).is_none());
        assert!(c.linea(119).is_none());
        assert!(c.linea(120).unwrap().contains("pares=0 iguales=1"));
        assert!(c.linea(120).is_none());
    }

    #[test]
    fn apagado_de_fabrica() {
        assert!(modo().is_none());
    }
}
