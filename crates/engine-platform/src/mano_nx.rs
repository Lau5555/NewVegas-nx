//! Los sensores de los dos Joy-Con para jugar con las manos (`mando_mano`). Los lee el hilo del mando;
//! con «Apuntar con el mando» apagado no se enciende nada.
use mando_mano::gestos::{self, Derecha, Izquierda};
use mando_mano::{Angulos, Muestra, Vec3};
use std::time::Instant;

/// `HidNpadIdType_No1` y `HidNpadStyleTag_NpadJoyDual`: los dos Joy-Con sueltos del jugador.
const JUGADOR: u32 = 0;
const JOY_DUAL: u32 = 1 << 2;
/// Atributos de libnx: el Joy-Con izquierdo y el derecho, conectados.
const LOS_DOS: u32 = 1 << 2 | 1 << 4;
const CLIC_DERECHO: u64 = 1 << 5;
const ZL: u64 = 1 << 8;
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

/// Apuntando con la mano, perder uno de los Joy-Con sueltos en plena partida pone la pausa.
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
        if antes && !estan && jugando && mando_mano::activa() {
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

/// Lo que la mano le suma al mando en una lectura.
#[derive(Default)]
pub struct Entrada {
    /// A la palanca derecha, de -1 a 1: a la derecha y hacia abajo.
    pub camara: Angulos,
    /// Apuntar, como ZL.
    pub mirar: bool,
    /// Golpear, como ZR.
    pub golpear: bool,
    /// ZL está agarrando: el juego no lo tiene que ver.
    pub agarrar: bool,
}

pub struct Sensor {
    /// El izquierdo puede faltar: sólo mueve el otro puño.
    izquierdo: Option<u32>,
    derecho: u32,
    derecha: Derecha,
    izquierda: Izquierda,
    ultima: Option<Instant>,
    clic: bool,
    anotadas: u32,
}

impl Sensor {
    /// Enciende los sensores. Con hid ya armado.
    pub fn iniciar(anotar: impl Fn(&str)) -> Option<Self> {
        let mut sensores = [0u32; 2];
        // SAFETY: `sensores` tiene el lugar para los dos que se piden.
        let rc = unsafe { hidGetSixAxisSensorHandles(sensores.as_mut_ptr(), 2, JUGADOR, JOY_DUAL) };
        let encender = |sensor: u32| {
            if rc != 0 {
                return rc;
            }
            // SAFETY: el identificador lo acaba de dar libnx.
            unsafe { hidStartSixAxisSensor(sensor) }
        };
        let [izquierdo, derecho] = sensores;
        let (rc_derecho, rc_izquierdo) = (encender(derecho), encender(izquierdo));
        anotar(&format!(
            "[horizon] mano: sensores 0x{rc:08x}, derecho 0x{rc_derecho:08x}, izquierdo 0x{rc_izquierdo:08x}"
        ));
        let izquierdo = (rc_izquierdo == 0).then_some(izquierdo);
        if rc_derecho != 0 {
            detener(izquierdo);
            return None;
        }
        Some(Self {
            izquierdo,
            derecho,
            derecha: Derecha::default(),
            izquierda: Izquierda::default(),
            ultima: None,
            clic: false,
            anotadas: 0,
        })
    }

    /// No es un `Drop`: con el proceso cerrando, hid ya no está y la llamada lo abortaría.
    pub fn apagar(mut self) {
        self.soltar();
        gestos::cerrar_izquierda(false);
        detener(Some(self.derecho));
        detener(self.izquierdo);
    }

    /// Lee las manos y las publica. `jugando`: en partida, sin menús. Los dos Joy-Con tienen que
    /// estar sueltos: `padUpdate` suma los estilos de No1 y los de la consola, y sólo No1 puede dar
    /// `JOY_DUAL`.
    pub fn leer(
        &mut self,
        jugando: bool,
        estilos: u32,
        botones: u64,
        anotar: impl Fn(&str),
    ) -> Entrada {
        let clic = botones & CLIC_DERECHO != 0;
        let antes = std::mem::replace(&mut self.clic, clic);
        let pedido = clic && !antes;
        let arma = gestos::arma();
        // Antes que la mano: al abrirla el juego la suelta sin llegar a verla en otro lado.
        let agarrar = self.izquierda.agarra(jugando && botones & ZL != 0, arma);
        gestos::cerrar_izquierda(agarrar);
        let muestra = (jugando && estilos & JOY_DUAL != 0)
            .then(|| muestra(self.derecho))
            .flatten();
        let Some(muestra_derecha) = muestra else {
            return Entrada { agarrar, ..self.soltar() };
        };
        let ahora = Instant::now();
        let ms = self.ultima.replace(ahora).map_or(0.0, |antes| {
            ahora.duration_since(antes).as_secs_f32() * 1000.0
        });
        let por_grado = mando_mano::opciones::por_grado();
        self.derecha.poner_sensibilidad(por_grado);
        self.izquierda.poner_sensibilidad(por_grado);
        let Some(pasada) = self.derecha.paso(&muestra_derecha, ms, pedido, arma) else {
            return Entrada { agarrar, ..self.soltar() };
        };
        if pasada.centrada && self.anotadas < ANOTACIONES {
            self.anotadas += 1;
            anotar(&format!(
                "[horizon] mano: centro; ejes {:.2?} gravedad {:.2?} al reves {}",
                muestra_derecha.direccion,
                muestra_derecha.aceleracion,
                self.derecha.traspuesta()
            ));
        }
        let otra = self
            .izquierdo
            .and_then(muestra)
            .and_then(|m| self.izquierda.paso(&m, ms, pedido, arma));
        if otra.is_none() {
            self.izquierda.soltar();
        }
        mando_mano::publicar(pasada.mano);
        mando_mano::publicar_izquierda(otra.and_then(|p| p.mano));
        let otra = otra.unwrap_or_default();
        gestos::publicar_ladeo([pasada.ladeo, otra.ladeo]);
        gestos::publicar_avance([pasada.avance, otra.avance]);
        gestos::girar_vista(pasada.vista);
        Entrada {
            camara: pasada.camara,
            mirar: pasada.mirar,
            golpear: pasada.golpear || otra.golpear,
            agarrar,
        }
    }

    fn soltar(&mut self) -> Entrada {
        self.derecha.soltar();
        self.izquierda.soltar();
        self.ultima = None;
        mando_mano::publicar(None);
        mando_mano::publicar_izquierda(None);
        gestos::publicar_ladeo([0.0; 2]);
        gestos::publicar_avance([0.0; 2]);
        Entrada::default()
    }
}

fn detener(sensor: Option<u32>) {
    if let Some(sensor) = sensor {
        // SAFETY: el identificador es el que se encendió.
        unsafe { hidStopSixAxisSensor(sensor) };
    }
}

fn muestra(sensor: u32) -> Option<Muestra> {
    let mut estado = Estado::default();
    // SAFETY: `estado` tiene la forma de libnx y se pide uno solo.
    let leidos = unsafe { hidGetSixAxisSensorStates(sensor, &mut estado, 1) };
    (leidos == 1 && estado.attributes & CONECTADO != 0).then_some(Muestra {
        direccion: estado.direction,
        aceleracion: estado.acceleration,
    })
}
