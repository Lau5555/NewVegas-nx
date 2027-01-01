//! Lo que se elige en «Tweaks»: apuntar con el Joy-Con, cuánto lo sigue y qué hace cada gesto, el campo de visión y la
//! retícula. Vale en el momento. Acá está el estado y su texto; el archivo lo escribe `d3d9-wgpu`.

use crate::botones::{Accion, Tabla, RECOMENDADA};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};
use std::sync::{Mutex, PoisonError};

/// Campos de visión para elegir, en grados como los del juego (75 de fábrica); el 0 es "el del juego".
pub const CAMPOS: [u8; 10] = [0, 60, 65, 70, 75, 80, 85, 90, 95, 100];

/// La sensibilidad en por ciento: las posiciones de la barra y la de fábrica, el doble de lo que gira la mano.
/// Con menos de 50, el límite del arma quedaría más allá de donde la mano ya está descansando.
pub const SENSIBILIDADES: u8 = 16;
pub const SENSIBILIDAD_DE_FABRICA: u8 = 15;
const MENOR: u8 = 50;
const PASO: u8 = 10;

/// Qué hace la retícula mientras se apunta con el Joy-Con.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum AlApuntar {
    Sigue,
    Apagada,
    Estandar,
}

/// Qué hace cada gesto, a gusto de cada jugador. De fábrica, todo prendido.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ajustes {
    /// Con la mano en el borde gira la vista, y con ella el cuerpo.
    pub girar: bool,
    /// El arma se ladea con la muñeca.
    pub ladeo: bool,
    /// El arma se acerca y se aleja, y con mira telescópica acercarla apunta.
    pub avance: bool,
    /// Con ZL y las dos manos juntas, un arma larga va a donde apuntan las dos y tiembla menos.
    pub dos_manos: bool,
    /// Así sostenida, además dispersa menos. Cambia el equilibrio del juego.
    pub dos_manos_precisa: bool,
    pub golpes: bool,
    /// Cuánto hay que mover la mano para pegar: 0 poco, 1 normal, 2 mucho.
    pub esfuerzo: u8,
    pub lanzar: bool,
    /// Un arma de mano en buena condición alcanza también a los que están detrás.
    pub atravesar: bool,
    /// Con ZL y un tirón, la persona que se mira se cae.
    pub derribar: bool,
    /// Con ZL y A se equipa lo que lleva la mano izquierda.
    pub equipar: bool,
    /// ZL agarra con un toque y suelta con otro, sin mantenerlo.
    pub alternar: bool,
    /// Mirarse la muñeca izquierda abre el Pip-Boy.
    pub pipboy: bool,
    /// Golpearse el pecho con el mando izquierdo parado usa un estimulante.
    pub estimulante: bool,
    /// Para manos que tiemblan: 0 normal, 1 alto, 2 máximo.
    pub suavizado: u8,
    /// SL y SR hacen lo de `botones`.
    pub sl_sr: bool,
    pub botones: Tabla,
    /// «Gyro Aim simple»: el mando derecho sólo apunta. Los que siguen valen con él.
    pub simple: bool,
    /// Lo que sube y baja por lo que mueve a los lados, un lugar de [`VERTICALES`].
    pub vertical: u8,
    pub invertir: bool,
    pub cuando: Cuando,
    /// Con el arma en la mira se mueve la vista, y no el arma.
    pub mira_vista: bool,
    /// Lo rápido que gira la vista en el borde: 0 lenta, 1 normal, 2 rápida.
    pub giro: u8,
    /// Mantener V.A.T.S. tira un arrojable y vuelve al arma.
    pub granada: bool,
    /// La ficha del arrojable elegido; 0, el que más tenga.
    pub arrojable: u32,
    /// Mantener el botón de la cámara muestra objetos del inventario, y la cruceta queda libre.
    pub rueda: bool,
    /// Lo que hace cada flecha con la rueda: izquierda, derecha y abajo.
    pub flechas: [Flecha; 3],
    /// Con la rueda abierta el tiempo va más lento.
    pub rueda_lenta: bool,
    /// Mantener el botón de activar corre.
    pub correr: bool,
    /// Un lugar de [`VELOCIDADES`].
    pub correr_velocidad: u8,
    /// Los puntos de acción que gasta: 0 ninguno, 1 pocos, 2 normal, 3 muchos.
    pub correr_gasto: u8,
    /// Al agarrar o acercar la mano, el brazo se estira hasta ahí.
    pub estirar: bool,
    /// Hasta dónde se ven los brazos: 0 enteros, 1 hasta el codo, 2 sólo las manos, 3 hasta el
    /// Pip-Boy.
    pub recortar: u8,
    /// La mano izquierda se cierra mientras agarra.
    pub cerrar_mano: bool,
    /// El puñetazo se ve ir y volver, y el brazo suelto sigue a la mano sin saltos.
    pub golpe_visible: bool,
    /// Un arma de mano le pega a quien la hoja toca al pasar, y no al que está enfrente.
    pub hoja: bool,
    /// Un arma de una mano se pone de punta al bajar el mando o al empujarlo.
    pub apunialar: bool,
    /// Un arma de golpe de dos manos la llevan los dos mandos, sin apretar nada.
    pub mazo: bool,
    /// Un golpe dado se siente distinto en carne, en metal y contra una pared.
    pub materiales: bool,
    /// Un arma pesada sigue a la mano con retraso.
    pub peso: bool,
    /// Cruzar el arma de mano adelante del cuerpo cubre.
    pub bloquear: bool,
    /// Empujar hacia adelante un arma de fuego pega un culatazo.
    pub culatazo: bool,
    /// Bajar la mano izquierda y subirla de golpe recarga.
    pub recargar: bool,
    /// La mano derecha en la cadera o en el hombro saca y guarda el arma corta o la larga.
    pub fundas: bool,
    /// Con ZL, la persona de pie que se mira queda sujeta y sigue a la mano.
    pub sujetar: bool,
    /// La luz del Pip-Boy sale del brazo izquierdo y se mueve con él.
    pub luz_pipboy: bool,
    /// Lo lejos que llega lo lanzado con el mismo envión: 0 poco, 1 normal, 2 mucho.
    pub tiro: u8,
    /// Cada mano vibra por lo suyo: el disparo, el golpe recibido, la cerradura.
    pub vibracion: bool,
    /// Modo Seguro: ni sangre ni mutilaciones.
    pub sin_sangre: bool,
    /// Modo Seguro: ropa en lugar de lencería.
    pub ropa: bool,
}

