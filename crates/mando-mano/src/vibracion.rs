//! Qué siente cada mano: el juego avisa lo que pasó y acá se vuelve fuerza y tono para cada mando, a lo largo del
//! tiempo. Todo efecto termina en cero. El hilo que le habla al mando está en `engine-platform`.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

/// Lo que se le manda a un mando: fuerza y hercios del motor grave, y del agudo.
pub type Mano = [f32; 4];
pub const QUIETA: Mano = [0.0, 160.0, 0.0, 320.0];

/// Contra qué dio el golpe de uno.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    Carne,
    Metal,
    Pared,
}

/// Lo que pasó en el juego. Las fuerzas van de 0 a 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Suceso {
    /// Con un arma larga también lo siente la izquierda, que la sostiene.
    Disparo { fuerza: f32, ms: f32, larga: bool },
    /// Un golpe recibido; `lado` va de -1, la izquierda, a 1, la derecha.
    Golpe { fuerza: f32, lado: f32 },
    /// Un golpe que se paró, con el mismo lado.
    Parado { lado: f32 },
    /// Daño sin nadie que pegue: una caída, el fuego, el agua.
    Dolor,
    /// El golpe de uno llegó al otro, que quizá lo paró.
    Acierto { parado: bool },
    /// Lo mismo, según contra qué dio. Con la opción apagada es un acierto, y la pared no se siente.
    Choque(Material),
    Explosion { fuerza: f32 },
    /// Girar la cerradura, con la derecha.
    Cerradura,
    /// Forzar la horquilla, con la izquierda.
    Horquilla,
    /// El corazón con poca vida.
    Latido { fuerza: f32 },
    /// Un golpecito del contador de radiación.
    Geiger,
    /// Un golpe de la música de la radio, suave.
    Radio { fuerza: f32 },
    /// Para encontrar el mando: -1 el izquierdo, 1 el derecho, 0 los dos.
    Buscar { lado: f32 },
}

/// Un punto de un efecto: cuándo, y la fuerza y el tono de cada motor. Entre dos puntos se va de a poco.
struct Punto(f32, Mano);

