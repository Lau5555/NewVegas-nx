//! `NVSW_RASTRO_SUELO=1`: para la mancha gris del suelo. Anota cuándo carga y se suelta cada celda, cuándo cambia su
//! `bDisplayHighDetail` (lo que contesta `CELL_ALL_3D_FADING_IN`), cuándo se oculta o vuelve su trozo de objetos y de
//! agua lejanos, y qué rectángulo de celdas deja sin suelo lejano el juego (`HighDetailRange`).
//!
//! Sólo lee la memoria del juego. Guarda cambios, no estados repetidos, en un texto en memoria; el hilo del latido lo
//! escribe junto, con [`sacar`]. Apagado, cada punto cuesta mirar una marca.

use std::fmt::Write;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::Engine;

/// Lo que entra entre dos latidos (5 s) y en toda la corrida (`log.txt` corta en 1 MiB). Lo que no entra se cuenta.
const TOPE_LATIDO: usize = 32 * 1024;
const TOPE_CORRIDA: usize = 256 * 1024;
/// Las celdas que nombra cada lista de una línea; las demás se cuentan.
const CELDAS: u32 = 16;

/// Una celda mide 4096 unidades.
const LADO: f32 = 4096.0;
/// `HighDetailRange`: centro x, centro y, medio ancho y medio alto.
const RECTANGULO: u32 = 0x011f_95f4;

/// `TESObjectCELL`.
const MARCAS: u32 = 0x24;
const INTERIOR: u8 = 1;
const ESTADO: u32 = 0x26;
const DATOS: u32 = 0x48;
const SUELO: u32 = 0x4c;
const DETALLE: u32 = 0xd0;

/// `BSSegmentedTriShape` y sus trozos.
const TROZOS: u32 = 0xc4;
const CUANTOS: u32 = 0xc8;
const TROZO: u32 = 0x14;
const TROZO_TRIANGULOS: u32 = 4;
const TROZO_VISIBLE: u32 = 8;

/// Si la corrida pidió el rastro.
pub fn encendido() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("NVSW_RASTRO_SUELO").is_ok_and(|v| v.trim() == "1"))
}

struct Rastro {
    desde: Instant,
    texto: String,
    escrito: usize,
    perdidos: u32,
    rectangulo: Option<[f32; 4]>,
}

impl Rastro {
    fn nuevo() -> Self {
        Self {
            desde: Instant::now(),
            texto: String::new(),
            escrito: 0,
            perdidos: 0,
            rectangulo: None,
        }
    }

    fn anotar(&mut self, linea: &str) {
        let mas = linea.len() + 12;
        if self.texto.len() + mas > TOPE_LATIDO
            || self.escrito + self.texto.len() + mas > TOPE_CORRIDA
        {
            self.perdidos = self.perdidos.saturating_add(1);
            return;
        }
        let ms = self.desde.elapsed().as_millis();
        let _ = write!(self.texto, "\n{ms} {linea}");
    }

    fn sacar(&mut self) -> Option<String> {
        if self.texto.is_empty() && self.perdidos == 0 {
            return None;
        }
        let texto = std::mem::take(&mut self.texto);
        let perdidos = std::mem::take(&mut self.perdidos);
        // Con el tope de la corrida lleno no queda nada que decir: un aviso y silencio.
        if texto.is_empty() && self.escrito >= TOPE_CORRIDA {
            return None;
        }
        let ms = self.desde.elapsed().as_millis();
        let hora = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() % 86_400);
        let (h, m, s) = (hora / 3600, hora / 60 % 60, hora % 60);
        let mut todo = format!("[suelo] a los {ms} ms, {h:02}:{m:02}:{s:02} UTC");
        if perdidos != 0 {
            let _ = write!(todo, ", {perdidos} líneas perdidas: no entraban");
        }
        self.escrito += texto.len();
        if perdidos != 0 && self.escrito + 256 > TOPE_CORRIDA {
            self.escrito = TOPE_CORRIDA;
        }
        todo.push_str(&texto);
        Some(todo)
    }
}

fn con<R>(f: impl FnOnce(&mut Rastro) -> R) -> R {
    static RASTRO: OnceLock<Mutex<Rastro>> = OnceLock::new();
    let rastro = RASTRO.get_or_init(|| Mutex::new(Rastro::nuevo()));
    f(&mut rastro.lock().unwrap_or_else(PoisonError::into_inner))
}

/// Lo anotado desde la última vez, en un solo texto. Lo llama el hilo del latido.
pub fn sacar() -> Option<String> {
    if !encendido() {
        return None;
    }
    con(Rastro::sacar)
}

