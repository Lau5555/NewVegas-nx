//! El sensor del Joy-Con derecho para apuntar con la mano (`mando_mano`). Lo lee el hilo del mando;
//! con el modo inmersivo apagado no se enciende nada.
use mando_mano::{Mano, Muestra, Vec3};
use std::time::Instant;

/// `HidNpadIdType_No1` y `HidNpadStyleTag_NpadJoyDual`: los dos Joy-Con sueltos del jugador.
const JUGADOR: u32 = 0;
const JOY_DUAL: u32 = 1 << 2;
/// Atributos de libnx: el Joy-Con izquierdo y el derecho, conectados.
const LOS_DOS: u32 = 1 << 2 | 1 << 4;
const DERECHO: usize = 1;
const CLIC_DERECHO: u64 = 1 << 5;
/// Cuántas veces se anota el centro en `log.txt`.
const ANOTACIONES: u32 = 4;

/// `HidSixAxisSensorState`.
#[repr(C)]
#[derive(Default)]
#[allow(dead_code)]
struct Estado {
    delta_time: u64,
    sampling_number: u64,
    acceleration: Vec3,
    angular_velocity: Vec3,
    angle: Vec3,
    direction: [Vec3; 3],
    attributes: u32,
    reserved: u32,
}
const CONECTADO: u32 = 1;
const _: () = assert!(std::mem::size_of::<Estado>() == 0x60);

unsafe extern "C" {
    fn hidGetSixAxisSensorHandles(handles: *mut u32, total: i32, id: u32, style: u32) -> u32;
    fn hidStartSixAxisSensor(handle: u32) -> u32;
    fn hidStopSixAxisSensor(handle: u32) -> u32;
    fn hidGetSixAxisSensorStates(handle: u32, states: *mut Estado, count: usize) -> usize;
}

/// Con el modo inmersivo encendido, perder uno de los Joy-Con sueltos en plena partida pone la pausa.
#[derive(Default)]
pub struct Desconexion {
    estaban: bool,
    /// Lo que falta tener apretado +, en ms.
    pausa: f64,
}

impl Desconexion {
    /// Más de un cuadro del juego, para que vea el botón apretado.
    const APRETADO: f64 = 100.0;

    /// Mira lo conectado en cada lectura. Con uno solo el estilo sigue siendo el de los dos: lo dicen los atributos.
    pub fn mirar(&mut self, estilos: u32, atributos: u32, jugando: bool) {
        let estan = estilos & JOY_DUAL != 0 && atributos & LOS_DOS == LOS_DOS;
        let antes = std::mem::replace(&mut self.estaban, estan);
        if antes && !estan && jugando && engine_core::inmersivo::encendido() {
            self.pausa = Self::APRETADO;
            engine_core::inmersivo::pedir_aviso();
        }
    }

    /// Si hay que sumar + a los botones de esta lectura, que duró `ms`.
    pub fn apretar(&mut self, ms: f64) -> bool {
        let si = self.pausa > 0.0;
        self.pausa -= if si { ms } else { 0.0 };
        si
    }
}

pub struct Sensor {
    sensor: u32,
    mano: Mano,
    ultima: Option<Instant>,
    clic: bool,
    anotadas: u32,
}

impl Sensor {
    /// Enciende el sensor. Con hid ya armado.
    pub fn iniciar(anotar: impl Fn(&str)) -> Option<Self> {
        let mut sensores = [0u32; 2];
        // SAFETY: `sensores` tiene el lugar para los dos que se piden.
        let rc = unsafe { hidGetSixAxisSensorHandles(sensores.as_mut_ptr(), 2, JUGADOR, JOY_DUAL) };
        let sensor = sensores[DERECHO];
        let encendido = if rc == 0 {
            // SAFETY: el identificador lo acaba de dar libnx.
            unsafe { hidStartSixAxisSensor(sensor) }
        } else {
            rc
        };
        anotar(&format!(
            "[horizon] mano: sensor derecho 0x{rc:08x} / 0x{encendido:08x}"
        ));
        (encendido == 0).then(|| Self {
            sensor,
            mano: Mano::default(),
            ultima: None,
            clic: false,
            anotadas: 0,
        })
    }

    /// No es un `Drop`: con el proceso cerrando, hid ya no está y la llamada lo abortaría.
    pub fn apagar(mut self) {
        self.soltar();
        // SAFETY: el identificador es el que se encendió.
        unsafe { hidStopSixAxisSensor(self.sensor) };
    }

    /// Lee la mano y la publica; contesta cuánto sumar a la palanca derecha. `jugando`: en partida,
    /// sin menús. Los dos Joy-Con tienen que estar sueltos: `padUpdate` suma los estilos de No1 y
    /// los de la consola, y sólo No1 puede dar `JOY_DUAL`.
    pub fn leer(
        &mut self,
        jugando: bool,
        estilos: u32,
        botones: u64,
        anotar: impl Fn(&str),
    ) -> f32 {
        let clic = botones & CLIC_DERECHO != 0;
        let antes = std::mem::replace(&mut self.clic, clic);
        let pedido = clic && !antes;
        let muestra = (jugando && estilos & JOY_DUAL != 0)
            .then(|| self.muestra())
            .flatten();
        let Some(muestra) = muestra else {
            return self.soltar();
        };
        let ahora = Instant::now();
        let ms = self.ultima.replace(ahora).map_or(0.0, |antes| {
            ahora.duration_since(antes).as_secs_f32() * 1000.0
        });
        let Some(salida) = self.mano.paso(&muestra, ms, pedido) else {
            return self.soltar();
        };
        if salida.centrada && self.anotadas < ANOTACIONES {
            self.anotadas += 1;
            anotar(&format!(
                "[horizon] mano: centro; ejes {:.2?} gravedad {:.2?} al reves {}",
                muestra.direccion,
                muestra.aceleracion,
                self.mano.traspuesta()
            ));
        }
        mando_mano::publicar(Some(salida.mano));
        salida.camara
    }

    fn soltar(&mut self) -> f32 {
        self.mano.soltar();
        self.ultima = None;
        mando_mano::publicar(None);
        0.0
    }

    fn muestra(&self) -> Option<Muestra> {
        let mut estado = Estado::default();
        // SAFETY: `estado` tiene la forma de libnx y se pide uno solo.
        let leidos = unsafe { hidGetSixAxisSensorStates(self.sensor, &mut estado, 1) };
        (leidos == 1 && estado.attributes & CONECTADO != 0).then_some(Muestra {
            direccion: estado.direction,
            aceleracion: estado.acceleration,
        })
    }
}
