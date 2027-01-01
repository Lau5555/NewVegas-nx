//! Por dónde pasa la hoja de un arma de mano, y a quién toca en el camino.
//!
//! El brazo de primera persona no llega tan lejos como el golpe del juego. Por eso la hoja se estira
//! desde el ojo hasta el cuerpo, sin pasar del alcance del arma: recibe el golpe lo que la hoja tapa en
//! la pantalla. Todo se mide desde el ojo, así caminar no cuenta como mover el arma.
use super::Vec3;

/// Cuántos cuadros se recuerdan, y cuánto de antes y de después del golpe cuenta. El mando recién avisa
/// cuando la mano ya viene rápido: lo que recorrió hasta ahí también pega.
const CUADROS: usize = 10;
const ANTES_MS: f32 = 160.0;
const DESPUES_MS: f32 = 180.0;
/// En cuántas partes se mira el camino entre dos cuadros.
const PARTES: usize = 6;
/// Lo que se le perdona a la puntería, además del ancho del cuerpo.
const GROSOR: f32 = 10.0;
/// Lo menos que corre la punta para lastimar, en unidades del juego por segundo (70 son un metro).
const MINIMA: f32 = 90.0;
/// A cuántos puede tocar un golpe.
pub const TOCADOS: usize = 4;

/// Alguien a quien se le puede pegar: una columna desde los pies.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cuerpo {
    pub quien: u32,
    /// Desde el ojo del jugador.
    pub pies: Vec3,
    pub alto: f32,
    pub radio: f32,
}

impl Cuerpo {
    /// A partir de la esfera que lo encierra: lo que no es alto es ancho (una persona, un perro).
    pub fn nuevo(quien: u32, pies: Vec3, centro: Vec3, esfera: f32) -> Option<Self> {
        let medio = centro[2] - pies[2];
        if !(esfera.is_finite() && medio.is_finite()) || esfera < 5.0 {
            return None;
        }
        let medio = medio.clamp(8.0, esfera.max(8.0));
        let radio = (esfera * esfera - medio * medio).max(0.0).sqrt().clamp(18.0, 90.0);
        Some(Self { quien, pies, alto: medio * 2.0, radio })
    }
}

/// La hoja en un cuadro, desde el ojo.
#[derive(Clone, Copy, Debug, Default)]
struct Tramo {
    mango: Vec3,
    punta: Vec3,
    /// Hace cuánto fue, y cuánto pasó desde el anterior.
    hace: f32,
    ms: f32,
}

#[derive(Default)]
pub struct Hoja {
    camino: Vec<Tramo>,
    queda: f32,
    tocados: Vec<u32>,
}

impl Hoja {
    pub const QUIETA: Hoja = Hoja { camino: Vec::new(), queda: 0.0, tocados: Vec::new() };

    pub fn soltar(&mut self) {
        *self = Self::QUIETA;
    }

    /// La hoja de este cuadro. Con un salto de tiempo lo anterior no sirve.
    pub fn mover(&mut self, mango: Vec3, punta: Vec3, ms: f32) {
        if ms > ANTES_MS {
            self.camino.clear();
        }
        for t in &mut self.camino {
            t.hace += ms;
        }
        if self.camino.len() == CUADROS {
            self.camino.remove(0);
        }
        self.camino.push(Tramo { mango, punta, hace: 0.0, ms });
        self.queda -= ms;
    }

    /// Empieza un golpe: nadie fue tocado todavía.
    pub fn empezar(&mut self) {
        self.queda = DESPUES_MS;
        self.tocados.clear();
    }

    pub fn pegando(&self) -> bool {
        self.queda > 0.0
    }

    pub fn toco(&self) -> bool {
        !self.tocados.is_empty()
    }

