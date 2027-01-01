//! Memoria acotada. El indice dispersa direcciones, nunca decide la igualdad.
//! El identificador incluye la generacion del mundo. La version es el contenido exacto.
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Id(pub u64, pub u32, pub u32, pub u32);

impl Id {
    fn slot(self, n: usize) -> usize {
        let h = self.1 ^ self.2.rotate_left(13) ^ self.3.rotate_left(21);
        ((u64::from(h.wrapping_mul(0x9e37_79b9)) * n as u64) >> 32) as usize
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub(crate) enum Motivo {
    Acierto,
    Frio,
    Reemplazo,
    Version,
    Ocupado,
    Activo,
    Otro,
    Limite,
    Verificado,
}

struct Entrada<K, V>(Id, K, V);

pub(crate) struct Tabla<K, V, const N: usize>(Mutex<Vec<Option<Entrada<K, V>>>>);

impl<K: Eq, V: Copy, const N: usize> Tabla<K, V, N> {
    pub const fn nueva() -> Self {
        Self(Mutex::new(Vec::new()))
    }

    pub fn buscar(&self, id: Id, version: &K) -> Result<V, Motivo> {
        let t = self.0.try_lock().map_err(|_| Motivo::Ocupado)?;
        match t.get(id.slot(N)).and_then(Option::as_ref) {
            None => Err(Motivo::Frio),
            Some(Entrada(i, _, _)) if *i != id => Err(Motivo::Reemplazo),
            Some(Entrada(_, k, _)) if k != version => Err(Motivo::Version),
            Some(Entrada(_, _, v)) => Ok(*v),
        }
    }

    pub fn poner(&self, id: Id, k: K, v: V) -> Option<K> {
        if let Ok(mut t) = self.0.try_lock() {
            if t.is_empty() {
                t.resize_with(N, || None);
            }
            return t[id.slot(N)].replace(Entrada(id, k, v)).map(|vieja| vieja.1);
        }
        None
    }

    pub fn vaciar(&self) {
        self.0.lock().unwrap_or_else(|p| p.into_inner()).clear();
    }
}

pub(crate) struct Opcion {
    claves: [&'static str; 3],
    modo: OnceLock<Option<Modo>>,
}

pub(crate) struct Modo {
    contar: bool,
    pub comprobar: bool,
    fallo: AtomicBool,
}

impl Opcion {
    pub const fn nueva(claves: [&'static str; 3]) -> Self {
        Self { claves, modo: OnceLock::new() }
    }

    #[inline]
    pub fn modo(&self) -> Option<&Modo> {
        self.modo.get_or_init(|| {
            let si = |k| std::env::var(k).is_ok_and(|s| s.trim() == "1");
            si(self.claves[0]).then(|| Modo {
                contar: si(self.claves[1]),
                comprobar: si(self.claves[2]),
                fallo: AtomicBool::new(false),
            })
        }).as_ref()
    }
}

pub(crate) struct Cuenta([AtomicU64; 9]);

impl Cuenta {
    pub const fn nueva() -> Self {
        Self([const { AtomicU64::new(0) }; 9])
    }

    pub fn anotar(&self, modo: &Modo, motivo: Motivo) {
        if modo.contar {
            self.0[motivo as usize].fetch_add(1, Relaxed);
        }
    }

    pub fn linea(&self, nombre: &str, modo: &Modo) -> Option<String> {
        if !modo.contar {
            return None;
        }
        let [a, f, r, v, o, d, x, l, c] = self.0.each_ref().map(|n| n.swap(0, Relaxed));
        let normal = f + r + v + o + d + x + l;
        Some(format!(
            "[{nombre}] cortos={a} normal={normal} frio={f} reemplazo={r} version={v} ocupado={o} \
             activo={d} otro={x} limite={l} iguales={c}"
        ))
    }
}

impl Modo {
    pub fn diferencia(&self, nombre: &str, id: Id, esperado: &[u8], real: &[u8]) -> Option<String> {
        assert_eq!(esperado.len(), real.len());
        let i = esperado.iter().zip(real).position(|(a, b)| a != b)?;
        if self.fallo.swap(true, Relaxed) {
            return None;
        }
        Some(format!(
            "[{nombre}] DIF id={id:?} byte={i} corto={:02x} original={:02x}", esperado[i], real[i]
        ))
    }
}

pub(crate) fn dormida(capa: u32, flags: u8, pendiente: u16) -> bool {
    capa & 0x7f == 0x1d && flags & 0xf == 0 && pendiente == u16::MAX
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apagada_incluso_con_diagnostico() {
        let op = Opcion::nueva([""; 3]);
        assert!(op.modo().is_none());
    }

    #[test]
    fn despertar_golpe_agarrar_o_cambiar_capa() {
        assert!(dormida(0x81d, 0, 65535));
        for bit in 0..4 {
            assert!(!dormida(29, 1 << bit, 65535));
        }
        assert!(!dormida(8, 0, 65535));
        assert!(!dormida(29, 0, 0));
    }

    #[test]
    fn identidad_reutilizada_carga_y_tope() {
        let t = Tabla::<_, _, 1>::nueva();
        let id = Id(3, 16, 32, 50);
        let _ = t.poner(id, 0, 1);
        assert_eq!(t.buscar(id, &0), Ok(1));
        for otro in [Id(4, 16, 32, 50), Id(3, 16, 32, 51), Id(3, 16, 36, 50)] {
            assert_eq!(t.buscar(otro, &0), Err(Motivo::Reemplazo));
        }
        for i in 0..10000 {
            let _ = t.poner(Id(4, i, 32, 50), i, i);
        }
        assert_eq!(t.0.lock().unwrap().len(), 1);
        assert_eq!(t.buscar(id, &0), Err(Motivo::Reemplazo));
        t.vaciar();
        assert_eq!(t.buscar(id, &0), Err(Motivo::Frio));
    }

    #[test]
    fn cada_bit_incluso_cero_negativo() {
        let t = Tabla::<_, _, 4>::nueva();
        let id = Id(3, 16, 32, 50);
        let _ = t.poner(id, [0u8; 256], 1);
        for i in 0..2048 {
            let mut k = [0; 256];
            k[i / 8] ^= 1 << (i % 8);
            assert_eq!(t.buscar(id, &k), Err(Motivo::Version));
        }
        let _guard = t.0.lock().unwrap();
        assert_eq!(t.buscar(id, &[0; 256]), Err(Motivo::Ocupado));
    }

    #[test]
    fn primera_diferencia_y_totales() {
        let m = Modo { contar: true, comprobar: true, fallo: AtomicBool::new(false) };
        let id = Id(1, 0, 0, 0);
        assert!(m.comprobar);
        assert!(m.diferencia("p", id, &[0], &[0]).is_none());
        assert!(m.diferencia("p", id, &[0, 1], &[0, 2]).unwrap().contains("byte=1"));
        assert!(m.diferencia("p", id, &[0], &[1]).is_none());
        let c = Cuenta::nueva();
        for motivo in [Motivo::Acierto, Motivo::Activo, Motivo::Otro, Motivo::Limite, Motivo::Verificado] {
            c.anotar(&m, motivo);
        }
        assert!(c.linea("p", &m).unwrap().contains("cortos=1 normal=3"));
        assert!(c.linea("p", &m).unwrap().contains("cortos=0 normal=0"));
    }
}