/// Las coordenadas de una celda exterior con sus datos puestos.
fn lugar(e: &Engine, celda: u32) -> Option<(i32, i32)> {
    if celda == 0 || e.mem.u8(celda.wrapping_add(MARCAS)) & INTERIOR != 0 {
        return None;
    }
    let datos = e.mem.u32(celda.wrapping_add(DATOS));
    (datos != 0).then(|| (e.mem.i32(datos), e.mem.i32(datos.wrapping_add(4))))
}

fn rectangulo_de(e: &Engine) -> [f32; 4] {
    [0, 4, 8, 12].map(|mas| e.mem.f32(RECTANGULO + mas))
}

/// Si el rectángulo le saca el suelo lejano al centro de la celda.
#[allow(clippy::cast_precision_loss)]
fn tapada([cx, cy, ancho, alto]: [f32; 4], (x, y): (i32, i32)) -> bool {
    let centro = |c: i32| (c as f32 + 0.5) * LADO;
    (centro(x) - cx).abs() < ancho && (centro(y) - cy).abs() < alto
}

fn si(v: bool) -> &'static str {
    if v {
        "si"
    } else {
        "no"
    }
}

fn linea_estado(e: &Engine, celda: u32, nuevo: u8) -> Option<String> {
    // Por debajo de 2 la celda se está armando o borrando: sus punteros pueden no valer.
    if nuevo < 2 {
        return None;
    }
    let viejo = e.mem.u8(celda.wrapping_add(ESTADO));
    if viejo == nuevo {
        return None;
    }
    let (x, y) = lugar(e, celda)?;
    let suelo = e.mem.u32(celda.wrapping_add(SUELO)) != 0;
    let detalle = e.mem.u8(celda.wrapping_add(DETALLE));
    let tapada = tapada(rectangulo_de(e), (x, y));
    Some(format!(
        "celda ({x},{y}) estado {viejo}>{nuevo} suelo {} detalle {detalle} lejano-tapado {}",
        si(suelo),
        si(tapada)
    ))
}

/// La celda va a pasar a `nuevo` (5 y 6: cargada). Se llama antes de escribirlo.
pub fn estado(e: &Engine, celda: u32, nuevo: u8) {
    if encendido() {
        if let Some(linea) = linea_estado(e, celda, nuevo) {
            con(|r| r.anotar(&linea));
        }
    }
}

fn linea_detalle(e: &Engine, celda: u32, nuevo: bool) -> Option<String> {
    let viejo = e.mem.u8(celda.wrapping_add(DETALLE)) != 0;
    if viejo == nuevo {
        return None;
    }
    let (x, y) = lugar(e, celda)?;
    let estado = e.mem.u8(celda.wrapping_add(ESTADO));
    let nuevo = u8::from(nuevo);
    Some(format!("celda ({x},{y}) detalle {nuevo} estado {estado}"))
}

/// `bDisplayHighDetail` va a pasar a `nuevo`. Se llama antes de escribirlo.
pub fn detalle(e: &Engine, celda: u32, nuevo: bool) {
    if encendido() {
        if let Some(linea) = linea_detalle(e, celda, nuevo) {
            con(|r| r.anotar(&linea));
        }
    }
}

#[allow(clippy::cast_possible_truncation)]
fn linea_rectangulo([cx, cy, ancho, alto]: [f32; 4]) -> String {
    let celda = |v: f32| (v / LADO).round() as i32;
    format!(
        "rectangulo sin suelo lejano: x {}..{} y {}..{}",
        celda(cx - ancho),
        celda(cx + ancho) - 1,
        celda(cy - alto),
        celda(cy + alto) - 1
    )
}

/// El juego acaba de publicar el rectángulo; se anota si cambió.
pub fn rectangulo(e: &Engine) {
    if encendido() {
        let ahora = rectangulo_de(e);
        con(|r| {
            if r.rectangulo != Some(ahora) {
                r.rectangulo = Some(ahora);
                r.anotar(&linea_rectangulo(ahora));
            }
        });
    }
}

/// El trozo `indice` de una malla: `None` si no tiene triángulos; si no, si está a la vista.
fn trozo(e: &Engine, malla: u32, indice: u32) -> Option<bool> {
    let trozos = e.mem.u32(malla.wrapping_add(TROZOS));
    if trozos == 0 {
        return None;
    }
    let este = trozos.wrapping_add(indice.wrapping_mul(TROZO));
    (e.mem.u32(este.wrapping_add(TROZO_TRIANGULOS)) != 0)
        .then(|| e.mem.u8(este.wrapping_add(TROZO_VISIBLE)) != 0)
}

