//! El brazo que se estira y se dobla en el codo para que la mano llegue a donde tiene que estar.
use super::{aplicar_a, arco, entera, ladeo_del_brazo, por, punto, traspuesta, Mat3, Vec3};
use std::time::{Duration, Instant};

/// Un brazo sin tocar, como lo pone el juego. Los largos salen de sus propios huesos.
#[derive(Clone, Copy, Debug)]
pub struct Brazo {
    /// Dónde está el hombro.
    pub hombro: Vec3,
    /// La rotación del brazo en el mundo, con el giro que ya lleve.
    pub superior: Mat3,
    /// Del hombro al codo, en los ejes del brazo.
    pub codo: Vec3,
    /// La rotación del antebrazo respecto del brazo.
    pub antebrazo: Mat3,
    /// Del codo a la mano, en los ejes del antebrazo.
    pub mano: Vec3,
}

/// Lo que hay que agregarle, cada giro en los ejes propios de su hueso.
#[derive(Clone, Copy, Debug)]
pub struct Estirado {
    pub superior: Mat3,
    pub antebrazo: Mat3,
    /// Lo que se corre el hombro, en el mundo: lo que el brazo derecho no alcanza.
    pub corrido: Vec3,
    /// Sobre qué eje dobla el codo, en los ejes del brazo: sirve para el cuadro que sigue.
    pub eje: Vec3,
}

/// Un brazo no se ve del todo recto ni del todo plegado.
const RECTO: f32 = 0.98;
const PLEGADO: f32 = 1.05;
/// Más que esto y se vería cortado en el hombro.
const HOMBRO: f32 = 14.0;

impl Brazo {
    /// Dónde está la mano si no se toca nada.
    pub fn lugar(&self) -> Vec3 {
        let hasta = aplicar_a(self.superior, self.a_la_mano(self.antebrazo));
        std::array::from_fn(|i| self.hombro[i] + hasta[i])
    }

    fn a_la_mano(&self, antebrazo: Mat3) -> Vec3 {
        let mano = aplicar_a(antebrazo, self.mano);
        std::array::from_fn(|i| self.codo[i] + mano[i])
    }

    /// Lleva la mano a `lugar`, o lo más cerca que llegue, ladeada sobre la línea del hombro a ella.
    /// `antes` es el eje del codo del cuadro anterior.
    pub fn estirar(&self, lugar: Vec3, ladeo: f32, antes: Option<Vec3>) -> Option<Estirado> {
        let largo = |v: Vec3| punto(v, v).sqrt();
        let hacia: Vec3 = std::array::from_fn(|i| lugar[i] - self.hombro[i]);
        let falta = largo(hacia);
        let (a, b) = (largo(self.codo), largo(self.mano));
        if ![falta, a, b].iter().all(|v| v.is_finite() && *v > 1e-3) {
            return None;
        }
        let distancia = falta.min((a + b) * RECTO).max((a - b).abs() * PLEGADO);
        // El codo se abre o se cierra en el plano en que ya estaba doblado.
        let al_hombro = self.codo.map(|v| -v / a);
        let a_la_mano = aplicar_a(self.antebrazo, self.mano).map(|v| v / b);
        let ahora = punto(al_hombro, a_la_mano).clamp(-1.0, 1.0).acos();
        let abierto = ((a * a + b * b - distancia * distancia) / (2.0 * a * b)).clamp(-1.0, 1.0).acos();
        let eje = eje_del_codo(al_hombro, a_la_mano, antes);
        let codo = ladeo_del_brazo(IGUAL, eje, abierto - ahora)?;
        let antebrazo = por(codo, self.antebrazo);
        // Después el brazo entero gira por el camino más corto hacia el lugar.
        let mano = self.a_la_mano(antebrazo);
        let giro = arco(mano, aplicar_a(traspuesta(self.superior), hacia))?;
        let ladeado = ladeo_del_brazo(IGUAL, mano, ladeo)?;
        let corrido = (falta - distancia).clamp(-HOMBRO, HOMBRO) / falta;
        Some(Estirado {
            superior: entera(por(giro, ladeado))?,
            antebrazo: entera(por(traspuesta(self.antebrazo), antebrazo))?,
            corrido: hacia.map(|v| v * corrido),
            eje,
        })
    }
}

