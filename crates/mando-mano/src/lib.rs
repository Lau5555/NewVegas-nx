//! Apuntar con la mano derecha (se elige en «Controls», sólo en la consola): la cuenta que lleva la
//! orientación del Joy-Con derecho a dos ángulos, y el estado que comparten el hilo del mando (los
//! publica) y el juego (los aplica al arma y a la bala). Sin dependencias, para probarla en la PC.
//!
//! Ángulos en radianes, con los signos del juego: giro positivo a la derecha, cabeceo positivo
//! hacia abajo. Ejes: x a la derecha, y adelante, z arriba; las matrices van por filas y se
//! aplican a vectores columna, como las `NiMatrix3`.

use opciones::Ajustes;
use std::sync::atomic::{AtomicU64, Ordering};

mod acople;
pub mod hoja;
pub mod atajos;
pub mod botin;
pub mod inventario;
pub mod botones;
pub mod brazo;
pub mod cambio;
pub mod comodidad;
pub mod controles;
pub mod dedos;
pub mod gestos;
pub mod luz;
pub mod maneras;
pub mod mensajes;
pub mod opciones;
pub mod posturas;
pub mod punta;
pub mod radio;
pub mod recorte;
pub mod reporte;
pub mod reticula;
pub mod rueda;
pub mod sujetar;
pub mod tactil;
pub mod vibracion;
pub mod vistos;

pub type Vec3 = [f32; 3];
pub type Mat3 = [Vec3; 3];
/// `[giro, cabeceo]`.
pub type Angulos = [f32; 2];

use std::f32::consts::PI;
const GRADO: f32 = PI / 180.0;
/// Hasta dónde se mueve el arma respecto de la vista (con 35 y 25 el brazo se iba de la pantalla).
pub const LIMITE: Angulos = [24.0 * GRADO, 18.0 * GRADO];
/// Lo que se le suma a [`LIMITE`] al golpear o tirar.
const AMPLIO: f32 = 0.6;
/// Cuánto tarda en sumarse y en irse con un arma de una mano.
const AMPLIAR_MS: f32 = 60.0;
const ACHICAR_MS: f32 = 300.0;
/// Más allá de esto la mano está descansando, no apuntando: el arma vuelve al centro. El brazo se
/// descansa hacia abajo; hacia arriba se le da más lugar.
const DESCANSO_GIRO: f32 = 75.0 * GRADO;
const DESCANSO_ABAJO: f32 = 50.0 * GRADO;
const DESCANSO_ARRIBA: f32 = 75.0 * GRADO;
/// Lo que la muñeca gira sin querer al apuntar. Desde el triple, el brazo se ladea lo mismo que ella.
const ZONA_LADEO: f32 = 4.0 * GRADO;
/// Desde esta parte del límite la mano empieza a mover la cámara, y en cuánto más llega al máximo.
const BORDE: f32 = 0.8;
const ANCHO_BORDE: f32 = 10.0 * GRADO;
/// La palanca que equivale a ese movimiento de cámara: al empezar y como máximo, por eje.
const CAMARA: [[f32; 2]; 2] = [[0.25, 0.6], [0.2, 0.45]];
const ZONA_MUERTA: f32 = 0.5 * GRADO;
/// Con un cambio de este tamaño el filtro sigue a la mano sin demora.
const CAMBIO_RAPIDO: f32 = 2.0 * GRADO;
const FILTRO_MINIMO: f32 = 0.15;
/// Cuántas veces más filtra el pulso con las dos manos en el arma.
const FIRMEZA: f32 = 2.0;
/// El paso para el que está pensado [`FILTRO_MINIMO`], en milisegundos.
const PASO_MS: f32 = 10.0;
/// Un hueco mayor entre lecturas (suspensión, pausa) vuelve a centrar.
const HUECO_MS: f32 = 1000.0;

/// Una lectura del sensor.
#[derive(Clone, Copy, Debug)]
pub struct Muestra {
    /// Los tres ejes del mando, uno por fila, en el mundo.
    pub direccion: Mat3,
    /// En unidades de gravedad; quieto marca hacia abajo.
    pub aceleracion: Vec3,
}

