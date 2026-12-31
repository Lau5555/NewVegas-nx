//! La calculadora de la página «Gráficos»: cuánto pesaría lo elegido con los relojes de ahora.
//!
//! Es una estimación del exterior, no una medición. Salen de corridas en la consola el cuadro de
//! partida, la parte de la placa que depende de la resolución, el reflejo del agua, el terreno
//! lejano y los árboles. Lo demás son pesos aproximados, para comparar una opción con otra.
use super::*;

/// Los relojes de fábrica en portátil (CPU, GPU y memoria, en MHz): con ellos se midió la partida.
const STOCK: [f32; 3] = [1020.0, 460.8, 1331.2];
/// El cuadro de «Recomendada» con esos relojes, en ms: el juego, y la placa en dos partes, la que
/// crece con los píxeles y la que no (a 960x544 la placa ahorró de 24 a 36 %).
const GAME_MS: f32 = 36.0;
const PIXELS_MS: f32 = 17.0;
const SCENE_MS: f32 = 7.0;
/// Lo que ocupan en la placa las imágenes del tamaño de la pantalla a 1280x720, en MB.
const TARGETS_MB: f32 = 30.0;
/// Lo que espera a la memoria y no sigue al reloj del procesador ni al de la placa.
const CPU_MEMORY: f32 = 0.25;
const GPU_MEMORY: f32 = 0.20;
/// La pantalla no muestra más.
const SCREEN_HZ: f32 = 60.0;

/// Los que leyó el host, en décimas de MHz. 0: todavía no se sabe.
static CLOCKS: [AtomicU32; 3] = [const { AtomicU32::new(0) }; 3];
/// Cuándo dijo la página por última vez que se ve, y si va en inglés.
static SEEN: Mutex<Option<(std::time::Instant, bool)>> = Mutex::new(None);
const SEEN_FOR: std::time::Duration = std::time::Duration::from_millis(500);

/// Los relojes que leyó el latido del host, en MHz. Al cargar, la consola baja la placa al mínimo
/// y sube el procesador: esa lectura no sirve para calcular y queda la anterior.
pub fn set_clocks(mhz: [Option<f32>; 3]) {
    if let [Some(cpu), Some(gpu), Some(memory)] = mhz {
        if gpu >= 200.0 && cpu >= 200.0 && memory >= 200.0 {
            for (to, v) in CLOCKS.iter().zip([cpu, gpu, memory]) {
                to.store((v * 10.0) as u32, Ordering::Relaxed);
            }
        }
    }
}

fn clocks() -> Option<[f32; 3]> {
    let read: [f32; 3] = std::array::from_fn(|i| CLOCKS[i].load(Ordering::Relaxed) as f32 / 10.0);
    read.iter().all(|&v| v > 0.0).then_some(read)
}

/// La página lo llama en cada cuadro en que se ve: si deja de llamar, la calculadora se va sola.
pub fn calculator_seen(en: bool) {
    *SEEN.lock().unwrap_or_else(|e| e.into_inner()) = Some((std::time::Instant::now(), en));
}

fn seen() -> Option<bool> {
    let seen = *SEEN.lock().unwrap_or_else(|e| e.into_inner());
    seen.filter(|(at, _)| at.elapsed() < SEEN_FOR).map(|(_, en)| en)
}

pub fn calculator_open() -> bool {
    seen().is_some()
}

/// Lo que suma una fila con respecto a «Recomendada», con los relojes de fábrica.
#[derive(Clone, Copy, Default)]
struct Cost {
    /// ms del juego.
    game: f32,
    /// ms de la placa a 1280x720: crecen con la resolución.
    pixels: f32,
    /// ms de la placa que no dependen de la resolución.
    scene: f32,
    /// MB en la placa.
    memory: f32,
}

