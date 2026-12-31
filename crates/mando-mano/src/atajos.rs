//! Granada rápida: el botón de V.A.T.S. mantenido saca el arrojable elegido, lo tira al soltarlo y vuelve al arma
//! de antes. Con un toque sigue siendo V.A.T.S. No es del juego original y viene apagada.
//!
//! Acá están los pasos y sus tiempos; el motor cuenta qué pasa en cada cuadro y cumple las órdenes.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};
use std::sync::{Mutex, PoisonError};

/// Hasta acá es un toque: V.A.T.S.
const TOQUE: f32 = 0.3;
/// Lo más que se espera cada paso, en segundos.
const SACAR: f32 = 3.0;
const ARRANCAR: f32 = 2.0;
const TIRAR: f32 = 4.0;
const VOLVER: f32 = 4.0;
/// Si el ataque no arrancó en este tiempo, se suelta un cuadro y se vuelve a apretar.
const REINTENTO: f32 = 0.4;
/// Lo más que cuenta un cuadro.
const CUADRO: f32 = 0.1;

/// Lo que ve el motor en un cuadro. Las fichas en 0 son «ninguna»; en la mano, los puños.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cuadro {
    pub segundos: f32,
    /// El botón de V.A.T.S.
    pub apretado: bool,
    /// Se puede pelear: sin menús, sin V.A.T.S. y con los controles del jugador.
    pub puede: bool,
    /// El arrojable elegido, si queda alguno.
    pub elegido: u32,
    /// Cuántos quedan del que se está tirando, o del elegido.
    pub quedan: i32,
    pub en_mano: u32,
    /// El arma está afuera.
    pub afuera: bool,
    /// Ninguna animación ocupa el arma.
    pub quieto: bool,
}

