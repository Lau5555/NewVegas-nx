//! Los botones que cambian con la rueda de objetos y con correr: el botón de la cámara abre la rueda, la cruceta queda
//! libre, dos toques de recarga cambian la munición y mantener el de activar corre. Acá se decide qué ve el juego de
//! cada uno; con las opciones apagadas no toca nada.

use crate::opciones::Flecha;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering::Relaxed};

/// Los controles del juego que se filtran, y el lugar de cada uno en [`VISTO`].
const ACTIVAR: i32 = 5;
const RECARGA: i32 = 7;
const CAMARA: i32 = 0xd;
/// Cambiar la munición con la cruceta para arriba.
const MUNICION: i32 = 0x12;

/// Desde acá, en segundos, mantener activar es correr.
const CORRER: f32 = 0.25;
/// Lo que puede durar un toque de recarga y lo que se espera el segundo.
const TOQUE: f32 = 0.3;
const ENTRE_TOQUES: f32 = 0.3;

const NUESTRO: u8 = 4;
const AHORA: u8 = 1;
const ANTES: u8 = 2;

/// Lo que ve el juego de cada control filtrado: si es nuestro, y cómo está y cómo estaba.
static VISTO: [AtomicU8; 4] = [const { AtomicU8::new(0) }; 4];
/// Lo que se multiplica la velocidad de correr; 0, nada.
static RAPIDEZ: AtomicU32 = AtomicU32::new(0);

/// Cuándo fue el último cuadro del jugador, y desde cuánto sin ellos lo que se muestra ya no vale.
static ULTIMO: Mutex<Option<Instant>> = Mutex::new(None);
const VIEJO: Duration = Duration::from_millis(400);

/// Si hace rato que no hay un cuadro del jugador: un menú o una carga.
fn viejo() -> bool {
    ULTIMO.lock().unwrap_or_else(PoisonError::into_inner).is_none_or(|u| u.elapsed() > VIEJO)
}

/// El jugador, al empezar un cuadro: si hacía rato que no había ([`Cuadro::volvio`]).
pub fn empezar() -> bool {
    let volvio = viejo();
    *ULTIMO.lock().unwrap_or_else(PoisonError::into_inner) = Some(Instant::now());
    volvio
}

/// [`visto`] para el juego: lo que quedó de antes de un menú no se vuelve a apretar.
pub fn contestar(control: i32, modo: u32) -> Option<bool> {
    visto(control, modo).map(|v| v && !viejo())
}

/// Lo que contesta el juego por un control: `modo` 0 apretado, 1 recién apretado, 2 recién soltado, 3 cambió.
/// Nada, si es el de siempre.
fn visto(control: i32, modo: u32) -> Option<bool> {
    let cual = [ACTIVAR, RECARGA, CAMARA, MUNICION].iter().position(|&c| c == control)?;
    let v = VISTO[cual].load(Relaxed);
    let (ahora, antes) = (v & AHORA != 0, v & ANTES != 0);
    (v & NUESTRO != 0).then_some(match modo {
        0 => ahora,
        1 => ahora && !antes,
        2 => !ahora && antes,
        3 => ahora != antes,
        _ => false,
    })
}

/// Por cuánto se multiplica la velocidad del jugador.
pub fn rapidez() -> Option<f32> {
    Some(f32::from_bits(RAPIDEZ.load(Relaxed))).filter(|&r| r > 1.0)
}

/// Las flechas de la linterna y del Pip-Boy: el juego las atiende donde lee su botón.
pub static LINTERNA: Aviso = Aviso(AtomicBool::new(false));
pub static PIPBOY: Aviso = Aviso(AtomicBool::new(false));

pub struct Aviso(AtomicBool);

impl Aviso {
    pub fn dar(&self) {
        self.0.store(true, Relaxed);
    }

    /// Si se pidió, una sola vez.
    pub fn tomar(&self) -> bool {
        self.0.swap(false, Relaxed)
    }
}

/// Lo que pasa en un cuadro.
#[derive(Clone, Copy, Debug, Default)]
pub struct Cuadro {
    pub segundos: f32,
    /// Pasó un rato sin cuadros: un menú o una carga. Lo que venga apretado no cuenta hasta soltarlo.
    pub volvio: bool,
    /// Las opciones, con un mando.
    pub con_rueda: bool,
    pub con_correr: bool,
    /// Se está jugando: sin menús, V.A.T.S. ni controles trabados.
    pub libre: bool,
    /// La rueda se ve.
    pub abierta: bool,
    /// El arma está en la mano y no guardada.
    pub afuera: bool,
    /// La palanca izquierda está empujada.
    pub se_mueve: bool,
    /// Los botones, como están.
    pub activar: bool,
    pub recarga: bool,
    pub camara: bool,
    pub arriba: bool,
    /// Izquierda, derecha y abajo.
    pub flechas: [bool; 3],
}