    /// Los que toca por primera vez en este golpe, en orden. `empieza`: el cuadro en que el mando avisó,
    /// que mira también lo ya recorrido. `hasta`: a cuántos, en total.
    pub fn tocar(&mut self, cuerpos: &[Cuerpo], alcance: f32, empieza: bool, hasta: usize) -> Vec<u32> {
        let mut nuevos = Vec::new();
        let n = self.camino.len();
        let desde = if empieza { 1 } else { n.saturating_sub(1).max(1) };
        for i in desde..n {
            let (a, b) = (self.camino[i - 1], self.camino[i]);
            if b.hace > ANTES_MS {
                continue;
            }
            for c in cuerpos {
                if self.tocados.len() >= hasta.min(TOCADOS) {
                    return nuevos;
                }
                if !self.tocados.contains(&c.quien) && pasa(&a, &b, c, alcance) {
                    self.tocados.push(c.quien);
                    nuevos.push(c.quien);
                }
            }
        }
        // Una estocada no barre: alcanza con que la hoja apunte al cuerpo.
        let ultimo = if empieza { self.camino.last().copied() } else { None };
        if let Some(b) = ultimo {
            for c in cuerpos {
                if self.tocados.len() >= hasta.min(TOCADOS) {
                    break;
                }
                if !self.tocados.contains(&c.quien) && toca(b.mango, b.punta, c, alcance) {
                    self.tocados.push(c.quien);
                    nuevos.push(c.quien);
                }
            }
        }
        nuevos
    }
}

/// Si entre dos cuadros la hoja pasa por el cuerpo con la punta rápida.
fn pasa(a: &Tramo, b: &Tramo, c: &Cuerpo, alcance: f32) -> bool {
    let corrio = largo(resta(b.punta, a.punta)) * estirar(b.punta, c, alcance);
    b.ms > 0.0
        && corrio * 1000.0 / b.ms >= MINIMA
        && (0..=PARTES).any(|p| {
            let t = p as f32 / PARTES as f32;
            toca(entre(a.mango, b.mango, t), entre(a.punta, b.punta, t), c, alcance)
        })
}

/// Cuánto hay que alejar la hoja del ojo para que la punta llegue al cuerpo, o al alcance del arma.
fn estirar(punta: Vec3, c: &Cuerpo, alcance: f32) -> f32 {
    let lejos = c.pies[0].hypot(c.pies[1]).min(alcance + c.radio);
    (lejos / largo(punta).max(1.0)).max(1.0)
}

fn toca(mango: Vec3, punta: Vec3, c: &Cuerpo, alcance: f32) -> bool {
    if c.pies[0].hypot(c.pies[1]) - c.radio > alcance {
        return false;
    }
    let k = estirar(punta, c, alcance);
    // Desde el antebrazo: a alguien pegado al jugador la hoja lo pasa.
    let [de, a] = [mango.map(|v| v * 0.5), punta.map(|v| v * k)];
    let cabeza = [c.pies[0], c.pies[1], c.pies[2] + c.alto];
    entre_segmentos(de, a, c.pies, cabeza) <= c.radio + GROSOR
}

/// Lo más cerca que pasan dos segmentos.
fn entre_segmentos(p: Vec3, q: Vec3, r: Vec3, s: Vec3) -> f32 {
    let (d, f, w) = (resta(q, p), resta(s, r), resta(p, r));
    let (a, e) = (punto(d, d).max(1e-6), punto(f, f).max(1e-6));
    let (b, c, g) = (punto(d, f), punto(d, w), punto(f, w));
    let junto = a * e - b * b;
    let u = if junto > 1e-6 { ((b * g - c * e) / junto).clamp(0.0, 1.0) } else { 0.0 };
    let v = ((b * u + g) / e).clamp(0.0, 1.0);
    let u = ((b * v - c) / a).clamp(0.0, 1.0);
    largo(std::array::from_fn(|i| w[i] + d[i] * u - f[i] * v))
}

