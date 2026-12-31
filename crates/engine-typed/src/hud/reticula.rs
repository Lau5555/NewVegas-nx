//! La retícula del jugador con «Apuntar con el mando» y la adaptable: dónde se ve la del juego y qué
//! se le pasa a `mando_mano::reticula`, que es quien la dibuja. No es del juego original y con las dos
//! opciones apagadas no toca nada.
use super::compass::{get_float, set_float};
use engine_core::abi::RetVal;
use engine_core::ptr::Ptr;
use engine_core::{typed_call, Engine};
use mando_mano::opciones::{self, AlApuntar};
use mando_mano::reticula::{self, Reticula};
use std::sync::Mutex;

/// La imagen de la retícula y los datos de lo que hay delante, en `HUDMainMenu`.
const RETICULA: u32 = 0x12c;
const OBJETIVO: u32 = 0xf4;
const X: i32 = 0xfa1;
const Y: i32 = 0xfa2;
const VISIBLE: i32 = 0xfa3;
/// 2 cuando lo que hay delante es hostil.
const ESTADO: i32 = 0xff4;
const PLAYER: u32 = 0x011d_ea3c;
const RAIZ_DEL_MUNDO: u32 = 0x011d_eb7c;
const CAMARA: u32 = 0xac;
/// Izquierda, derecha, arriba y abajo del cono de la cámara, a distancia 1.
const CONO: u32 = 0xdc;
/// Los dos colores del HUD: el que eligió el jugador y el de lo hostil.
const COLOR: u32 = 1;
const COLOR_HOSTIL: u32 = 2;
/// Lo que corre la retícula del juego para que no se vea.
const AFUERA: f32 = 20_000.0;
/// La precisión se calcula uno de cada tantos cuadros, y la abertura la sigue de a poco.
const CADA: u32 = 4;

struct Estado {
    /// El tile y, por eje, dónde lo puso el juego y dónde quedó.
    movida: Option<(u32, [[f32; 2]; 2])>,
    cuadro: u32,
    precision: f32,
    abierta: f32,
}
static ESTADO_ACTUAL: Mutex<Estado> =
    Mutex::new(Estado { movida: None, cuadro: 0, precision: 0.0, abierta: 0.0 });

/// Una vez por cuadro de juego, después de los tiles del HUD.
pub fn actualizar(e: &mut Engine, hud: u32) {
    let adaptable = opciones::adaptable();
    let mano = mando_mano::aplicada().filter(|_| mando_mano::activa());
    let modo = mano.map_or(AlApuntar::Estandar, |_| opciones::al_apuntar());
    let tile = e.mem.u32(hud + RETICULA);
    // El motor se llama sin el candado: `actualizar` corre sólo en el hilo del juego.
    let mut estado = std::mem::replace(
        &mut *ESTADO_ACTUAL.lock().unwrap_or_else(|v| v.into_inner()),
        Estado { movida: None, cuadro: 0, precision: 0.0, abierta: 0.0 },
    );
    if tile != 0 {
        paso(e, hud, tile, &mut estado, adaptable, modo, mano);
    }
    *ESTADO_ACTUAL.lock().unwrap_or_else(|v| v.into_inner()) = estado;
}