fn cost(row: Row, value: usize) -> Cost {
    let of = |list: &[f32]| list.get(value).copied().unwrap_or(0.0);
    let game = |list: &[f32]| Cost { game: of(list), ..Cost::default() };
    let pixels = |list: &[f32]| Cost { pixels: of(list), ..Cost::default() };
    let scene = |list: &[f32]| Cost { scene: of(list), ..Cost::default() };
    match row {
        // Medidos: el reflejo (0,9 ms), los dos del terreno (de 2,3 a 6,3 % y 90 MB) y los árboles.
        Row::Water => Cost { scene: of(&[0.0, 0.9]), game: of(&[0.0, 0.5]), ..Cost::default() },
        Row::TerrainNear => Cost { game: of(&[0.0, 1.0]), memory: of(&[0.0, 60.0]), ..Cost::default() },
        Row::TerrainDetail => {
            Cost { game: of(&[0.0, 0.5, 1.5]), memory: of(&[0.0, 30.0, 80.0]), ..Cost::default() }
        }
        Row::TreeDistance => game(&[0.0, 0.0, 0.0, 0.5]),
        // Aproximados.
        Row::Textures => Cost { memory: of(&[0.0, -120.0, -180.0]), ..Cost::default() },
        Row::Multisample => pixels(&[0.0, 2.5, 5.0]),
        Row::TransparencyMultisample => pixels(&[0.0, 0.8]),
        Row::Anisotropy => pixels(&[-0.4, 0.0, 0.5, 1.0]),
        // Una lectura más por vecino en cada punto de la pantalla; el color es sólo cuentas.
        Row::Fxaa => pixels(&[0.0, 0.9]),
        Row::Sharpness => pixels(&[0.0, 0.6, 0.6, 0.6]),
        Row::ColorStyle => pixels(&[0.0, 0.2, 0.2, 0.2]),
        Row::Ambient => pixels(&[0.0, 3.0, 3.0, 3.0]),
        // Sin medir: la mitad de las muestras de uno de los tres pasos.
        Row::AmbientEconomy => pixels(&[0.0, -1.0]),
        Row::SunShadows => Cost {
            game: of(&[0.0, 3.0, 5.0]),
            scene: of(&[0.0, 3.0, 4.0]),
            memory: of(&[0.0, 16.0, 16.0]),
            ..Cost::default()
        },
        Row::ScreenEffects => pixels(&[-2.0, -0.8, 0.0]),
        Row::DepthOfField => pixels(&[0.0, 1.2]),
        Row::RadialBlur => pixels(&[0.0, 0.3, 0.6]),
        Row::Decals => Cost {
            game: of(&[-0.1, 0.0, 0.2, 0.4, 1.0]),
            pixels: of(&[-0.1, 0.0, 0.1, 0.2, 0.6]),
            ..Cost::default()
        },
        Row::WaterRefractions => pixels(&[0.0, 0.7]),
        Row::WaterDisplacement => pixels(&[0.0, 0.4]),
        Row::WaterDepth => pixels(&[0.0, 0.3]),
        Row::WaterReflectionSize => scene(&[0.0, 0.3, 0.9]),
        Row::WaterReflectionDetail => {
            Cost { game: of(&[0.0, 1.5]), scene: of(&[0.0, 1.0]), ..Cost::default() }
        }
        Row::WaterSilhouettes => scene(&[-0.2, 0.0]),
        Row::WaterBlur => scene(&[0.0, 0.2, 0.4]),
        Row::WaterMultisample => scene(&[0.0, 0.5]),
        Row::Distances => Cost {
            game: of(&[-3.0, -2.0, -1.5, -1.0, 0.0, -0.3, 3.0]),
            scene: of(&[-1.5, -1.0, -0.8, -0.5, 0.0, 0.0, 1.5]),
            ..Cost::default()
        },
        Row::ActorShadows => {
            Cost { game: of(&[0.0, 1.0, 1.5, 3.0]), scene: of(&[0.0, 0.6, 0.9, 1.8]), ..Cost::default() }
        }
        Row::ShadowResolution => scene(&[0.0, 0.2, 0.6]),
        Row::ShadowFilter => pixels(&[0.0, 0.3, 0.6]),
        Row::ShadowDistance => game(&[0.0, 0.1, 0.3, 0.5]),
        Row::LightDistance => {
            Cost { game: of(&[0.0, 0.5, 1.0, 1.4]), pixels: of(&[0.0, 0.5, 1.0, 1.3]), ..Cost::default() }
        }
        Row::SpecularDistance => {
            Cost { game: of(&[0.0, 0.1, 0.2, 0.3]), pixels: of(&[0.0, 0.2, 0.4, 0.6]), ..Cost::default() }
        }
        Row::GameThreads | Row::DrawingThread => game(&[0.0, 6.0]),
        _ => Cost::default(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Estimate {
    fps: f32,
    /// ms por cuadro del juego y de la placa.
    game: f32,
    gpu: f32,
    /// MB en la placa de más o de menos que «Recomendada».
    memory: f32,
    /// Consumo contra «Recomendada» con los relojes de fábrica, en %.
    power: f32,
}

fn estimate(values: &[usize; ROW_COUNT], custom: &[bool; ROW_COUNT], clocks: [f32; 3]) -> Estimate {
    // Un valor propio del INI no está en la tabla: cuenta como el de «Recomendada».
    let value = |row: Row| (!custom[row as usize]).then_some(values[row as usize]);
    let off = |row: Row| value(row) == Some(0);
    let mut sum = Cost::default();
    for row in ROWS {
        // Sin sombras de personajes o sin suavizado, los ajustes que dependen de ellos no pesan.
        let idle = match row {
            Row::ShadowResolution | Row::ShadowFilter | Row::ShadowDistance => off(Row::ActorShadows),
            Row::TransparencyMultisample => off(Row::Multisample),
            Row::AmbientEconomy => off(Row::Ambient),
            _ => false,
        };
        if let (false, Some(v)) = (idle, value(row)) {
            let c = cost(row, v);
            sum.game += c.game;
            sum.pixels += c.pixels;
            sum.scene += c.scene;
            sum.memory += c.memory;
        }
    }
    let (w, h) = value(Row::Resolution).and_then(|v| SIZES.get(v)).copied().unwrap_or(SIZES[0]);
    let area = (w * h) as f32 / (SIZES[0].0 * SIZES[0].1) as f32;
    let samples = value(Row::Multisample).map_or(0.0, |v| [0.0, 7.0, 22.0][v.min(2)]);
    let memory = sum.memory + (TARGETS_MB + samples) * area - TARGETS_MB;

    let slower = |i: usize| STOCK[i] / clocks[i].max(1.0);
    let game = (GAME_MS + sum.game).max(5.0) * ((1.0 - CPU_MEMORY) * slower(0) + CPU_MEMORY * slower(2));
    let gpu = ((PIXELS_MS + sum.pixels).max(1.0) * area + (SCENE_MS + sum.scene).max(1.0))
        * ((1.0 - GPU_MEMORY) * slower(1) + GPU_MEMORY * slower(2));
    let limit = match value(Row::FrameLimit).and_then(|v| LIMIT_VALUES.get(v)) {
        Some(&limit) if limit > 0 => (limit as f32).min(SCREEN_HZ),
        _ => SCREEN_HZ,
    };
    let fps = (1000.0 / game.max(gpu)).min(limit);
    Estimate { fps, game, gpu, memory, power: power(fps, game, gpu, clocks) }
}

/// Cada parte gasta según el tiempo que trabaja y el cuadrado de su reloj, más un fijo de pantalla y
/// sistema. 100: «Recomendada» con los relojes de fábrica.
fn power(fps: f32, game: f32, gpu: f32, clocks: [f32; 3]) -> f32 {
    let watts = |fps: f32, game: f32, gpu: f32, clocks: [f32; 3]| {
        let busy = |ms: f32| (ms * fps / 1000.0).min(1.0);
        let speed = |i: usize| (clocks[i] / STOCK[i]).powi(2);
        0.35 + 0.05 * speed(2) + 0.25 * busy(game) * speed(0) + 0.35 * busy(gpu) * speed(1)
    };
    let gpu_stock = PIXELS_MS + SCENE_MS;
    100.0 * watts(fps, game, gpu, clocks) / watts(1000.0 / GAME_MS, GAME_MS, gpu_stock, STOCK)
}

fn card(e: &Estimate, read: Option<[f32; 3]>, en: bool) -> String {
    let t = |es: &'static str, english: &'static str| if en { english } else { es };
    let clocks = read.map_or_else(
        || t("Relojes: de fabrica", "Clocks: stock").to_owned(),
        |[cpu, gpu, memory]| format!("CPU {cpu:.0}  GPU {gpu:.0}  RAM {memory:.0} MHz"),
    );
    let slow = if e.fps * e.game.max(e.gpu) < 990.0 {
        t("Llega al limite de FPS", "Reaches the FPS limit")
    } else if e.game >= e.gpu {
        t("Frena el CPU", "CPU is the bottleneck")
    } else {
        t("Frena la GPU", "GPU is the bottleneck")
    };
    [
        format!("{TITLE}{}", t("CALCULADORA (estimado)", "CALCULATOR (estimate)")),
        format!(" {clocks}"),
        format!(" FPS       ~{:.0}", e.fps),
        format!(" {} ~{:.0} ms", t("CPU      ", "CPU      "), e.game),
        format!(" {} ~{:.0} ms", t("GPU      ", "GPU      "), e.gpu),
        format!(" {} {:+.0} MB *", t("Memoria  ", "Memory   "), e.memory + 0.0),
        format!(" {} {:.0} % *", t("Consumo  ", "Power    "), e.power),
        format!(" {slow}"),
        format!("{DIM}{}", t("* contra Recomendada", "* against Recommended")),
    ]
    .join("\n")
}

/// Lo que se dibuja: nada si la página no se ve o si está abierto el menú rápido.
pub(crate) fn calculator_text() -> Option<String> {
    let en = seen()?;
    if open() {
        return None;
    }
    let guard = state_guard();
    let chosen = guard.as_ref()?;
    let custom = std::array::from_fn(|i| chosen.custom[i].is_some());
    let read = clocks();
    Some(card(&estimate(&chosen.values, &custom, read.unwrap_or(STOCK)), read, en))
}

#[cfg(test)]
mod tests {
    use super::*;

    const OWN: [bool; ROW_COUNT] = [false; ROW_COUNT];

    fn profile(index: usize) -> [usize; ROW_COUNT] {
        let mut values = [0; ROW_COUNT];
        for (row, value) in profile_rows(index) {
            values[row as usize] = value;
        }
        values
    }

    #[test]
    fn recommended_is_the_reference() {
        for (row, value) in profile_rows(0) {
            let c = cost(row, value);
            assert_eq!([c.game, c.pixels, c.scene, c.memory], [0.0; 4], "{row:?}");
        }
        let e = estimate(&profile(0), &OWN, STOCK);
        assert_eq!((e.game, e.gpu, e.memory), (36.0, 24.0, 0.0));
        assert!((e.power - 100.0).abs() < 0.01);
        assert!((27.0..29.0).contains(&e.fps));
    }

    #[test]
    fn every_weight_list_covers_its_row() {
        for row in ROWS.into_iter().filter(|&r| r != Row::Profile) {
            // Pasado el último valor no hay peso; en el último, si la fila pesa, sí.
            let weighs = (0..values(row).len()).any(|v| total(cost(row, v)) != 0.0);
            assert_eq!(total(cost(row, values(row).len())), 0.0, "{row:?}");
            let last = total(cost(row, values(row).len() - 1));
            assert!(!weighs || last != 0.0 || [Row::ScreenEffects, Row::WaterSilhouettes].contains(&row), "{row:?}");
        }
        fn total(c: Cost) -> f32 {
            c.game.abs() + c.pixels.abs() + c.scene.abs() + c.memory.abs()
        }
    }

    #[test]
    fn better_quality_costs_more_and_clocks_help() {
        let [low, medium, high] = [1, 2, 3].map(|i| estimate(&profile(i), &OWN, STOCK));
        assert!(low.gpu < medium.gpu && medium.gpu < high.gpu);
        assert!(low.game < medium.game && medium.game < high.game);
        let fast = estimate(&profile(3), &OWN, [1785.0, 768.0, 1600.0]);
        assert!(fast.fps > high.fps && fast.power > high.power);
    }

    #[test]
    fn resolution_moves_only_the_gpu_as_measured() {
        let mut values = profile(0);
        let full = estimate(&values, &OWN, STOCK);
        values[Row::Resolution as usize] = 1;
        let small = estimate(&values, &OWN, STOCK);
        assert_eq!((small.game, small.fps), (full.game, full.fps));
        let saved = 1.0 - small.gpu / full.gpu;
        assert!((0.24..=0.36).contains(&saved), "{saved}");
        assert!(small.memory < 0.0);
    }

    #[test]
    fn idle_rows_and_own_values_weigh_nothing() {
        let mut values = profile(0);
        let base = estimate(&values, &OWN, STOCK);
        for row in [Row::ShadowResolution, Row::ShadowFilter, Row::TransparencyMultisample, Row::AmbientEconomy] {
            values[row as usize] = 1;
        }
        assert_eq!(estimate(&values, &OWN, STOCK), base);
        values[Row::ActorShadows as usize] = 3;
        assert!(estimate(&values, &OWN, STOCK).gpu > base.gpu);
        let mut own = OWN;
        own[Row::ActorShadows as usize] = true;
        own[Row::Resolution as usize] = true;
        assert!(estimate(&values, &own, STOCK).game == base.game);
    }

    #[test]
    fn the_card_fits_and_loading_clocks_are_ignored() {
        for en in [false, true] {
            for read in [None, Some([1785.0, 1267.2, 1600.0])] {
                for i in 0..4 {
                    let text = card(&estimate(&profile(i), &OWN, read.unwrap_or(STOCK)), read, en);
                    assert!(text.is_ascii());
                    assert!(text.lines().count() <= LINES);
                    assert!(text.lines().all(|l| l.chars().count() <= 34), "{text}");
                    assert!(!text.contains("-0 MB"), "{text}");
                }
            }
        }
        set_clocks([Some(1020.0), Some(460.8), Some(1331.2)]);
        set_clocks([Some(1785.0), Some(76.8), Some(1331.2)]);
        set_clocks([Some(1785.0), None, Some(1331.2)]);
        assert_eq!(clocks(), Some(STOCK));
    }
}
