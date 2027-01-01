//! Lee la pantalla táctil y le pasa al juego lo que decide `mando_mano::tactil`: el cursor, el botón del ratón, la
//! rueda y «volver».
use mando_mano::tactil::{publicar, Dedos, Salida};

/// `HidTouchState` de libnx.
#[repr(C)]
#[derive(Clone, Copy, Default)]
#[allow(dead_code)]
struct Toque {
    delta_time: u64,
    attributes: u32,
    finger_id: u32,
    x: u32,
    y: u32,
    diameter_x: u32,
    diameter_y: u32,
    rotation_angle: u32,
    reserved: u32,
}
const _: () = assert!(std::mem::size_of::<Toque>() == 0x28);

/// `HidTouchScreenState` de libnx.
#[repr(C)]
#[derive(Default)]
#[allow(dead_code)]
struct Pantalla {
    sampling_number: u64,
    count: i32,
    reserved: u32,
    touches: [Toque; 16],
}
const _: () = assert!(std::mem::size_of::<Pantalla>() == 0x290);

unsafe extern "C" {
    fn hidInitializeTouchScreen();
    fn hidGetTouchScreenStates(states: *mut Pantalla, count: usize) -> usize;
}

/// Lo que tarda el juego en ver que el dedo ya no manda.
const CALLAR_MS: f64 = 60.0;
/// La palanca más allá de esto es que alguien la mueve.
const PALANCA: i32 = 10_000;

#[derive(Default)]
pub(super) struct Tactil {
    lista: bool,
    dedos: Dedos,
    esquina: mando_mano::inventario::Esquina,
    antes: Salida,
    /// Lo que falta para dejar pasar el botón que le sacó el cursor al dedo.
    callar: f64,
}

impl Tactil {
    /// `vale`: hay un menú del juego delante. Devuelve si hay que apretar «volver» y si los botones del mando
    /// todavía no pasan, porque el juego no vio que el dedo soltó el cursor.
    pub fn leer(&mut self, vale: bool, botones: u64, sticks: &[[i32; 2]; 2], ms: f64) -> (bool, bool) {
        let salida = if vale {
            let mut dedos = [[0.0; 2]; 2];
            let cuantos = self.apoyados(&mut dedos);
            let otro = botones != 0 || sticks.iter().flatten().any(|v| v.abs() > PALANCA);
            let lista = mando_mano::inventario::abierto() && !mando_mano::rueda::abierta();
            if self.esquina.leer(lista && !otro, &dedos[..cuantos], ms) {
                self.dedos = Dedos::default();
                Salida::default()
            } else {
                self.dedos.paso(&dedos[..cuantos], otro, ms.min(50.0) as f32)
            }
        } else {
            self.esquina = Default::default();
            self.dedos = Dedos::default();
            Salida::default()
        };
        if salida.lugar.is_some() || self.antes.lugar.is_some() {
            publicar(salida.lugar);
        }
        if salida.boton != self.antes.boton {
            super::input::button(0, salida.boton);
        }
        if salida.rueda != 0 {
            super::input::moved(0, 0, salida.rueda * 120);
        }
        self.callar = if vale && self.antes.lugar.is_some() && salida.lugar.is_none() && botones != 0 {
            CALLAR_MS
        } else {
            (self.callar - ms).max(0.0)
        };
        self.antes = salida;
        (salida.volver, self.callar > 0.0)
    }

    fn apoyados(&mut self, dedos: &mut [[f32; 2]; 2]) -> usize {
        if !self.lista {
            self.lista = true;
            // SAFETY: hid está armado; lo comprueba quien llama.
            unsafe { hidInitializeTouchScreen() };
        }
        let mut pantalla = Pantalla::default();
        // SAFETY: se pide un solo estado y hay lugar para uno.
        if unsafe { hidGetTouchScreenStates(&mut pantalla, 1) } != 1 {
            return 0;
        }
        let cuantos = usize::try_from(pantalla.count).unwrap_or(0).min(2);
        for (lugar, toque) in dedos.iter_mut().zip(&pantalla.touches[..cuantos]) {
            *lugar = [toque.x as f32, toque.y as f32];
        }
        cuantos
    }
}
