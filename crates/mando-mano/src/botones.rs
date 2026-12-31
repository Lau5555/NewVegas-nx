//! SL y SR de los dos Joy-Con sueltos: cada uno hace una cosa con un toque y otra si se lo mantiene.
//! El juego original no los usa; acá se reconoce la pulsación y se avisa qué se eligió para ella.

use crate::opciones::Ajustes;
use crate::posturas::Gesto;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// `HidNpadButton`: SL y SR del izquierdo, SL y SR del derecho.
const BITS: [u64; 4] = [1 << 24, 1 << 25, 1 << 26, 1 << 27];
/// Desde acá es mantener y no un toque.
const MANTENER_MS: f32 = 400.0;
/// Lo más que cuenta una lectura: un tirón del juego no convierte un toque en mantener.
const LECTURA_MS: f32 = 100.0;

/// Lo que puede hacer una pulsación, en el orden del menú y del archivo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Accion {
    Nada,
    Pipboy,
    Linterna,
    Estimulante,
    Municion,
    Guardar,
    Centrar,
    /// Las dos manos en el arma sin ZL, mientras se mantiene: no vale para un toque.
    Acoplar,
}

impl Accion {
    pub const TODAS: [Accion; 8] = [
        Accion::Nada,
        Accion::Pipboy,
        Accion::Linterna,
        Accion::Estimulante,
        Accion::Municion,
        Accion::Guardar,
        Accion::Centrar,
        Accion::Acoplar,
    ];

    /// Las que se pueden elegir para un toque (0) o para mantener (1).
    pub fn elegibles(forma: usize) -> &'static [Accion] {
        &Self::TODAS[..Self::TODAS.len() - usize::from(forma == 0)]
    }
}

/// Lo de cada botón, en el orden de [`BITS`]: con un toque y manteniéndolo.
pub type Tabla = [[Accion; 2]; 4];

pub const RECOMENDADA: Tabla = [
    [Accion::Pipboy, Accion::Linterna],
    [Accion::Nada, Accion::Estimulante],
    [Accion::Municion, Accion::Guardar],
    [Accion::Centrar, Accion::Acoplar],
];

static LINTERNA: AtomicBool = AtomicBool::new(false);
static MUNICION: AtomicBool = AtomicBool::new(false);
static GUARDAR: AtomicBool = AtomicBool::new(false);

/// El juego: si hay que prender o apagar la linterna. Una sola vez, como las otras dos.
pub fn tomar_linterna() -> bool {
    LINTERNA.swap(false, Relaxed)
}

/// El juego: si hay que pasar a la munición que sigue.
pub fn tomar_municion() -> bool {
    MUNICION.swap(false, Relaxed)
}

/// El juego: si hay que guardar el arma, o sacarla.
pub fn tomar_guardar() -> bool {
    GUARDAR.swap(false, Relaxed)
}

/// Lo que queda para el hilo del mando en una lectura.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pulsado {
    pub centrar: bool,
    pub acoplar: bool,
}

#[derive(Clone, Copy, Default)]
struct Boton {
    /// Se lo vio suelto jugando: apretado desde antes, no cuenta.
    listo: bool,
    /// Cuánto lleva apretado.
    lleva: Option<f32>,
}

#[derive(Default)]
pub struct Botones([Boton; 4]);

impl Botones {
    /// Sin jugar: olvida todo, también lo que el juego no llegó a tomar.
    pub fn soltar(&mut self) {
        *self = Botones::default();
        for aviso in [&LINTERNA, &MUNICION, &GUARDAR] {
            aviso.store(false, Relaxed);
        }
    }