/// Un golpe seco y agudo, y el cuerpo del disparo detrás.
const DISPARO: &[Punto] = &[
    Punto(0.0, [0.75, 160.0, 1.0, 320.0]),
    Punto(18.0, [1.0, 130.0, 0.6, 280.0]),
    Punto(45.0, [0.45, 100.0, 0.15, 220.0]),
    Punto(110.0, [0.0, 80.0, 0.0, 180.0]),
];
const GOLPE: &[Punto] = &[
    Punto(0.0, [1.0, 150.0, 0.5, 240.0]),
    Punto(35.0, [0.8, 110.0, 0.2, 200.0]),
    Punto(160.0, [0.0, 75.0, 0.0, 160.0]),
];
/// Metálico: casi todo agudo, con un rebote.
const PARADO: &[Punto] = &[
    Punto(0.0, [0.4, 180.0, 0.9, 400.0]),
    Punto(20.0, [0.1, 160.0, 0.3, 360.0]),
    Punto(35.0, [0.2, 160.0, 0.6, 380.0]),
    Punto(80.0, [0.0, 140.0, 0.0, 320.0]),
];
/// Dos golpes sordos.
const LATIDO: &[Punto] = &[
    Punto(0.0, [0.8, 70.0, 0.0, 160.0]),
    Punto(60.0, [0.0, 60.0, 0.0, 160.0]),
    Punto(170.0, [0.0, 60.0, 0.0, 160.0]),
    Punto(180.0, [0.55, 65.0, 0.0, 160.0]),
    Punto(250.0, [0.0, 55.0, 0.0, 160.0]),
];
const TIC: &[Punto] = &[Punto(0.0, [0.0, 160.0, 0.5, 420.0]), Punto(12.0, [0.0, 160.0, 0.0, 420.0])];
const COMPAS: &[Punto] = &[
    Punto(0.0, [0.0, 90.0, 0.0, 200.0]),
    Punto(15.0, [0.35, 90.0, 0.12, 200.0]),
    Punto(90.0, [0.0, 70.0, 0.0, 180.0]),
];
const DOLOR: &[Punto] = &[
    Punto(0.0, [0.5, 120.0, 0.1, 200.0]),
    Punto(60.0, [0.35, 90.0, 0.0, 180.0]),
    Punto(150.0, [0.0, 75.0, 0.0, 160.0]),
];
const ACIERTO: &[Punto] = &[
    Punto(0.0, [0.8, 160.0, 0.6, 260.0]),
    Punto(25.0, [0.5, 120.0, 0.1, 220.0]),
    Punto(80.0, [0.0, 90.0, 0.0, 180.0]),
];
/// Blando: casi todo grave, que se hunde.
const CARNE: &[Punto] = &[
    Punto(0.0, [0.9, 120.0, 0.25, 200.0]),
    Punto(30.0, [0.7, 85.0, 0.05, 170.0]),
    Punto(110.0, [0.0, 60.0, 0.0, 150.0]),
];
/// Un chasquido y la chapa que queda sonando.
const METAL: &[Punto] = &[
    Punto(0.0, [0.5, 200.0, 1.0, 520.0]),
    Punto(15.0, [0.2, 180.0, 0.6, 480.0]),
    Punto(60.0, [0.05, 170.0, 0.35, 470.0]),
    Punto(190.0, [0.0, 160.0, 0.0, 450.0]),
];
/// Seco: todo junto y nada después.
const PARED: &[Punto] = &[
    Punto(0.0, [1.0, 170.0, 0.8, 300.0]),
    Punto(18.0, [0.6, 150.0, 0.2, 260.0]),
    Punto(50.0, [0.0, 130.0, 0.0, 220.0]),
];
/// Pega, retumba y se va apagando.
const EXPLOSION: &[Punto] = &[
    Punto(0.0, [1.0, 160.0, 0.9, 300.0]),
    Punto(60.0, [1.0, 95.0, 0.35, 200.0]),
    Punto(120.0, [0.6, 70.0, 0.1, 160.0]),
    Punto(170.0, [0.75, 80.0, 0.15, 160.0]),
    Punto(420.0, [0.0, 50.0, 0.0, 120.0]),
];
/// Un diente de la cerradura y el silencio hasta el que sigue.
const CERRADURA: &[Punto] = &[
    Punto(0.0, [0.1, 160.0, 0.5, 340.0]),
    Punto(14.0, [0.0, 160.0, 0.0, 300.0]),
    Punto(70.0, QUIETA),
];
/// La horquilla que cruje.
const HORQUILLA: &[Punto] = &[
    Punto(0.0, [0.2, 180.0, 0.7, 420.0]),
    Punto(12.0, [0.1, 170.0, 0.15, 360.0]),
    Punto(26.0, [0.2, 180.0, 0.8, 460.0]),
    Punto(45.0, [0.0, 160.0, 0.0, 380.0]),
    Punto(55.0, QUIETA),
];

/// Lo que puede sonar a la vez: el arma, el cuerpo, el golpe de uno, una explosión y la cerradura.
const CANALES: usize = 7;

#[derive(Clone, Copy)]
struct Efecto {
    puntos: &'static [Punto],
    /// La fuerza en cada mano: izquierda y derecha.
    fuerza: [f32; 2],
    /// Por cuánto se estira.
    largo: f32,
    /// Cuánto lleva, en milisegundos.
    lleva: f32,
}

impl Efecto {
    fn duracion(&self) -> f32 {
        self.puntos.last().map_or(0.0, |ultimo| ultimo.0 * self.largo)
    }

    fn ahora(&self) -> Mano {
        let t = self.lleva / self.largo;
        let Some(sigue) = self.puntos.iter().position(|p| p.0 > t) else {
            return QUIETA;
        };
        let (a, b) = (&self.puntos[sigue.saturating_sub(1)], &self.puntos[sigue]);
        let parte = if b.0 > a.0 { (t - a.0) / (b.0 - a.0) } else { 0.0 };
        std::array::from_fn(|i| a.1[i] + (b.1[i] - a.1[i]) * parte)
    }
}

/// Un número del juego, que puede venir roto, entre `menor` y `mayor`.
fn entre(x: f32, menor: f32, mayor: f32) -> f32 {
    if x.is_finite() { x.clamp(menor, mayor) } else { menor }
}

