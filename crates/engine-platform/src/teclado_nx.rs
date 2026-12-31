//! El teclado de la consola (`swkbd`) para los textos que el juego pide escribir: el nombre del personaje y todo lo que
//! abre su menú de texto. Con el mando no había cómo. Acá, lo que no toca al juego: cuándo abrirlo, qué ve el mando
//! mientras tanto y el paso de UTF-8 a la página 1252 del juego. Lo que toca al juego, en `host/src/teclado.rs`.
//!
//! `NVSW_TECLADO=0` en `entorno.txt` lo apaga.
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

/// Lo que ve el hilo del mando.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Estado {
    /// Sin menú de texto: el mando es del juego.
    Libre,
    /// El menú de texto está abierto: X o Y piden el teclado y el juego no los ve.
    Menu,
    /// El teclado de la consola tiene la pantalla: el juego no ve el mando.
    Teclado,
}

static ESTADO: AtomicU8 = AtomicU8::new(Estado::Libre as u8);
static PEDIDO: AtomicBool = AtomicBool::new(false);

pub fn estado() -> Estado {
    match ESTADO.load(Ordering::Acquire) {
        0 => Estado::Libre,
        1 => Estado::Menu,
        _ => Estado::Teclado,
    }
}

pub fn poner(estado: Estado) {
    ESTADO.store(estado as u8, Ordering::Release);
}

pub fn pedir() {
    PEDIDO.store(true, Ordering::Release);
}

/// Si X o Y pidieron el teclado desde la última vez.
pub fn pedido() -> bool {
    PEDIDO.swap(false, Ordering::AcqRel)
}

/// X e Y de `HidNpadButton_*`.
const X_O_Y: u64 = 0b1100;
/// Lo más que se espera, al cerrar el teclado, a que se suelten los botones que lo cerraron.
const SOLTAR_MS: f64 = 1000.0;

#[derive(Debug, PartialEq)]
pub enum Lectura {
    /// El juego no ve esta lectura.
    Nada,
    /// Los botones que ve el juego, y si X o Y se apretaron recién.
    Pasa(u64, bool),
}

/// El mando con el menú de texto o el teclado abiertos.
#[derive(Default)]
pub struct Filtro {
    resta: f64,
    antes: bool,
}

impl Filtro {
    pub fn leer(&mut self, estado: Estado, botones: u64, ms: f64) -> Lectura {
        let apretado = botones & X_O_Y != 0;
        let recien = !std::mem::replace(&mut self.antes, apretado) && apretado;
        if estado == Estado::Teclado {
            self.resta = SOLTAR_MS;
            return Lectura::Nada;
        }
        if self.resta > 0.0 && botones != 0 {
            self.resta -= ms;
            return Lectura::Nada;
        }
        self.resta = 0.0;
        match estado {
            Estado::Menu => Lectura::Pasa(botones & !X_O_Y, recien),
            _ => Lectura::Pasa(botones, false),
        }
    }
}

/// Cuadros que el menú lleva a la vista antes de abrir el teclado solo: que se llegue a dibujar.
const ASENTAR: u32 = 15;

/// Cuándo abrir el teclado: solo, una vez por menú, y después cada vez que lo piden.
#[derive(Default)]
pub struct Paso {
    menu: u32,
    cuadros: u32,
    abierto: bool,
}

impl Paso {
    pub const fn nuevo() -> Self {
        Self { menu: 0, cuadros: 0, abierto: false }
    }

    /// Un cuadro con el menú de texto en `menu` (0: ninguno). Si toca abrir el teclado.
    pub fn cuadro(&mut self, menu: u32, pedido: bool) -> bool {
        if menu != self.menu {
            *self = Self { menu, ..Self::nuevo() };
        }
        if menu == 0 {
            return false;
        }
        self.cuadros = self.cuadros.saturating_add(1);
        if self.cuadros < ASENTAR {
            return false;
        }
        !std::mem::replace(&mut self.abierto, true) || pedido
    }
}

/// Lo escrito, en la página 1252 del juego: lo que ahí no existe (y los controles) no se escribe.
pub fn a_1252(texto: &str) -> Vec<u8> {
    use engine_core::mod_files::text::cp1252_byte;
    texto
        .chars()
        .filter(|c| !c.is_control())
        .map(|c| (c, cp1252_byte(c)))
        .filter(|&(c, b)| b != b'?' || c == '?')
        .map(|(_, b)| b)
        .collect()
}

pub fn de_1252(texto: &[u8]) -> String {
    texto.iter().map(|&b| engine_core::mod_files::text::cp1252_char(b)).collect()
}

/// Los códigos que el menú del juego entiende (`007e6620`), para dejar `nuevo` donde había `antes` letras: al final,
/// borrar todo y escribir letra por letra, que es lo que respeta el ancho del renglón.
pub fn codigos(antes: usize, nuevo: &[u8]) -> Vec<u32> {
    const BORRAR: u32 = 0x8000_0000;
    const FINAL: u32 = 0x8000_0006;
    std::iter::once(FINAL)
        .chain(std::iter::repeat_n(BORRAR, antes))
        .chain(nuevo.iter().map(|&b| u32::from(b)))
        .collect()
}

/// El código de Enter del menú.
pub const ACEPTAR: u32 = 0x8000_0008;

#[derive(Debug, PartialEq, Eq)]
pub enum Respuesta {
    Aceptado(String),
    Cancelado,
    /// No se pudo abrir: los bytes libres de la memoria del sistema.
    SinMemoria(u64),
    /// No se pudo abrir: el error de la consola.
    Fallo(u64),
}