/// Lo que cambia en una pasada de `update_segments`: una línea, si cambió algo.
#[derive(Debug, Default)]
pub struct Pasada {
    ocultos: (String, u32),
    vueltos: (String, u32),
}

impl Pasada {
    /// `None` con el rastro apagado.
    pub fn empezar() -> Option<Self> {
        encendido().then(Self::default)
    }

    /// El trozo `indice`, de la celda `lugar`, va a quedar oculto o a la vista. Se llama antes de escribirlo.
    pub fn trozo(
        &mut self,
        e: &Engine,
        (malla, indice): (u32, u32),
        lugar: (i32, i32),
        celda: u32,
        ocultar: bool,
    ) {
        if trozo(e, malla, indice) != Some(ocultar) {
            return;
        }
        let (lista, cuantos) = if ocultar {
            &mut self.ocultos
        } else {
            &mut self.vueltos
        };
        *cuantos += 1;
        if *cuantos > CELDAS {
            return;
        }
        let _ = write!(lista, " ({},{})", lugar.0, lugar.1);
        if !ocultar {
            // Por qué vuelve: la celda ya no está, o está sin cargar o sin detalle.
            if celda == 0 {
                lista.push_str("sin-celda");
            } else {
                let estado = e.mem.u8(celda.wrapping_add(ESTADO));
                let detalle = e.mem.u8(celda.wrapping_add(DETALLE));
                let _ = write!(lista, "e{estado}d{detalle}");
            }
        }
    }

    fn linea(&self, agua: bool, nivel: u32, base: (i32, i32)) -> Option<String> {
        if self.ocultos.1 + self.vueltos.1 == 0 {
            return None;
        }
        let que = if agua { "agua" } else { "objetos" };
        let mut s = format!("{que} n{nivel} ({},{}):", base.0, base.1);
        for (nombre, (lista, cuantos)) in [("oculta", &self.ocultos), ("vuelve", &self.vueltos)] {
            if *cuantos != 0 {
                let _ = write!(s, " {nombre}{lista}");
                if *cuantos > CELDAS {
                    let _ = write!(s, " y {} mas", cuantos - CELDAS);
                }
            }
        }
        Some(s)
    }

    pub fn terminar(self, agua: bool, nivel: u32, base: (i32, i32)) {
        if let Some(linea) = self.linea(agua, nivel, base) {
            con(|r| r.anotar(&linea));
        }
    }
}

fn ocultos(e: &Engine, malla: u32) -> u32 {
    // El nivel más grande tiene 32 por 32 celdas.
    let cuantos = e.mem.u32(malla.wrapping_add(CUANTOS)).min(1024);
    let oculto = |i: &u32| trozo(e, malla, *i) == Some(false);
    u32::try_from((0..cuantos).filter(oculto).count()).unwrap_or(u32::MAX)
}