/// Reparte entre las manos: la del lado contrario lo siente apenas.
fn repartir(fuerza: f32, lado: f32) -> [f32; 2] {
    let lado = if lado.is_finite() { lado.clamp(-1.0, 1.0) } else { 0.0 };
    [fuerza * (1.0 - 0.8 * lado.max(0.0)), fuerza * (1.0 + 0.8 * lado.min(0.0))]
}

impl Suceso {
    fn efecto(self) -> (usize, Efecto) {
        let (canal, puntos, fuerza, largo) = match self {
            Self::Disparo { fuerza, ms, larga } => {
                let fuerza = entre(fuerza, 0.35, 1.0);
                (0, DISPARO, [fuerza * if larga { 0.45 } else { 0.12 }, fuerza], entre(ms / 180.0, 0.7, 1.8))
            }
            Self::Golpe { fuerza, lado } => (1, GOLPE, repartir(entre(fuerza, 0.4, 1.0), lado), 1.0),
            Self::Parado { lado } => (1, PARADO, repartir(0.8, lado), 1.0),
            Self::Dolor => (1, DOLOR, [0.7; 2], 1.0),
            Self::Acierto { parado: false } => (2, ACIERTO, [0.15, 0.75], 1.0),
            Self::Acierto { parado: true } => (2, PARADO, [0.2, 0.8], 1.0),
            Self::Choque(material) => {
                let puntos = match material {
                    Material::Carne => CARNE,
                    Material::Metal => METAL,
                    Material::Pared => PARED,
                };
                (2, puntos, [0.15, 0.75], 1.0)
            }
            Self::Explosion { fuerza } => {
                let fuerza = entre(fuerza, 0.2, 1.0);
                (3, EXPLOSION, [fuerza; 2], 0.6 + 0.6 * fuerza)
            }
            Self::Cerradura => (4, CERRADURA, [0.15, 0.8], 1.0),
            Self::Horquilla => (4, HORQUILLA, [0.9, 0.25], 1.0),
            Self::Latido { fuerza } => (5, LATIDO, [entre(fuerza, 0.3, 1.0); 2], 1.0),
            Self::Geiger => (5, TIC, [0.9, 0.3], 1.0),
            Self::Radio { fuerza } => (6, COMPAS, [entre(fuerza, 0.3, 1.0); 2], 1.0),
            Self::Buscar { lado } => (5, EXPLOSION, repartir(1.0, lado), 1.4),
        };
        (canal, Efecto { puntos, fuerza, largo, lleva: 0.0 })
    }

    /// Lo que se siente sin «Material al golpear».
    fn sin_material(self) -> Option<Self> {
        match self {
            Self::Choque(Material::Pared) => None,
            Self::Choque(_) => Some(Self::Acierto { parado: false }),
            otro => Some(otro),
        }
    }

    /// Los que el juego repite mientras duran: el que suena termina antes de empezar otro.
    fn espera(self) -> bool {
        matches!(self, Self::Cerradura | Self::Horquilla | Self::Dolor | Self::Geiger)
    }
}

/// Los efectos que están sonando.
pub struct Mezcla([Option<Efecto>; CANALES]);

impl Mezcla {
    const VACIA: Mezcla = Mezcla([None; CANALES]);

    fn sumar(&mut self, suceso: Suceso) {
        let (canal, efecto) = suceso.efecto();
        if self.0[canal].is_none() || !suceso.espera() {
            self.0[canal] = Some(efecto);
        }
    }

    /// Lo que siente cada mano ahora, y avanza `ms`. En cada motor gana el más fuerte. `None`, nada suena.
    fn paso(&mut self, ms: f32) -> Option<[Mano; 2]> {
        let mut manos = [QUIETA; 2];
        let mut suena = false;
        for lugar in &mut self.0 {
            let Some(efecto) = lugar else { continue };
            suena = true;
            let v = efecto.ahora();
            for (mano, fuerza) in manos.iter_mut().zip(efecto.fuerza) {
                for motor in [0, 2] {
                    if v[motor] * fuerza > mano[motor] {
                        (mano[motor], mano[motor + 1]) = (v[motor] * fuerza, v[motor + 1]);
                    }
                }
            }
            efecto.lleva += ms.max(0.0);
            if efecto.lleva >= efecto.duracion() {
                *lugar = None;
            }
        }
        suena.then_some(manos)
    }
}