impl Muestra {
    fn sirve(&self) -> bool {
        finita(&self.direccion)
    }

    /// Cuánto se sacude la mano, sin la gravedad: 0 quieta.
    pub(crate) fn sacudida(&self) -> f32 {
        let [x, y, z] = aplicar_a(self.direccion, self.aceleracion);
        // Quieto, el sensor marca (0, 0, -1) en el mundo.
        punto([x, y, z + 1.0], [x, y, z + 1.0]).sqrt()
    }
}

/// Lo que sale de cada lectura.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Salida {
    pub mano: Angulos,
    /// Cuánto giró la muñeca, positivo como las agujas del reloj visto por el jugador.
    pub ladeo: f32,
    /// Para sumar a la palanca derecha (-1 a 1), con los signos de los ángulos.
    pub camara: Angulos,
    /// Los ángulos sin filtro ni límite.
    pub cruda: Angulos,
    /// Lo que la mano acelera hacia adelante y en total, en gravedades, sin la gravedad.
    pub empuje: f32,
    pub sacudida: f32,
    /// Cuánto giró el mando desde la lectura anterior, en radianes.
    pub vuelta: f32,
    /// Si esta lectura fijó el centro.
    pub centrada: bool,
}

/// El centro elegido y el filtro.
#[derive(Default)]
pub struct Mano {
    centro: Option<Centro>,
    filtrada: Angulos,
    /// Lo que quedaba a la derecha al centrar, en los ejes del mando, y el ladeo con filtro.
    derecha: Option<Vec3>,
    ladeo: f32,
    traspuesta: bool,
    anterior: Option<Mat3>,
    /// Lo que el arma gira de más (o de menos) por cada grado de la mano; en 0 la sigue igual.
    de_mas: f32,
    /// Lo que se agranda [`LIMITE`]: un golpe es más amplio que apuntar.
    alcance_de_mas: f32,
    /// La vista empieza a girar donde lo haría con ese límite, aunque ahora el arma no llegue tan lejos.
    vista_de_mas: f32,
    /// Lo que la otra mano corre el apuntado, y si las dos sostienen el arma.
    de_la_otra: Angulos,
    acopladas: bool,
    ajustes: Ajustes,
}

#[derive(Clone, Copy)]
struct Centro {
    /// Hacia dónde apuntaba la mano, en los ejes del mando: sirve con cualquier agarre.
    adelante: Vec3,
    /// Lo mismo en el mundo, horizontal.
    frente: [f32; 2],
}

impl Centro {
    /// Cuánto se apartó la mano, a la derecha y hacia abajo.
    fn angulos(&self, al_mundo: Mat3) -> Angulos {
        let v = aplicar_a(al_mundo, self.adelante);
        let [fx, fy] = self.frente;
        [
            (v[0] * fy - v[1] * fx).atan2(v[0] * fx + v[1] * fy),
            -v[2].clamp(-1.0, 1.0).asin(),
        ]
    }
}

