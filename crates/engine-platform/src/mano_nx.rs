//! Los sensores de los dos Joy-Con para jugar con las manos (`mando_mano`). Los lee el hilo del mando;
//! con «Apuntar con el mando» apagado no se enciende nada.
use mando_mano::botones::Botones;
use mando_mano::gestos::{self, Derecha, Izquierda};
use mando_mano::maneras::{self, Fundas, Recarga};
use mando_mano::opciones::Ajustes;
use mando_mano::posturas::Posturas;
use mando_mano::{Angulos, Muestra, Vec3};
use std::time::Instant;

/// `HidNpadIdType_No1` y `HidNpadStyleTag_NpadJoyDual`: los dos Joy-Con sueltos del jugador.
const JUGADOR: u32 = 0;
const JOY_DUAL: u32 = 1 << 2;
const CLIC_DERECHO: u64 = 1 << 5;
const ZL: u64 = 1 << 8;
const ZR: u64 = 1 << 9;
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
    /// El gesto de recargar, como Y.
    pub recargar: bool,
}

pub struct Sensor {
    /// El izquierdo puede faltar: sólo mueve el otro puño.
    izquierdo: Option<u32>,
    derecho: u32,
    derecha: Derecha,
    izquierda: Izquierda,
    posturas: Posturas,
    recarga: Recarga,
    fundas: Fundas,
    botones: Botones,
    gatillo: bool,
    ultima: Option<Instant>,
    clic: bool,
    anotadas: u32,
    posturas_anotadas: u32,
    tiros_anotados: u32,
    acoples_anotados: u32,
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
            posturas: Posturas::default(),
            recarga: Recarga::default(),
            fundas: Fundas::default(),
            botones: Botones::default(),
            gatillo: false,
            ultima: None,
            clic: false,
            anotadas: 0,
            posturas_anotadas: 0,
            tiros_anotados: 0,
            acoples_anotados: 0,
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
        let ajustes = mando_mano::opciones::vigentes();
        self.derecha.poner_ajustes(ajustes);
        self.izquierda.poner_ajustes(ajustes);
        // Antes que la mano: al abrirla el juego la suelta sin llegar a verla en otro lado.
        let agarrar = self.izquierda.agarra(jugando && !ajustes.simple && botones & ZL != 0, arma);
        gestos::cerrar_izquierda(agarrar);
        // El toque que suelta, alternando, tampoco es del juego.
        let agarrar = self.izquierda.usa_zl();
        let muestra = (jugando && estilos & JOY_DUAL != 0)
            .then(|| medir(self.derecho))
            .flatten();
        let Some(muestra_derecha) = muestra else {
            return Entrada { agarrar, ..self.soltar() };
        };
        let ahora = Instant::now();
        let ms = self.ultima.replace(ahora).map_or(0.0, |antes| {
            ahora.duration_since(antes).as_secs_f32() * 1000.0
        });
        // SL y SR, después de saber que son los dos Joy-Con sueltos.
        let pulsado = self.botones.paso(botones, ms, ajustes);
        let pedido = pedido || pulsado.centrar;
        // Con «Gyro Aim simple» no hay nada que unir.
        let acoplar = pulsado.acoplar && !ajustes.simple;
        let mazo = ajustes.mazo && arma.dos_manos && arma.suelta;
        let sostiene = (botones & ZL != 0 || acoplar || mazo) && !agarrar;
        if acoplar {
            // El botón elegido para unir las manos alcanza, aunque ZL no lo haga.
            self.derecha.poner_ajustes(Ajustes { dos_manos: true, ..ajustes });
        }
        let por_grado = mando_mano::opciones::por_grado();
        self.derecha.poner_sensibilidad(por_grado);
        self.izquierda.poner_sensibilidad(por_grado);
        // La granada rápida aprieta por el jugador: también se tira con el envión.
        let gatillo = jugando && (botones & ZR != 0 || mando_mano::atajos::ataca(0));
        let apretado = std::mem::replace(&mut self.gatillo, gatillo);
        if gatillo && !apretado {
            // Empieza otro: el anterior ya no cuenta.
            gestos::publicar_tiro(None);
        }
        self.derecha.poner_gatillo(gatillo);
        let muestra_izquierda = self.izquierdo.and_then(medir);
        self.derecha.poner_otra(muestra_izquierda.filter(|_| sostiene));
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
        if pasada.acopladas && self.acoples_anotados < ANOTACIONES {
            self.acoples_anotados += 1;
            anotar("[horizon] mano: las dos en el arma");
        }
        if pasada.culatazo {
            maneras::publicar_culatazo();
        }
        let libre = ajustes.fundas && !(arma.quieta || gatillo || pedido || acoplar || botones & ZL != 0);
        let de_golpe = arma.de_golpe && !arma.guardada;
        if let Some(funda) = self.fundas.paso(muestra_derecha.aceleracion, ms, libre, de_golpe) {
            funda.publicar();
        }
        let mut recargar = false;
        if let Some(m) = &muestra_izquierda {
            // Con los puños o guantes en alto la izquierda pega: ahí no cuentan las posturas.
            let pega = arma.de_golpe && !arma.guardada && !arma.una_mano && !arma.dos_manos;
            let ocupada = pega || pedido || gatillo || botones & ZL != 0;
            if let Some(gesto) = self.posturas.paso(m.aceleracion, ms, ocupada, ajustes) {
                gesto.publicar();
                if self.posturas_anotadas < ANOTACIONES {
                    self.posturas_anotadas += 1;
                    anotar(&format!("[horizon] mano: {gesto:?}; gravedad {:.2?}", m.aceleracion));
                }
            }
            let de_fuego = !(arma.guardada || arma.de_golpe || arma.arrojadiza || arma.quieta);
            let puede = ajustes.recargar && de_fuego && !(ocupada || acoplar);
            recargar = self.recarga.paso(m.aceleracion, ms, puede, ajustes.dureza());
        } else {
            self.recarga.soltar();
        }
        let otra = muestra_izquierda
            .and_then(|m| self.izquierda.paso(&m, ms, pedido, arma));
        if otra.is_none() {
            self.izquierda.soltar();
        }
        mando_mano::publicar(pasada.mano);
        mando_mano::publicar_izquierda(otra.and_then(|p| p.mano));
        let otra = otra.unwrap_or_default();
        gestos::publicar_acopladas(pasada.acopladas);
        gestos::publicar_ladeo([pasada.ladeo, otra.ladeo]);
        gestos::publicar_avance([pasada.avance, otra.avance]);
        gestos::publicar_punta(pasada.punta);
        gestos::girar_vista(pasada.vista);
        gestos::publicar_golpes([pasada.golpe, otra.golpe]);
        if pasada.tiro.is_some() {
            gestos::publicar_tiro(pasada.tiro);
            if self.tiros_anotados < 2 * ANOTACIONES {
                self.tiros_anotados += 1;
                anotar(&format!("[horizon] mano: {:.2?}", pasada.tiro));
            }
        }
        Entrada {
            camara: pasada.camara,
            mirar: pasada.mirar,
            golpear: pasada.golpear || otra.golpear,
            agarrar,
            recargar,
        }
    }

    fn soltar(&mut self) -> Entrada {
        self.derecha.soltar();
        self.izquierda.soltar();
        self.posturas.soltar();
        self.recarga.soltar();
        self.fundas.soltar();
        maneras::tomar_culatazo();
        self.botones.soltar();
        self.ultima = None;
        mando_mano::publicar(None);
        mando_mano::publicar_izquierda(None);
        gestos::publicar_acopladas(false);
        gestos::publicar_ladeo([0.0; 2]);
        gestos::publicar_avance([0.0; 2]);
        gestos::publicar_punta(0.0);
        Entrada::default()
    }
}

fn detener(sensor: Option<u32>) {
    if let Some(sensor) = sensor {
        // SAFETY: el identificador es el que se encendió.
        unsafe { hidStopSixAxisSensor(sensor) };
    }
}

fn medir(sensor: u32) -> Option<Muestra> {
    let mut estado = Estado::default();
    // SAFETY: `estado` tiene la forma de libnx y se pide uno solo.
    let leidos = unsafe { hidGetSixAxisSensorStates(sensor, &mut estado, 1) };
    (leidos == 1 && estado.attributes & CONECTADO != 0).then_some(Muestra {
        direccion: estado.direction,
        aceleracion: estado.acceleration,
    })
}