fn paso(
    e: &mut Engine,
    hud: u32,
    tile: u32,
    estado: &mut Estado,
    adaptable: bool,
    modo: AlApuntar,
    mano: Option<mando_mano::Angulos>,
) {
    let sigue = mano.filter(|_| modo == AlApuntar::Sigue);
    let escondida = adaptable || modo == AlApuntar::Apagada;
    if !escondida && sigue.is_none() {
        reticula::publicar(None);
        if estado.movida.is_some() {
            mover(e, tile, estado, [0.0; 2]);
            estado.movida = None;
        }
        return;
    }
    let tangentes = tangentes(e);
    let centro = sigue.map_or([0.0; 2], |mano| reticula::en_pantalla(mano, tangentes));
    if escondida {
        mover(e, tile, estado, [AFUERA, 0.0]);
    } else {
        let (ancho, alto) = pantalla(e);
        mover(e, tile, estado, [centro[0] * ancho / 2.0, -centro[1] * alto / 2.0]);
    }
    let se_ve = adaptable && modo != AlApuntar::Apagada && get_float(e, tile, VISIBLE) != 0.0;
    if !se_ve {
        reticula::publicar(None);
        return;
    }
    if estado.cuadro % CADA == 0 {
        let jugador = e.mem.u32(PLAYER);
        estado.precision = crate::forms::weapon::dispersion(e, Ptr::new(jugador));
    }
    estado.cuadro = estado.cuadro.wrapping_add(1);
    estado.abierta += (estado.precision - estado.abierta) * 0.25;
    let objetivo = e.mem.u32(hud + OBJETIVO);
    let hostil = objetivo != 0 && get_float(e, objetivo, ESTADO) == 2.0;
    let color = color_del_hud(e, if hostil { COLOR_HOSTIL } else { COLOR });
    reticula::publicar(Some(Reticula {
        centro,
        abertura: reticula::abertura(estado.abierta + reticula::retroceso(), tangentes[1]),
        color,
    }));
}

/// Corre la retícula del juego `cuanto` desde donde la puso el juego. Si él la cambió de lugar desde
/// el cuadro anterior, vale el lugar nuevo.
fn mover(e: &mut Engine, tile: u32, estado: &mut Estado, cuanto: [f32; 2]) {
    let antes = estado.movida.filter(|(de, _)| *de == tile).map(|(_, m)| m);
    let mut ejes = [[0.0; 2]; 2];
    for (i, rasgo) in [X, Y].into_iter().enumerate() {
        let esta = get_float(e, tile, rasgo);
        let del_juego = match antes {
            Some(m) if (m[i][1] - esta).abs() < 0.01 => m[i][0],
            _ => esta,
        };
        let va = del_juego + cuanto[i];
        if (va - esta).abs() >= 0.01 {
            set_float(e, tile, rasgo, va);
        }
        ejes[i] = [del_juego, va];
    }
    estado.movida = Some((tile, ejes));
}

/// Las tangentes de medio campo de visión de la cámara del mundo, a lo ancho y a lo alto.
fn tangentes(e: &mut Engine) -> [f32; 2] {
    let raiz = e.mem.u32(RAIZ_DEL_MUNDO);
    if raiz == 0 {
        return [0.0; 2];
    }
    let camara = e.mem.u32(raiz + CAMARA);
    if camara == 0 {
        return [0.0; 2];
    }
    [e.mem.f32(camara + CONO + 4), e.mem.f32(camara + CONO + 8)]
}

/// Lo que mide la pantalla en las unidades de la interfaz.
fn pantalla(e: &mut Engine) -> (f32, f32) {
    let ancho = typed_call!(
        crate::interface::FAMILY,
        0x0071_5d40,
        crate::interface::interface_manager::interface_manager_get_screen_width(e)
    )
    .into_ret()
    .f32();
    let alto = typed_call!(
        crate::interface::FAMILY,
        0x0071_5da0,
        crate::interface::interface_manager::fn_00715da0(e)
    )
    .into_ret()
    .f32();
    (ancho, alto)
}

fn color_del_hud(e: &mut Engine, cual: u32) -> [f32; 3] {
    let manager = typed_call!(
        crate::interface::FAMILY,
        0x0071_8b60,
        crate::interface::operations::system_color_manager_get_instance(e)
    );
    e.with_stack(16, |e, color| {
        for i in 0..4 {
            e.mem.set_f32(color.addr() + 4 * i, 1.0);
        }
        typed_call!(
            crate::interface::FAMILY,
            0x0071_9060,
            crate::interface::operations::system_color_manager_get_color(
                e,
                manager,
                cual,
                crate::word_as(color)
            )
        );
        [0, 4, 8].map(|i| e.mem.f32(color.addr() + i))
    })
}
