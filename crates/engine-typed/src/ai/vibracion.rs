//! Le avisa a `mando_mano::vibracion` lo que pasa, para que lo sienta la mano que corresponde. No es del juego original:
//! con la opción apagada, sin un mando que vibre o con la vibración del juego en no, queda la del juego.
use engine_core::Engine;
pub(crate) use mando_mano::vibracion::{Material, Suceso};

/// `bGamePadRumble`, la opción del menú del juego.
const VIBRACION_DEL_JUEGO: u32 = 0x011e_0854;
const JUGADOR: u32 = 0x011d_ea3c;
/// En una referencia: hacia dónde mira y dónde está.
const RUMBO: u32 = 0x2c;
const LUGAR: u32 = 0x30;
/// La ficha de una referencia, la clase de ficha de las criaturas, su tipo y el que es de los robots.
const FICHA: u32 = 0x20;
const CRIATURA: u8 = 0x2b;
const TIPO: u32 = 0x12c;
const ROBOT: u8 = 6;

/// `true` si lo siente, y entonces no va la vibración del juego.
pub(crate) fn sentir(e: &mut Engine, suceso: Suceso) -> bool {
    e.mem.u8(VIBRACION_DEL_JUEGO) != 0 && mando_mano::vibracion::sentir(suceso)
}

/// El golpe del jugador que le dio a `victima`.
pub(crate) fn choque_con(e: &Engine, victima: u32) -> Suceso {
    let ficha = if victima != 0 { e.mem.u32(victima + FICHA) } else { 0 };
    let robot = ficha != 0 && e.mem.u8(ficha + 4) == CRIATURA && e.mem.u8(ficha + TIPO) == ROBOT;
    Suceso::Choque(if robot { Material::Metal } else { Material::Carne })
}

/// De qué lado del jugador está `quien`: -1 a la izquierda, 1 a la derecha, 0 adelante, atrás o si no hay nadie.
pub(crate) fn lado_de(e: &mut Engine, quien: u32) -> f32 {
    let jugador = e.mem.u32(JUGADOR);
    if quien == 0 || jugador == 0 || quien == jugador {
        return 0.0;
    }
    let hacia = |i: u32| e.mem.f32(quien + LUGAR + 4 * i) - e.mem.f32(jugador + LUGAR + 4 * i);
    let (x, y) = (hacia(0), hacia(1));
    let lejos = x.hypot(y);
    if !(lejos > 1.0) {
        return 0.0;
    }
    let (seno, coseno) = e.mem.f32(jugador + RUMBO).sin_cos();
    (x * coseno - y * seno) / lejos
}
