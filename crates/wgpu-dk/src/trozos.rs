//! Trozos fijos de 1 MiB, visibles para la CPU y la GPU, donde la cola deja lo que escribe.
//!
//! Antes cada escritura se copiaba a un `Vec` y cada envío pedía **un** intermedio seguido con la
//! suma de todo. Tras un rato de juego la memoria queda partida y un pedido de 5 a 10 MB no entra,
//! aunque sobre memoria: en la b270 eso cerró el juego. Acá un dato grande se reparte en varios
//! trozos ya reservados.
//!
//! Este módulo sólo reparte el lugar; no habla con deko3d y se prueba en la PC.

use crate::nativo::Nat;

pub(crate) const TAM: usize = 1 << 20;
/// Los que se reservan al abrir deko3d.
pub(crate) const INICIALES: usize = 16;
/// Hasta cuántos se llega antes de esperar a la GPU. Cada uno se pide por separado (1 MiB).
pub(crate) const MAXIMO: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Trozo {
    pub nativa: Nat,
    pub gpu: u64,
    pub cpu: usize,
}

/// Lugar para `n` bytes seguidos dentro de un trozo.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Hueco {
    pub gpu: u64,
    pub cpu: usize,
    pub n: usize,
}

/// `NVSW_TROZOS=0` vuelve al intermedio por envío.
#[cfg(target_os = "horizon")]
pub(crate) fn pedidos() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| !std::env::var("NVSW_TROZOS").is_ok_and(|v| v.trim() == "0"))
}

#[derive(Debug, Default)]
pub(crate) struct Reparto {
    libres: Vec<Trozo>,
    /// El que se está llenando y cuánto lleva. Sigue abierto entre envíos: la CPU escribe después
    /// de lo que la GPU lee, así un envío chico no gasta un trozo entero.
    actual: Option<(Trozo, usize)>,
    /// Los cerrados: vuelven cuando la GPU termine el próximo envío.
    llenos: Vec<Trozo>,
    total: usize,
    /// Los que esperan a la GPU, y lo más que hubo ocupado a la vez.
    en_vuelo: usize,
    pub pico: usize,
}

impl Reparto {
    pub(crate) const fn nuevo() -> Self {
        Self { libres: Vec::new(), actual: None, llenos: Vec::new(), total: 0, en_vuelo: 0, pico: 0 }
    }

    pub(crate) fn total(&self) -> usize {
        self.total
    }

    pub(crate) fn hay_libre(&self) -> bool {
        !self.libres.is_empty()
    }

    pub(crate) fn sumar(&mut self, t: Trozo) {
        self.total += 1;
        self.libres.push(t);
    }

    /// Hasta `quiere` bytes, en múltiplos de `paso` (la fila de una textura; 1 para un búfer).
    /// `None`: no queda ningún trozo, o `paso` no entra en uno.
    pub(crate) fn lugar(&mut self, quiere: usize, paso: usize, alineacion: usize) -> Option<Hueco> {
        if quiere == 0 || paso == 0 || paso > TAM {
            return None;
        }
        loop {
            let Some((t, usado)) = self.actual else {
                let t = self.libres.pop()?;
                self.actual = Some((t, 0));
                self.pico = self.pico.max(self.en_vuelo + self.llenos.len() + 1);
                continue;
            };
            let n = quiere.min(TAM - usado) / paso * paso;
            if n == 0 {
                self.actual = None;
                self.llenos.push(t);
                continue;
            }
            self.actual = Some((t, (usado + n).next_multiple_of(alineacion).min(TAM)));
            return Some(Hueco { gpu: t.gpu + usado as u64, cpu: t.cpu + usado, n });
        }
    }

    /// Los cerrados, para devolverlos cuando la GPU termine el envío que se está armando.
    pub(crate) fn tomar_llenos(&mut self) -> Vec<Trozo> {
        self.en_vuelo += self.llenos.len();
        std::mem::take(&mut self.llenos)
    }

    /// El envío no salió: sus trozos todavía tienen datos por copiar.
    pub(crate) fn devolver_llenos(&mut self, v: Vec<Trozo>) {
        self.en_vuelo -= v.len();
        self.llenos.extend(v);
    }

    /// La GPU terminó con `t`.
    pub(crate) fn soltar(&mut self, t: Trozo) {
        self.en_vuelo -= 1;
        self.libres.push(t);
    }
}