const IGUAL: Mat3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

fn cruz(a: Vec3, b: Vec3) -> Vec3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// Con el brazo casi recto el eje no se distingue: sigue el de antes, así el codo no salta de lado.
fn eje_del_codo(al_hombro: Vec3, a_la_mano: Vec3, antes: Option<Vec3>) -> Vec3 {
    let eje = cruz(al_hombro, a_la_mano);
    let doblado = punto(eje, eje);
    if doblado > 0.01 {
        return eje;
    }
    if let Some(antes) = antes {
        return antes;
    }
    if doblado > 1e-4 {
        return eje;
    }
    let otro = if al_hombro[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] };
    cruz(al_hombro, otro)
}

/// Cuánto va la mano hacia lo agarrado, de 0 a 1: ni salta al agarrarlo ni al soltarlo.
#[derive(Clone, Copy, Debug, Default)]
pub struct Llegada {
    parte: f32,
    /// Dónde está, o estaba, lo agarrado: desde el ojo y en los ejes de la vista.
    lugar: Vec3,
    antes: Option<Instant>,
}

const LLEGA: Duration = Duration::from_millis(150);
/// Tras una pausa no se saltea el movimiento.
const CUADRO_LARGO: Duration = Duration::from_millis(50);
/// Sin un cuadro de la mano en este tiempo, el juego dejó de mover los brazos.
const OLVIDADA: Duration = Duration::from_millis(300);

impl Llegada {
    pub const NADA: Self = Self { parte: 0.0, lugar: [0.0; 3], antes: None };

    /// El lugar al que va la mano y cuánto del camino lleva, suave en las dos puntas. `lugar` es el de lo
    /// agarrado; al soltarlo la mano vuelve desde el último, y con `None` ya volvió.
    pub fn paso(&mut self, lugar: Option<Vec3>, ahora: Instant) -> Option<(Vec3, f32)> {
        let pasado = self.antes.map_or(Duration::ZERO, |antes| ahora.saturating_duration_since(antes));
        self.antes = Some(ahora);
        let cuanto = pasado.min(CUADRO_LARGO).as_secs_f32() / LLEGA.as_secs_f32();
        self.parte = (self.parte + if lugar.is_some() { cuanto } else { -cuanto }).clamp(0.0, 1.0);
        self.lugar = lugar.unwrap_or(self.lugar);
        let suave = self.parte * self.parte * (3.0 - 2.0 * self.parte);
        (lugar.is_some() || suave > 0.0).then_some((self.lugar, suave))
    }

    /// Si la mano está yendo, sosteniendo o volviendo.
    pub fn en_marcha(&self, ahora: Instant) -> bool {
        self.antes.is_some_and(|antes| ahora.saturating_duration_since(antes) < OLVIDADA)
    }
}

/// Lo más cerca del ojo que va la mano.
const DELANTE: f32 = 10.0;

