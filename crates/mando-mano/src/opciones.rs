//! Lo que se elige en «Controls»: apuntar con el Joy-Con, el campo de visión y la retícula. Vale en
//! el momento. Acá está el estado y su texto; el archivo lo escribe `d3d9-wgpu`.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};

/// Campos de visión para elegir, en grados como los del juego (75 de fábrica); el 0 es "el del juego".
pub const CAMPOS: [u8; 10] = [0, 60, 65, 70, 75, 80, 85, 90, 95, 100];

/// Qué hace la retícula mientras se apunta con el Joy-Con.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum AlApuntar {
    Sigue,
    Apagada,
    Estandar,
}

static APUNTAR: AtomicBool = AtomicBool::new(false);
static CAMPO: AtomicU8 = AtomicU8::new(0);
static ADAPTABLE: AtomicBool = AtomicBool::new(false);
static AL_APUNTAR: AtomicU8 = AtomicU8::new(AlApuntar::Sigue as u8);

pub fn apuntar() -> bool {
    APUNTAR.load(Relaxed)
}

pub fn poner_apuntar(si: bool) {
    APUNTAR.store(si, Relaxed);
}

/// El lugar en [`CAMPOS`].
pub fn campo() -> u8 {
    CAMPO.load(Relaxed)
}

pub fn poner_campo(n: u8) {
    CAMPO.store(if usize::from(n) < CAMPOS.len() { n } else { 0 }, Relaxed);
}

/// El campo de visión elegido, en grados, o `None` con el del juego.
pub fn grados() -> Option<f32> {
    match CAMPOS[usize::from(campo())] {
        0 => None,
        g => Some(f32::from(g)),
    }
}

/// La retícula propia, que se abre y se cierra con la precisión del arma.
pub fn adaptable() -> bool {
    ADAPTABLE.load(Relaxed)
}

pub fn poner_adaptable(si: bool) {
    ADAPTABLE.store(si, Relaxed);
}

pub fn al_apuntar() -> AlApuntar {
    match AL_APUNTAR.load(Relaxed) {
        1 => AlApuntar::Apagada,
        2 => AlApuntar::Estandar,
        _ => AlApuntar::Sigue,
    }
}

pub fn poner_al_apuntar(n: u8) {
    AL_APUNTAR.store(n.min(2), Relaxed);
}

/// El texto que se guarda.
pub fn escribir() -> String {
    format!(
        "apuntar={}\ncampo={}\nreticula={}\nreticula_al_apuntar={}\n",
        u8::from(apuntar()),
        CAMPOS[usize::from(campo())],
        u8::from(adaptable()),
        al_apuntar() as u8
    )
}

/// Pone lo guardado. Lo que falte o no se entienda queda como venía.
pub fn leer(texto: &str) {
    for linea in texto.lines() {
        let Some((clave, valor)) = linea.split_once('=') else {
            continue;
        };
        let Ok(n) = valor.trim().parse::<u8>() else {
            continue;
        };
        match clave.trim() {
            "apuntar" => poner_apuntar(n == 1),
            "campo" => {
                if let Some(i) = CAMPOS.iter().position(|&c| c == n) {
                    poner_campo(i as u8);
                }
            }
            "reticula" => poner_adaptable(n == 1),
            "reticula_al_apuntar" => poner_al_apuntar(n),
            _ => {}
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Una sola prueba: el estado es de todo el proceso.
    #[test]
    fn se_guarda_y_se_lee_igual() {
        leer("apuntar=1\ncampo=90\nreticula=1\nreticula_al_apuntar=2\n");
        assert!(apuntar() && adaptable() && al_apuntar() == AlApuntar::Estandar);
        assert_eq!(grados(), Some(90.0));
        let texto = escribir();
        leer("apuntar=0\ncampo=0\nreticula=0\nreticula_al_apuntar=0\n");
        assert_eq!((apuntar(), grados(), al_apuntar()), (false, None, AlApuntar::Sigue));
        leer(&texto);
        assert_eq!(escribir(), texto);
        // Un archivo roto o de otra versión no cambia lo que no entiende.
        leer("campo=77\nreticula=x\notra=1\nbasura\n");
        assert_eq!(escribir(), texto);
        leer("apuntar=0\ncampo=0\nreticula=0\nreticula_al_apuntar=0\n");
    }
}