/// Baja la fuerza según la opción del panel: 0 suave, 1 media, 2 fuerte.
fn segun_nivel(mano: Mano, nivel: u8) -> Mano {
    let tope = [0.4, 0.7, 1.0][usize::from(nivel.min(2))];
    [mano[0] * tope, mano[1], mano[2] * tope, mano[3]]
}

/// Junta dos vibraciones de la misma mano: en cada motor queda la más fuerte.
pub fn juntar(a: Mano, b: Mano) -> Mano {
    let [mut grave, mut agudo] = [[a[0], a[1]], [a[2], a[3]]];
    if b[0] > grave[0] {
        grave = [b[0], b[1]];
    }
    if b[2] > agudo[0] {
        agudo = [b[2], b[3]];
    }
    [grave[0], grave[1], agudo[0], agudo[1]]
}

static MEZCLA: Mutex<Mezcla> = Mutex::new(Mezcla::VACIA);
static AVISO: Condvar = Condvar::new();
/// Hay un mando que puede vibrar.
static LISTA: AtomicBool = AtomicBool::new(false);

/// Corta lo que esté sonando: un mando nuevo no hereda lo del anterior.
pub fn poner_lista(si: bool) {
    let mut mezcla = MEZCLA.lock().unwrap_or_else(PoisonError::into_inner);
    LISTA.store(si, Relaxed);
    *mezcla = Mezcla::VACIA;
}

pub fn callar() {
    *MEZCLA.lock().unwrap_or_else(PoisonError::into_inner) = Mezcla::VACIA;
}

/// Avisa lo que pasó. `false` si nadie lo va a sentir, y entonces vale la vibración del juego.
pub fn sentir(suceso: Suceso) -> bool {
    let ajustes = crate::opciones::vigentes();
    // El latido, el contador y la radio tienen su propia opción.
    let propio = matches!(suceso, Suceso::Latido { .. } | Suceso::Geiger | Suceso::Radio { .. } | Suceso::Buscar { .. });
    if !LISTA.load(Relaxed) || !(ajustes.vibracion || propio) {
        return false;
    }
    let suceso = if ajustes.materiales { Some(suceso) } else { suceso.sin_material() };
    let Some(suceso) = suceso else {
        return false;
    };
    let mut mezcla = MEZCLA.lock().unwrap_or_else(PoisonError::into_inner);
    // Pudo irse el mando mientras se esperaba.
    if !LISTA.load(Relaxed) {
        return false;
    }
    mezcla.sumar(suceso);
    drop(mezcla);
    AVISO.notify_one();
    true
}

/// Espera hasta `cuanto`, o menos si pasa algo que se sienta.
pub fn esperar(cuanto: Duration) {
    let mezcla = MEZCLA.lock().unwrap_or_else(PoisonError::into_inner);
    let _ = AVISO.wait_timeout(mezcla, cuanto);
}

