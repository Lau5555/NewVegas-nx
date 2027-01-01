//! El saqueo rápido: mirar un contenedor o un cuerpo muestra al lado lo que tiene, y se saca sin abrir su menú
//! ni frenar el juego. Acá van la elección, los botones y el texto; lo que toca el juego está en
//! `engine-typed/src/ai/botin.rs` y el dibujo en `d3d9-wgpu`. La idea es la de QuickLootEE (MIT) y QuickLoot IE
//! (GPL-3.0); el código es propio.
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Cuántas filas se ven a la vez y cuántas letras entran de cada nombre.
const FILAS: usize = 6;
const LETRAS: usize = 30;
/// Cuánto hay que mantener el botón para sacar todo.
const MANTENER: f32 = 0.5;
/// La cruceta mantenida repite: la primera vez tarda más.
const REPITE: f32 = 0.35;
const SIGUE: f32 = 0.11;
/// Lo publicado más viejo que esto es de una partida que ya no corre (menú, carga).
const VIGENCIA: Duration = Duration::from_millis(300);

/// Los botones de la cruceta, como los da el mando.
pub const ARRIBA: u32 = 1;
pub const ABAJO: u32 = 2;
pub const DERECHA: u32 = 8;

/// Las marcas de línea del panel de `d3d9-wgpu`.
const TITULO: char = '\u{1}';
const PIE: char = '\u{3}';

#[derive(Clone, Debug, PartialEq)]
pub struct Fila {
    pub ficha: u32,
    pub nombre: String,
    pub cantidad: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Orden {
    Nada,
    Todo,
    /// Abrir el menú completo del juego.
    Abrir,
}

/// Las palabras del pie, en el idioma del juego.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rotulos {
    pub sacar: &'static str,
    pub robar: &'static str,
    /// Mantener para sacar todo.
    pub todo: &'static str,
    /// Cruceta derecha: el menú completo.
    pub abrir: &'static str,
    /// En lugar de las filas, cuando no hay nada.
    pub vacio: &'static str,
}

static ROTULOS: Mutex<Rotulos> = Mutex::new(Rotulos {
    sacar: "Take",
    robar: "Steal",
    todo: "(hold) All",
    abrir: "Right: Open",
    vacio: "Empty",
});
static ACTUAL: Mutex<Option<(Instant, Arc<str>)>> = Mutex::new(None);
static TAPADOS: AtomicU32 = AtomicU32::new(0);
static TAPADO: Mutex<Option<Instant>> = Mutex::new(None);

pub fn rotular(r: Rotulos) {
    *ROTULOS.lock().unwrap_or_else(PoisonError::into_inner) = r;
}

pub fn rotulos() -> Rotulos {
    *ROTULOS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// El texto que se dibuja; `None`, nada.
pub fn publicar(texto: Option<String>) {
    *ACTUAL.lock().unwrap_or_else(PoisonError::into_inner) = texto.map(|t| (Instant::now(), t.into()));
}

pub fn actual() -> Option<Arc<str>> {
    let guarda = ACTUAL.lock().unwrap_or_else(PoisonError::into_inner);
    let (cuando, texto) = guarda.as_ref()?;
    (cuando.elapsed() < VIGENCIA).then(|| texto.clone())
}

/// Los botones que mientras se ve la lista son de ella, y no del juego.
pub fn tapar(mascara: u32) {
    if mascara == 0 && TAPADOS.load(Relaxed) == 0 {
        return;
    }
    *TAPADO.lock().unwrap_or_else(PoisonError::into_inner) = Some(Instant::now());
    TAPADOS.store(mascara, Relaxed);
}

pub fn tapados() -> u32 {
    let mascara = TAPADOS.load(Relaxed);
    if mascara == 0 {
        return 0;
    }
    let cuando = *TAPADO.lock().unwrap_or_else(PoisonError::into_inner);
    if cuando.is_some_and(|c| c.elapsed() < VIGENCIA) { mascara } else { 0 }
}

/// Lo que se tapa en este cuadro: con la lista a la vista, `suyos`; y siempre los que ya eran de ella y siguen
/// apretados, hasta que se suelten (mantener «todo» vacía la lista y no tiene que guardar el arma).
pub fn tapa(se_ve: bool, suyos: u32, antes: u32, apretados: u32) -> u32 {
    (if se_ve { suyos } else { 0 }) | (antes & apretados)
}

/// El nombre en la Switch de un botón del mando del juego, que los ubica como los de Xbox.
pub fn boton(mascara: u32) -> &'static str {
    match mascara {
        0x1000 => "B",
        0x2000 => "A",
        0x4000 => "Y",
        0x8000 => "X",
        0x100 => "L",
        0x200 => "R",
        0x10 => "+",
        0x20 => "-",
        0x40 => "L3",
        0x80 => "R3",
        _ => "?",
    }
}