/// El bloque quedó fuera de las celdas cargadas: vuelve entero. Se llama antes de mostrarlo.
pub fn vuelve_entero(e: &Engine, malla: u32, agua: bool, nivel: u32, base: (i32, i32)) {
    if encendido() {
        let ocultos = ocultos(e, malla);
        if ocultos != 0 {
            let que = if agua { "agua" } else { "objetos" };
            let (x, y) = base;
            con(|r| {
                r.anotar(&format!(
                    "{que} n{nivel} ({x},{y}): vuelve entero, {ocultos} ocultos"
                ));
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CELDA: u32 = 0x2000_0000;
    const DATO: u32 = CELDA + 0x200;
    const MALLA: u32 = CELDA + 0x400;
    const LISTA: u32 = CELDA + 0x600;

    fn motor() -> Engine {
        let mut e = Engine::new();
        e.mem.map(CELDA, 0x1000);
        e.mem.map(RECTANGULO & !0xfff, 0x1000);
        e.mem.set_u32(CELDA + DATOS, DATO);
        e.mem.set_i32(DATO, -20);
        e.mem.set_i32(DATO + 4, 3);
        // Cinco por cinco celdas alrededor de (-20, 3).
        for (i, v) in [-19.5 * LADO, 3.5 * LADO, 2.5 * LADO, 2.5 * LADO]
            .into_iter()
            .enumerate()
        {
            e.mem.set_f32(RECTANGULO + 4 * i as u32, v);
        }
        e
    }

    #[test]
    fn la_celda_dice_su_cambio_y_si_el_rectangulo_la_tapa() {
        let e = motor();
        e.mem.set_u8(CELDA + ESTADO, 3);
        e.mem.set_u32(CELDA + SUELO, 1);
        let linea = linea_estado(&e, CELDA, 5).unwrap();
        assert_eq!(
            linea,
            "celda (-20,3) estado 3>5 suelo si detalle 0 lejano-tapado si"
        );
        e.mem.set_i32(DATO, -17);
        let linea = linea_estado(&e, CELDA, 5).unwrap();
        assert!(linea.ends_with("lejano-tapado no"), "{linea}");
        assert_eq!(linea_estado(&e, CELDA, 3), None, "sin cambio");
        assert_eq!(linea_estado(&e, CELDA, 1), None, "se borra");
        e.mem.set_u8(CELDA + MARCAS, INTERIOR);
        assert_eq!(linea_estado(&e, CELDA, 5), None, "interior");
    }

    #[test]
    fn el_detalle_se_anota_solo_al_cambiar() {
        let e = motor();
        e.mem.set_u8(CELDA + ESTADO, 6);
        assert_eq!(linea_detalle(&e, CELDA, false), None);
        let linea = linea_detalle(&e, CELDA, true).unwrap();
        assert_eq!(linea, "celda (-20,3) detalle 1 estado 6");
        e.mem.set_u8(CELDA + DETALLE, 1);
        assert_eq!(linea_detalle(&e, CELDA, true), None);
        e.mem.set_u32(CELDA + DATOS, 0);
        assert_eq!(linea_detalle(&e, CELDA, false), None, "sin datos");
    }

    #[test]
    fn el_rectangulo_sale_en_celdas() {
        assert_eq!(
            linea_rectangulo(rectangulo_de(&motor())),
            "rectangulo sin suelo lejano: x -22..-18 y 1..5"
        );
    }

    #[test]
    fn la_pasada_cuenta_solo_los_trozos_que_cambian() {
        let e = motor();
        e.mem.set_u32(MALLA + TROZOS, LISTA);
        e.mem.set_u32(MALLA + CUANTOS, 4);
        // A la vista, oculto, vacío y a la vista.
        for (i, (triangulos, visible)) in [(9, 1), (9, 0), (0, 0), (9, 1)].into_iter().enumerate() {
            let este = LISTA + TROZO * i as u32;
            e.mem.set_u32(este + TROZO_TRIANGULOS, triangulos);
            e.mem.set_u8(este + TROZO_VISIBLE, visible);
        }
        assert_eq!(ocultos(&e, MALLA), 1);
        e.mem.set_u8(CELDA + ESTADO, 6);
        let mut p = Pasada::default();
        p.trozo(&e, (MALLA, 0), (1, 1), CELDA, true);
        p.trozo(&e, (MALLA, 1), (1, 2), CELDA, false);
        p.trozo(&e, (MALLA, 2), (1, 3), CELDA, false);
        p.trozo(&e, (MALLA, 3), (1, 4), CELDA, false);
        assert_eq!(
            p.linea(false, 4, (-20, 0)).unwrap(),
            "objetos n4 (-20,0): oculta (1,1) vuelve (1,2)e6d0"
        );
        let mut p = Pasada::default();
        assert_eq!(p.linea(true, 4, (0, 0)), None);
        p.trozo(&e, (MALLA, 1), (1, 2), 0, false);
        assert_eq!(
            p.linea(true, 4, (0, 0)).unwrap(),
            "agua n4 (0,0): vuelve (1,2)sin-celda"
        );
        for _ in 0..20 {
            p.trozo(&e, (MALLA, 0), (1, 1), CELDA, true);
        }
        assert!(p.linea(true, 4, (0, 0)).unwrap().contains(" y 4 mas"));
    }

    #[test]
    fn el_texto_tiene_tope_y_sale_junto() {
        let mut r = Rastro::nuevo();
        assert_eq!(r.sacar(), None);
        r.anotar("uno");
        r.anotar("dos");
        let texto = r.sacar().unwrap();
        assert_eq!(texto.lines().count(), 3, "{texto}");
        assert!(texto.starts_with("[suelo] a los "));
        assert_eq!(r.sacar(), None);

        let larga = "x".repeat(1000);
        for _ in 0..100 {
            r.anotar(&larga);
        }
        assert!(r.texto.len() <= TOPE_LATIDO);
        assert!(r.sacar().unwrap().contains("líneas perdidas"));

        let mut total = 0;
        for _ in 0..1000 {
            r.anotar(&larga);
            total += r.sacar().map_or(0, |t| t.len());
        }
        assert!(total < TOPE_CORRIDA + 64 * 1024, "{total}");
        assert_eq!(r.sacar(), None);
    }
}