/// Cuándo mueve el arma «Gyro Aim simple».
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Cuando {
    Siempre,
    ConLaMira,
    SinLaMira,
}

/// Lo que hace una flecha con un toque, en el orden del menú y del archivo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Flecha {
    /// El acceso directo del juego.
    Acceso,
    Estimulante,
    /// El arma que se llevaba antes.
    Anterior,
    /// El arrojable que sigue, para la granada rápida.
    Arrojable,
    Pipboy,
    Linterna,
    Municion,
    Guardar,
    Nada,
}

impl Cuando {
    pub const TODOS: [Cuando; 3] = [Cuando::Siempre, Cuando::ConLaMira, Cuando::SinLaMira];
}

impl Flecha {
    pub const TODAS: [Flecha; 9] = [
        Flecha::Acceso,
        Flecha::Estimulante,
        Flecha::Anterior,
        Flecha::Arrojable,
        Flecha::Pipboy,
        Flecha::Linterna,
        Flecha::Municion,
        Flecha::Guardar,
        Flecha::Nada,
    ];
}

/// En por ciento.
pub const VERTICALES: [u8; 5] = [50, 75, 100, 125, 150];
pub const VELOCIDADES: [u8; 5] = [125, 140, 160, 180, 200];
/// Puntos de acción por segundo.
const GASTOS: [f32; 4] = [0.0, 4.0, 8.0, 14.0];

impl Ajustes {
    pub const DE_FABRICA: Ajustes = Ajustes {
        girar: true,
        ladeo: true,
        avance: true,
        dos_manos: false,
        dos_manos_precisa: false,
        golpes: true,
        esfuerzo: 1,
        lanzar: true,
        atravesar: true,
        derribar: false,
        equipar: true,
        alternar: false,
        pipboy: false,
        estimulante: false,
        suavizado: 0,
        sl_sr: false,
        botones: RECOMENDADA,
        simple: false,
        vertical: 2,
        invertir: false,
        cuando: Cuando::SinLaMira,
        mira_vista: false,
        giro: 1,
        granada: false,
        arrojable: 0,
        rueda: false,
        flechas: crate::controles::FLECHAS,
        rueda_lenta: false,
        correr: false,
        correr_velocidad: 1,
        correr_gasto: 2,
        estirar: true,
        recortar: 1,
        cerrar_mano: true,
        golpe_visible: true,
        hoja: true,
        apunialar: true,
        mazo: true,
        materiales: true,
        peso: false,
        bloquear: false,
        culatazo: false,
        recargar: false,
        fundas: false,
        sujetar: true,
        luz_pipboy: true,
        tiro: 1,
        vibracion: true,
        sin_sangre: false,
        ropa: false,
    };