/// Lo que hay que hacer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Salida {
    pub municion: bool,
    /// Cuál de las flechas se apretó con la rueda cerrada.
    pub flecha: Option<usize>,
    /// Con la rueda abierta: la categoría de antes o la que sigue, y la página que sigue.
    pub categoria: i32,
    pub pagina: bool,
    /// Se mantiene el botón de la rueda.
    pub rueda: bool,
    /// Se mantiene el botón de correr.
    pub correr: bool,
}

/// Cómo está un botón filtrado, y cómo se lo mostró al juego.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Boton {
    #[default]
    Suelto,
    /// Apretado, y el juego lo ve así.
    Pasa(f32),
    /// Recarga apretada con el arma en la mano: puede ser el primero de dos toques.
    Primero(f32),
    /// Activar apretado caminando, que el juego no ve: puede ser un toque.
    Tapado(f32),
    /// Un toque de recarga que espera al segundo.
    Espera(f32),
    /// Apretado, sin que el juego lo vea, hasta que se suelte.
    Nada,
}

#[derive(Clone, Copy, Debug)]
pub struct Controles {
    activar: Boton,
    recarga: Boton,
    flechas: [bool; 3],
    /// La cámara y la cruceta para arriba se vieron sueltas jugando.
    lista_camara: bool,
    lista_arriba: bool,
}

/// Pasa al juego cómo está un control. Con `callado`, sin que se note que se soltó.
fn mostrar(cual: usize, nuestro: bool, ahora: bool, callado: bool) {
    let antes = VISTO[cual].load(Relaxed) & AHORA != 0 && !callado;
    let v = if nuestro { NUESTRO | (u8::from(ahora) * AHORA) | (u8::from(antes) * ANTES) } else { 0 };
    VISTO[cual].store(v, Relaxed);
}

/// Cuánto y cómo se corre: `None`, no se corre.
pub fn publicar_rapidez(r: Option<f32>) {
    RAPIDEZ.store(r.unwrap_or(0.0).to_bits(), Relaxed);
}

impl Controles {
    pub const fn nuevos() -> Controles {
        Controles {
            activar: Boton::Suelto,
            recarga: Boton::Suelto,
            flechas: [true; 3],
            lista_camara: false,
            lista_arriba: false,
        }
    }

    pub fn paso(&mut self, c: Cuadro) -> Salida {
        let mut s = Salida::default();
        if c.volvio {
            (self.activar, self.recarga) = (Boton::Nada, Boton::Nada);
            (self.lista_camara, self.lista_arriba, self.flechas) = (false, false, [true; 3]);
        }
        self.correr(c, &mut s);
        self.recargar(c, &mut s);
        self.con_la_rueda(c, &mut s);
        s
    }

    fn correr(&mut self, c: Cuadro, s: &mut Salida) {
        if !c.con_correr {
            self.activar = if c.activar { Boton::Nada } else { Boton::Suelto };
            return mostrar(0, false, false, true);
        }
        let mut ahora = false;
        self.activar = match self.activar {
            _ if !c.activar => {
                // Un toque caminando: recién ahora se sabe que lo era.
                ahora = c.libre && matches!(self.activar, Boton::Tapado(t) if t < CORRER);
                Boton::Suelto
            }
            Boton::Suelto if !c.libre || !c.se_mueve => {
                ahora = true;
                Boton::Pasa(0.0)
            }
            Boton::Suelto => Boton::Tapado(0.0),
            Boton::Pasa(t) => {
                ahora = true;
                s.correr = c.libre && c.se_mueve && t >= CORRER;
                Boton::Pasa(t + c.segundos)
            }
            Boton::Tapado(t) => {
                s.correr = c.libre && t + c.segundos >= CORRER;
                Boton::Tapado(t + c.segundos)
            }
            otro => otro,
        };
        mostrar(0, true, ahora, false);
    }