fn punto(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn traspuesta(m: Mat3) -> Mat3 {
    std::array::from_fn(|f| std::array::from_fn(|c| m[c][f]))
}

fn por(a: Mat3, b: Mat3) -> Mat3 {
    let b = traspuesta(b);
    std::array::from_fn(|f| std::array::from_fn(|c| punto(a[f], b[c])))
}

fn aplicar_a(m: Mat3, v: Vec3) -> Vec3 {
    std::array::from_fn(|f| punto(m[f], v))
}

fn finita(m: &Mat3) -> bool {
    m.iter().flatten().all(|v| v.is_finite())
}

/// La rotación que lleva "adelante" a donde apunta la mano, en los ejes de la vista.
fn rotacion(mano: Angulos) -> Mat3 {
    let (sg, cg) = mano[0].sin_cos();
    let (sc, cc) = mano[1].sin_cos();
    por(
        [[cg, sg, 0.0], [-sg, cg, 0.0], [0.0, 0.0, 1.0]],
        [[1.0, 0.0, 0.0], [0.0, cc, sc], [0.0, -sc, cc]],
    )
}

/// El ladeo, positivo como las agujas del reloj, alrededor de "adelante".
fn ladeado(ladeo: f32) -> Mat3 {
    let (s, c) = ladeo.sin_cos();
    [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]
}

/// Cuánto se apartó `derecha` de la horizontal, alrededor de `adelante` (los dos en el mundo).
fn ladeo_de(adelante: Vec3, derecha: Vec3) -> f32 {
    let largo = adelante[0].hypot(adelante[1]).max(1e-3);
    let [x, y] = [adelante[1] / largo, -adelante[0] / largo];
    let arriba = [y * adelante[2], -x * adelante[2], x * adelante[1] - y * adelante[0]];
    (-punto(derecha, arriba)).atan2(punto(derecha, [x, y, 0.0]))
}

/// El mismo ángulo, entre -180 y 180 grados.
fn media_vuelta(angulo: f32) -> f32 {
    angulo - (angulo / (2.0 * PI)).round() * 2.0 * PI
}

/// Un paso del filtro, con la misma respuesta aunque el hilo del mando se atrase.
/// `calma`: cuántas veces más tarda, y cuánto más grande tiene que ser un cambio para pasar sin filtro.
fn filtrar(actual: f32, meta: f32, ms: f32, calma: f32) -> f32 {
    let falta = meta - actual;
    let cerca = (falta.abs() / (CAMBIO_RAPIDO * calma)).clamp(FILTRO_MINIMO, 1.0);
    actual + falta * (1.0 - (1.0 - cerca).powf((ms / (PASO_MS * calma)).max(0.0)))
}

impl Mano {
    /// Olvida el centro: la próxima lectura lo fija de nuevo.
    pub fn soltar(&mut self) {
        self.soltar_apuntado();
        self.derecha = None;
        self.ladeo = 0.0;
    }

    /// Lo mismo sin olvidar cuál es la muñeca derecha: la gravedad la dice siempre.
    pub fn soltar_apuntado(&mut self) {
        self.centro = None;
        self.filtrada = [0.0; 2];
        self.anterior = None;
    }

    /// Cuánto gira el arma por cada grado de la mano ([`opciones::por_grado`]). Dura hasta que se cambie.
    pub fn poner_sensibilidad(&mut self, por_grado: f32) {
        self.de_mas = por_grado - 1.0;
    }

    /// Dura hasta que se cambie.
    pub fn poner_ajustes(&mut self, ajustes: Ajustes) {
        self.ajustes = ajustes;
    }

    /// Con `amplio` la mano llega más lejos: para golpear y tirar, no para apuntar.
    pub fn poner_amplio(&mut self, amplio: bool) {
        self.alcance_de_mas = if amplio { AMPLIO } else { 0.0 };
        self.vista_de_mas = self.alcance_de_mas;
    }

    /// Un arma de una mano llega más lejos sólo mientras pega: quieta allá se iba de la pantalla. Vuelve de a
    /// poco. Va después de [`poner_amplio`](Self::poner_amplio).
    fn poner_amplio_al_pegar(&mut self, antes: f32, pegando: bool, ms: f32) {
        let paso = AMPLIO * ms.max(0.0);
        self.alcance_de_mas = if pegando {
            (antes + paso / AMPLIAR_MS).min(AMPLIO)
        } else {
            (antes - paso / ACHICAR_MS).max(0.0)
        };
        self.vista_de_mas = AMPLIO;
    }

    /// Lo que pone la otra mano en un arma larga. Dura hasta que se cambie.
    fn poner_otra(&mut self, suma: Angulos, acopladas: bool) {
        self.de_la_otra = suma;
        self.acopladas = acopladas;
    }

    /// Cuántas veces más tarda el filtro del pulso. Con las dos manos el arma pesa más.
    fn calma(&self) -> f32 {
        self.ajustes.calma() * if self.acopladas { FIRMEZA } else { 1.0 }
    }

    /// Del mando al mundo.
    fn al_mundo(&self, muestra: &Muestra) -> Mat3 {
        if self.traspuesta { muestra.direccion } else { traspuesta(muestra.direccion) }
    }

    fn por_grado(&self) -> f32 {
        1.0 + self.de_mas
    }

    pub fn traspuesta(&self) -> bool {
        self.traspuesta
    }

    /// Una lectura, `ms` después de la anterior. `None` si no se puede usar.
    pub fn paso(&mut self, muestra: &Muestra, ms: f32, recentrar: bool) -> Option<Salida> {
        if !finita(&muestra.direccion) {
            return None;
        }
        if recentrar || ms > HUECO_MS {
            self.soltar();
        }
        let centrada = self.centro.is_none();
        if centrada {
            let antes = self.traspuesta;
            self.elegir_convencion(muestra);
            if antes != self.traspuesta {
                self.derecha = None;
            }
        }
        // Las columnas son los ejes del mando: lleva del mando al mundo.
        let al_mundo = self.al_mundo(muestra);
        let centro = match self.centro {
            Some(centro) => centro,
            None => *self.centro.insert(centrar(al_mundo)?),
        };
        let v = aplicar_a(al_mundo, centro.adelante);
        let [fx, fy] = centro.frente;
        let [giro, cabeceo] = centro.angulos(al_mundo);
        let descansa = giro.abs() > DESCANSO_GIRO || !(-DESCANSO_ARRIBA..=DESCANSO_ABAJO).contains(&cabeceo);
        let derecha = *self
            .derecha
            .get_or_insert_with(|| aplicar_a(traspuesta(al_mundo), [fy, -fx, 0.0]));
        let ladeo = ladeo_de(v, aplicar_a(al_mundo, derecha));
        let ladeo = if descansa || !self.ajustes.ladeo {
            0.0
        } else {
            (sin_temblor(ladeo, ZONA_LADEO, PI).abs() * 1.5).min(ladeo.abs()).copysign(ladeo)
        };
        let calma = self.calma();
        // Por el lado más corto: dando la vuelta entera pasa de 180 a -180 sin desandar el camino.
        let meta = self.ladeo + media_vuelta(ladeo - self.ladeo);
        self.ladeo = media_vuelta(filtrar(self.ladeo, meta, ms, calma));
        if ladeo == 0.0 && self.ladeo.abs() < 0.05 * GRADO {
            self.ladeo = 0.0;
        }
        // El pulso se filtra sobre la mano, antes de la sensibilidad: así se siente igual con cualquiera.
        let por_grado = self.por_grado();
        let alcance = 1.0 + self.alcance_de_mas;
        let alcance_de_la_vista = 1.0 + self.vista_de_mas;
        // El arma va a donde apuntan las dos; `giro` y `cabeceo` son de ésta.
        let [apunta_giro, apunta_cabeceo] =
            [giro + self.de_la_otra[0], (cabeceo + self.de_la_otra[1]) * self.ajustes.vertical()];
        let objetivo = if descansa {
            [0.0; 2]
        } else {
            [
                sin_temblor(apunta_giro, ZONA_MUERTA, LIMITE[0] * alcance / por_grado),
                sin_temblor(apunta_cabeceo, ZONA_MUERTA, LIMITE[1] * alcance / por_grado),
            ]
        };
        for (actual, meta) in self.filtrada.iter_mut().zip(objetivo) {
            *actual = filtrar(*actual, meta, ms, calma);
        }
        let camara = if descansa || !self.ajustes.girar {
            [0.0; 2]
        } else {
            [
                camara(apunta_giro * por_grado / alcance_de_la_vista, 0),
                camara(apunta_cabeceo * por_grado / alcance_de_la_vista, 1),
            ]
            .map(|v| v * self.ajustes.vista())
        };
        // Quieto, el sensor marca (0, 0, -1) en el mundo.
        let marca = aplicar_a(al_mundo, muestra.aceleracion);
        let propia = [-marca[0], -marca[1], -marca[2] - 1.0];
        let vuelta = self.anterior.replace(al_mundo).map_or(0.0, |antes| {
            // La traza de la rotación entre las dos lecturas es 1 + 2 cos(ángulo).
            let traza: f32 = (0..3).map(|f| punto(antes[f], al_mundo[f])).sum();
            ((traza - 1.0) / 2.0).clamp(-1.0, 1.0).acos()
        });
        Some(Salida {
            mano: self.filtrada.map(|v| v * por_grado),
            ladeo: self.ladeo,
            camara,
            cruda: [giro, cabeceo],
            empuje: propia[0] * fx + propia[1] * fy,
            sacudida: punto(propia, propia).sqrt(),
            vuelta,
            centrada,
        })
    }

    /// Las filas de `direccion` son los ejes del mando; si la gravedad dice con claridad que son
    /// las columnas, se lee al revés.
    fn elegir_convencion(&mut self, muestra: &Muestra) {
        let a = muestra.aceleracion;
        let fuerza = punto(a, a).sqrt();
        if !(0.8..=1.2).contains(&fuerza) {
            return;
        }
        let d = muestra.direccion;
        let por_filas = punto(a, [d[0][2], d[1][2], d[2][2]]).abs();
        let por_columnas = punto(a, d[2]).abs();
        if (por_filas - por_columnas).abs() > 0.1 * fuerza {
            self.traspuesta = por_columnas > por_filas;
        }
    }
}

/// Toma como "adelante" la punta del mando (su eje y) o, si está parado, su dorso (-z).
fn centrar(al_mundo: Mat3) -> Option<Centro> {
    let eje = |v: Vec3| {
        let v = aplicar_a(al_mundo, v);
        (v[0].hypot(v[1]), v)
    };
    let punta = eje([0.0, 1.0, 0.0]);
    let (largo, v) = if punta.0 >= 0.5 {
        punta
    } else {
        eje([0.0, 0.0, -1.0])
    };
    if largo < 0.1 {
        return None;
    }
    let frente = [v[0] / largo, v[1] / largo];
    let adelante = aplicar_a(traspuesta(al_mundo), [frente[0], frente[1], 0.0]);
    Some(Centro { adelante, frente })
}

fn sin_temblor(angulo: f32, zona: f32, limite: f32) -> f32 {
    let fuera = (angulo.abs() - zona).max(0.0);
    fuera.min(limite).copysign(angulo)
}

fn camara(angulo: f32, eje: usize) -> f32 {
    let fuera = angulo.abs() - BORDE * LIMITE[eje];
    if fuera <= 0.0 {
        return 0.0;
    }
    let [desde, hasta] = CAMARA[eje];
    (desde + (hasta - desde) * (fuera / ANCHO_BORDE).min(1.0)).copysign(angulo)
}

/// La rotación que hay que agregar, en los ejes propios de un hueso, para que gire con la mano
/// alrededor de los ejes de la vista: `vista` y `padre` son rotaciones del mundo, `local` la del
/// hueso respecto de su padre.
/// Se ladea primero, así gira sobre el cañón y sigue apuntando a lo mismo.
pub fn rotacion_del_hueso(
    vista: Mat3,
    padre: Mat3,
    local: Mat3,
    mano: Angulos,
    ladeo: f32,
) -> Option<Mat3> {
    let hueso = por(traspuesta(vista), por(padre, local));
    entera(por(traspuesta(hueso), por(por(rotacion(mano), ladeado(ladeo)), hueso)))
}

/// Una matriz de ceros (un esqueleto sin actualizar) borraría los brazos.
fn entera(m: Mat3) -> Option<Mat3> {
    let entera = m.iter().all(|f| (punto(*f, *f) - 1.0).abs() < 0.02);
    (finita(&m) && entera).then_some(m)
}

/// Lo que hay que correr en el mundo un hueso ladeado para que `hasta` (un punto del mundo, medido
/// desde el hueso con el arma ya apuntada y sin ladear) quede quieto.
pub fn corrido_del_ladeo(vista: Mat3, mano: Angulos, ladeo: f32, hasta: Vec3) -> Vec3 {
    let arma = por(vista, rotacion(mano));
    let quieto = aplicar_a(traspuesta(arma), hasta);
    let girado = aplicar_a(ladeado(ladeo), quieto);
    let corrido = aplicar_a(arma, std::array::from_fn(|i| quieto[i] - girado[i]));
    if corrido.iter().all(|v| v.is_finite()) { corrido } else { [0.0; 3] }
}

/// Gira un brazo sobre la línea del hombro a la mano, que queda en su lugar: `brazo` es la rotación
/// del hueso en el mundo y `a_la_mano` va del hombro a la mano. En los ejes propios del hueso.
pub fn ladeo_del_brazo(brazo: Mat3, a_la_mano: Vec3, ladeo: f32) -> Option<Mat3> {
    let eje = aplicar_a(traspuesta(brazo), a_la_mano);
    let largo = punto(eje, eje).sqrt();
    if !largo.is_finite() || largo < 1e-3 {
        return None;
    }
    let [x, y, z] = eje.map(|v| v / largo);
    let (s, c) = ladeo.sin_cos();
    let r = 1.0 - c;
    entera([
        [c + x * x * r, x * y * r - z * s, x * z * r + y * s],
        [y * x * r + z * s, c + y * y * r, y * z * r - x * s],
        [z * x * r - y * s, z * y * r + x * s, c + z * z * r],
    ])
}

/// `v` llevado por `m`, y de vuelta.
pub fn llevar(m: Mat3, v: Vec3) -> Vec3 {
    aplicar_a(m, v)
}

pub fn traer(m: Mat3, v: Vec3) -> Vec3 {
    aplicar_a(traspuesta(m), v)
}

/// Lo mismo para el brazo izquierdo, que cuelga del hueso que ya mueve la derecha: `puesta` es lo que
/// el arma llevaba cuando se calculó `padre`, y el brazo tiene que terminar girado sólo por `izquierda`.
pub fn rotacion_del_otro_brazo(
    vista: Mat3,
    padre: Mat3,
    local: Mat3,
    puesta: Angulos,
    derecha: Angulos,
    izquierda: Angulos,
) -> Option<Mat3> {
    let sin_mover = por(traspuesta(rotacion(puesta)), por(traspuesta(vista), por(padre, local)));
    let movido = por(rotacion(derecha), sin_mover);
    entera(por(traspuesta(movido), por(rotacion(izquierda), sin_mover)))
}

/// Dónde descansa la mano libre, desde el ojo: derecha, adelante y arriba.
const MANO_LIBRE: Vec3 = [-11.0, 30.0, -9.0];

/// El giro propio del brazo que no lleva nada, para que su mano se vea y siga a `mano`. El juego lo deja
/// fuera de la pantalla, así que no se parte de su postura: `brazo` es la rotación del hueso en el
/// mundo, `hombro` va del ojo al hueso y `a_la_mano`, del hueso a la mano en los ejes de él.
pub fn brazo_libre(vista: Mat3, brazo: Mat3, hombro: Vec3, a_la_mano: Vec3, mano: Angulos) -> Option<Mat3> {
    let lugar = aplicar_a(vista, aplicar_a(rotacion(mano), MANO_LIBRE));
    let hacia = aplicar_a(traspuesta(brazo), std::array::from_fn(|i| lugar[i] - hombro[i]));
    arco(a_la_mano, hacia)
}

/// El giro más corto que lleva la dirección `de` a la dirección `a`.
fn arco(de: Vec3, a: Vec3) -> Option<Mat3> {
    let [largo_a, largo_b] = [de, a].map(|v| punto(v, v).sqrt());
    if !(largo_a.is_finite() && largo_b.is_finite()) || largo_a < 1e-3 || largo_b < 1e-3 {
        return None;
    }
    let (a, b) = (de.map(|v| v / largo_a), a.map(|v| v / largo_b));
    let c = punto(a, b);
    // Justo al revés no hay un eje para girarlo.
    if c < -0.999 {
        return None;
    }
    let [x, y, z] = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let r = 1.0 / (1.0 + c);
    entera([
        [c + x * x * r, x * y * r - z, x * z * r + y],
        [y * x * r + z, c + y * y * r, y * z * r - x],
        [z * x * r - y, z * y * r + x, c + z * z * r],
    ])
}

/// `direccion` (del mundo, de largo 1) girada con la mano: hacia dónde se sostiene lo agarrado.
pub fn desviar(direccion: Vec3, mano: Angulos) -> Vec3 {
    let largo = punto(direccion, direccion).sqrt();
    if !largo.is_finite() || largo < 1e-3 {
        return direccion;
    }
    let mirada = -(direccion[2] / largo).clamp(-1.0, 1.0).asin();
    let [giro, cabeceo] = angulos_de_tiro(mirada, mano);
    let rumbo = direccion[0].atan2(direccion[1]) + giro;
    let (sg, cg) = rumbo.sin_cos();
    let (sc, cc) = cabeceo.sin_cos();
    [sg * cc * largo, cg * cc * largo, -sc * largo]
}

/// `a` por `b`, por filas.
pub fn producto(a: Mat3, b: Mat3) -> Mat3 {
    por(a, b)
}

/// Los ángulos de tiro del juego para la mano: lo que se suma al giro del cuerpo y el cabeceo
/// final, con la vista cabeceada `mirada`.
pub fn angulos_de_tiro(mirada: f32, mano: Angulos) -> Angulos {
    let d = aplicar_a(rotacion(mano), [0.0, 1.0, 0.0]);
    let d = aplicar_a(rotacion([0.0, mirada]), d);
    [d[0].atan2(d[1]), -d[2].clamp(-1.0, 1.0).asin()]
}

/// Dos ángulos en una palabra; "nada" es un NaN.
struct Celda(AtomicU64);

impl Celda {
    const fn nueva() -> Self {
        Self(AtomicU64::new(u64::MAX))
    }

    fn poner(&self, v: Option<Angulos>) {
        let bits = v.map_or(u64::MAX, |[g, c]| {
            (u64::from(g.to_bits()) << 32) | u64::from(c.to_bits())
        });
        self.0.store(bits, Ordering::Relaxed);
    }

    fn leer(&self) -> Option<Angulos> {
        let bits = self.0.load(Ordering::Relaxed);
        let v = [
            f32::from_bits((bits >> 32) as u32),
            f32::from_bits(bits as u32),
        ];
        v.iter().all(|a| a.is_finite()).then_some(v)
    }
}

static MANO: Celda = Celda::nueva();
static APLICADA: Celda = Celda::nueva();
static IZQUIERDA: Celda = Celda::nueva();

/// Elegida en «Tweaks», o por el modo inmersivo. Sólo en la consola.
pub fn activa() -> bool {
    cfg!(target_os = "horizon") && (opciones::apuntar() || opciones::inmersivo())
}

/// El hilo del mando: hacia dónde apunta la mano, o `None` si no manda.
pub fn publicar(mano: Option<Angulos>) {
    MANO.poner(mano);
}

/// El juego: lo último publicado.
pub fn mano() -> Option<Angulos> {
    MANO.leer()
}

/// El juego: lo que el arma lleva puesto en este cuadro. La bala usa esto y no [`mano`], así sale
/// siempre hacia donde se ve el arma.
pub fn aplicar(mano: Option<Angulos>) {
    APLICADA.poner(mano);
}

pub fn aplicada() -> Option<Angulos> {
    APLICADA.leer()
}

/// La mano izquierda, como [`publicar`] y [`mano`].
pub fn publicar_izquierda(mano: Option<Angulos>) {
    IZQUIERDA.poner(mano);
}

pub fn izquierda() -> Option<Angulos> {
    IZQUIERDA.leer()
}

#[cfg(test)]
mod pruebas;