fn punto(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn largo(a: Vec3) -> f32 {
    punto(a, a).sqrt()
}
fn resta(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] - b[i])
}
fn entre(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Una persona a `lejos` y a `grados` hacia la derecha, con el ojo del jugador a 110 del piso.
    fn persona(quien: u32, lejos: f32, grados: f32) -> Cuerpo {
        let g = grados.to_radians();
        let pies = [lejos * g.sin(), lejos * g.cos(), -110.0];
        Cuerpo::nuevo(quien, pies, [pies[0], pies[1], -46.0], 70.0).unwrap()
    }

    fn hacia(grados: f32, lejos: f32) -> Vec3 {
        let g = grados.to_radians();
        [lejos * g.sin(), lejos * g.cos(), -15.0]
    }

    /// De lado a lado en `cuadros` de 33 ms; el mando avisa en el del medio.
    fn barrer(h: &mut Hoja, de: f32, a: f32, cuadros: usize, cuerpos: &[Cuerpo], hasta: usize) -> Vec<u32> {
        let mut todos = Vec::new();
        for i in 0..=cuadros {
            let g = de + (a - de) * i as f32 / cuadros as f32;
            h.mover(hacia(g, 30.0), hacia(g, 75.0), 33.0);
            let empieza = i == cuadros / 2;
            if empieza {
                h.empezar();
            }
            if h.pegando() {
                todos.extend(h.tocar(cuerpos, 100.0, empieza, hasta));
            }
        }
        todos
    }

    #[test]
    fn un_barrido_pega_a_todos_los_que_cruza_una_vez_y_en_orden() {
        let gente = [persona(1, 90.0, 35.0), persona(2, 90.0, 0.0), persona(3, 90.0, -35.0)];
        let mut h = Hoja::QUIETA;
        assert_eq!(barrer(&mut h, -60.0, 60.0, 6, &gente, TOCADOS), [3, 2, 1]);
        h.soltar();
        assert_eq!(barrer(&mut h, -60.0, 60.0, 6, &gente, 1), [3], "sin atravesar se queda en el primero");
    }

    #[test]
    fn no_pega_a_quien_la_hoja_no_cruza_ni_al_que_esta_lejos() {
        let gente = [persona(1, 90.0, 80.0), persona(2, 180.0, 0.0), persona(3, 90.0, 180.0)];
        assert!(barrer(&mut Hoja::default(), -30.0, 30.0, 4, &gente, TOCADOS).is_empty());
    }

    #[test]
    fn un_barrido_de_un_solo_cuadro_no_saltea_a_nadie() {
        let mut h = Hoja::QUIETA;
        h.mover(hacia(-50.0, 30.0), hacia(-50.0, 75.0), 33.0);
        h.mover(hacia(50.0, 30.0), hacia(50.0, 75.0), 33.0);
        h.empezar();
        assert_eq!(h.tocar(&[persona(7, 80.0, 0.0)], 100.0, true, TOCADOS), [7]);
    }

    #[test]
    fn apoyarla_despacio_no_lastima_y_una_estocada_si() {
        let uno = [persona(5, 90.0, 0.0)];
        let mut h = Hoja::QUIETA;
        h.mover(hacia(-40.0, 30.0), hacia(-40.0, 75.0), 33.0);
        h.empezar();
        for i in 1..5 {
            let g = -40.0 + i as f32;
            h.mover(hacia(g, 30.0), hacia(g, 75.0), 33.0);
            assert!(h.tocar(&uno, 100.0, i == 1, TOCADOS).is_empty());
        }
        h.soltar();
        h.mover(hacia(0.0, 30.0), hacia(0.0, 75.0), 33.0);
        h.empezar();
        assert_eq!(h.tocar(&uno, 100.0, true, TOCADOS), [5]);
    }

    #[test]
    fn una_criatura_baja_recibe_si_la_hoja_baja() {
        let pies = [0.0, 80.0, -110.0];
        let bicho = [Cuerpo::nuevo(9, pies, [0.0, 80.0, -95.0], 35.0).unwrap()];
        assert!(barrer(&mut Hoja::default(), -50.0, 50.0, 6, &bicho, TOCADOS).is_empty(), "pasa por arriba");
        let mut h = Hoja::QUIETA;
        h.mover([-25.0, 25.0, -20.0], [-50.0, 50.0, -60.0], 33.0);
        h.mover([25.0, 25.0, -20.0], [50.0, 50.0, -60.0], 33.0);
        h.empezar();
        assert_eq!(h.tocar(&bicho, 100.0, true, TOCADOS), [9]);
    }
}