/// Abre el teclado y espera a que se cierre. Con él abierto no se puede presentar.
#[cfg(target_os = "horizon")]
pub fn abrir(titulo: &str, inicial: &str, maximo: u32) -> Respuesta {
    use std::ffi::{CString, c_char};
    unsafe extern "C" {
        /// `wgpu-dk/native/teclado.h`.
        fn dkp_teclado(
            titulo: *const c_char, inicial: *const c_char, maximo: u32, salida: *mut c_char, cabe: u32,
            detalle: *mut u64,
        ) -> u32;
    }
    let c = |s: &str| CString::new(s.replace('\0', "")).unwrap_or_default();
    let (titulo, inicial) = (c(titulo), c(inicial));
    // UTF-8: hasta cuatro bytes por letra y el 0 del final.
    let mut salida = vec![0u8; maximo as usize * 4 + 1];
    let mut detalle = 0u64;
    // SAFETY: los textos terminan en 0 y viven durante la llamada; `salida` tiene los bytes que se le dicen.
    let que = unsafe {
        dkp_teclado(
            titulo.as_ptr(), inicial.as_ptr(), maximo, salida.as_mut_ptr().cast(), salida.len() as u32, &mut detalle,
        )
    };
    match que {
        0 => {
            let fin = salida.iter().position(|&b| b == 0).unwrap_or(salida.len());
            Respuesta::Aceptado(String::from_utf8_lossy(&salida[..fin]).into_owned())
        }
        1 => Respuesta::Cancelado,
        2 => Respuesta::SinMemoria(detalle),
        _ => Respuesta::Fallo(detalle),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn se_abre_solo_una_vez_por_menu_y_despues_cuando_lo_piden() {
        let mut p = Paso::nuevo();
        assert!(!p.cuadro(0, true));
        let abiertos: Vec<u32> = (1..=60).filter(|_| p.cuadro(0x100, false)).collect();
        assert_eq!(abiertos, [ASENTAR]);
        assert!(p.cuadro(0x100, true));
        assert!(!p.cuadro(0x100, false));
        // Otro menú en la misma dirección, después de cerrarse el primero.
        assert!(!p.cuadro(0, false));
        assert_eq!((1..=60).filter(|_| p.cuadro(0x100, false)).count(), 1);
        // Y otro que reemplaza al que estaba.
        assert_eq!((1..=60).filter(|_| p.cuadro(0x200, false)).count(), 1);
    }

    #[test]
    fn un_pedido_antes_de_asentarse_no_lo_abre_dos_veces() {
        let mut p = Paso::nuevo();
        assert_eq!((1..=60).filter(|&n| p.cuadro(0x100, n == 3)).count(), 1);
    }

    #[test]
    fn el_boton_que_cierra_el_teclado_no_llega_al_juego() {
        let mut f = Filtro::default();
        const A: u64 = 1;
        assert_eq!(f.leer(Estado::Libre, A, 10.0), Lectura::Pasa(A, false));
        assert_eq!(f.leer(Estado::Teclado, 0, 10.0), Lectura::Nada);
        assert_eq!(f.leer(Estado::Menu, A, 10.0), Lectura::Nada);
        assert_eq!(f.leer(Estado::Menu, 0, 10.0), Lectura::Pasa(0, false));
        assert_eq!(f.leer(Estado::Menu, A, 10.0), Lectura::Pasa(A, false));
        // Apretado sin soltar: vuelve al juego al segundo, no queda trabado.
        f.leer(Estado::Teclado, A, 10.0);
        let nadas = (0..500).take_while(|_| f.leer(Estado::Libre, A, 10.0) == Lectura::Nada).count();
        assert_eq!(nadas, 100);
    }

    #[test]
    fn x_o_y_piden_el_teclado_una_vez_y_el_juego_no_los_ve() {
        let mut f = Filtro::default();
        const Y: u64 = 8;
        assert_eq!(f.leer(Estado::Menu, Y | 1, 10.0), Lectura::Pasa(1, true));
        assert_eq!(f.leer(Estado::Menu, Y | 1, 10.0), Lectura::Pasa(1, false));
        assert_eq!(f.leer(Estado::Menu, 0, 10.0), Lectura::Pasa(0, false));
        assert_eq!(f.leer(Estado::Menu, 4, 10.0), Lectura::Pasa(0, true));
        // Sin menú de texto son del juego.
        assert_eq!(f.leer(Estado::Libre, Y, 10.0), Lectura::Pasa(Y, false));
        // El Y que quedó apretado mientras el teclado estaba abierto no lo vuelve a pedir.
        f.leer(Estado::Teclado, Y, 10.0);
        assert_eq!(f.leer(Estado::Menu, Y, 2000.0), Lectura::Nada);
        assert_eq!(f.leer(Estado::Menu, Y, 10.0), Lectura::Pasa(0, false));
    }

    #[test]
    fn los_nombres_con_acentos_van_y_vuelven() {
        assert_eq!(a_1252("Ñandú €"), [0xd1, b'a', b'n', b'd', 0xfa, b' ', 0x80]);
        assert_eq!(de_1252(&a_1252("Ñandú €")), "Ñandú €");
        assert_eq!(a_1252("Ana\n漢?"), b"Ana?");
    }

    #[test]
    fn se_borra_lo_que_habia_y_se_escribe_letra_por_letra() {
        assert_eq!(codigos(2, &[b'A', 0xd1]), [0x8000_0006, 0x8000_0000, 0x8000_0000, 0x41, 0xd1]);
    }
}