    fn recargar(&mut self, c: Cuadro, s: &mut Salida) {
        if !c.con_rueda {
            self.recarga = if c.recarga { Boton::Nada } else { Boton::Suelto };
            return mostrar(1, false, false, true);
        }
        let (mut ahora, mut callado) = (false, false);
        self.recarga = match self.recarga {
            // Si se guardó sola (los puños), repetir el toque la sacaría.
            Boton::Espera(_) if !c.libre || !c.afuera => Boton::Suelto,
            Boton::Espera(_) if c.recarga => {
                s.municion = true;
                Boton::Nada
            }
            // No hubo segundo toque: el juego ve el primero, de un cuadro.
            Boton::Espera(t) if t <= c.segundos => {
                ahora = true;
                Boton::Suelto
            }
            Boton::Espera(t) => Boton::Espera(t - c.segundos),
            Boton::Primero(t) if !c.recarga && c.libre && c.afuera && t < TOQUE => {
                callado = true;
                Boton::Espera(ENTRE_TOQUES)
            }
            _ if !c.recarga => Boton::Suelto,
            Boton::Suelto => {
                ahora = true;
                if c.afuera && c.libre { Boton::Primero(0.0) } else { Boton::Pasa(0.0) }
            }
            Boton::Primero(t) => {
                ahora = true;
                Boton::Primero(t + c.segundos)
            }
            Boton::Pasa(t) => {
                ahora = true;
                Boton::Pasa(t)
            }
            otro => otro,
        };
        mostrar(1, true, ahora, callado);
    }

    fn con_la_rueda(&mut self, c: Cuadro, s: &mut Salida) {
        if !c.con_rueda || !c.libre {
            (self.lista_camara, self.lista_arriba, self.flechas) = (false, false, [true; 3]);
            mostrar(2, c.con_rueda, false, !c.con_rueda);
            return mostrar(3, c.con_rueda, false, true);
        }
        self.lista_camara |= !c.camara;
        self.lista_arriba |= !c.arriba;
        s.rueda = c.camara && self.lista_camara;
        mostrar(2, true, c.arriba && self.lista_arriba, false);
        mostrar(3, true, false, true);
        let nuevas: [bool; 3] = std::array::from_fn(|n| c.flechas[n] && !self.flechas[n]);
        self.flechas = c.flechas;
        if s.rueda || c.abierta {
            s.categoria = i32::from(nuevas[1]) - i32::from(nuevas[0]);
            s.pagina = nuevas[2];
        } else {
            s.flecha = nuevas.iter().position(|&n| n);
        }
    }
}

/// Correr gastando puntos de acción: mientras se corre no se recuperan.
#[derive(Clone, Copy, Debug, Default)]
pub struct Carrera {
    /// Los puntos que tienen que quedar.
    quedan: Option<f32>,
    /// Se terminaron: hay que soltar el botón.
    cansado: bool,
}

impl Carrera {
    pub const fn nueva() -> Carrera {
        Carrera { quedan: None, cansado: false }
    }

    /// Si se corre, y cuántos puntos hay que descontar.
    pub fn paso(&mut self, segundos: f32, pide: bool, puede: bool, puntos: f32, gasto: f32) -> (bool, f32) {
        self.cansado &= pide;
        if !pide || !puede || self.cansado {
            self.quedan = None;
            return (false, 0.0);
        }
        if gasto <= 0.0 {
            return (true, 0.0);
        }
        // Si algo más los gastó, se sigue desde ahí.
        let quedan = self.quedan.map_or(puntos, |q| q.min(puntos)) - gasto * segundos;
        if quedan <= 0.0 {
            *self = Carrera { quedan: None, cansado: true };
            return (false, puntos.max(0.0));
        }
        self.quedan = Some(quedan);
        (true, puntos - quedan)
    }
}

/// La otra arma: la que se llevaba antes de la de ahora.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Anterior {
    ahora: u32,
    antes: u32,
}

impl Anterior {
    pub const fn nueva() -> Anterior {
        Anterior { ahora: 0, antes: 0 }
    }

    /// Lo que hay en la mano; sin nada no cambia.
    pub fn ver(&mut self, en_mano: u32) {
        if en_mano != 0 && en_mano != self.ahora {
            *self = Anterior { ahora: en_mano, antes: self.ahora };
        }
    }

    pub fn cual(&self, en_mano: u32) -> u32 {
        if en_mano == 0 { self.ahora } else { self.antes }
    }
}

/// El arrojable que sigue al elegido, dando la vuelta; 0 si no lleva ninguno.
pub fn otro_arrojable(elegido: u32) -> u32 {
    let lleva = crate::atajos::arrojables();
    let este = crate::atajos::cual(elegido);
    let sigue = lleva.iter().position(|a| a.ficha == este).map_or(0, |n| (n + 1) % lleva.len());
    lleva.get(sigue).map_or(0, |a| a.ficha)
}