/// Lo que va a cada mano ahora ([`Mezcla::paso`]), con la fuerza elegida. `ms` es lo que pasó desde la vez anterior.
pub fn paso(ms: f32, nivel: u8) -> Option<[Mano; 2]> {
    let manos = MEZCLA.lock().unwrap_or_else(PoisonError::into_inner).paso(ms)?;
    Some(manos.map(|mano| segun_nivel(mano, nivel)))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const TODOS: [Suceso; 16] = [
        Suceso::Disparo { fuerza: 1.0, ms: 330.0, larga: true },
        Suceso::Golpe { fuerza: 1.0, lado: -1.0 },
        Suceso::Parado { lado: 0.0 },
        Suceso::Dolor,
        Suceso::Acierto { parado: false },
        Suceso::Acierto { parado: true },
        Suceso::Choque(Material::Carne),
        Suceso::Choque(Material::Metal),
        Suceso::Choque(Material::Pared),
        Suceso::Explosion { fuerza: 1.0 },
        Suceso::Cerradura,
        Suceso::Horquilla,
        Suceso::Latido { fuerza: 1.0 },
        Suceso::Geiger,
        Suceso::Radio { fuerza: 1.0 },
        Suceso::Buscar { lado: 0.0 },
    ];

    #[test]
    fn todo_efecto_se_siente_y_termina_en_cero() {
        for suceso in TODOS {
            let mut mezcla = Mezcla::VACIA;
            mezcla.sumar(suceso);
            let (mut veces, mut mayor, mut ultima) = (0, 0.0f32, [QUIETA; 2]);
            while let Some(manos) = mezcla.paso(5.0) {
                for mano in manos {
                    assert!((0.0..=1.0).contains(&mano[0]) && (0.0..=1.0).contains(&mano[2]), "{suceso:?}");
                    assert!((40.0..=640.0).contains(&mano[1]) && (80.0..=1280.0).contains(&mano[3]), "{suceso:?}");
                    mayor = mayor.max(mano[0]).max(mano[2]);
                }
                ultima = manos;
                veces += 1;
                assert!(veces <= 120, "{suceso:?}");
            }
            assert!(mayor > 0.3, "{suceso:?}");
            assert!(ultima.iter().all(|m| m[0] < 0.1 && m[2] < 0.1), "{suceso:?} {ultima:?}");
            assert!(mezcla.paso(5.0).is_none());
        }
    }

    #[test]
    fn sin_la_opcion_el_golpe_es_el_de_siempre() {
        assert_eq!(Suceso::Choque(Material::Metal).sin_material(), Some(Suceso::Acierto { parado: false }));
        assert_eq!(Suceso::Choque(Material::Pared).sin_material(), None);
        assert_eq!(Suceso::Dolor.sin_material(), Some(Suceso::Dolor));
    }

    #[test]
    fn cada_mano_siente_lo_suyo() {
        let primera = |suceso| {
            let mut mezcla = Mezcla::VACIA;
            mezcla.sumar(suceso);
            mezcla.paso(5.0).unwrap().map(|m| m[0] + m[2])
        };
        let [izquierda, derecha] = primera(Suceso::Golpe { fuerza: 1.0, lado: -1.0 });
        assert!(izquierda > 3.0 * derecha);
        let [izquierda, derecha] = primera(Suceso::Golpe { fuerza: 1.0, lado: 1.0 });
        assert!(derecha > 3.0 * izquierda);
        let [izquierda, derecha] = primera(Suceso::Golpe { fuerza: 1.0, lado: f32::NAN });
        assert_eq!(izquierda, derecha);
        let disparo = |larga| primera(Suceso::Disparo { fuerza: 0.8, ms: 200.0, larga });
        assert!(disparo(true)[0] > disparo(false)[0] && disparo(true)[1] > disparo(true)[0]);
    }

    #[test]
    fn el_disparo_vuelve_a_empezar_y_la_cerradura_espera() {
        let mut mezcla = Mezcla::VACIA;
        mezcla.sumar(TODOS[0]);
        let primero = mezcla.paso(60.0);
        assert_ne!(mezcla.paso(0.0), primero);
        mezcla.sumar(TODOS[0]);
        assert_eq!(mezcla.paso(0.0), primero);
        let mut mezcla = Mezcla::VACIA;
        mezcla.sumar(Suceso::Cerradura);
        mezcla.paso(40.0);
        mezcla.sumar(Suceso::Cerradura);
        assert_eq!(mezcla.paso(0.0), Some([QUIETA; 2].map(|m| [0.0, m[1], 0.0, m[3]])));
    }

    #[test]
    fn la_opcion_baja_la_fuerza_y_gana_el_mas_fuerte() {
        let mano = [0.8, 100.0, 0.5, 200.0];
        assert!(segun_nivel(mano, 0)[0] < segun_nivel(mano, 1)[0]);
        assert_eq!(segun_nivel(mano, 2), mano);
        assert_eq!(juntar(mano, [0.9, 60.0, 0.1, 70.0]), [0.9, 60.0, 0.5, 200.0]);
        assert_eq!(juntar(QUIETA, QUIETA), QUIETA);
    }
}