    /// Por cuánto se multiplica el envión que hace falta para pegar.
    pub fn dureza(self) -> f32 {
        [0.65, 1.0, 1.5][usize::from(self.esfuerzo.min(2))]
    }

    /// Por cuánto se multiplica la fuerza de lo lanzado.
    pub(crate) fn alcance_del_tiro(self) -> f32 {
        [0.65, 1.0, 1.6][usize::from(self.tiro.min(2))]
    }

    /// Cuántas veces más tarda el filtro del pulso.
    pub(crate) fn calma(self) -> f32 {
        [1.0, 2.5, 5.0][usize::from(self.suavizado.min(2))]
    }

    /// Por cuánto se multiplica lo que sube y baja; negativo, al revés.
    pub(crate) fn vertical(self) -> f32 {
        let cuanto = f32::from(VERTICALES[usize::from(self.vertical).min(VERTICALES.len() - 1)]) / 100.0;
        if self.invertir { -cuanto } else { cuanto }
    }

    pub(crate) fn vista(self) -> f32 {
        [0.6, 1.0, 1.5][usize::from(self.giro.min(2))]
    }

    /// Por cuánto se multiplica la velocidad al correr.
    pub fn rapidez(self) -> f32 {
        f32::from(VELOCIDADES[usize::from(self.correr_velocidad).min(VELOCIDADES.len() - 1)]) / 100.0
    }

    /// Los puntos de acción que se gastan por segundo al correr.
    pub fn gasto(self) -> f32 {
        GASTOS[usize::from(self.correr_gasto.min(3))]
    }

    /// Lo que vale en el juego: con «Gyro Aim simple» no hay gestos, y sin él lo suyo no cuenta.
    fn en_juego(self) -> Ajustes {
        let fabrica = Ajustes::DE_FABRICA;
        if self.simple {
            return Ajustes {
                ladeo: false,
                avance: false,
                dos_manos: false,
                dos_manos_precisa: false,
                golpes: false,
                hoja: false,
                apunialar: false,
                mazo: false,
                peso: false,
                bloquear: false,
                culatazo: false,
                recargar: false,
                fundas: false,
                sujetar: false,
                luz_pipboy: false,
                lanzar: false,
                atravesar: false,
                derribar: false,
                equipar: false,
                alternar: false,
                pipboy: false,
                estimulante: false,
                estirar: false,
                recortar: 0,
                ..self
            };
        }
        Ajustes {
            vertical: fabrica.vertical,
            invertir: false,
            cuando: Cuando::Siempre,
            mira_vista: false,
            giro: fabrica.giro,
            ..self
        }
    }
}

impl Default for Ajustes {
    fn default() -> Self {
        Self::DE_FABRICA
    }
}

static AJUSTES: Mutex<Ajustes> = Mutex::new(Ajustes::DE_FABRICA);

