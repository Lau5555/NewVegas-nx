//! b290: lectura adelantada de los `.bsa`. El juego lee sus archivos de a 128 KB, uno tras otro, y en la consola cada
//! pedido a la SD tiene un costo fijo que pesa más que los datos: 2 MB de texturas en el hilo principal eran ~240 ms.
//!
//! Cuando un pedido sigue justo al anterior y es igual de grande, se lee un tramo mayor (256 KB y después 512 KB) y
//! los pedidos siguientes salen de la memoria. El primero de cada archivo queda como estaba, y el último de un archivo
//! es más corto: no adelanta nada. El juego recibe los mismos bytes.
//!
//! Hay [`TRAMOS`] tramos para todos los archivos juntos, así que la memoria tiene tope. `NVSW_BSA_ADELANTO=0` lo apaga.

use std::fs::File;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

/// Lo que se guarda a la vez: el hilo principal, los dos de carga y uno de más. Son 2 MB como mucho.
const TRAMOS: usize = 4;
/// Las secuencias que se recuerdan (sólo números).
const SECUENCIAS: usize = 12;
/// Un pedido menor no es parte de un archivo grande leído de corrido.
const MENOR: u64 = 64 << 10;
const MAYOR: u64 = 512 << 10;

/// Dónde terminó una lectura y de cuánto fue.
#[derive(Clone, Copy, Default)]
struct Secuencia {
    id: u64,
    fin: u64,
    pedido: u64,
    /// El último tramo que se adelantó; 0, ninguno.
    tramo: u64,
}

#[derive(Default)]
struct Tramo {
    id: u64,
    inicio: u64,
    datos: Vec<u8>,
}

/// Lo guardado, lo más nuevo al final.
#[derive(Default)]
pub(super) struct Adelanto {
    tramos: Vec<Tramo>,
    secuencias: Vec<Secuencia>,
}

static GUARDADO: Mutex<Adelanto> = Mutex::new(Adelanto {
    tramos: Vec::new(),
    secuencias: Vec::new(),
});
/// Pedidos servidos de la memoria, tramos leídos y bytes leídos de más que nadie pidió.
static CUENTA: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

pub(super) fn prendido() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| match std::env::var("NVSW_BSA_ADELANTO") {
        Ok(v) => v.trim() != "0",
        Err(_) => cfg!(target_os = "horizon"),
    })
}

/// Un número que no se repite para cada archivo abierto.
pub(super) fn numero() -> u64 {
    static ULTIMO: AtomicU64 = AtomicU64::new(0);
    ULTIMO.fetch_add(1, Relaxed) + 1
}

/// Como `super::read_at`, del archivo abierto número `id`.
pub(super) fn leer(file: &File, id: u64, inicio: u64, n: u32) -> Result<Vec<u8>, u32> {
    Adelanto::leer(&GUARDADO, id, inicio, n, |at, n| super::read_at(file, at, n))
}

/// Se cerró el archivo: lo suyo no sirve más.
pub(super) fn cerrar(id: u64) {
    let mut a = tomar(&GUARDADO);
    a.secuencias.retain(|s| s.id != id);
    a.tramos.retain(|t| {
        if t.id == id {
            CUENTA[2].fetch_add(t.datos.len() as u64, Relaxed);
        }
        t.id != id
    });
}