    pub fn paso(&mut self, botones: u64, ms: f32, ajustes: Ajustes) -> Pulsado {
        let mut pulsado = Pulsado::default();
        if !ajustes.sl_sr {
            *self = Botones::default();
            return pulsado;
        }
        for ((boton, bit), [toque, mantener]) in self.0.iter_mut().zip(BITS).zip(ajustes.botones) {
            let apretado = botones & bit != 0;
            let antes = boton.lleva;
            boton.lleva = (apretado && boton.listo)
                .then(|| antes.map_or(0.0, |lleva| lleva + ms.clamp(0.0, LECTURA_MS)));
            boton.listo |= !apretado;
            match (antes, boton.lleva) {
                (Some(lleva), None) if lleva < MANTENER_MS => pulsado.hacer(toque),
                (Some(antes), Some(lleva)) if lleva >= MANTENER_MS => {
                    if antes < MANTENER_MS {
                        pulsado.hacer(mantener);
                    }
                    pulsado.acoplar |= mantener == Accion::Acoplar;
                }
                _ => {}
            }
        }
        pulsado
    }
}

impl Pulsado {
    fn hacer(&mut self, accion: Accion) {
        match accion {
            Accion::Nada | Accion::Acoplar => {}
            Accion::Pipboy => Gesto::Pipboy.publicar(),
            Accion::Estimulante => Gesto::Estimulante.publicar(),
            Accion::Linterna => LINTERNA.store(true, Relaxed),
            Accion::Municion => MUNICION.store(true, Relaxed),
            Accion::Guardar => GUARDAR.store(true, Relaxed),
            Accion::Centrar => self.centrar = true,
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const DERECHO_SR: usize = 3;

    fn prendidos() -> Ajustes {
        Ajustes { sl_sr: true, ..Ajustes::DE_FABRICA }
    }

    /// Aprieta un botón `ms` y lo suelta: cuántas veces centró, y cuántas lecturas acopló.
    fn apretar(b: &mut Botones, cual: usize, ms: usize, a: Ajustes) -> (usize, usize) {
        let mut cuenta = (0, 0);
        let lecturas = std::iter::repeat_n(BITS[cual], ms / 10).chain([0]);
        for p in lecturas.map(|bits| b.paso(bits, 10.0, a)) {
            cuenta.0 += usize::from(p.centrar);
            cuenta.1 += usize::from(p.acoplar);
        }
        cuenta
    }

    #[test]
    fn un_toque_y_mantener_no_se_mezclan() {
        let mut b = Botones::default();
        b.paso(0, 10.0, prendidos());
        assert_eq!(apretar(&mut b, DERECHO_SR, 100, prendidos()), (1, 0));
        let (centro, acoplo) = apretar(&mut b, DERECHO_SR, 1000, prendidos());
        assert!(centro == 0 && (55..=60).contains(&acoplo), "{centro} {acoplo}");
        // Un tirón en medio del toque no lo vuelve largo.
        b.paso(BITS[DERECHO_SR], 10.0, prendidos());
        b.paso(BITS[DERECHO_SR], 900.0, prendidos());
        assert!(b.paso(0, 10.0, prendidos()).centrar);
    }

    #[test]
    fn apagados_o_apretados_de_antes_no_hacen_nada() {
        let mut b = Botones::default();
        for largo in [100, 1000] {
            assert_eq!(apretar(&mut b, DERECHO_SR, largo, Ajustes::DE_FABRICA), (0, 0));
        }
        let mut b = Botones::default();
        assert_eq!(apretar(&mut b, DERECHO_SR, 1000, prendidos()), (0, 0));
        assert_eq!(apretar(&mut b, DERECHO_SR, 100, prendidos()), (1, 0));
    }

    /// Una sola prueba para los avisos al juego: son de todo el proceso.
    #[test]
    fn cada_aviso_llega_una_vez() {
        let mut b = Botones::default();
        b.paso(0, 10.0, prendidos());
        apretar(&mut b, 0, 1000, prendidos());
        assert_eq!([tomar_linterna(), tomar_linterna()], [true, false]);
        apretar(&mut b, 2, 100, prendidos());
        assert_eq!([tomar_municion(), tomar_municion(), tomar_guardar()], [true, false, false]);
        apretar(&mut b, 2, 1000, prendidos());
        assert_eq!([tomar_guardar(), tomar_guardar(), tomar_municion()], [true, false, false]);
        apretar(&mut b, 2, 1000, prendidos());
        b.soltar();
        assert!(!tomar_guardar());
    }
}