pub fn ajustes() -> Ajustes {
    *AJUSTES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Los que usa el juego ([`Ajustes::en_juego`]). El menú y el archivo usan [`ajustes`].
pub fn vigentes() -> Ajustes {
    ajustes().en_juego()
}

pub fn cambiar_ajustes(cambio: impl FnOnce(&mut Ajustes)) {
    cambio(&mut AJUSTES.lock().unwrap_or_else(PoisonError::into_inner));
}

static APUNTAR: AtomicBool = AtomicBool::new(false);
/// El modo inmersivo de la partida: no se guarda.
static INMERSIVO: AtomicBool = AtomicBool::new(false);
static CAMPO: AtomicU8 = AtomicU8::new(0);
static SENSIBILIDAD: AtomicU8 = AtomicU8::new(SENSIBILIDAD_DE_FABRICA);
static ADAPTABLE: AtomicBool = AtomicBool::new(false);
static AL_APUNTAR: AtomicU8 = AtomicU8::new(AlApuntar::Sigue as u8);

pub fn apuntar() -> bool {
    APUNTAR.load(Relaxed)
}

pub fn poner_apuntar(si: bool) {
    APUNTAR.store(si, Relaxed);
}

pub fn inmersivo() -> bool {
    INMERSIVO.load(Relaxed)
}

pub fn poner_inmersivo(si: bool) {
    INMERSIVO.store(si, Relaxed);
}

/// La posición en la barra, de 0 a [`SENSIBILIDADES`] - 1.
pub fn sensibilidad() -> u8 {
    SENSIBILIDAD.load(Relaxed)
}

pub fn poner_sensibilidad(n: u8) {
    SENSIBILIDAD.store(n.min(SENSIBILIDADES - 1), Relaxed);
}

fn por_ciento() -> u8 {
    MENOR + PASO * sensibilidad()
}

/// Cuánto gira el arma por cada grado de la mano, de 0,5 a 2.
pub fn por_grado() -> f32 {
    f32::from(por_ciento()) / 100.0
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

impl AlApuntar {
    /// Lo que corresponde ahora: sin la mano no hay a quién seguir, pero apagada es apagada siempre.
    pub fn con_la_mano(self, activa: bool) -> Self {
        match self {
            Self::Sigue if !activa => Self::Estandar,
            otro => otro,
        }
    }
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

/// Lo que hace una flecha (izquierda, derecha y abajo). Lo que no existe no lo cambia.
pub fn poner_flecha(cual: usize, n: u8) {
    if let Some(&flecha) = Flecha::TODAS.get(usize::from(n)) {
        cambiar_ajustes(|a| a.flechas[cual] = flecha);
    }
}

/// SL y SR en el archivo: con un toque, y con `_mantener` manteniéndolos.
const BOTONES: [&str; 4] = ["sl_izquierdo", "sr_izquierdo", "sl_derecho", "sr_derecho"];
const MANTENER: &str = "_mantener";

/// El botón y la forma de apretarlo de una clave del archivo.
fn boton(clave: &str) -> Option<(usize, usize)> {
    let (nombre, forma) = clave.strip_suffix(MANTENER).map_or((clave, 0), |nombre| (nombre, 1));
    BOTONES.iter().position(|&b| b == nombre).map(|cual| (cual, forma))
}

/// El texto que se guarda.
pub fn escribir() -> String {
    let a = ajustes();
    let mut texto = format!(
        "apuntar={}\nsensibilidad={}\ncampo={}\nreticula={}\nreticula_al_apuntar={}\n\
         girar={}\nladeo={}\navance={}\ngolpes={}\nesfuerzo={}\nlanzar={}\n\
         atravesar={}\ntirar_al_piso={}\nequipar={}\nalternar={}\n\
         pipboy={}\nestimulante={}\ndos_manos={}\ndos_manos_precisa={}\nsuavizado={}\nsl_sr={}\n",
        u8::from(apuntar()),
        por_ciento(),
        CAMPOS[usize::from(campo())],
        u8::from(adaptable()),
        al_apuntar() as u8,
        u8::from(a.girar),
        u8::from(a.ladeo),
        u8::from(a.avance),
        u8::from(a.golpes),
        a.esfuerzo,
        u8::from(a.lanzar),
        u8::from(a.atravesar),
        u8::from(a.derribar),
        u8::from(a.equipar),
        u8::from(a.alternar),
        u8::from(a.pipboy),
        u8::from(a.estimulante),
        u8::from(a.dos_manos),
        u8::from(a.dos_manos_precisa),
        a.suavizado,
        u8::from(a.sl_sr)
    );
    for (nombre, [toque, mantener]) in BOTONES.iter().zip(a.botones) {
        texto += &format!("{nombre}={}\n{nombre}{MANTENER}={}\n", toque as u8, mantener as u8);
    }
    let [izquierda, derecha, abajo] = a.flechas.map(|f| f as u8);
    texto += &format!(
        "simple={}\nvertical={}\ninvertir={}\ncuando={}\nmira_vista={}\ngiro={}\ngranada={}\narrojable={}\n\
         rueda={}\nflecha_izquierda={izquierda}\nflecha_derecha={derecha}\nflecha_abajo={abajo}\nrueda_lenta={}\n\
         correr={}\ncorrer_velocidad={}\ncorrer_gasto={}\n\
         estirar={}\nrecortar={}\ncerrar_mano={}\ngolpe_visible={}\nhoja={}\napunialar={}\nmazo={}\n\
         materiales={}\npeso={}\nbloquear={}\nculatazo={}\nrecargar={}\nfundas={}\nsujetar={}\nluz_pipboy={}\n\
         tiro={}\nvibracion={}\nsin_sangre={}\nropa={}\n",
        u8::from(a.simple),
        a.vertical,
        u8::from(a.invertir),
        a.cuando as u8,
        u8::from(a.mira_vista),
        a.giro,
        u8::from(a.granada),
        a.arrojable,
        u8::from(a.rueda),
        u8::from(a.rueda_lenta),
        u8::from(a.correr),
        a.correr_velocidad,
        a.correr_gasto,
        u8::from(a.estirar),
        a.recortar,
        u8::from(a.cerrar_mano),
        u8::from(a.golpe_visible),
        u8::from(a.hoja),
        u8::from(a.apunialar),
        u8::from(a.mazo),
        u8::from(a.materiales),
        u8::from(a.peso),
        u8::from(a.bloquear),
        u8::from(a.culatazo),
        u8::from(a.recargar),
        u8::from(a.fundas),
        u8::from(a.sujetar),
        u8::from(a.luz_pipboy),
        a.tiro,
        u8::from(a.vibracion),
        u8::from(a.sin_sangre),
        u8::from(a.ropa)
    );
    texto.push_str(&crate::comodidad::escribir());
    texto
}

/// Todo lo que se guarda, como sin archivo.
pub fn de_fabrica() {
    poner_apuntar(false);
    poner_sensibilidad(SENSIBILIDAD_DE_FABRICA);
    poner_campo(0);
    poner_adaptable(false);
    poner_al_apuntar(AlApuntar::Sigue as u8);
    cambiar_ajustes(|a| *a = Ajustes::DE_FABRICA);
    crate::comodidad::de_fabrica();
}

/// Pone lo guardado. Lo que falte o no se entienda queda como venía.
pub fn leer(texto: &str) {
    for linea in texto.lines() {
        let Some((clave, valor)) = linea.split_once('=') else {
            continue;
        };
        // El único que no entra en un byte.
        if clave.trim() == "arrojable" {
            if let Ok(ficha) = valor.trim().parse() {
                cambiar_ajustes(|a| a.arrojable = ficha);
            }
            continue;
        }
        let Ok(n) = valor.trim().parse::<u8>() else {
            continue;
        };
        match clave.trim() {
            "apuntar" => poner_apuntar(n == 1),
            "sensibilidad" if n >= MENOR => poner_sensibilidad((n - MENOR) / PASO),
            "campo" => {
                if let Some(i) = CAMPOS.iter().position(|&c| c == n) {
                    poner_campo(i as u8);
                }
            }
            "reticula" => poner_adaptable(n == 1),
            "reticula_al_apuntar" => poner_al_apuntar(n),
            "girar" => cambiar_ajustes(|a| a.girar = n != 0),
            "ladeo" => cambiar_ajustes(|a| a.ladeo = n != 0),
            "avance" => cambiar_ajustes(|a| a.avance = n != 0),
            "golpes" => cambiar_ajustes(|a| a.golpes = n != 0),
            "esfuerzo" => cambiar_ajustes(|a| a.esfuerzo = n.min(2)),
            "lanzar" => cambiar_ajustes(|a| a.lanzar = n != 0),
            "atravesar" => cambiar_ajustes(|a| a.atravesar = n != 0),
            // «derribar», la de antes, quedó guardada encendida de fábrica: no se lee.
            "tirar_al_piso" => cambiar_ajustes(|a| a.derribar = n != 0),
            "equipar" => cambiar_ajustes(|a| a.equipar = n != 0),
            "alternar" => cambiar_ajustes(|a| a.alternar = n != 0),
            "pipboy" => cambiar_ajustes(|a| a.pipboy = n != 0),
            "estimulante" => cambiar_ajustes(|a| a.estimulante = n != 0),
            "dos_manos" => cambiar_ajustes(|a| a.dos_manos = n != 0),
            "dos_manos_precisa" => cambiar_ajustes(|a| a.dos_manos_precisa = n != 0),
            "suavizado" => cambiar_ajustes(|a| a.suavizado = n.min(2)),
            "sl_sr" => cambiar_ajustes(|a| a.sl_sr = n != 0),
            "simple" => cambiar_ajustes(|a| a.simple = n != 0),
            "vertical" if usize::from(n) < VERTICALES.len() => cambiar_ajustes(|a| a.vertical = n),
            "invertir" => cambiar_ajustes(|a| a.invertir = n != 0),
            "cuando" => {
                if let Some(&cuando) = Cuando::TODOS.get(usize::from(n)) {
                    cambiar_ajustes(|a| a.cuando = cuando);
                }
            }
            "mira_vista" => cambiar_ajustes(|a| a.mira_vista = n != 0),
            "giro" => cambiar_ajustes(|a| a.giro = n.min(2)),
            "granada" => cambiar_ajustes(|a| a.granada = n != 0),
            "rueda" => cambiar_ajustes(|a| a.rueda = n != 0),
            "flecha_izquierda" => poner_flecha(0, n),
            "flecha_derecha" => poner_flecha(1, n),
            "flecha_abajo" => poner_flecha(2, n),
            "rueda_lenta" => cambiar_ajustes(|a| a.rueda_lenta = n != 0),
            "correr" => cambiar_ajustes(|a| a.correr = n != 0),
            "correr_velocidad" if usize::from(n) < VELOCIDADES.len() => {
                cambiar_ajustes(|a| a.correr_velocidad = n);
            }
            "correr_gasto" => cambiar_ajustes(|a| a.correr_gasto = n.min(3)),
            "estirar" => cambiar_ajustes(|a| a.estirar = n != 0),
            "recortar" => cambiar_ajustes(|a| a.recortar = n.min(3)),
            "cerrar_mano" => cambiar_ajustes(|a| a.cerrar_mano = n != 0),
            "golpe_visible" => cambiar_ajustes(|a| a.golpe_visible = n != 0),
            "hoja" => cambiar_ajustes(|a| a.hoja = n != 0),
            "apunialar" => cambiar_ajustes(|a| a.apunialar = n != 0),
            "mazo" => cambiar_ajustes(|a| a.mazo = n != 0),
            "materiales" => cambiar_ajustes(|a| a.materiales = n != 0),
            "peso" => cambiar_ajustes(|a| a.peso = n != 0),
            "bloquear" => cambiar_ajustes(|a| a.bloquear = n != 0),
            "culatazo" => cambiar_ajustes(|a| a.culatazo = n != 0),
            "recargar" => cambiar_ajustes(|a| a.recargar = n != 0),
            "fundas" => cambiar_ajustes(|a| a.fundas = n != 0),
            "sujetar" => cambiar_ajustes(|a| a.sujetar = n != 0),
            "luz_pipboy" => cambiar_ajustes(|a| a.luz_pipboy = n != 0),
            "tiro" => cambiar_ajustes(|a| a.tiro = n.min(2)),
            "vibracion" => cambiar_ajustes(|a| a.vibracion = n != 0),
            "sin_sangre" => cambiar_ajustes(|a| a.sin_sangre = n != 0),
            "ropa" => cambiar_ajustes(|a| a.ropa = n != 0),
            clave => {
                if let Some((cual, forma)) = boton(clave) {
                    if let Some(&accion) = Accion::elegibles(forma).get(usize::from(n)) {
                        cambiar_ajustes(|a| a.botones[cual][forma] = accion);
                    }
                } else {
                    crate::comodidad::poner(clave, n);
                }
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Una sola prueba: el estado es de todo el proceso.
    #[test]
    fn apagada_vale_tambien_sin_la_mano() {
        use AlApuntar::{Apagada, Estandar, Sigue};
        assert_eq!([Sigue, Apagada, Estandar].map(|m| m.con_la_mano(false)), [Estandar, Apagada, Estandar]);
        assert_eq!([Sigue, Apagada, Estandar].map(|m| m.con_la_mano(true)), [Sigue, Apagada, Estandar]);
    }

    #[test]
    fn se_guarda_y_se_lee_igual() {
        let _sola = crate::comodidad::una_sola();
        assert_eq!(por_grado(), 2.0, "de fábrica, el doble que la mano");
        // Un archivo de antes de «Tweaks» deja los gestos como estaban.
        leer("apuntar=1\nsensibilidad=170\n");
        assert_eq!(ajustes(), Ajustes::DE_FABRICA);
        let otros = Ajustes {
            girar: false,
            ladeo: false,
            avance: false,
            dos_manos: true,
            dos_manos_precisa: true,
            golpes: false,
            esfuerzo: 2,
            lanzar: false,
            atravesar: false,
            derribar: true,
            equipar: false,
            alternar: true,
            pipboy: true,
            estimulante: true,
            suavizado: 1,
            sl_sr: true,
            botones: [
                [Accion::Nada, Accion::Acoplar],
                [Accion::Centrar, Accion::Pipboy],
                [Accion::Linterna, Accion::Nada],
                [Accion::Guardar, Accion::Municion],
            ],
            simple: true,
            vertical: 4,
            invertir: true,
            cuando: Cuando::ConLaMira,
            mira_vista: true,
            giro: 2,
            granada: true,
            arrojable: 0x0100_4330,
            rueda: true,
            flechas: [Flecha::Nada, Flecha::Acceso, Flecha::Pipboy],
            rueda_lenta: true,
            correr: true,
            correr_velocidad: 4,
            correr_gasto: 0,
            estirar: false,
            recortar: 2,
            cerrar_mano: false,
            golpe_visible: false,
            hoja: false,
            apunialar: false,
            mazo: false,
            materiales: false,
            peso: true,
            bloquear: true,
            culatazo: true,
            recargar: true,
            fundas: true,
            sujetar: false,
            luz_pipboy: false,
            tiro: 2,
            vibracion: false,
            sin_sangre: true,
            ropa: true,
        };
        assert_eq!((otros.vertical(), otros.rapidez(), otros.gasto()), (-1.5, 2.0, 0.0));
        // Cada modo de apuntar deja afuera lo del otro.
        let simple = otros.en_juego();
        assert!(!simple.pipboy && !simple.dos_manos && simple.invertir && simple.granada);
        let completo = Ajustes { simple: false, ..otros }.en_juego();
        assert!(completo.pipboy && completo.dos_manos && !completo.mira_vista && completo.vertical() == 1.0);
        cambiar_ajustes(|a| *a = otros);
        let texto = escribir();
        de_fabrica();
        assert_eq!((ajustes(), apuntar(), por_grado()), (Ajustes::DE_FABRICA, false, 2.0));
        leer(&texto);
        assert_eq!(ajustes(), otros);
        cambiar_ajustes(|a| *a = Ajustes::DE_FABRICA);
        leer("apuntar=1\nsensibilidad=170\ncampo=90\nreticula=1\nreticula_al_apuntar=2\n");
        assert!(apuntar() && adaptable() && al_apuntar() == AlApuntar::Estandar);
        assert_eq!((grados(), por_grado()), (Some(90.0), 1.7));
        let texto = escribir();
        leer("apuntar=0\nsensibilidad=100\ncampo=0\nreticula=0\nreticula_al_apuntar=0\n");
        assert_eq!((apuntar(), grados(), al_apuntar()), (false, None, AlApuntar::Sigue));
        leer(&texto);
        assert_eq!(escribir(), texto);
        // El derribo que las versiones de antes guardaron encendido queda apagado.
        leer("derribar=1\n");
        assert!(!ajustes().derribar && ajustes().sujetar);
        // Un archivo roto o de otra versión no cambia lo que no entiende.
        leer("campo=77\nsensibilidad=0\nsensibilidad=300\nreticula=x\notra=1\nbasura\n");
        // Acoplar no vale para un toque, y no hay acción 8.
        leer("sl_derecho=7\nsr_derecho_mantener=8\nzl=1\ncuando=3\nflecha_abajo=9\nvertical=5\narrojable=-1\n");
        assert_eq!(escribir(), texto);
        for n in 0..=SENSIBILIDADES {
            poner_sensibilidad(n);
            let (puesta, texto) = (sensibilidad(), escribir());
            assert_eq!(puesta, n.min(SENSIBILIDADES - 1));
            poner_sensibilidad(0);
            leer(&texto);
            assert_eq!(sensibilidad(), puesta);
        }
        assert_eq!(por_grado(), 2.0);
        leer("apuntar=0\nsensibilidad=100\ncampo=0\nreticula=0\nreticula_al_apuntar=0\n");
    }
}