/// Dónde poner la mano para que se vea sobre `lugar` (desde el ojo y en los ejes de la vista: a la derecha,
/// adelante y arriba), `antes` más cerca. Los brazos se dibujan con otro ángulo de cámara que el mundo: el mismo
/// punto no cae en el mismo lugar de la pantalla. `angulos`: el de los brazos y el del mundo, en grados.
pub fn sobre_lo_agarrado(lugar: Vec3, antes: f32, angulos: [f32; 2]) -> Option<Vec3> {
    let lejos = punto(lugar, lugar).sqrt();
    if !lejos.is_finite() || lejos < 1e-3 {
        return None;
    }
    let [brazos, mundo] = angulos.map(|grados| (grados.to_radians() / 2.0).tan());
    let parte = brazos / mundo;
    let sano = angulos.iter().all(|grados| (10.0..=170.0).contains(grados));
    let parte = if sano { parte } else { 1.0 };
    let cerca = ((lejos - antes) / lejos).max(0.0);
    let [x, y, z] = lugar.map(|v| v * cerca);
    Some([x * parte, y.max(DELANTE), z * parte])
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::rotacion;

    const AHI: Vec3 = [5.0, 60.0, -12.0];

    fn brazo() -> Brazo {
        Brazo {
            hombro: [-12.0, -4.0, -10.0],
            superior: rotacion([0.4, -0.3]),
            codo: [18.0, 0.0, 0.0],
            antebrazo: rotacion([1.1, 0.2]),
            mano: [16.0, 1.0, 0.0],
        }
    }

    /// Dónde queda la mano con lo agregado, como lo arma el juego: padre, local y giro propio.
    fn queda(b: &Brazo, e: &Estirado) -> Vec3 {
        let superior = por(b.superior, e.superior);
        let antebrazo = por(por(superior, b.antebrazo), e.antebrazo);
        let (codo, mano) = (aplicar_a(superior, b.codo), aplicar_a(antebrazo, b.mano));
        std::array::from_fn(|i| b.hombro[i] + e.corrido[i] + codo[i] + mano[i])
    }

    fn lejos(a: Vec3, b: Vec3) -> f32 {
        let d: Vec3 = std::array::from_fn(|i| a[i] - b[i]);
        punto(d, d).sqrt()
    }

    #[test]
    fn la_mano_llega_y_el_ladeo_no_la_mueve() {
        let b = brazo();
        for lugar in [[-6.0, 18.0, -8.0], [4.0, 22.0, 2.0], [-20.0, 10.0, -22.0]] {
            for ladeo in [0.0, 0.7, -1.2] {
                let e = b.estirar(lugar, ladeo, None).unwrap();
                assert!(lejos(queda(&b, &e), lugar) < 0.02, "{lugar:?} {:?}", queda(&b, &e));
                assert!(lejos(e.corrido, [0.0; 3]) < 0.01);
            }
        }
    }

    #[test]
    fn en_su_lugar_no_cambia_nada() {
        let b = brazo();
        let e = b.estirar(b.lugar(), 0.0, None).unwrap();
        for (fila, igual) in e.superior.iter().chain(&e.antebrazo).zip(IGUAL.iter().chain(&IGUAL)) {
            assert!(lejos(*fila, *igual) < 0.01, "{e:?}");
        }
    }

    #[test]
    fn lo_que_no_alcanza_lo_corre_el_hombro_con_tope() {
        let b = brazo();
        let hacia = |d: f32| -> Vec3 { [b.hombro[0], b.hombro[1] + d, b.hombro[2]] };
        let cerca = b.estirar(hacia(40.0), 0.0, None).unwrap();
        assert!(lejos(queda(&b, &cerca), hacia(40.0)) < 0.02);
        let lejano = b.estirar(hacia(200.0), 0.0, None).unwrap();
        assert!((lejos(lejano.corrido, [0.0; 3]) - HOMBRO).abs() < 0.01);
        assert!(queda(&b, &lejano)[1] > queda(&b, &cerca)[1]);
    }

    #[test]
    fn un_brazo_recto_o_sin_huesos_no_rompe_nada() {
        let recto = Brazo { antebrazo: IGUAL, mano: [16.0, 0.0, 0.0], ..brazo() };
        let lugar = [-6.0, 18.0, -8.0];
        let e = recto.estirar(lugar, 0.0, None).unwrap();
        assert!(lejos(queda(&recto, &e), lugar) < 0.02);
        assert!(Brazo { mano: [0.0; 3], ..brazo() }.estirar(lugar, 0.0, None).is_none());
        assert!(Brazo { superior: [[0.0; 3]; 3], ..brazo() }.estirar(lugar, 0.0, None).is_none());
        assert!(brazo().estirar([f32::NAN; 3], 0.0, None).is_none());
    }

    #[test]
    fn llega_de_a_poco_y_vuelve() {
        let (mut l, t) = (Llegada::NADA, Instant::now());
        let en = |ms: u64| t + Duration::from_millis(ms);
        assert_eq!(l.paso(Some(AHI), en(0)), Some((AHI, 0.0)));
        let medio = l.paso(Some(AHI), en(40)).unwrap().1;
        assert!(medio > 0.0 && medio < 0.5);
        // Un cuadro larguísimo cuenta como uno de 50 ms.
        assert!(l.paso(Some(AHI), en(5000)).unwrap().1 < 1.0);
        for i in 1..5 {
            l.paso(Some(AHI), en(5000 + 40 * i));
        }
        assert_eq!(l.paso(Some(AHI), en(5200)), Some((AHI, 1.0)));
        for i in 1..6 {
            l.paso(None, en(5200 + 40 * i));
        }
        assert_eq!(l.paso(None, en(5450)), None);
    }

    /// Al soltar, la mano vuelve desde donde estaba, sin saltar.
    #[test]
    fn al_soltar_vuelve_de_a_poco() {
        let inicio = Instant::now();
        let en = |ms| inicio + Duration::from_millis(ms);
        let mut l = Llegada::NADA;
        for i in 0..=5 {
            l.paso(Some(AHI), en(40 * i));
        }
        let (lugar, parte) = l.paso(None, en(210)).unwrap();
        assert_eq!(lugar, AHI);
        assert!(parte > 0.9 && parte < 1.0, "{parte}");
        assert!(l.en_marcha(en(400)) && !l.en_marcha(en(600)) && !Llegada::NADA.en_marcha(en(0)));
    }

    #[test]
    fn la_mano_se_ve_sobre_lo_agarrado() {
        let lugar = [20.0, 60.0, -25.0];
        let en_pantalla = |p: Vec3, grados: f32| {
            let t = (grados.to_radians() / 2.0).tan();
            [p[0] / (p[1] * t), p[2] / (p[1] * t)]
        };
        for (brazos, mundo) in [(55.0, 75.0), (75.0, 75.0), (90.0, 60.0)] {
            let mano = sobre_lo_agarrado(lugar, 8.0, [brazos, mundo]).unwrap();
            let (a, b) = (en_pantalla(mano, brazos), en_pantalla(lugar, mundo));
            assert!((a[0] - b[0]).abs() < 1e-4 && (a[1] - b[1]).abs() < 1e-4, "{a:?} {b:?}");
            assert!(mano[1] < lugar[1]);
        }
        // Un ángulo que no sirve no la mueve de costado, y nunca queda pegada al ojo ni detrás.
        let igual = sobre_lo_agarrado(lugar, 0.0, [0.0, f32::NAN]).unwrap();
        assert!(lejos(igual, lugar) < 1e-3);
        assert_eq!(sobre_lo_agarrado([3.0, -5.0, 0.0], 8.0, [55.0, 75.0]).unwrap()[1], DELANTE);
        assert!(sobre_lo_agarrado([f32::NAN; 3], 8.0, [55.0, 75.0]).is_none());
        assert!(sobre_lo_agarrado([0.0; 3], 8.0, [55.0, 75.0]).is_none());
    }

    /// Si la animación pasa por el brazo recto, el codo sigue doblando para el mismo lado.
    #[test]
    fn el_codo_no_cambia_de_lado_al_pasar_por_recto() {
        let doblado = |angulo: f32| Brazo { antebrazo: rotacion_en_z(angulo), ..recto_en_x() };
        let lugar = [20.0, 5.0, 0.0];
        let antes = doblado(0.3).estirar(lugar, 0.0, None).unwrap().eje;
        for angulo in [0.05, 0.0, -0.05] {
            let eje = doblado(angulo).estirar(lugar, 0.0, Some(antes)).unwrap().eje;
            assert!(punto(eje, antes) > 0.0, "{angulo}: {eje:?}");
        }
    }

    fn recto_en_x() -> Brazo {
        Brazo { hombro: [0.0; 3], superior: IGUAL, codo: [15.0, 0.0, 0.0], antebrazo: IGUAL, mano: [14.0, 0.0, 0.0] }
    }

    fn rotacion_en_z(angulo: f32) -> Mat3 {
        let (s, c) = angulo.sin_cos();
        [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]]
    }
}