fn tomar(todo: &Mutex<Adelanto>) -> MutexGuard<'_, Adelanto> {
    todo.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Adelanto {
    /// Lo que haya guardado desde `inicio`, hasta `n` bytes. Lo entregado, y lo anterior, se suelta.
    fn servir(&mut self, id: u64, inicio: u64, n: usize) -> Option<Vec<u8>> {
        let i = self.tramos.iter().position(|t| {
            t.id == id && inicio >= t.inicio && inicio - t.inicio < t.datos.len() as u64
        })?;
        let mut t = self.tramos.remove(i);
        #[allow(clippy::cast_possible_truncation)]
        let desde = (inicio - t.inicio) as usize;
        let hasta = desde.saturating_add(n).min(t.datos.len());
        let salida = t.datos[desde..hasta].to_vec();
        CUENTA[2].fetch_add(desde as u64, Relaxed);
        if hasta < t.datos.len() {
            t.datos.drain(..hasta);
            t.inicio += hasta as u64;
            self.tramos.push(t);
        }
        Some(salida)
    }

    /// De cuánto conviene leer un pedido de `n` en `inicio` (`n` mismo: sin adelantar), y lo anota.
    fn tamano(&mut self, id: u64, inicio: u64, n: u64) -> u64 {
        let previa = self
            .secuencias
            .iter()
            .position(|s| s.id == id && s.fin == inicio)
            .map(|i| self.secuencias.remove(i));
        let sigue = previa.filter(|s| s.pedido == n && n >= MENOR && n <= MAYOR / 2);
        let tramo = sigue.map_or(0, |s| (s.tramo.max(n) * 2).min(MAYOR) / n * n);
        if self.secuencias.len() == SECUENCIAS {
            self.secuencias.remove(0);
        }
        self.secuencias.push(Secuencia {
            id,
            fin: inicio + n,
            pedido: n,
            tramo,
        });
        tramo.max(n)
    }

    /// Un pedido servido de la memoria también corre la secuencia.
    fn seguir(&mut self, id: u64, inicio: u64, n: u64) {
        if let Some(s) = self
            .secuencias
            .iter_mut()
            .find(|s| s.id == id && s.fin == inicio)
        {
            s.fin += n;
        }
    }

    fn guardar(&mut self, id: u64, inicio: u64, datos: Vec<u8>) {
        if datos.is_empty() {
            return;
        }
        if self.tramos.len() == TRAMOS {
            let viejo = self.tramos.remove(0);
            CUENTA[2].fetch_add(viejo.datos.len() as u64, Relaxed);
        }
        self.tramos.push(Tramo { id, inicio, datos });
    }

    /// El candado no se tiene mientras se lee de la SD.
    fn leer(
        todo: &Mutex<Self>,
        id: u64,
        inicio: u64,
        n: u32,
        disco: impl Fn(u64, u32) -> Result<Vec<u8>, u32>,
    ) -> Result<Vec<u8>, u32> {
        let mut salida = Vec::new();
        let (at, falta, total) = {
            let mut a = tomar(todo);
            if let Some(listo) = a.servir(id, inicio, n as usize) {
                CUENTA[0].fetch_add(1, Relaxed);
                a.seguir(id, inicio, u64::from(n));
                if listo.len() == n as usize {
                    return Ok(listo);
                }
                salida = listo;
            }
            #[allow(clippy::cast_possible_truncation)]
            let falta = n - salida.len() as u32;
            let at = inicio + salida.len() as u64;
            // Lo que quedó a medias se termina de leer tal cual, sin adelantar.
            let total = if salida.is_empty() {
                a.tamano(id, at, u64::from(falta))
            } else {
                u64::from(falta)
            };
            (at, falta, total)
        };
        let mut datos = if total > u64::from(falta) {
            #[allow(clippy::cast_possible_truncation)]
            match disco(at, total as u32) {
                Ok(datos) => {
                    CUENTA[1].fetch_add(1, Relaxed);
                    datos
                }
                // Un error más adelante no es de lo que pidió el juego.
                Err(_) => disco(at, falta)?,
            }
        } else {
            disco(at, falta)?
        };
        if datos.len() > falta as usize {
            let resto = datos[falta as usize..].to_vec();
            datos.truncate(falta as usize);
            datos.shrink_to_fit();
            tomar(todo).guardar(id, at + u64::from(falta), resto);
        }
        if salida.is_empty() {
            return Ok(datos);
        }
        salida.extend_from_slice(&datos);
        Ok(salida)
    }
}