/// Lo que tiene que hacer el motor, una vez.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Orden {
    #[default]
    Nada,
    /// Equipar esa ficha y acordarse de cuál de las armas iguales había en la mano.
    Equipar(u32),
    /// Sacar el arma que se lleva.
    Sacar,
    /// Volver a esa ficha (0, los puños) y, si estaba guardada, guardarla.
    Volver { ficha: u32, guardar: bool },
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Paso {
    #[default]
    Nada,
    Esperando,
    Sacando,
    Cargando { arranco: bool },
    Lanzando,
    Volviendo,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Granada {
    paso: Paso,
    /// Cuánto lleva en este paso.
    lleva: f32,
    antes: bool,
    solto: bool,
    tira: u32,
    habia: i32,
    anterior: u32,
    guardada: bool,
    atacar: bool,
}

impl Granada {
    pub const fn nueva() -> Self {
        Granada {
            paso: Paso::Nada,
            lleva: 0.0,
            antes: false,
            solto: false,
            tira: 0,
            habia: 0,
            anterior: 0,
            guardada: false,
            atacar: false,
        }
    }

    /// El que se está tirando, para contar ese aunque se elija otro en el medio.
    pub fn tira(&self) -> Option<u32> {
        (self.paso != Paso::Nada).then_some(self.tira)
    }

    /// Si aprieta el gatillo por el jugador.
    pub fn atacar(&self) -> bool {
        self.atacar
    }

    fn a(&mut self, paso: Paso) {
        self.paso = paso;
        self.lleva = 0.0;
        self.atacar = false;
    }

    /// Un cuadro. Dice la orden y si fue un toque, que es del V.A.T.S.
    pub fn paso(&mut self, c: Cuadro) -> (Orden, bool) {
        let antes = std::mem::replace(&mut self.antes, c.apretado);
        self.lleva += c.segundos.clamp(0.0, CUADRO);
        if !c.apretado {
            self.solto = true;
        }
        // Otra arma en la mano, y no porque se acabaron: el jugador eligió, y vale lo suyo.
        let otra = c.en_mano != self.tira && c.quedan > 0;
        match self.paso {
            Paso::Nada => {
                if c.apretado && !antes && c.puede && c.elegido != 0 && c.quedan > 0 {
                    self.solto = false;
                    self.tira = c.elegido;
                    self.a(Paso::Esperando);
                }
            }
            Paso::Esperando => {
                if !c.puede {
                    self.a(Paso::Nada);
                } else if self.solto {
                    self.a(Paso::Nada);
                    return (Orden::Nada, true);
                } else if self.lleva >= TOQUE && c.quieto {
                    self.anterior = c.en_mano;
                    self.guardada = !c.afuera;
                    self.habia = c.quedan;
                    self.a(Paso::Sacando);
                    if c.en_mano != self.tira {
                        return (Orden::Equipar(self.tira), false);
                    }
                }
            }
            Paso::Sacando => {
                if c.en_mano != self.tira {
                    if c.en_mano != self.anterior || self.lleva > SACAR {
                        self.a(Paso::Nada);
                    }
                } else if !c.puede || self.lleva > SACAR {
                    self.a(Paso::Volviendo);
                } else if c.quieto {
                    if c.afuera {
                        self.a(Paso::Cargando { arranco: false });
                        self.atacar = true;
                    } else {
                        return (Orden::Sacar, false);
                    }
                }
            }
            Paso::Cargando { arranco } => {
                if otra {
                    self.a(Paso::Nada);
                } else if !c.puede {
                    self.a(Paso::Volviendo);
                } else if arranco || !c.quieto {
                    if self.solto {
                        self.a(Paso::Lanzando);
                    } else {
                        self.paso = Paso::Cargando { arranco: true };
                        self.atacar = true;
                    }
                } else if self.lleva > ARRANCAR {
                    self.a(Paso::Volviendo);
                } else {
                    // Un cuadro suelto cada tanto: el juego espera ver apretar.
                    let vuelta = |t: f32| (t / REINTENTO) as u32;
                    self.atacar = vuelta(self.lleva) == vuelta(self.lleva - c.segundos.clamp(0.0, CUADRO));
                }
            }
            Paso::Lanzando => {
                if otra {
                    self.a(Paso::Nada);
                } else if c.quieto && c.quedan < self.habia || self.lleva > TIRAR {
                    self.a(Paso::Volviendo);
                }
            }
            Paso::Volviendo => {
                if otra || self.lleva > VOLVER {
                    self.a(Paso::Nada);
                } else if c.puede && c.quieto {
                    self.a(Paso::Nada);
                    let guardar = self.guardada;
                    if self.anterior != self.tira || guardar {
                        return (Orden::Volver { ficha: self.anterior, guardar }, false);
                    }
                }
            }
        }
        (Orden::Nada, false)
    }
}

/// El botón de V.A.T.S. es de la granada; hubo un toque que era del juego.
static NUESTRO: AtomicBool = AtomicBool::new(false);
static VATS: AtomicBool = AtomicBool::new(false);
/// Atacar, en este cuadro (1) y en el anterior (2).
static ATACAR: AtomicU8 = AtomicU8::new(0);

/// El juego, en cada cuadro.
pub fn publicar(nuestro: bool, toque: bool, atacar: bool) {
    NUESTRO.store(nuestro, Relaxed);
    // Un toque que nadie usó no abre V.A.T.S. más tarde.
    VATS.store(toque, Relaxed);
    ATACAR.store(ATACAR.load(Relaxed) << 1 & 2 | u8::from(atacar), Relaxed);
}

/// Si se acaba de apretar V.A.T.S.: lo que dice el botón, salvo que lo use la granada.
pub fn vats(boton: bool) -> bool {
    if NUESTRO.load(Relaxed) { VATS.swap(false, Relaxed) } else { boton }
}

/// Lo que la granada suma al control de atacar, con las formas de preguntar del juego: apretado, recién apretado,
/// recién soltado y cualquiera de los dos cambios.
pub fn ataca(modo: u32) -> bool {
    let n = ATACAR.load(Relaxed);
    let (ahora, antes) = (n & 1 != 0, n & 2 != 0);
    match modo {
        0 => ahora,
        1 => ahora && !antes,
        2 => !ahora && antes,
        3 => ahora != antes,
        _ => false,
    }
}

/// Un arrojable que lleva el jugador.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Arrojable {
    pub ficha: u32,
    pub nombre: &'static str,
    pub cuantos: i32,
}