/// Lo que hace de fábrica cada flecha: izquierda, derecha y abajo.
pub const FLECHAS: [Flecha; 3] = [Flecha::Anterior, Flecha::Arrojable, Flecha::Estimulante];

#[cfg(test)]
mod pruebas {
    use super::*;

    const DT: f32 = 1.0 / 30.0;

    /// Repite un cuadro y cuenta las veces que el juego ve cada control apretarse y soltarse.
    fn pasar(k: &mut Controles, segundos: f32, c: Cuadro, control: i32) -> (u32, u32, Vec<Salida>) {
        let (mut bajo, mut subio, mut salidas) = (0, 0, Vec::new());
        for _ in 0..(segundos / DT).round() as u32 {
            salidas.push(k.paso(Cuadro { segundos: DT, ..c }));
            bajo += u32::from(visto(control, 1) == Some(true));
            subio += u32::from(visto(control, 2) == Some(true));
        }
        (bajo, subio, salidas)
    }

    /// Una sola prueba para lo que se comparte con el juego: es de todo el proceso.
    #[test]
    fn lo_que_ve_el_juego() {
        let mut k = Controles::nuevos();
        // Apagado, todo como siempre.
        let todo = Cuadro { libre: true, activar: true, recarga: true, camara: true, ..Cuadro::default() };
        assert!(pasar(&mut k, 0.5, todo, ACTIVAR).2.iter().all(|&s| s == Salida::default()));
        assert_eq!([ACTIVAR, RECARGA, CAMARA, MUNICION, 4].map(|c| visto(c, 0)), [None; 5]);

        // Activar: caminando, un toque se ve al soltar y mantener corre sin activar nada.
        let nada = Cuadro { con_correr: true, libre: true, se_mueve: true, ..Cuadro::default() };
        let b = Cuadro { activar: true, ..nada };
        pasar(&mut k, 0.2, nada, ACTIVAR);
        assert_eq!(pasar(&mut k, 0.1, b, ACTIVAR).0, 0);
        let (bajo, subio, _) = pasar(&mut k, 0.2, nada, ACTIVAR);
        assert_eq!((bajo, subio), (1, 1));
        let (bajo, _, salidas) = pasar(&mut k, 1.0, b, ACTIVAR);
        assert!(bajo == 0 && !salidas[3].correr && salidas[10].correr);
        assert_eq!(pasar(&mut k, 0.2, nada, ACTIVAR).0, 0);
        // Quieto, activa enseguida; si después camina, corre.
        assert_eq!(pasar(&mut k, DT, Cuadro { se_mueve: false, ..b }, ACTIVAR).0, 1);
        let (bajo, _, salidas) = pasar(&mut k, 1.0, b, ACTIVAR);
        assert!(bajo == 0 && salidas[15].correr);

        // Recarga: un toque recarga un rato después, dos cambian la munición, mantener guarda como siempre.
        let nada = Cuadro { con_rueda: true, libre: true, afuera: true, ..Cuadro::default() };
        let r = Cuadro { recarga: true, ..nada };
        pasar(&mut k, 0.2, nada, RECARGA);
        assert_eq!(pasar(&mut k, 0.1, r, RECARGA).0, 1);
        assert_eq!(pasar(&mut k, 0.2, nada, RECARGA).1, 0, "todavía puede venir el segundo");
        let (bajo, subio, salidas) = pasar(&mut k, 0.4, nada, RECARGA);
        assert!((bajo, subio) == (1, 1) && !salidas.iter().any(|s| s.municion));
        pasar(&mut k, 0.1, r, RECARGA);
        pasar(&mut k, 0.1, nada, RECARGA);
        let (bajo, subio, salidas) = pasar(&mut k, 0.5, r, RECARGA);
        assert_eq!((bajo, subio, salidas.iter().filter(|s| s.municion).count()), (0, 0, 1));
        assert_eq!(pasar(&mut k, 1.0, nada, RECARGA).1, 0);
        assert_eq!(pasar(&mut k, 1.0, r, RECARGA).0, 1);
        assert_eq!(pasar(&mut k, 1.0, nada, RECARGA).1, 1);
        // Con el arma guardada, el toque sólo la saca.
        let guardada = Cuadro { afuera: false, ..r };
        pasar(&mut k, DT, guardada, RECARGA);
        pasar(&mut k, 0.1, r, RECARGA);
        assert_eq!(pasar(&mut k, 1.0, nada, RECARGA).0, 0);

        // Los puños se guardan al apretar: el toque no se repite.
        pasar(&mut k, DT, r, RECARGA);
        pasar(&mut k, 0.1, guardada, RECARGA);
        assert_eq!(pasar(&mut k, 1.0, Cuadro { recarga: false, ..guardada }, RECARGA).0, 0);

        // Lo que cerró un menú no activa nada al volver.
        let cierra = Cuadro { con_correr: true, se_mueve: true, activar: true, ..nada };
        k.paso(Cuadro { volvio: true, segundos: DT, ..cierra });
        assert_eq!(pasar(&mut k, 0.1, Cuadro { activar: false, ..cierra }, ACTIVAR).0, 0);

        // Arriba es la cámara, la cámara es la rueda y la cruceta no cambia la munición.
        let arriba = Cuadro { arriba: true, ..nada };
        let (bajo, _, salidas) = pasar(&mut k, 0.2, arriba, CAMARA);
        assert!(bajo == 1 && salidas.iter().all(|&s| s == Salida::default()));
        assert_eq!([visto(MUNICION, 0), visto(MUNICION, 1)], [Some(false); 2]);
        assert_eq!(pasar(&mut k, 0.2, nada, CAMARA).1, 1);
        let l = Cuadro { camara: true, ..nada };
        let (bajo, _, salidas) = pasar(&mut k, 0.2, l, CAMARA);
        assert!(bajo == 0 && salidas.iter().all(|s| s.rueda));
        // Con la rueda, las flechas la recorren; sin ella hacen lo suyo, una vez y no la que ya venía apretada.
        let derecha = Cuadro { flechas: [false, true, false], ..l };
        assert_eq!(pasar(&mut k, 0.3, derecha, CAMARA).2.iter().map(|s| s.categoria).sum::<i32>(), 1);
        let sigue = Cuadro { camara: false, ..derecha };
        assert!(pasar(&mut k, 0.3, sigue, CAMARA).2.iter().all(|s| s.flecha.is_none()));
        pasar(&mut k, 0.1, nada, CAMARA);
        let salidas = pasar(&mut k, 0.3, sigue, CAMARA).2;
        assert_eq!(salidas.iter().filter_map(|s| s.flecha).collect::<Vec<_>>(), [1]);
        // Al salir de un menú, lo que venía apretado no cuenta.
        pasar(&mut k, 0.1, Cuadro { libre: false, flechas: [true; 3], arriba: true, ..l }, CAMARA);
        let (bajo, _, salidas) = pasar(&mut k, 0.3, Cuadro { flechas: [true; 3], arriba: true, ..l }, CAMARA);
        assert!(bajo == 0 && salidas.iter().all(|&s| s == Salida::default()));
        k.paso(Cuadro { con_rueda: true, recarga: true, ..Cuadro::default() });
        assert_eq!(contestar(RECARGA, 0), Some(false), "sin cuadros no vale");
        assert!(empezar() && !empezar());
        assert_eq!((contestar(RECARGA, 0), contestar(4, 0)), (Some(true), None));
        k.paso(Cuadro::default());
        assert_eq!(visto(CAMARA, 0), None);

        assert_eq!(rapidez(), None);
        publicar_rapidez(Some(1.6));
        assert_eq!(rapidez(), Some(1.6));
        publicar_rapidez(None);
        assert_eq!(rapidez(), None);
    }