/// La línea del registro, si hubo lecturas adelantadas desde la anterior.
pub(super) fn sacar() -> Option<String> {
    let [servidos, tramos, demas] = [0, 1, 2].map(|i| CUENTA[i].swap(0, Relaxed));
    (servidos + tramos != 0).then(|| {
        format!("[bsa] adelanto: {tramos} tramos, {servidos} pedidos de la memoria, {} KB de más", demas >> 10)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    const K: u64 = 1024;

    struct Disco {
        datos: Vec<u8>,
        pedidos: RefCell<Vec<(u64, u32)>>,
        falla_desde: u64,
    }

    impl Disco {
        fn nuevo(largo: u64) -> Self {
            Self {
                datos: (0..largo).map(|i| (i ^ (i >> 8) ^ (i >> 16)) as u8).collect(),
                pedidos: RefCell::default(),
                falla_desde: u64::MAX,
            }
        }
        fn tramo(&self, at: u64, n: u32) -> Vec<u8> {
            let fin = self.datos.len().min(at as usize + n as usize);
            self.datos[fin.min(at as usize)..fin].to_vec()
        }
        fn pedir(&self, todo: &Mutex<Adelanto>, id: u64, at: u64, n: u32) -> Result<usize, u32> {
            let r = Adelanto::leer(todo, id, at, n, |at, n| {
                self.pedidos.borrow_mut().push((at, n));
                if at + u64::from(n) > self.falla_desde {
                    return Err(23);
                }
                Ok(self.tramo(at, n))
            })?;
            assert_eq!(r, self.tramo(at, n), "{id} {at} {n}");
            Ok(r.len())
        }
    }

    #[test]
    fn de_corrido_lee_menos_veces_y_lo_mismo() {
        let d = Disco::nuevo(4096 * K);
        let todo = Mutex::default();
        // 2,3 MB desde el medio: 18 pedidos enteros y uno corto.
        let (mut at, fin) = (77 * K, 77 * K + 2340 * K);
        while at < fin {
            let n = (128 * K).min(fin - at);
            at += d.pedir(&todo, 1, at, n as u32).unwrap() as u64;
        }
        let pedidos = d.pedidos.borrow();
        assert_eq!(pedidos[0], (77 * K, 128 << 10));
        assert_eq!(pedidos[1].1, 256 << 10);
        assert!(pedidos[2..].iter().all(|p| p.1 == 512 << 10));
        assert_eq!(pedidos.len(), 6);
    }

    #[test]
    fn lo_suelto_lo_chico_y_lo_enorme_quedan_igual() {
        let d = Disco::nuevo(4096 * K);
        let todo = Mutex::default();
        let casos = [
            (0, 128 * K),
            (900 * K, 128 * K),
            (1028 * K, 40 * K),
            (1068 * K, 40 * K),
            (0, 1024 * K),
            (1024 * K, 1024 * K),
            (5, 0),
            (5000 * K, 128 * K),
        ];
        for (at, n) in casos {
            d.pedir(&todo, 1, at, n as u32).unwrap();
        }
        let directos: Vec<_> = casos.iter().map(|&(a, n)| (a, n as u32)).collect();
        assert_eq!(*d.pedidos.borrow(), directos);
    }

    #[test]
    fn el_fin_del_archivo_y_los_errores_son_los_del_pedido() {
        let d = Disco::nuevo(300 * K);
        let todo = Mutex::default();
        for (at, da) in [(0, 128), (128, 128), (256, 44), (300, 0)] {
            assert_eq!(d.pedir(&todo, 1, at * K, 128 << 10).unwrap(), da << 10);
        }
        let mut d = Disco::nuevo(900 * K);
        d.falla_desde = 300 * K;
        let todo = Mutex::default();
        assert!(d.pedir(&todo, 1, 0, 128 << 10).is_ok());
        assert!(d.pedir(&todo, 1, 128 * K, 128 << 10).is_ok());
        assert_eq!(d.pedir(&todo, 1, 256 * K, 128 << 10), Err(23));
    }

    #[test]
    fn varios_a_la_vez_y_con_tope() {
        let d = [Disco::nuevo(2048 * K), Disco::nuevo(1900 * K + 7)];
        let todo = Mutex::default();
        // Al azar pero repetible: secuencias mezcladas de dos archivos, con saltos.
        let mut azar = 12345u64;
        let mut lectores = [0u64; 7];
        for _ in 0..4000 {
            azar = azar.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let r = azar >> 33;
            let i = (r % 7) as usize;
            if r % 11 == 0 {
                lectores[i] = (r >> 5) % (2048 * K);
            }
            let n = if r % 13 == 0 { (r >> 7) % (300 * K) } else { 128 * K };
            lectores[i] += d[i % 2].pedir(&todo, i as u64 % 2, lectores[i], n as u32).unwrap() as u64;
            let a = tomar(&todo);
            assert!(a.tramos.len() <= TRAMOS && a.secuencias.len() <= SECUENCIAS);
            assert!(a.tramos.iter().all(|t| t.datos.len() as u64 <= MAYOR));
        }
    }
}