static LLEVA: Mutex<Vec<Arrojable>> = Mutex::new(Vec::new());
/// Los nombres ya vistos: son pocos y el menú los pide fijos.
static NOMBRES: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
/// Lo que entra en la fila del menú.
const LARGO: usize = 17;

fn nombre_fijo(nombre: &str) -> &'static str {
    let mut corto: String = nombre.chars().filter(|c| (' '..'\u{100}').contains(c)).take(LARGO).collect();
    corto.truncate(corto.trim_end().len());
    let mut vistos = NOMBRES.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(visto) = vistos.iter().find(|v| **v == corto) {
        return visto;
    }
    let nuevo: &'static str = Box::leak(corto.into_boxed_str());
    vistos.push(nuevo);
    nuevo
}

/// El juego, cada tanto: los que lleva, con su nombre y cuántos.
pub fn publicar_arrojables(lista: impl IntoIterator<Item = (u32, String, i32)>) {
    let mut nueva: Vec<_> = lista
        .into_iter()
        .map(|(ficha, nombre, cuantos)| Arrojable { ficha, nombre: nombre_fijo(&nombre), cuantos })
        .collect();
    nueva.sort_by_key(|a| (a.nombre, a.ficha));
    *LLEVA.lock().unwrap_or_else(PoisonError::into_inner) = nueva;
}