/// Cómo está un contenedor, como lo dice el juego (`BGSOpenCloseForm::GetOpenState`).
pub const ABIERTA: u32 = 1;
pub const ABRIENDO: u32 = 2;
pub const CERRADA: u32 = 3;

/// Lo que pasó al terminar de abrirse una tapa.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Termino {
    /// La abrió el saqueo rápido: no va el menú del juego.
    pub es_nuestra: bool,
    /// Ya no se la mira: se cierra enseguida.
    pub cerrar: bool,
}

/// El contenedor que abrió el saqueo rápido, por su identificador: queda abierto hasta que se lo deja de mirar.
#[derive(Debug, Default)]
pub struct Tapa {
    cual: u32,
    cerrar: bool,
}

impl Tapa {
    pub const fn ninguna() -> Self {
        Self { cual: 0, cerrar: false }
    }

    pub fn cual(&self) -> u32 {
        self.cual
    }

    pub fn abrir(&mut self, cual: u32) {
        *self = Self { cual, cerrar: false };
    }

    pub fn soltar(&mut self) {
        *self = Self::ninguna();
    }

    /// Un cuadro mirando `mira` con la tapa en `estado`: la que hay que cerrar ahora.
    pub fn irse(&mut self, mira: u32, estado: u32) -> Option<u32> {
        if self.cual == 0 {
            return None;
        }
        self.cerrar = mira != self.cual;
        if !self.cerrar || estado == ABRIENDO {
            return None;
        }
        let cual = self.cual;
        self.soltar();
        (estado == ABIERTA).then_some(cual)
    }