    #[test]
    fn correr_gasta_y_se_corta_sin_puntos() {
        let mut c = Carrera::nueva();
        let mut puntos = 10.0f32;
        let mut cuadros = 0;
        loop {
            // El juego los recupera mientras tanto.
            puntos += 6.0 * DT;
            let (corre, gasta) = c.paso(DT, true, true, puntos, 8.0);
            puntos -= gasta;
            if !corre {
                break;
            }
            cuadros += 1;
        }
        assert!((35..=39).contains(&cuadros), "10 puntos a 8 por segundo: {cuadros}");
        assert_eq!(c.paso(DT, true, true, 50.0, 8.0), (false, 0.0), "hasta soltar");
        c.paso(DT, false, true, 50.0, 8.0);
        assert!(c.paso(DT, true, true, 50.0, 8.0).0);
        assert_eq!(c.paso(DT, true, false, 50.0, 8.0), (false, 0.0));
        assert_eq!(c.paso(DT, true, true, 0.0, 0.0), (true, 0.0), "sin gasto no se cansa");
    }

    #[test]
    fn la_anterior_va_y_vuelve() {
        let mut a = Anterior::nueva();
        for arma in [0, 5, 5, 0, 7] {
            a.ver(arma);
        }
        assert_eq!((a.cual(7), a.cual(0)), (5, 7));
        a.ver(5);
        assert_eq!(a.cual(5), 7);
    }
}