pub fn arrojables() -> Vec<Arrojable> {
    LLEVA.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// Cuál se tira: el pedido, o con 0 el que más tenga.
pub fn cual(pedido: u32) -> u32 {
    let lleva = LLEVA.lock().unwrap_or_else(PoisonError::into_inner);
    if pedido != 0 {
        return lleva.iter().find(|a| a.ficha == pedido).map_or(0, |a| a.ficha);
    }
    lleva.iter().max_by_key(|a| (a.cuantos, std::cmp::Reverse(a.ficha))).map_or(0, |a| a.ficha)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const GRANADA: u32 = 7;
    const RIFLE: u32 = 3;

    /// Un juego de mentira: equipar, sacar y tirar tardan lo suyo.
    struct Juego {
        g: Granada,
        c: Cuadro,
        ocupado: f32,
        cargando: bool,
        ordenes: Vec<Orden>,
        toques: u32,
    }

    impl Juego {
        fn nuevo(en_mano: u32, quedan: i32) -> Self {
            let c = Cuadro {
                segundos: 1.0 / 30.0,
                puede: true,
                elegido: GRANADA,
                quedan,
                en_mano,
                afuera: true,
                quieto: true,
                ..Cuadro::default()
            };
            Juego { g: Granada::nueva(), c, ocupado: 0.0, cargando: false, ordenes: vec![], toques: 0 }
        }

        fn pasar(&mut self, segundos: f32, apretado: bool) {
            for _ in 0..(segundos * 30.0).round() as u32 {
                self.c.apretado = apretado;
                self.ocupado -= self.c.segundos;
                self.c.quieto = self.ocupado <= 0.0 && !self.cargando;
                let (orden, toque) = self.g.paso(self.c);
                self.toques += u32::from(toque);
                match orden {
                    Orden::Nada => {}
                    Orden::Equipar(f) => (self.c.en_mano, self.ocupado) = (f, 0.5),
                    Orden::Sacar => (self.c.afuera, self.ocupado) = (true, 0.5),
                    Orden::Volver { ficha, guardar } => (self.c.en_mano, self.c.afuera) = (ficha, !guardar),
                }
                if orden != Orden::Nada {
                    self.ordenes.push(orden);
                }
                let ataca = self.g.atacar();
                if ataca && self.c.en_mano == GRANADA && self.c.quieto {
                    self.cargando = true;
                } else if self.cargando && !ataca {
                    self.cargando = false;
                    self.ocupado = 0.6;
                    self.c.quedan -= 1;
                }
            }
        }
    }

    #[test]
    fn un_toque_es_vats_y_mantener_tira_y_vuelve() {
        let mut j = Juego::nuevo(RIFLE, 2);
        j.pasar(0.2, true);
        j.pasar(0.5, false);
        assert_eq!((j.toques, j.ordenes.len(), j.c.quedan), (1, 0, 2));
        j.pasar(2.5, true);
        assert_eq!((j.c.en_mano, j.c.quedan, j.g.atacar()), (GRANADA, 2, true), "mantiene la granada en alto");
        j.pasar(2.0, false);
        let volver = Orden::Volver { ficha: RIFLE, guardar: false };
        assert_eq!(j.ordenes, [Orden::Equipar(GRANADA), volver]);
        assert_eq!((j.c.en_mano, j.c.quedan, j.toques, j.g.tira()), (RIFLE, 1, 1, None));
    }

    #[test]
    fn soltar_enseguida_tira_igual_y_la_ultima_tambien_vuelve() {
        let mut j = Juego::nuevo(0, 1);
        j.c.afuera = false;
        j.pasar(0.4, true);
        j.pasar(4.0, false);
        // Sin arma y guardada: vuelve a los puños y los baja.
        let volver = Orden::Volver { ficha: 0, guardar: true };
        assert_eq!(j.ordenes, [Orden::Equipar(GRANADA), Orden::Sacar, volver]);
        assert_eq!(j.c.quedan, 0);
        // Ya no queda ninguna: el botón no hace nada de esto.
        j.pasar(1.0, true);
        assert_eq!((j.ordenes.len(), j.g.tira()), (3, None));
    }

    #[test]
    fn con_la_granada_ya_en_la_mano_no_cambia_de_arma() {
        let mut j = Juego::nuevo(GRANADA, 3);
        j.pasar(1.0, true);
        j.pasar(2.0, false);
        assert_eq!((j.ordenes.len(), j.c.quedan, j.g.tira()), (0, 2, None));
    }

    #[test]
    fn si_no_se_puede_o_se_elige_otra_arma_no_insiste() {
        // Apretado desde antes de poder: no cuenta.
        let mut j = Juego::nuevo(RIFLE, 3);
        j.c.puede = false;
        j.pasar(0.2, true);
        j.c.puede = true;
        j.pasar(1.0, true);
        assert!(j.ordenes.is_empty());
        j.pasar(0.1, false);
        j.pasar(1.5, true);
        assert!(j.g.atacar());
        j.c.en_mano = 9;
        j.pasar(0.1, true);
        assert_eq!((j.g.tira(), j.g.atacar(), j.ordenes.len()), (None, false, 1));
        // Un ataque que nunca arranca termina volviendo solo.
        let mut j = Juego::nuevo(RIFLE, 3);
        j.pasar(0.6, true);
        j.c.quieto = true;
        for _ in 0..90 {
            j.g.paso(Cuadro { apretado: true, quieto: true, ..j.c });
        }
        assert_eq!(j.g.tira(), None);
    }

    /// Una sola prueba con el estado de todo el proceso.
    #[test]
    fn lo_que_ve_el_juego() {
        assert!(vats(true) && !vats(false));
        publicar(true, false, true);
        assert!(!vats(true));
        assert_eq!([0, 1, 2, 3].map(ataca), [true, true, false, true]);
        publicar(true, true, true);
        assert_eq!([0, 1, 2, 3].map(ataca), [true, false, false, false]);
        assert!(vats(false) && !vats(false), "un toque vale una vez");
        publicar(false, false, false);
        assert_eq!([0, 1, 2, 3].map(ataca), [false, false, true, true]);
        publicar(false, false, false);
        assert_eq!([0, 1, 2, 3].map(ataca), [false; 4]);

        assert_eq!(cual(0), 0);
        let lista = [(5, "Mina de fragmentación\u{1}".to_owned(), 2), (4, "Dinamita".to_owned(), 9)];
        publicar_arrojables(lista);
        let nombres: Vec<_> = arrojables().iter().map(|a| a.nombre).collect();
        assert_eq!(nombres, ["Dinamita", "Mina de fragmenta"]);
        assert_eq!((cual(0), cual(5), cual(6)), (4, 5, 0));
        publicar_arrojables([]);
    }
}