    pub fn termino(&mut self, cual: u32) -> Termino {
        let es_nuestra = cual != 0 && cual == self.cual;
        let cerrar = es_nuestra && self.cerrar;
        if cerrar {
            self.soltar();
        }
        Termino { es_nuestra, cerrar }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lista {
    /// Lo que se mira, y de dónde se saca: un montón de ceniza guarda lo del cuerpo.
    pub clave: u32,
    pub de: u32,
    pub titulo: String,
    pub robo: bool,
    pub filas: Vec<Fila>,
    elegida: usize,
    /// Los botones del cuadro anterior.
    antes: u32,
    /// Lo que falta para que la cruceta repita y lo que lleva apretado el de sacar todo.
    repite: f32,
    lleva: f32,
}

impl Lista {
    /// `apretados`: los botones que ya venían apretados, que no cuentan hasta soltarse.
    pub fn nueva(clave: u32, de: u32, titulo: String, robo: bool, filas: Vec<Fila>, apretados: u32) -> Self {
        // Lo apretado de antes no llega nunca a «todo».
        let lleva = f32::NEG_INFINITY;
        Self { clave, de, titulo, robo, filas, elegida: 0, antes: apretados, repite: REPITE, lleva }
    }

    /// Lo que hay ahora, con la elección donde estaba.
    pub fn cambiar(&mut self, filas: Vec<Fila>) {
        let ficha = self.elegida();
        self.filas = filas;
        let misma = self.filas.iter().position(|f| Some(f.ficha) == ficha);
        self.elegida = misma.unwrap_or(self.elegida).min(self.filas.len().saturating_sub(1));
    }

    pub fn elegida(&self) -> Option<u32> {
        self.filas.get(self.elegida).map(|f| f.ficha)
    }

    /// Un cuadro con la lista a la vista. `todo`: el botón que se mantiene para sacar todo.
    pub fn cuadro(&mut self, botones: u32, todo: u32, delta: f32) -> Orden {
        let nuevos = botones & !self.antes;
        let paso = match botones & (ARRIBA | ABAJO) {
            ARRIBA => -1,
            ABAJO => 1,
            _ => 0,
        };
        if paso != 0 && nuevos & (ARRIBA | ABAJO) != 0 {
            self.mover(paso);
            self.repite = REPITE;
        } else if paso != 0 {
            self.repite -= delta;
            if self.repite <= 0.0 {
                self.mover(paso);
                self.repite = SIGUE;
            }
        }
        let antes = self.lleva;
        if botones & todo == 0 {
            self.lleva = 0.0;
        } else {
            self.lleva += delta;
        }
        self.antes = botones;
        if antes < MANTENER && self.lleva >= MANTENER && !self.filas.is_empty() {
            Orden::Todo
        } else if nuevos & DERECHA != 0 {
            Orden::Abrir
        } else {
            Orden::Nada
        }
    }

    /// De la última se pasa a la primera, y al revés.
    fn mover(&mut self, paso: i32) {
        let n = self.filas.len() as i32;
        if n > 0 {
            self.elegida = (self.elegida as i32 + paso).rem_euclid(n) as usize;
        }
    }

    /// El panel: `activar` y `todo` son los botones, para el pie.
    pub fn texto(&self, r: Rotulos, activar: u32, todo: u32) -> String {
        let n = self.filas.len();
        let desde = self.elegida.saturating_sub(FILAS / 2).min(n.saturating_sub(FILAS));
        let mut t = format!("{TITULO}{}", corto(&self.titulo));
        if n > FILAS {
            t += &format!("  {}/{n}", self.elegida + 1);
        }
        for (i, f) in self.filas.iter().enumerate().skip(desde).take(FILAS) {
            t += if i == self.elegida { "\n> " } else { "\n  " };
            t += &corto(&f.nombre);
            if f.cantidad > 1 {
                t += &format!(" ({})", f.cantidad);
            }
        }
        if n == 0 {
            t += &format!("\n  {}\n{PIE}{}", r.vacio, r.abrir);
            return t;
        }
        let sacar = if self.robo { r.robar } else { r.sacar };
        t += &format!("\n{PIE}{} {sacar}  {} {}\n{PIE}{}", boton(activar), boton(todo), r.todo, r.abrir);
        t
    }
}

/// Un texto del juego (Windows-1252) listo para dibujar.
pub fn leido(bytes: &[u8]) -> String {
    let letra = |&b: &u8| match b {
        0x91 | 0x92 => '\'',
        0x93 | 0x94 => '"',
        0x96 | 0x97 => '-',
        0..=0x1f | 0x7f..=0xa0 => ' ',
        _ => char::from(b),
    };
    bytes.iter().map(letra).collect::<String>().trim().to_owned()
}

fn corto(s: &str) -> String {
    if s.chars().count() <= LETRAS {
        return s.to_owned();
    }
    let mut c: String = s.chars().take(LETRAS - 2).collect();
    c.truncate(c.trim_end().len());
    c + ".."
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const TODO: u32 = 0x4000;

    fn lista(n: u32) -> Lista {
        let filas = (0..n).map(|i| Fila { ficha: i + 1, nombre: format!("Cosa {i}"), cantidad: i as i32 + 1 });
        Lista::nueva(9, 9, "Nevera".into(), false, filas.collect(), 0)
    }

    #[test]
    fn la_cruceta_elige_da_la_vuelta_y_repite() {
        let mut l = lista(3);
        l.cuadro(ABAJO, TODO, 0.03);
        assert_eq!(l.elegida(), Some(2));
        l.cuadro(ABAJO, TODO, 0.03);
        assert_eq!(l.elegida(), Some(2), "un toque es un paso");
        for _ in 0..12 {
            l.cuadro(ABAJO, TODO, 0.03);
        }
        assert_eq!(l.elegida(), Some(3), "mantenida, repite");
        l.cuadro(0, TODO, 0.03);
        l.cuadro(ABAJO, TODO, 0.03);
        assert_eq!(l.elegida(), Some(1));
        l.cuadro(0, TODO, 0.03);
        l.cuadro(ARRIBA, TODO, 0.03);
        assert_eq!(l.elegida(), Some(3));
    }

    #[test]
    fn todo_pide_mantener_una_vez_y_abrir_un_toque() {
        let mut l = lista(2);
        let ordenes = |l: &mut Lista, n: usize| (0..n).filter(|_| l.cuadro(TODO, TODO, 0.05) == Orden::Todo).count();
        assert_eq!(ordenes(&mut l, 8), 0);
        assert_eq!(l.cuadro(0, TODO, 0.05), Orden::Nada, "un toque no saca nada");
        assert_eq!(ordenes(&mut l, 60), 1);
        assert_eq!(l.cuadro(DERECHA, TODO, 0.05), Orden::Abrir);
        assert_eq!(l.cuadro(DERECHA, TODO, 0.05), Orden::Nada);
        // Lo que ya venía apretado al aparecer la lista no cuenta.
        let mut l = Lista::nueva(1, 1, String::new(), false, lista(2).filas, TODO | DERECHA);
        assert!((0..60).all(|_| l.cuadro(TODO | DERECHA, TODO, 0.05) == Orden::Nada));
        l.cuadro(0, TODO, 0.05);
        assert_eq!(ordenes(&mut l, 60), 1);
    }

    #[test]
    fn al_sacar_la_eleccion_queda_en_su_lugar() {
        let mut l = lista(4);
        l.elegida = 2;
        let mut f = l.filas.clone();
        f.remove(0);
        l.cambiar(f.clone());
        assert_eq!((l.elegida, l.elegida()), (1, Some(3)), "sigue a lo elegido");
        f.remove(1);
        l.cambiar(f.clone());
        assert_eq!(l.elegida(), Some(4), "si se sacó, la que ocupa su lugar");
        l.cambiar(Vec::new());
        assert_eq!(l.elegida(), None);
        assert_eq!(l.cuadro(ABAJO, TODO, 0.05), Orden::Nada);
    }

    #[test]
    fn el_texto_marca_lo_elegido_y_no_pasa_de_la_ventana() {
        let mut l = lista(14);
        l.elegida = 12;
        let t = l.texto(rotulos(), 0x1000, TODO);
        let lineas: Vec<&str> = t.split('\n').collect();
        assert_eq!(lineas[0], "\u{1}Nevera  13/14");
        assert_eq!(lineas.len(), 1 + FILAS + 2);
        assert_eq!(lineas.iter().filter(|l| l.starts_with('>')).copied().collect::<Vec<_>>(), ["> Cosa 12 (13)"]);
        assert_eq!(lineas[7], "\u{3}B Take  Y (hold) All");
        let mut l = lista(1);
        l.robo = true;
        l.filas[0].nombre = "x".repeat(50);
        let t = l.texto(rotulos(), 0x1000, TODO);
        assert!(t.contains("Steal") && t.split('\n').all(|l| l.chars().count() <= LETRAS + 12));
        assert!(!t.contains("1/1"));
    }

    #[test]
    fn lo_apretado_sigue_tapado_hasta_soltarse() {
        let suyos = ARRIBA | ABAJO | DERECHA | TODO;
        let t = tapa(true, suyos, 0, 0);
        assert_eq!(t, suyos);
        let t = tapa(false, suyos, t, TODO | 0x1000);
        assert_eq!(t, TODO);
        assert_eq!(tapa(false, suyos, t, 0), 0);
        let vacia = tapa(true, DERECHA, suyos, TODO | 0x1000);
        assert_eq!(vacia, DERECHA | TODO, "vaciada con el botón todavía apretado");
        assert_eq!(tapa(true, DERECHA, vacia, 0), DERECHA);
        assert_eq!(tapa(false, suyos, 0, TODO), 0, "sin lista no se tapa nada");
        tapar(TODO);
        assert_eq!(tapados(), TODO);
        tapar(0);
        assert_eq!(tapados(), 0);
    }

    #[test]
    fn los_textos_del_juego_se_leen_en_su_codificacion() {
        assert_eq!(leido(b"Ca\xf1\xf3n \x93A\x94 d\x92or "), "Cañón \"A\" d'or");
        assert_eq!(leido(b"\x01 "), "");
    }

    #[test]
    fn lo_vacio_se_ve_y_solo_ofrece_abrir() {
        let mut l = Lista::nueva(1, 1, "Caja".into(), false, Vec::new(), 0);
        let t = l.texto(rotulos(), 0x1000, TODO);
        assert_eq!(t.lines().count(), 3);
        assert!(t.contains(rotulos().vacio) && t.contains(rotulos().abrir) && !t.contains(rotulos().sacar));
        assert_eq!(l.elegida(), None);
        l.cuadro(0, TODO, 0.01);
        assert_eq!(l.cuadro(TODO, TODO, 1.0), Orden::Nada);
        assert_eq!(l.cuadro(ABAJO, TODO, 0.01), Orden::Nada);
        assert_eq!(l.cuadro(DERECHA, TODO, 0.01), Orden::Abrir);
    }

    #[test]
    fn la_tapa_se_cierra_al_irse_aunque_se_este_abriendo() {
        let mut t = Tapa::default();
        assert!(!t.termino(7).es_nuestra);
        t.abrir(7);
        assert_eq!(t.irse(7, ABIERTA), None);
        assert_eq!(t.termino(7), Termino { es_nuestra: true, cerrar: false });
        assert_eq!(t.irse(0, ABIERTA), Some(7));
        assert!(!t.termino(7).es_nuestra);
        t.abrir(7);
        assert_eq!(t.irse(9, ABRIENDO), None);
        assert!(!t.termino(8).es_nuestra);
        assert_eq!(t.termino(7), Termino { es_nuestra: true, cerrar: true });
        assert_eq!(t.cual(), 0);
        t.abrir(7);
        t.irse(0, ABRIENDO);
        t.irse(7, ABRIENDO);
        assert!(!t.termino(7).cerrar);
        t.abrir(7);
        t.soltar();
        assert!(!t.termino(7).es_nuestra);
    }
}
