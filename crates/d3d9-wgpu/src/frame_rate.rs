//! The frame-rate counter: a small readout in the top-right corner of the game's window, the
//! port's own (not the game's), off until the player presses F11 or `Fallout.ini`'s
//! `[nv-rs Display] bShowFrameRate=1` turns it on from the start ([`show`]).
//!
//! It shows two lines: the frames a second averaged over about half a second, and the longest
//! time between two frames in about the last second ("max 9.3 ms": a stutter shows there even
//! when the average is high). It counts the frames the window was given: the time is taken on
//! the queue thread right after each frame's `present` returns, where the frame reaches the swap
//! chain ([`Meter`]), not when the game's loop turns or the render thread hands the frame on.
//!
//! It is drawn by the wgpu backend into the window's frame after the game's frame is in it and
//! after the window's capture is taken, just before the present ([`Overlay`]): it is never in the
//! back buffer, so never in an F12 report's picture, an `NV_SHOT` capture of the game's frame or
//! of the window's (`wgpu-window-N.bmp`), nor in anything the comparison tools read. Only a
//! backend on the game's window draws it (offscreen ones never do), and the real Direct3D 9
//! fallback has none.
//!
//! Off, a present costs one atomic read and a branch: nothing is measured, made or written. On,
//! each present takes one timestamp under an uncontended lock and draws one instanced quad list
//! from buffers made once; the text and its quads are made again about four times a second.

use std::sync::atomic::{AtomicU16, AtomicU32, AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// Whether the counter shows ([`show`], [`window_key`]).
static SHOWN: AtomicBool = AtomicBool::new(false);

/// Shows or hides the counter: the run's default (`Fallout.ini`'s `bShowFrameRate`), set by the
/// host before the game starts.
pub fn show(on: bool) {
    SHOWN.store(on, Ordering::Relaxed);
}

/// Whether the counter shows now.
pub fn shown() -> bool {
    SHOWN.load(Ordering::Relaxed)
}

/// El acabado de la imagen que se eligió en el panel (`crate::acabado`): suavizado, nivel de nitidez
/// y estilo de color. Todo en cero: la imagen del juego tal cual.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Finish {
    pub fxaa: bool,
    pub sharpness: u8,
    pub color: u8,
    /// De -2 a 2, los de la página «Comodidad» ([`set_light`]).
    pub brightness: i8,
    pub contrast: i8,
}

static FINISH: AtomicU32 = AtomicU32::new(0);

pub fn set_finish(finish: Finish) {
    FINISH.store(u32::from_le_bytes([u8::from(finish.fxaa), finish.sharpness, finish.color, 0]), Ordering::Relaxed);
}

pub fn finish() -> Finish {
    let [fxaa, sharpness, color, _] = FINISH.load(Ordering::Relaxed).to_le_bytes();
    let [brightness, contrast] = LIGHT.load(Ordering::Relaxed).to_le_bytes().map(|v| v as i8);
    Finish { fxaa: fxaa == 1, sharpness, color, brightness, contrast }
}

/// Brillo y contraste, aparte de lo que se elige en el panel: cambian solos entre portátil y televisor.
static LIGHT: AtomicU16 = AtomicU16::new(0);

pub fn set_light(light: [i8; 2]) {
    LIGHT.store(u16::from_le_bytes(light.map(|v| v as u8)), Ordering::Relaxed);
}

/// La hora y la batería que se ven en la esquina; 0, nada. Hora, minuto y batería (255: no se sabe).
static CORNER: AtomicU32 = AtomicU32::new(0);

pub fn set_corner(what: Option<(u8, u8, Option<u32>)>) {
    let packed = what.map_or(0, |(hour, minute, battery)| {
        let battery = battery.map_or(255, |b| b.min(100) as u8);
        u32::from_le_bytes([battery, minute, hour, 0x80])
    });
    CORNER.store(packed, Ordering::Relaxed);
}

pub(crate) fn corner_shows() -> bool {
    CORNER.load(Ordering::Relaxed) != 0
}

/// Las dos líneas de la esquina y su generación: la hora y la batería si se publicaron, con los cuadros por
/// segundo debajo cuando el contador está puesto; si no, el contador solo.
pub(crate) fn corner_lines(
    fps: bool,
    (readout, generation): (Option<Readout>, u64),
) -> (Option<[Line; 2]>, u64) {
    use std::fmt::Write;
    let packed = CORNER.load(Ordering::Relaxed);
    if packed == 0 {
        return (readout.map(lines), generation);
    }
    let [battery, minute, hour, _] = packed.to_le_bytes();
    let (mut time, mut charge) = (Line::default(), Line::default());
    let _ = write!(time, "{hour:02}:{minute:02}");
    if battery != 255 {
        let _ = write!(charge, "{battery}%");
    }
    // El bit más alto no lo usa el contador: las dos generaciones no se confunden.
    let own = u64::from(packed) << 32;
    match readout.filter(|_| fps) {
        Some(r) => {
            let _ = write!(time, " {}", charge.as_str());
            (Some([time, lines(r)[0]]), own | (generation & 0xffff_ffff))
        }
        None => (Some([time, charge]), own),
    }
}

/// Whether a wgpu device draws the game's window, so the counter can show: set by the device that
/// owns the window ([`window_device`]). Without one (the real Direct3D 9 fallback, offscreen
/// runs) F11 is the game's like any key ([`window_key`]).
static WINDOW_DEVICES: AtomicUsize = AtomicUsize::new(0);

/// A wgpu device on the game's window was made (`true`) or dropped (`false`): counted, as a
/// device made again (a new device before the old one is dropped) keeps the counter.
pub(crate) fn window_device(made: bool) {
    if made {
        WINDOW_DEVICES.fetch_add(1, Ordering::Relaxed);
    } else if WINDOW_DEVICES.load(Ordering::Relaxed) > 0 {
        // Devices are made and dropped on the render thread, one at a time.
        WINDOW_DEVICES.fetch_sub(1, Ordering::Relaxed);
    }
}

/// As if a wgpu device drew the game's window (`true`) or none did (tests).
#[doc(hidden)]
pub fn set_window_device(on: bool) {
    WINDOW_DEVICES.store(usize::from(on), Ordering::Relaxed);
}

/// The window was activated, the display changed or the machine woke (`crate::window_changed`):
/// the time until the next frame is no frame's, as after a minimised window gave none
/// ([`Meter::no_frame`]).
static GAP: AtomicBool = AtomicBool::new(false);

pub(crate) fn gap() {
    GAP.store(true, Ordering::Relaxed);
}

/// Whether a gap ([`gap`]) came since the last call.
pub(crate) fn take_gap() -> bool {
    GAP.swap(false, Ordering::Relaxed)
}

/// `VK_F11`: the counter's key. The game has no default use for it (its quick save and load are
/// F5 and F9, the Pip-Boy's pages F1 to F3), and Windows does not take it as it takes F10.
pub const KEY: usize = 0x7a;

/// `WM_KEYDOWN`, `WM_KEYUP`, `WM_SYSKEYDOWN`, `WM_SYSKEYUP`.
const KEY_MESSAGES: [u32; 4] = [0x100, 0x101, 0x104, 0x105];

/// A key message of the game's window (`message`, `wparam`, `lparam` as the window procedure
/// gets them; `shift`: a Shift key is held): true when it is the counter's key, which then goes no
/// further (the game never sees it go down or up). Its first press toggles the counter, or with
/// Shift switches the new lighting ([`key`]); the repeats Windows sends while it is held (bit 30 of
/// `lparam`, the key was already down) and its release change nothing. While no wgpu device draws
/// the game's window ([`window_device`]: the real Direct3D 9 fallback has no counter) F11 is not
/// taken: false, and it reaches the game.
pub fn window_key(message: u32, wparam: usize, lparam: isize, shift: bool) -> bool {
    if wparam != KEY || !KEY_MESSAGES.contains(&message) {
        return false;
    }
    let down = message == 0x100 || message == 0x104;
    key(down, lparam & (1 << 30) != 0, shift)
}

/// The counter's key (F11) went down (`repeat`: again while held) or up, from any window layer
/// (the Win32 window's messages through [`window_key`], another layer's key events by its own
/// key codes), `shift` while a Shift key is held: true when it is taken, and so goes no further.
/// Its first press toggles the counter; with Shift, while the new lighting can be switched
/// (`crate::scene_light::switch_key`), it switches the new lighting instead (F11 is the port's
/// key either way, so Shift+F11 takes nothing more from the game or from mods). Repeats and the
/// release change nothing. While no wgpu device draws the game's window ([`window_device`]) it is
/// not taken: false, and it reaches the game.
pub fn key(down: bool, repeat: bool, shift: bool) -> bool {
    if WINDOW_DEVICES.load(Ordering::Relaxed) == 0 {
        return false;
    }
    if down && !repeat && !(shift && crate::scene_light::switch_key().is_some()) {
        SHOWN.fetch_xor(true, Ordering::Relaxed);
    }
    true
}

/// How often the numbers are made again; the average is over the last two such periods, the
/// slowest frame over the last four.
const PERIOD: Duration = Duration::from_millis(250);
const AVERAGED: usize = 2;
const KEPT: usize = 4;

/// One period's frames: how many, their time in all, the longest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Period {
    frames: u32,
    time: Duration,
    longest: Duration,
}

/// What the counter shows: frames a second (whole) and the slowest frame in tenths of a
/// millisecond.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Readout {
    pub fps: u32,
    pub slowest_tenths_ms: u32,
}

/// The presented frames' times: no allocation, a fixed amount of work per frame.
#[derive(Debug, Default)]
pub struct Meter {
    last: Option<Instant>,
    open: Period,
    /// The closed periods, newest at `at - 1` (a ring), `filled` of them.
    done: [Period; KEPT],
    at: usize,
    filled: usize,
    readout: Option<Readout>,
    /// Counts the readouts made: the drawing makes its text again when this changes.
    generation: u64,
    /// Counts the presents timed, kept through a reset (tests: none while the counter is off).
    presents: u64,
}

impl Meter {
    /// A frame reached the swap chain at `now`.
    pub fn presented(&mut self, now: Instant) {
        self.presents += 1;
        if let Some(last) = self.last {
            self.frame(now.saturating_duration_since(last));
        }
        self.last = Some(now);
    }

    /// A frame `time` after the one before.
    pub fn frame(&mut self, time: Duration) {
        let p = &mut self.open;
        p.frames += 1;
        p.time += time;
        p.longest = p.longest.max(time);
        if p.time < PERIOD {
            return;
        }
        self.done[self.at] = std::mem::take(&mut self.open);
        self.at = (self.at + 1) % KEPT;
        self.filled = (self.filled + 1).min(KEPT);
        let newest =
            |n: usize| (1..=n.min(self.filled)).map(|i| self.done[(self.at + KEPT - i) % KEPT]);
        let (frames, nanos) = newest(AVERAGED).fold((0u128, 0u128), |(f, t), p| {
            (f + u128::from(p.frames), t + p.time.as_nanos())
        });
        let longest = newest(KEPT).map(|p| p.longest).max().unwrap_or_default();
        // Rounded to the nearest, halves up.
        let fps = (frames * 2_000_000_000 + nanos) / (2 * nanos.max(1));
        let tenths = (longest.as_nanos() + 50_000) / 100_000;
        self.readout = Some(Readout {
            fps: fps.min(99_999) as u32,
            slowest_tenths_ms: tenths.min(99_999) as u32,
        });
        self.generation += 1;
    }

    /// Everything forgotten: the counter was just turned on, and the time since the last frame
    /// it saw is not a frame's.
    pub fn reset(&mut self) {
        let generation = self.generation + 1;
        *self = Meter {
            generation,
            presents: self.presents,
            ..Meter::default()
        };
    }

    /// The window took no frame (minimised, sized to nothing, lost) or was away ([`gap`]): the
    /// next present only starts the clock, so the time away is not shown as a slow frame. A frame
    /// the game itself was slow to give (a load, a stall) still counts in full: the player saw it.
    pub fn no_frame(&mut self) {
        self.last = None;
    }

    /// The presents timed so far (tests).
    pub fn presents(&self) -> u64 {
        self.presents
    }

    /// The numbers to show (none until the first period ends) and their generation.
    pub fn readout(&self) -> (Option<Readout>, u64) {
        (self.readout, self.generation)
    }
}

/// One line of the readout, made without allocating.
#[derive(Clone, Copy, Default)]
pub struct Line {
    bytes: [u8; 16],
    len: usize,
}

impl Line {
    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.bytes[..self.len]).unwrap_or("")
    }
}

impl std::fmt::Write for Line {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        let end = self.len + s.len();
        if end > self.bytes.len() {
            return Err(std::fmt::Error);
        }
        self.bytes[self.len..end].copy_from_slice(s.as_bytes());
        self.len = end;
        Ok(())
    }
}

/// The readout's two lines: "144 fps" and "max 9.3 ms".
pub fn lines(r: Readout) -> [Line; 2] {
    use std::fmt::Write;
    let (mut a, mut b) = (Line::default(), Line::default());
    let _ = write!(a, "{} fps", r.fps);
    let t = r.slowest_tenths_ms;
    let _ = write!(b, "max {}.{} ms", t / 10, t % 10);
    [a, b]
}

/// The characters the readout uses, in the glyph strip's order (a space is drawn as nothing).
const GLYPHS: &str = "0123456789.fpsmax:%";

/// The most quads one readout takes: the plate and two lines of at most 16 characters.
const MAX_QUADS: usize = 1 + 2 * 16;
/// A quad: its rectangle in clip space (x, y, width, height), the glyph strip's part it shows
/// (u, v, width, height; u below 0: no texture, the plate), its colour.
const QUAD_FLOATS: usize = 12;
const QUAD_BYTES: usize = QUAD_FLOATS * 4;

/// The quads for `lines` in a `width` by `height` window with glyph cells `cell` (width, height
/// in pixels) of the strip: the dark plate, then each character right-aligned in the top-right
/// corner. Returns how many of `out` were written.
fn layout(
    lines: &[Line; 2],
    (width, height): (u32, u32),
    cell: (u32, u32),
    out: &mut [[f32; QUAD_FLOATS]; MAX_QUADS],
) -> usize {
    let (fw, fh) = (width.max(1) as f32, height.max(1) as f32);
    let (cw, ch) = (cell.0 as f32, cell.1 as f32);
    let count = GLYPHS.chars().count() as f32;
    let pad = (ch / 3.0).round();
    let margin = (ch / 2.0).round();
    let widest = lines.iter().map(|l| l.len).max().unwrap_or(0) as f32;
    let plate = [
        fw - margin - widest * cw - 2.0 * pad,
        margin,
        widest * cw + 2.0 * pad,
        2.0 * ch + 2.0 * pad,
    ];
    let clip = |[x, y, w, h]: [f32; 4]| {
        [
            x / fw * 2.0 - 1.0,
            1.0 - (y + h) / fh * 2.0,
            w / fw * 2.0,
            h / fh * 2.0,
        ]
    };
    let mut n = 0;
    let mut push = |rect: [f32; 4], uv: [f32; 4], colour: [f32; 4]| {
        let mut q = [0.0; QUAD_FLOATS];
        q[..4].copy_from_slice(&clip(rect));
        q[4..8].copy_from_slice(&uv);
        q[8..].copy_from_slice(&colour);
        out[n] = q;
        n += 1;
    };
    push(plate, [-1.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 0.6]);
    for (row, line) in lines.iter().enumerate() {
        let right = fw - margin - pad;
        let y = margin + pad + row as f32 * ch;
        for (i, c) in line.as_str().chars().enumerate() {
            let Some(g) = GLYPHS.chars().position(|x| x == c) else {
                continue;
            };
            let x = right - (line.len - i) as f32 * cw;
            push(
                [x, y, cw, ch],
                [g as f32 / count, 0.0, 1.0 / count, 1.0],
                [1.0, 1.0, 0.9, 1.0],
            );
        }
    }
    n
}

/// The glyphs' height for a window `height` pixels high: about a 45th of it, from 14 to 48
/// pixels, whatever the game's own interface size.
pub(crate) fn glyph_height(height: u32) -> u32 {
    (height / 45).clamp(14, 48)
}

const SHADER: &str = "
struct Q { rect: vec4<f32>, uv: vec4<f32>, colour: vec4<f32> }
@group(0) @binding(0) var t: texture_2d<f32>;
@group(0) @binding(1) var s: sampler;
@group(0) @binding(2) var<storage, read> qs: array<Q>;
struct V {
    @builtin(position) p: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) colour: vec4<f32>,
    @location(2) plate: f32,
}
@vertex fn vs(@builtin(vertex_index) i: u32, @builtin(instance_index) n: u32) -> V {
    let q = qs[n];
    let c = vec2<f32>(f32(i & 1u), f32((i >> 1u) & 1u));
    var v: V;
    v.p = vec4<f32>(q.rect.xy + c * q.rect.zw, 0.0, 1.0);
    v.uv = q.uv.xy + vec2<f32>(c.x, 1.0 - c.y) * q.uv.zw;
    v.colour = q.colour;
    v.plate = select(0.0, 1.0, q.uv.x < 0.0);
    return v;
}
@fragment fn fs(v: V) -> @location(0) vec4<f32> {
    let a = textureSample(t, s, v.uv).a;
    return vec4<f32>(v.colour.rgb, v.colour.a * mix(a, 1.0, v.plate));
}
";

/// The counter's drawing on one device and window format: its pipeline, the quads' buffer and
/// the glyph strip, made once (the strip again when the window's height changes its size).
pub(crate) struct Overlay {
    pipeline: wgpu::RenderPipeline,
    /// The window format the pipeline is made for.
    pub(crate) format: wgpu::TextureFormat,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    quads: wgpu::Buffer,
    /// The glyph strip's height and cell, and the bind group on it.
    strip: Option<(u32, (u32, u32), wgpu::BindGroup)>,
    /// What the quads were last made for: the readout's generation and the window's size.
    made_for: Option<(u64, (u32, u32))>,
    count: u32,
    /// Times drawn (tests).
    pub(crate) drawn: u64,
    /// El panel de ajustes ([`panel`]): sus quads y la imagen de su texto, con el hash que la hizo
    /// (el texto solo se rasteriza cuando cambia: elegir o cambiar un valor).
    panel_quads: wgpu::Buffer,
    /// Para el panel achicado (ventanas chicas): la letra se promedia en vez de perder trazos.
    panel_smooth: wgpu::Sampler,
    panel_image: Option<(u64, (u32, u32), wgpu::BindGroup)>,
    /// The notes, made ahead ([`Overlay::prepare_notes`]).
    notes: Option<Notes>,
    /// La retícula propia ([`mando_mano::reticula`]): sus quads y el grupo que los lleva.
    reticle: Option<(wgpu::Buffer, wgpu::BindGroup)>,
}

/// La retícula: el punto, cuatro rayitas y el borde oscuro de cada uno, que va debajo.
const RETICLE_QUADS: usize = 10;

/// Los quads de `r` en una ventana de `size` píxeles. Todo cae en píxeles enteros, para que las rayitas
/// no cambien de grosor cuando se abren.
fn reticle_layout(
    r: &mando_mano::reticula::Reticula,
    (width, height): (u32, u32),
) -> [[f32; QUAD_FLOATS]; RETICLE_QUADS] {
    let (w, h) = (width.max(1) as f32, height.max(1) as f32);
    // A 720 líneas: rayitas de 10 x 2 píxeles y nunca a menos de 4 del centro.
    let unit = (h / 720.0).max(0.5);
    let thick = (2.0 * unit).round().max(1.0);
    let long = (10.0 * unit).round().max(3.0);
    let open = (r.abertura * h / 2.0).max(4.0 * unit).round();
    let edge = unit.round().max(1.0);
    let half = (thick / 2.0).floor();
    // Desde la esquina de arriba a la izquierda, con y hacia abajo.
    let x = ((r.centro[0] + 1.0) * w / 2.0).round();
    let y = ((1.0 - r.centro[1]) * h / 2.0).round();
    let marks = [
        [x - half, y - half, thick, thick],
        [x - half - open - long, y - half, long, thick],
        [x - half + thick + open, y - half, long, thick],
        [x - half, y - half - open - long, thick, long],
        [x - half, y - half + thick + open, thick, long],
    ];
    let quad = |[left, top, wide, tall]: [f32; 4], [red, green, blue]: [f32; 3], alpha: f32| {
        [
            left / w * 2.0 - 1.0,
            1.0 - (top + tall) / h * 2.0,
            wide / w * 2.0,
            tall / h * 2.0,
            -1.0,
            0.0,
            0.0,
            0.0,
            red,
            green,
            blue,
            alpha,
        ]
    };
    let mut out = [[0.0; QUAD_FLOATS]; RETICLE_QUADS];
    for (i, m) in marks.into_iter().enumerate() {
        let around = [m[0] - edge, m[1] - edge, m[2] + 2.0 * edge, m[3] + 2.0 * edge];
        out[i] = quad(around, [0.0; 3], 0.45);
        out[i + marks.len()] = quad(m, r.color, 0.9);
    }
    out
}

/// Los quads del panel ([`panel`]) como mucho: velo, borde, recuadro, cabecera, barra de la fila
/// elegida, raya del pie (en lugar del velo) y uno por línea de texto (cada una con su color).
const PANEL_QUADS: usize = 5 + panel::LINES;

/// A qué tamaño va un texto de `cols` por `lines` celdas en una ventana: cuántas veces la celda se
/// dibuja su imagen y por cuánto se estira. El mayor entero que entra (letra nítida); si ni el
/// doble entra (640x480), el doble achicado hasta que entre.
fn panel_scale((cols, lines): (u32, u32), (width, height): (u32, u32)) -> (u32, f32) {
    let (w, h) = ((cols * 6).max(1) as f32, (lines * 8).max(1) as f32);
    whole_scale((width as f32 * 0.96 / w).min(height as f32 * 0.94 / h))
}

fn whole_scale(fits: f32) -> (u32, f32) {
    if fits >= 2.0 {
        // El GDI de Windows dibuja al tamaño final; el mapa de bits se estira entero.
        let s = fits.floor();
        if cfg!(windows) { (s as u32, 1.0) } else { (1, s) }
    } else {
        (2, fits / 2.0)
    }
}

/// Dónde va un panel: los ajustes, la calculadora o la lista del saqueo rápido.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sitio {
    /// En el medio, con el juego oscurecido detrás.
    Centro,
    /// Arriba a la izquierda.
    Esquina,
    /// A la derecha de la mira, sin taparla.
    AlLado,
    /// Lo mismo, con la letra más grande y aire entre renglones, título y pie.
    Amplio,
    /// Abajo y al medio, por debajo de la pantalla y los botones del Pip-Boy.
    Pie,
}

/// Los quads del panel: `styles` es la marca de cada línea ([`panel::style`]), `text` el tamaño en
/// píxeles que ocupa el texto entero en la ventana.
fn panel_layout(
    styles: &[char],
    (tw, th): (f32, f32),
    (width, height): (u32, u32),
    sitio: Sitio,
) -> Vec<[f32; QUAD_FLOATS]> {
    let (fw, fh) = (width.max(1) as f32, height.max(1) as f32);
    let n = styles.len().max(1) as f32;
    let line = th / n;
    let amplio = sitio == Sitio::Amplio;
    let (paso, aire, margen) = if amplio { (line * 1.3, line * 0.6, 1.0) } else { (line, 0.0, 0.6) };
    let pie = styles.iter().position(|&c| c == panel::DIM).filter(|_| amplio);
    // Dónde empieza cada renglón, contando el aire tras el título y antes del pie.
    let baja = |i: usize| {
        let huecos = u8::from(i > 0) + u8::from(pie.is_some_and(|p| i >= p));
        i as f32 * paso + f32::from(huecos) * aire
    };
    let th = if amplio { baja(styles.len().max(1) - 1) + line } else { th };
    let pad = (line * margen).min((fw - tw) / 2.0).min((fh - th) / 2.0).max(0.0);
    let medio = ((fh - th) / 2.0).max(0.0).floor();
    let (x, y) = match sitio {
        // A la altura del contador de FPS, que va en la otra esquina.
        Sitio::Esquina => ((pad + line * 0.7).floor(), (pad + line * 0.7).floor()),
        Sitio::Centro => (((fw - tw) / 2.0).max(0.0).floor(), medio),
        Sitio::Pie => (((fw - tw) / 2.0).max(0.0).floor(), (fh - th - pad - 6.0).max(0.0).floor()),
        Sitio::AlLado | Sitio::Amplio => ((fw * 0.57 + pad).min(fw - tw - pad - 2.0).max(0.0).floor(), medio),
    };
    let mut out = Vec::with_capacity(PANEL_QUADS);
    let mut quad = |[x, y, w, h]: [f32; 4], uv: [f32; 4], colour: [f32; 4]| {
        let mut q = [0.0; QUAD_FLOATS];
        q[..4].copy_from_slice(&[
            x / fw * 2.0 - 1.0,
            1.0 - (y + h) / fh * 2.0,
            w / fw * 2.0,
            h / fh * 2.0,
        ]);
        q[4..8].copy_from_slice(&uv);
        q[8..].copy_from_slice(&colour);
        out.push(q);
    };
    const FLAT: [f32; 4] = [-1.0, 0.0, 0.0, 0.0];
    let (bx, bw) = (x - pad, tw + 2.0 * pad);
    if sitio == Sitio::Centro {
        quad([0.0, 0.0, fw, fh], FLAT, [0.0, 0.0, 0.0, 0.72]);
    }
    quad([bx - 2.0, y - pad - 2.0, bw + 4.0, th + 2.0 * pad + 4.0], FLAT, [0.85, 0.60, 0.20, 1.0]);
    quad([bx, y - pad, bw, th + 2.0 * pad], FLAT, [0.03, 0.04, 0.06, 1.0]);
    quad([bx, y - pad, bw, pad + line * if sitio == Sitio::Centro { 2.2 } else { 1.2 }], FLAT, [0.13, 0.11, 0.07, 1.0]);
    if let Some(i) = styles.iter().position(|&c| c == '>') {
        // La letra ocupa 7 de los 8 píxeles de la celda: la barra sube medio para quedar centrada.
        let sobra = (paso - line) / 2.0;
        quad([bx, y + baja(i) - 0.06 * line - sobra, bw, paso], FLAT, [0.42, 0.28, 0.06, 1.0]);
    }
    if let Some(p) = pie {
        let alto = (line * 0.08).max(1.0).floor();
        quad([x, (y + baja(p) - aire * 0.7).floor(), tw, alto], FLAT, [0.85, 0.60, 0.20, 0.55]);
    }
    for (i, &style) in styles.iter().enumerate().take(panel::LINES) {
        let colour = match style {
            panel::TITLE => [1.0, 0.76, 0.30, 1.0],
            panel::SECTION => [1.0, 0.70, 0.22, 1.0],
            panel::DIM => [0.66, 0.70, 0.74, 1.0],
            '>' => [1.0, 1.0, 1.0, 1.0],
            _ => [0.88, 0.90, 0.88, 1.0],
        };
        quad([x, y + baja(i), tw, line], [0.0, i as f32 / n, 1.0, 1.0 / n], colour);
    }
    out
}

/// How long a note shows after it is given ([`Overlay::draw_note`]: the new lighting's switch).
pub const NOTE_TIME: Duration = Duration::from_secs(3);

/// Whether a note given to show until `until` shows at `now`.
pub(crate) fn note_shows(until: std::time::Instant, now: std::time::Instant) -> bool {
    now < until
}

/// b280: hasta cuándo se ve el aviso de una partida que no se guardó, y cuándo salió.
static GUARDADO: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
static HAY_AVISO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
const AVISO_GUARDADO: Duration = Duration::from_secs(10);
/// El guardado se reintenta cada pocos segundos: mientras siga fallando, el aviso vuelve recién a este tiempo.
const ENTRE_AVISOS: Duration = Duration::from_secs(60);

/// b280: una partida no se pudo guardar: se dice en la pantalla. De cualquier hilo.
pub fn avisar_guardado() {
    use std::sync::atomic::Ordering;
    let ahora = std::time::Instant::now();
    let mut salio = GUARDADO.lock().unwrap_or_else(|e| e.into_inner());
    if toca_avisar(*salio, ahora) {
        *salio = Some(ahora);
        HAY_AVISO.store(true, Ordering::Release);
    }
}

fn toca_avisar(salio: Option<std::time::Instant>, ahora: std::time::Instant) -> bool {
    salio.is_none_or(|t| ahora.saturating_duration_since(t) >= ENTRE_AVISOS)
}

/// El aviso, mientras se vea. Sin ninguno cuesta una lectura.
pub(crate) fn aviso_guardado() -> Option<&'static str> {
    use std::sync::atomic::Ordering;
    if !HAY_AVISO.load(Ordering::Acquire) {
        return None;
    }
    let salio = GUARDADO.lock().unwrap_or_else(|e| e.into_inner());
    if salio.is_some_and(|t| t.elapsed() < AVISO_GUARDADO) {
        return Some(panel::texto_guardado());
    }
    HAY_AVISO.store(false, Ordering::Release);
    None
}

/// The notes' drawing, made ahead for one glyph height (on a thread of the device's, with the
/// overlay: no frame makes a texture or a bind group for a note): each text's image size and the
/// bind group on its image, its quads' buffer and the plate and text quads it was last written for
/// (the text, the window's size, whether the counter showed above it).
struct Notes {
    glyph: u32,
    texts: Vec<(&'static str, (u32, u32), wgpu::BindGroup)>,
    quads: wgpu::Buffer,
    written: Option<(&'static str, (u32, u32), bool)>,
}

/// A note's two quads in a `width` by `height` window: its dark plate and its text (`text`: the
/// text image's width and height in pixels), right-aligned with the counter's plate in the
/// top-right corner, glyphs `glyph` pixels high: in the counter's place, or under it while the
/// counter shows (`below`).
fn note_layout(
    text: (u32, u32),
    (width, height): (u32, u32),
    glyph: u32,
    below: bool,
) -> [[f32; QUAD_FLOATS]; 2] {
    let (fw, fh) = (width.max(1) as f32, height.max(1) as f32);
    let ch = glyph as f32;
    let (tw, th) = (text.0 as f32, text.1 as f32);
    let pad = (ch / 3.0).round();
    let margin = (ch / 2.0).round();
    // The counter's plate is two lines high with its padding; the note sits a padding under it.
    let top = if below {
        margin + 2.0 * ch + 3.0 * pad
    } else {
        margin
    };
    let clip = |[x, y, w, h]: [f32; 4]| {
        [
            x / fw * 2.0 - 1.0,
            1.0 - (y + h) / fh * 2.0,
            w / fw * 2.0,
            h / fh * 2.0,
        ]
    };
    let quad = |rect: [f32; 4], uv: [f32; 4], colour: [f32; 4]| {
        let mut q = [0.0; QUAD_FLOATS];
        q[..4].copy_from_slice(&clip(rect));
        q[4..8].copy_from_slice(&uv);
        q[8..].copy_from_slice(&colour);
        q
    };
    [
        quad(
            [
                fw - margin - tw - 2.0 * pad,
                top,
                tw + 2.0 * pad,
                th + 2.0 * pad,
            ],
            [-1.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 0.0, 0.6],
        ),
        quad(
            [fw - margin - pad - tw, top + pad, tw, th],
            [0.0, 0.0, 1.0, 1.0],
            [1.0, 1.0, 0.9, 1.0],
        ),
    ]
}

impl Overlay {
    /// The counter's drawing for the window format `format` (with the driver's `cache`, where
    /// there is one).
    pub(crate) fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        cache: Option<&wgpu::PipelineCache>,
    ) -> Overlay {
        use wgpu::ShaderStages as S;
        crate::made_here::pipeline();
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frame rate"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: S::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: S::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: S::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: std::num::NonZeroU64::new(QUAD_BYTES as u64),
                    },
                    count: None,
                },
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("frame rate"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("frame rate"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache,
        });
        let quads = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame rate"),
            size: (MAX_QUADS * QUAD_BYTES) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // El panel tiene sus propios quads: el contador y él pueden verse en el mismo frame.
        let panel_quads = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("settings panel"),
            size: (PANEL_QUADS * QUAD_BYTES) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Overlay {
            pipeline,
            format,
            layout,
            // Nearest: the glyphs are drawn at their own size.
            sampler: device.create_sampler(&wgpu::SamplerDescriptor::default()),
            quads,
            strip: None,
            made_for: None,
            count: 0,
            drawn: 0,
            panel_quads,
            panel_smooth: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("settings panel"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            panel_image: None,
            notes: None,
            reticle: None,
        }
    }

    /// La retícula propia sobre el frame que ya tiene el juego. Un solo dibujo, y sin leer imagen.
    pub(crate) fn draw_reticle(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        size: (u32, u32),
        reticle: &mando_mano::reticula::Reticula,
    ) {
        if self.reticle.is_none() {
            let quads = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("reticle"),
                size: (RETICLE_QUADS * QUAD_BYTES) as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            // El sombreador es el del contador y pide una imagen: acá no pinta nada.
            crate::made_here::texture();
            let blank = crate::loading::texture(device, queue, (1, 1, &[255; 4]));
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("reticle"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&blank),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: quads.as_entire_binding(),
                    },
                ],
            });
            self.reticle = Some((quads, group));
        }
        let Some((quads, group)) = &self.reticle else {
            return;
        };
        let mut bytes = [0u8; RETICLE_QUADS * QUAD_BYTES];
        let marks = reticle_layout(reticle, size);
        for (at, value) in bytes.chunks_exact_mut(4).zip(marks.iter().flatten()) {
            at.copy_from_slice(&value.to_le_bytes());
        }
        d3d9_stream::hitch::timed(d3d9_stream::hitch::Call::WriteBuffer, || {
            queue.write_buffer(quads, 0, &bytes)
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("reticle"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, group, &[]);
        pass.draw(0..4, 0..RETICLE_QUADS as u32);
    }

    /// El panel de ajustes ([`panel`]) sobre el frame que ya tiene el juego (y el contador, si se
    /// ve): un velo oscuro en toda la ventana, su recuadro y su texto, donde dice `sitio`; el velo,
    /// sólo en el centro. Nunca se ven dos a la vez. La imagen del
    /// texto se hace de nuevo sólo cuando el texto cambia (el jugador elige o cambia un valor), no
    /// por frame.
    pub(crate) fn draw_panel(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        (width, height): (u32, u32),
        text: &str,
        sitio: Sitio,
    ) {
        if text.is_empty() {
            return;
        }
        let styles: Vec<char> = text.split('\n').map(panel::style).collect();
        let plain = panel::plain(text);
        let cols = plain.lines().map(|l| l.chars().count()).max().unwrap_or(0) as u32;
        let (raster, stretch) = if sitio == Sitio::Centro {
            panel_scale((cols, styles.len() as u32), (width, height))
        } else if sitio == Sitio::Amplio {
            // Un cuarto más grande; lo que no es entero se achica desde el de arriba, sin dientes.
            let quiere = height as f32 / 288.0;
            let entero = quiere.ceil().max(1.0);
            (entero as u32, quiere / entero)
        } else {
            whole_scale(height as f32 / 360.0)
        };
        let hash = text_hash(text) ^ u64::from(raster);
        if !matches!(&self.panel_image, Some((h, _, _)) if *h == hash) {
            if let Some((w, h, px)) = crate::loading::text_image(&plain, raster * 8, ("Consolas", 700)) {
                crate::made_here::texture();
                let view = crate::loading::texture(device, queue, (w, h, &px));
                let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("settings panel"),
                    layout: &self.layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(if stretch < 1.0 {
                                &self.panel_smooth
                            } else {
                                &self.sampler
                            }),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: self.panel_quads.as_entire_binding(),
                        },
                    ],
                });
                self.panel_image = Some((hash, (w, h), group));
            }
        }
        let Some((_, (tw, th), group)) = self.panel_image.as_ref() else {
            return;
        };
        let size = (*tw as f32 * stretch, *th as f32 * stretch);
        let quads = panel_layout(&styles, size, (width, height), sitio);
        let mut bytes = [0u8; PANEL_QUADS * QUAD_BYTES];
        for (at, value) in bytes.chunks_exact_mut(4).zip(quads.iter().flatten()) {
            at.copy_from_slice(&value.to_le_bytes());
        }
        d3d9_stream::hitch::timed(d3d9_stream::hitch::Call::WriteBuffer, || {
            queue.write_buffer(&self.panel_quads, 0, &bytes)
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("settings panel"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, group, &[]);
        pass.draw(0..4, 0..quads.len() as u32);
        self.drawn += 1;
    }

    /// Makes the notes `texts` ahead for a window whose glyphs are `glyph` pixels high
    /// ([`glyph_height`]): each text drawn into an image (`crate::loading::text_image`, the
    /// counter's font), its texture and bind group, and their quads' buffer. On a thread of the
    /// device's, with the overlay ([`Overlay::new`]); a text no image can be made of is left out.
    pub(crate) fn prepare_notes(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        glyph: u32,
        texts: &[&'static str],
    ) {
        let quads = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("note"),
            size: (2 * QUAD_BYTES) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let texts = texts
            .iter()
            .filter_map(|&text| {
                let (w, h, px) = crate::loading::text_image(text, glyph, ("Consolas", 700))?;
                crate::made_here::texture();
                let view = crate::loading::texture(device, queue, (w, h, &px));
                let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("note"),
                    layout: &self.layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&self.sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: quads.as_entire_binding(),
                        },
                    ],
                });
                Some((text, (w, h), group))
            })
            .collect();
        self.notes = Some(Notes {
            glyph,
            texts,
            quads,
            written: None,
        });
    }

    /// The glyph height the notes were made for (none: not made).
    pub(crate) fn notes_glyph(&self) -> Option<u32> {
        self.notes.as_ref().map(|n| n.glyph)
    }

    /// Si la nota `text` está hecha para este alto de letra.
    pub(crate) fn has_note(&self, text: &str, glyph: u32) -> bool {
        self.notes
            .as_ref()
            .is_some_and(|n| n.glyph == glyph && n.texts.iter().any(|(t, _, _)| *t == text))
    }

    /// Takes `other`'s notes (made ahead with another overlay of the same format).
    pub(crate) fn take_notes(&mut self, other: Overlay) {
        self.notes = other.notes;
    }

    /// Draws the note `text` into `target`, a `width` by `height` window frame that already holds
    /// the game's frame (and the counter, when it shows: `below`, the note goes under it), after
    /// everything recorded into `encoder` so far, from the notes made ahead
    /// ([`Overlay::prepare_notes`]); its quads written again only when the text, the window's size
    /// or the counter's showing changed. False when the notes were not made for this window's
    /// glyph height (nothing drawn: the device has them made).
    pub(crate) fn draw_note(
        &mut self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        size: (u32, u32),
        text: &'static str,
        below: bool,
    ) -> bool {
        let glyph = glyph_height(size.1);
        let Some(notes) = self.notes.as_mut().filter(|n| n.glyph == glyph) else {
            return false;
        };
        let Some((_, image, group)) = notes.texts.iter().find(|(t, _, _)| *t == text) else {
            return true;
        };
        if notes.written != Some((text, size, below)) {
            notes.written = Some((text, size, below));
            let mut bytes = [0u8; 2 * QUAD_BYTES];
            let rects = note_layout(*image, size, glyph, below);
            for (b, v) in bytes.chunks_exact_mut(4).zip(rects.iter().flatten()) {
                b.copy_from_slice(&v.to_le_bytes());
            }
            d3d9_stream::hitch::timed(d3d9_stream::hitch::Call::WriteBuffer, || {
                queue.write_buffer(&notes.quads, 0, &bytes)
            });
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("note"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, group, &[]);
        pass.draw(0..4, 0..2);
        true
    }

    /// The glyph strip at `height` pixels: its cell and bind group, made when the height changed;
    /// none when Windows' GDI fails (other systems: the port's bitmap font, always drawn).
    fn strip(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        height: u32,
    ) -> Option<(u32, u32)> {
        if let Some((h, cell, _)) = &self.strip {
            if *h == height {
                return Some(*cell);
            }
        }
        self.strip = None;
        // Consolas (and the bitmap font off Windows): every glyph the same width, so the strip's
        // cells are equal.
        let (w, h, px) = crate::loading::text_image(GLYPHS, height, ("Consolas", 700))?;
        let n = GLYPHS.chars().count() as u32;
        let view = crate::loading::texture(device, queue, (w, h, &px));
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frame rate"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: self.quads.as_entire_binding(),
                },
            ],
        });
        // The strip is drawn whole; each cell a whole number of pixels wide.
        let cell = (w / n, h);
        self.strip = Some((height, cell, group));
        self.made_for = None;
        Some(cell)
    }

    /// Draws the two lines `shown` (with their generation) into `target`, a `width` by `height` window frame
    /// that already holds the game's frame: after everything recorded into `encoder` so far.
    /// Nothing before the first readout. The quads are made again only when the readout or the
    /// window's size changed.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        size: (u32, u32),
        (shown, generation): (Option<[Line; 2]>, u64),
    ) {
        let Some(shown) = shown else { return };
        let Some(cell) = self.strip(device, queue, glyph_height(size.1)) else {
            return;
        };
        if self.made_for != Some((generation, size)) {
            let mut quads = [[0.0f32; QUAD_FLOATS]; MAX_QUADS];
            let n = layout(&shown, size, cell, &mut quads);
            let mut bytes = [0u8; MAX_QUADS * QUAD_BYTES];
            for (b, v) in bytes.chunks_exact_mut(4).zip(quads.iter().flatten()) {
                b.copy_from_slice(&v.to_le_bytes());
            }
            d3d9_stream::hitch::timed(d3d9_stream::hitch::Call::WriteBuffer, || {
                queue.write_buffer(&self.quads, 0, &bytes[..n * QUAD_BYTES])
            });
            self.count = n as u32;
            self.made_for = Some((generation, size));
        }
        let Some((_, _, group)) = &self.strip else {
            return;
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("frame rate"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, group, &[]);
        pass.draw(0..4, 0..self.count);
        self.drawn += 1;
    }
}

/// Un hash de `text` para saber si la imagen del panel que hay es la suya (FNV-1a de 64 bits; un
/// texto de panel son unos cientos de bytes, una vez).
fn text_hash(text: &str) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100_0000_01b3);
    }
    hash
}

/// El panel de ajustes del launcher y de los gráficos: `L + R + -` lo abre y lo cierra en el menú
/// principal y en partida, y mientras está abierto el mando es suyo (el juego no ve ni un botón).
/// Arriba/Abajo eligen el parámetro, Izquierda/Derecha cambian el valor (y lo aplican en vivo
/// donde se puede), A aplica y guarda en disco, B o - cierran.
///
/// El panel lee settings.ini, Fallout-switch.ini y FalloutPrefs-switch.ini.
/// Sólo escribe al editar. nvhost copia los dos últimos al perfil del juego.
pub mod panel {
    mod anotar;
    mod ayuda;
    mod calculadora;
    mod experimentos;
    mod pagina;

    pub(crate) use calculadora::calculator_text;
    pub use calculadora::{calculator_open, calculator_seen, set_clocks};
    pub use pagina::{
        menu_choose, menu_custom, menu_remember, menu_rows, menu_save, menu_state, menu_undo, MenuRow,
    };

    /// Sólo al arrancar, después de entorno.txt y antes de crear el motor.
    pub fn experimentos_guardados() -> Vec<(&'static str, &'static str)> {
        experimentos::startup()
    }

    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicUsize, Ordering};
    use std::sync::Mutex;

    // El idioma es del panel. No cambia sLanguage, perfiles ni claves del motor.
    fn language_path() -> PathBuf {
        root().join("menu-language.txt")
    }

    fn load_english() -> bool {
        std::fs::read_to_string(language_path()).is_ok_and(|s| s.trim() == "en")
    }

    fn language() -> &'static AtomicBool {
        static ENGLISH: std::sync::OnceLock<AtomicBool> = std::sync::OnceLock::new();
        ENGLISH.get_or_init(|| AtomicBool::new(load_english()))
    }

    thread_local! {
        /// El menú del juego arma sus textos en el idioma del juego, que puede no ser el del panel.
        static MENU_ENGLISH: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    }

    fn english() -> bool {
        if let Some(en) = MENU_ENGLISH.get() {
            return en;
        }
        language().load(Ordering::Relaxed)
    }

    fn tr(es: &'static str, en: &'static str) -> &'static str {
        if english() {
            en
        } else {
            es
        }
    }

    /// b280: el aviso de una partida que no se guardó.
    pub(super) fn texto_guardado() -> &'static str {
        tr(
            "NO SE PUDO GUARDAR LA PARTIDA. Revisa el espacio de la SD.",
            "THE GAME COULD NOT BE SAVED. Check the space on the SD card.",
        )
    }

    fn change_language(en: bool) {
        language().store(en, Ordering::Relaxed);
        let result = write(&language_path(), if en { "en\n" } else { "es\n" });
        *SAID.lock().unwrap_or_else(|e| e.into_inner()) = Some(match result {
            Ok(()) => tr("Idioma guardado", "Language saved").into(),
            Err(_) => tr(
                "Idioma solo para esta sesion",
                "Language changed for this session only",
            )
            .into(),
        });
    }

    /// b276: fuerza de la vibracion (0 suave, 1 media, 2 fuerte). Prenderla o apagarla es del juego.
    fn vibration_path() -> PathBuf {
        root().join("vibracion.txt")
    }

    const VIBRATION_NAMES: [&str; 3] = ["suave", "media", "fuerte"];

    fn parse_vibration(text: &str) -> u8 {
        VIBRATION_NAMES.iter().position(|n| *n == text.trim()).unwrap_or(1) as u8
    }

    fn vibration_level() -> &'static AtomicU8 {
        static LEVEL: std::sync::OnceLock<AtomicU8> = std::sync::OnceLock::new();
        LEVEL.get_or_init(|| {
            AtomicU8::new(parse_vibration(&std::fs::read_to_string(vibration_path()).unwrap_or_default()))
        })
    }

    /// El nivel elegido; `nvhost` se lo pasa al hilo de la vibracion.
    pub fn vibration() -> u8 {
        vibration_level().load(Ordering::Relaxed)
    }

    /// Cambia el nivel; `true` si quedó escrito. La usan el menú rápido y «Controls».
    pub fn set_vibration(level: u8) -> bool {
        let level = level.min(2);
        vibration_level().store(level, Ordering::Relaxed);
        write(&vibration_path(), &format!("{}\n", VIBRATION_NAMES[usize::from(level)])).is_ok()
    }

    /// Uno por personaje; el 0 conserva el nombre de cuando era uno solo.
    fn controls_path(character: u32) -> PathBuf {
        root().join(match character {
            0 => "controles.txt".to_string(),
            n => format!("controles-{n}.txt"),
        })
    }

    /// b285: lo que «Controls» guarda aparte de la vibración; el texto lo arma y lo lee `mando-mano`.
    /// `None` sólo si ese personaje todavía no tiene: uno que no se pudo leer no se pisa.
    pub fn controls(character: u32) -> Option<String> {
        match std::fs::read_to_string(controls_path(character)) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            leido => Some(leido.unwrap_or_default()),
        }
    }

    /// `true` si quedó escrito.
    pub fn set_controls(character: u32, text: &str) -> bool {
        write(&controls_path(character), text).is_ok()
    }

    fn change_vibration(level: usize) {
        *SAID.lock().unwrap_or_else(|e| e.into_inner()) = Some(match set_vibration(level as u8) {
            true => tr("Vibracion guardada", "Vibration saved").into(),
            false => tr(
                "Vibracion solo para esta sesion",
                "Vibration changed for this session only",
            )
            .into(),
        });
    }

    /// Las filas, en el orden en que se ven.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    enum Row {
        Profile,
        Preset,
        Resolution,
        FrameLimit,
        FpsCounter,
        Textures,
        Multisample,
        Anisotropy,
        Ambient,
        SunShadows,
        Water,
        Distances,
        GameThreads,
        DrawingThread,
        /// Bloque 219: las opciones de imagen del launcher original (`FalloutPrefs.ini`). «Screen
        /// Effects»: ninguno, Bloom (`[BlurShader] bUseBlurShader`) o HDR (`[BlurShaderHDR]
        /// bDoHighDynamicRange`). Sin la clave, `Fallout_default.ini` deja el Bloom puesto.
        ScreenEffects,
        DepthOfField,
        RadialBlur,
        Decals,
        WaterRefractions,
        WaterDisplacement,
        TransparencyMultisample,
        /// b231: las opciones de INI medidas para el hilo principal.
        AnimationTasks,
        /// Las que faltaban del launcher original ([`EXTRAS`]).
        ActorShadows,
        ShadowResolution,
        ShadowFilter,
        ShadowDistance,
        LightDistance,
        SpecularDistance,
        TerrainNear,
        TerrainDetail,
        TreeDistance,
        WaterDepth,
        WaterReflectionSize,
        WaterReflectionDetail,
        WaterSilhouettes,
        WaterBlur,
        WaterMultisample,
        Language,
        Vibration,
        /// Lo que el port hace sobre la imagen terminada ([`crate::frame_rate::Finish`]).
        Fxaa,
        Sharpness,
        ColorStyle,
        /// La oclusión ambiental con la mitad de las muestras.
        AmbientEconomy,
    }

    /// Cuántas filas tiene la pestaña de gráficos.
    const ROW_COUNT: usize = 43;
    /// Cuántas líneas de la lista (filas y títulos de sección) se ven: se corre con el cursor.
    const VISIBLE_ROWS: usize = 15;

    const ROWS: [Row; ROW_COUNT] = [
        Row::Profile,
        Row::Preset,
        Row::Resolution,
        Row::FrameLimit,
        Row::FpsCounter,
        Row::Textures,
        Row::Multisample,
        Row::Anisotropy,
        Row::Ambient,
        Row::SunShadows,
        Row::Water,
        Row::Distances,
        Row::GameThreads,
        Row::DrawingThread,
        Row::ScreenEffects,
        Row::DepthOfField,
        Row::RadialBlur,
        Row::Decals,
        Row::WaterRefractions,
        Row::WaterDisplacement,
        Row::TransparencyMultisample,
        Row::AnimationTasks,
        Row::ActorShadows,
        Row::ShadowResolution,
        Row::ShadowFilter,
        Row::ShadowDistance,
        Row::LightDistance,
        Row::SpecularDistance,
        Row::TerrainNear,
        Row::TerrainDetail,
        Row::TreeDistance,
        Row::WaterDepth,
        Row::WaterReflectionSize,
        Row::WaterReflectionDetail,
        Row::WaterSilhouettes,
        Row::WaterBlur,
        Row::WaterMultisample,
        Row::Language,
        Row::Vibration,
        Row::Fxaa,
        Row::Sharpness,
        Row::ColorStyle,
        Row::AmbientEconomy,
    ];

    /// Las filas como se ven: por secciones. El índice de cada una sigue siendo el de [`ROWS`].
    const SECTIONS: [(&str, &str, &[Row]); 7] = [
        ("CALIDAD", "QUALITY", &[Row::Profile]),
        ("GENERAL", "GENERAL", &[
            Row::FrameLimit, Row::FpsCounter, Row::Preset, Row::Language,
            Row::Vibration,
        ]),
        ("IMAGEN", "IMAGE", &[
            Row::Resolution, Row::Textures, Row::Multisample, Row::TransparencyMultisample,
            Row::Fxaa, Row::Sharpness, Row::ColorStyle, Row::Anisotropy, Row::Ambient,
            Row::AmbientEconomy, Row::ScreenEffects, Row::DepthOfField, Row::RadialBlur, Row::Decals,
        ]),
        ("SOMBRAS Y LUCES", "SHADOWS AND LIGHTS", &[
            Row::SunShadows, Row::ActorShadows, Row::ShadowResolution, Row::ShadowFilter,
            Row::ShadowDistance, Row::LightDistance, Row::SpecularDistance,
        ]),
        ("DISTANCIAS", "DISTANCES", &[
            Row::Distances, Row::TerrainNear, Row::TerrainDetail, Row::TreeDistance,
        ]),
        ("AGUA", "WATER", &[
            Row::Water, Row::WaterReflectionSize, Row::WaterReflectionDetail,
            Row::WaterSilhouettes, Row::WaterBlur, Row::WaterRefractions,
            Row::WaterDisplacement, Row::WaterDepth, Row::WaterMultisample,
        ]),
        ("RENDIMIENTO", "PERFORMANCE", &[
            Row::GameThreads, Row::DrawingThread, Row::AnimationTasks,
        ]),
    ];

    /// La fila que queda `step` lugares más allá en la pantalla, dando la vuelta.
    fn moved(row: usize, step: isize) -> usize {
        let order = SECTIONS.iter().flat_map(|s| s.2.iter().map(|&r| r as usize));
        let order: Vec<usize> = order.collect();
        let at = order.iter().position(|&r| r == row).unwrap_or(0) as isize;
        order[(at + step).rem_euclid(order.len() as isize) as usize]
    }

    /// La primera fila de la sección que sigue o de la anterior (ZR y ZL).
    fn next_section(row: usize, step: isize) -> usize {
        let at = SECTIONS.iter().position(|s| s.2.iter().any(|&r| r as usize == row));
        let to = (at.unwrap_or(0) as isize + step).rem_euclid(SECTIONS.len() as isize);
        SECTIONS[to as usize].2[0] as usize
    }

    /// Una opción del launcher original: los nombres de sus valores y, por cada clave del INI, lo
    /// que lleva con cada uno («» no la toca).
    struct Extra {
        row: Row,
        section: &'static str,
        names: &'static [&'static str],
        keys: &'static [(&'static str, &'static [&'static str])],
    }

    /// Los valores son los de `low.ini`, `medium.ini`, `high.ini` y `veryhigh.ini` del juego.
    const EXTRAS: [Extra; 15] = [
        // Cuántos personajes con sombra, afuera / adentro.
        Extra { row: Row::ActorShadows, section: "Display",
            names: &["OFF", "2 / 2", "2 / 4", "6 / 6"], keys: &[
                ("bDrawShadows", &["0", "1", "1", "1"]),
                ("iActorShadowCountExt", &["", "2", "2", "6"]),
                ("iActorShadowCountInt", &["", "2", "4", "6"]),
            ] },
        Extra { row: Row::ShadowResolution, section: "Display",
            names: &["256", "512", "1024"],
            keys: &[("iShadowMapResolution", &["256", "512", "1024"])] },
        Extra { row: Row::ShadowFilter, section: "Display",
            names: &["OFF", "Bajo", "Alto"], keys: &[("iShadowFilter", &["0", "1", "2"])] },
        Extra { row: Row::ShadowDistance, section: "Display", names: &LEVELS,
            keys: &[("fShadowLODStartFade", &["100.0000", "200.0000", "460.0000", "1000.0000"])] },
        Extra { row: Row::LightDistance, section: "Display", names: &LEVELS,
            keys: &[("fLightLODStartFade", &["200.0000", "1000.0000", "2500.0000", "3500.0000"])] },
        Extra { row: Row::SpecularDistance, section: "Display", names: &LEVELS,
            keys: &[("fSpecularLODStartFade", &["200.0000", "500.0000", "1000.0000", "2000.0000"])] },
        Extra { row: Row::TerrainNear, section: "TerrainManager", names: &["Baja", "Alta"],
            keys: &[("fBlockLoadDistanceLow", &["25000.0000", "50000.0000"])] },
        Extra { row: Row::TerrainDetail, section: "TerrainManager",
            names: &["Bajo", "Medio", "Alto"],
            keys: &[("fSplitDistanceMult", &["0.7500", "1.0000", "1.5000"])] },
        Extra { row: Row::TreeDistance, section: "TerrainManager",
            names: &["OFF", "Baja", "Media", "Alta"],
            keys: &[("fTreeLoadDistance", &["0.0000", "25000.0000", "26000.0000", "40000.0000"])] },
        Extra { row: Row::WaterDepth, section: "Water", names: &ONOFF,
            keys: &[("bUseWaterDepth", &["0", "1"])] },
        Extra { row: Row::WaterReflectionSize, section: "Water",
            names: &["256", "512", "1024"], keys: &[
                ("iWaterReflectWidth", &["256", "512", "1024"]),
                ("iWaterReflectHeight", &["256", "512", "1024"]),
            ] },
        Extra { row: Row::WaterReflectionDetail, section: "Water", names: &ONOFF,
            keys: &[("bForceHighDetailReflections", &["0", "1"])] },
        Extra { row: Row::WaterSilhouettes, section: "Water", names: &ONOFF,
            keys: &[("bAutoWaterSilhouetteReflections", &["0", "1"])] },
        Extra { row: Row::WaterBlur, section: "Water", names: &["OFF", "Bajo", "Alto"], keys: &[
            ("bUseWaterReflectionBlur", &["0", "1", "1"]),
            ("iWaterBlurAmount", &["0", "2", "4"]),
        ] },
        Extra { row: Row::WaterMultisample, section: "Display", names: &["OFF", "4x"],
            keys: &[("iWaterMultiSamples", &["1", "4"])] },
    ];
    const LEVELS: [&str; 4] = ["Baja", "Media", "Alta", "Muy alta"];

    /// Lo que el INI tiene para una de [`EXTRAS`]: el valor y, si no es de los del menú, cómo se
    /// muestra (queda como está hasta que el jugador cambie la fila).
    fn extra_value(extra: &Extra, prefs: &str) -> (usize, Option<String>) {
        let has: Vec<Option<String>> =
            extra.keys.iter().map(|(key, _)| get(prefs, extra.section, key)).collect();
        let number = |s: &str| s.trim().parse::<f32>().ok();
        let same = |i: usize| {
            extra.keys.iter().zip(&has).all(|((_, options), raw)| {
                options[i].is_empty()
                    || raw.as_deref().and_then(number).zip(number(options[i]))
                        .is_some_and(|(a, b)| (a - b).abs() < 0.001)
            })
        };
        if let Some(i) = (0..extra.names.len()).find(|&i| same(i)) {
            return (i, None);
        }
        let shown = match has.as_slice() {
            [Some(v)] => format!("INI {v}"),
            all if all.iter().all(Option::is_none) => "Sin definir".into(),
            _ => "Personalizado".into(),
        };
        (0, Some(shown))
    }

    /// Los valores de cada fila, como se ven. Sin acentos: la fuente del overlay es ASCII.
    /// b285: el que coincide con lo elegido; si no coincide ninguno, «Personalizado» (no se elige).
    const PROFILE: [&str; 4] = ["Recomendada", "Baja", "Media", "Alta"];
    const PRESET: [&str; 2] = ["fixes", "vanilla"];
    const RESOLUTION: [&str; 5] = ["1280x720", "960x544", "1600x900", "1920x1080", "640x480"];
    const LIMITS: [&str; 4] = ["30", "40", "60", "0 (sin limite)"];
    /// Los mismos límites en número, para el pacer del backend.
    const LIMIT_VALUES: [u32; 4] = [30, 40, 60, 0];
    const ONOFF: [&str; 2] = ["OFF", "ON"];
    /// Las mismas tres del menú «Display» del juego (Large, Medium y Small).
    const TEXTURES: [&str; 3] = ["Alta", "Media", "Baja"];
    const MIP_SKIP: [u32; 3] = [0, 1, 2];
    const MULTISAMPLE: [&str; 3] = ["OFF", "2x", "4x"];
    const ANISO: [&str; 4] = ["OFF", "2x", "4x", "8x"];
    const AMBIENT: [&str; 4] = ["OFF", "0.5", "0.7", "1.0"];
    const SHADOWS: [&str; 3] = ["OFF", "Solo entorno", "Entorno + Personajes"];
    /// Bloque 27: `Switch` son las de `FalloutPrefs-switch.ini` (LOD 2,5 / 2,5 / 3,0, pasto 0).
    /// b231: de menor a mayor (antes «Cerca» mostraba más lejos que «Switch»).
    /// b285: «PC media» y «PC alta» son las de `medium.ini` y `high.ini` del juego.
    const DISTANCES: [&str; 7] =
        ["Muy cerca", "Switch", "PC media", "Cerca", "Media", "PC alta", "Alta"];
    /// Las dos opciones de hilos del launcher de nv-rs (`[nv-rs Threads]`): el índice 0 es el de
    /// fábrica en los dos (hilos en paralelo, `bSteppedThreads=0`; hilo de render propio,
    /// `bRenderThread=1`).
    const GAME_THREADS: [&str; 2] = ["En paralelo", "De a uno (lento)"];
    const DRAWING_THREAD: [&str; 2] = ["Propio", "Hilo principal"];
    const SCREEN_EFFECTS: [&str; 3] = ["Ninguno", "Bloom", "HDR"];
    const RADIAL_BLUR: [&str; 3] = ["OFF", "Bajo", "Alto"];
    /// `iMaxDecalsPerFrame`: el de la Switch (2) y los del launcher.
    const DECALS: [&str; 5] = ["0", "2", "5", "10", "50"];
    const DECAL_VALUES: [u32; 5] = [0, 2, 5, 10, 50];

    /// La resolución de cada valor, en píxeles.
    const LOD_ACTORS: [&str; 7] = ["1.5", "2.5", "2.5", "6.0", "9.0", "6.0", "15.0"];
    const LOD_OBJECTS: [&str; 7] = ["1.5", "2.5", "2.5", "4.0", "6.0", "7.5", "10.0"];
    const LOD_ITEMS: [&str; 7] = ["3.0", "3.0", "3.5", "4.0", "6.0", "4.5", "10.0"];
    const GRASS_FADE: [&str; 7] = ["0.0000", "0.0000", "3000", "3000", "5000", "5000", "7000"];
    const SIZES: [(u32, u32); 5] = [(1280, 720), (960, 544), (1600, 900), (1920, 1080), (640, 480)];

    fn values(row: Row) -> &'static [&'static str] {
        match row {
            Row::Language => &["Espanol", "English"],
            Row::Vibration => &["Suave", "Media", "Fuerte"],
            Row::Fxaa | Row::AmbientEconomy => &ONOFF,
            Row::Sharpness => &["OFF", "Baja", "Media", "Alta"],
            Row::ColorStyle => &["OFF", "Vivo", "Natural", "Contraste"],
            Row::Profile => &PROFILE,
            Row::Preset => &PRESET,
            Row::Resolution => &RESOLUTION,
            Row::FrameLimit => &LIMITS,
            Row::FpsCounter => &ONOFF,
            Row::Textures => &TEXTURES,
            Row::Multisample => &MULTISAMPLE,
            Row::Anisotropy => &ANISO,
            Row::Ambient => &AMBIENT,
            Row::SunShadows => &SHADOWS,
            Row::Water => &ONOFF,
            Row::Distances => &DISTANCES,
            Row::GameThreads => &GAME_THREADS,
            Row::DrawingThread => &DRAWING_THREAD,
            Row::ScreenEffects => &SCREEN_EFFECTS,
            Row::RadialBlur => &RADIAL_BLUR,
            Row::Decals => &DECALS,
            Row::DepthOfField
            | Row::WaterRefractions
            | Row::WaterDisplacement
            | Row::AnimationTasks
            | Row::TransparencyMultisample => &ONOFF,
            _ => EXTRAS.iter().find(|x| x.row == row).map_or(&ONOFF, |x| x.names),
        }
    }

    fn title(row: Row) -> &'static str {
        match row {
            Row::Language => "Idioma / Language",
            Row::Vibration => tr("Vibracion", "Vibration"),
            Row::Fxaa => tr("Suavizado rapido (FXAA)", "Fast smoothing (FXAA)"),
            Row::Sharpness => tr("Nitidez", "Sharpness"),
            Row::ColorStyle => tr("Color", "Color"),
            Row::AmbientEconomy => tr("Oclusion economica", "Cheaper occlusion"),
            Row::Profile => tr("Calidad grafica", "Graphics quality"),
            Row::Preset => tr("Modo de motor", "Engine mode"),
            Row::Resolution => tr("Resolucion", "Resolution"),
            Row::FrameLimit => tr("Limite de FPS", "FPS limit"),
            Row::FpsCounter => tr("Contador de FPS", "FPS counter"),
            Row::Textures => tr("Calidad de texturas", "Texture quality"),
            Row::Multisample => tr(
                "Antialiasing",
                "Anti-aliasing",
            ),
            Row::Anisotropy => tr("Filtrado anisotropico", "Anisotropic filtering"),
            Row::Ambient => tr("Oclusion ambiental", "Ambient occlusion"),
            Row::SunShadows => tr("Sombras del sol", "Sun shadows"),
            Row::Water => tr("Reflejos de agua", "Water reflections"),
            Row::GameThreads => tr("Hilos del juego", "Game threads"),
            Row::DrawingThread => tr("Hilo de dibujo", "Render thread"),
            Row::Distances => tr("Distancias de vision", "View distances"),
            Row::ScreenEffects => tr("Efectos de pantalla", "Screen effects"),
            Row::DepthOfField => tr("Profundidad de campo", "Depth of field"),
            Row::RadialBlur => tr("Desenfoque radial", "Radial blur"),
            Row::Decals => tr("Calcomanias por cuadro", "Decals per frame"),
            Row::WaterRefractions => tr("Refraccion del agua", "Water refraction"),
            Row::WaterDisplacement => tr("Ondas del agua", "Water ripples"),
            Row::TransparencyMultisample => tr("AA de transparencias", "Transparency AA"),
            Row::AnimationTasks => tr("Animaciones en tareas", "Animation tasks"),
            Row::ActorShadows => tr("Sombras de personajes", "Character shadows"),
            Row::ShadowResolution => tr("Resolucion de sombras", "Shadow resolution"),
            Row::ShadowFilter => tr("Suavizado de sombras", "Shadow smoothing"),
            Row::ShadowDistance => tr("Distancia de sombras", "Shadow distance"),
            Row::LightDistance => tr("Distancia de luces", "Light distance"),
            Row::SpecularDistance => tr("Distancia de brillos", "Specular distance"),
            Row::TerrainNear => tr("Alcance del terreno", "Terrain range"),
            Row::TerrainDetail => tr("Detalle del terreno lejano", "Distant terrain detail"),
            Row::TreeDistance => tr("Arboles lejanos", "Distant trees"),
            Row::WaterDepth => tr("Profundidad del agua", "Water depth"),
            Row::WaterReflectionSize => tr("Resolucion del reflejo", "Reflection resolution"),
            Row::WaterReflectionDetail => tr("Reflejos completos", "Full reflections"),
            Row::WaterSilhouettes => tr("Reflejos simples", "Simple reflections"),
            Row::WaterBlur => tr("Desenfoque del reflejo", "Reflection blur"),
            Row::WaterMultisample => tr("Suavizado del reflejo", "Reflection anti-aliasing"),
        }
    }

    /// Para qué sirve la fila, en una línea.
    fn hint(row: Row) -> &'static str {
        match row {
            Row::Profile => tr(
                "Cambia todo lo grafico. Baja a Alta: las del juego",
                "Sets all graphics. Low to High: the game's own",
            ),
            Row::Preset => tr(
                "fixes: con arreglos del port. vanilla: como el original",
                "fixes: with port fixes. vanilla: as the original",
            ),
            Row::Resolution => tr(
                "Mas baja: mas FPS e imagen menos nitida",
                "Lower: more FPS and a less sharp picture",
            ),
            Row::FrameLimit => tr(
                "Tope de cuadros por segundo",
                "Maximum frames per second",
            ),
            Row::FpsCounter => tr(
                "Muestra los FPS arriba a la derecha",
                "Shows FPS in the top right corner",
            ),
            Row::Textures => tr(
                "Media y baja: menos nitidas, menos memoria",
                "Medium and low: less sharp, less memory",
            ),
            Row::Multisample => tr(
                "Suaviza los bordes de los objetos",
                "Smooths object edges",
            ),
            Row::Anisotropy => tr(
                "Suelo y paredes mas nitidos vistos de costado",
                "Sharper ground and walls at an angle",
            ),
            Row::Ambient => tr(
                "Oscurece rincones y uniones",
                "Darkens corners and creases",
            ),
            Row::SunShadows => tr(
                "Sombras del sol hechas por nv-rs",
                "Sun shadows made by nv-rs",
            ),
            Row::Water => tr(
                "El agua refleja el cielo y el paisaje",
                "Water reflects the sky and landscape",
            ),
            Row::Distances => tr(
                "Personajes, objetos y pasto a lo lejos",
                "Distant characters, objects and grass",
            ),
            Row::GameThreads => tr(
                "En paralelo es lo normal y lo mas rapido",
                "Parallel is the normal and fastest choice",
            ),
            Row::DrawingThread => tr(
                "Propio es lo normal y lo mas rapido",
                "Dedicated is the normal and fastest choice",
            ),
            Row::ScreenEffects => tr(
                "Resplandor de las luces fuertes",
                "Glow around bright lights",
            ),
            Row::DepthOfField => tr(
                "Desenfoca el fondo en algunos momentos",
                "Blurs the background at some moments",
            ),
            Row::RadialBlur => tr(
                "Desenfoque por golpes y efectos",
                "Blur from hits and effects",
            ),
            Row::Decals => tr(
                "Marcas de balas y sangre que se crean por cuadro",
                "Bullet holes and blood created per frame",
            ),
            Row::WaterRefractions => tr(
                "Deforma lo que se ve bajo el agua",
                "Bends what is seen underwater",
            ),
            Row::WaterDisplacement => tr(
                "Ondas al caminar o disparar en el agua",
                "Ripples from walking or shooting in water",
            ),
            Row::TransparencyMultisample => tr(
                "Suaviza rejas y plantas. Necesita antialiasing",
                "Smooths fences and plants. Needs anti-aliasing",
            ),
            Row::AnimationTasks => tr(
                "Experimental: puede dar errores. Recomendado OFF",
                "Experimental: may cause errors. OFF recommended",
            ),
            Row::Language => tr(
                "Idioma de este menu",
                "Language of this menu",
            ),
            Row::Vibration => tr(
                "Fuerza. Se prende o apaga en el menu del juego",
                "Strength. Turn it on or off in the game's menu",
            ),
            Row::Fxaa => tr(
                "Bordes mas suaves; ablanda un poco los textos",
                "Smoother edges; softens text a little",
            ),
            Row::Sharpness => tr(
                "Resalta el detalle de la imagen",
                "Brings out detail in the image",
            ),
            Row::ColorStyle => tr(
                "Natural afloja el tono anaranjado",
                "Natural eases the orange tint",
            ),
            Row::AmbientEconomy => tr(
                "La mitad de las muestras; necesita la oclusion",
                "Half the samples; needs ambient occlusion on",
            ),
            Row::ActorShadows => tr(
                "Cuantos dan sombra: afuera / adentro",
                "How many cast shadows: outdoors / indoors",
            ),
            Row::ShadowResolution => tr(
                "Mas alto: borde mas nitido, mas trabajo de la placa",
                "Higher: sharper edges, more GPU work",
            ),
            Row::ShadowFilter => tr(
                "Bordes mas suaves en las sombras de personajes",
                "Softer edges on character shadows",
            ),
            Row::ShadowDistance => tr(
                "Hasta donde se ven las sombras de personajes",
                "How far character shadows are visible",
            ),
            Row::LightDistance => tr(
                "Hasta donde iluminan lamparas y fuegos",
                "How far lamps and fires light the scene",
            ),
            Row::SpecularDistance => tr(
                "Hasta donde se ven los brillos de metal y vidrio",
                "How far shine on metal and glass is visible",
            ),
            Row::TerrainNear => tr(
                "Hasta donde llega el terreno lejano detallado",
                "How far detailed distant terrain reaches",
            ),
            Row::TerrainDetail => tr(
                "Mas alto: montes lejanos con mas forma",
                "Higher: distant hills keep more shape",
            ),
            Row::TreeDistance => tr(
                "Hasta donde se ven los arboles",
                "How far trees are visible",
            ),
            Row::WaterDepth => tr(
                "El agua se ve mas opaca donde es mas honda",
                "Water looks thicker where it is deeper",
            ),
            Row::WaterReflectionSize => tr(
                "Nitidez de lo que se refleja en el agua",
                "Sharpness of what the water reflects",
            ),
            Row::WaterReflectionDetail => tr(
                "Refleja todo con detalle. Pesado",
                "Reflects everything in detail. Heavy",
            ),
            Row::WaterSilhouettes => tr(
                "Refleja solo siluetas donde el juego lo decide. Liviano",
                "Silhouettes only where the game allows it. Light",
            ),
            Row::WaterBlur => tr(
                "Suaviza el reflejo del agua",
                "Softens the water reflection",
            ),
            Row::WaterMultisample => tr(
                "Bordes mas suaves en el reflejo del agua",
                "Softer edges in the water reflection",
            ),
        }
    }

    /// Si la fila sólo se aplica al reiniciar el juego (el motor lee su INI al arrancar).
    // Los nombres que se guardan en INI siguen siendo los originales.
    fn display_value(value: &str) -> &str {
        if !english() {
            return value;
        }
        match value {
            "Recomendada" => "Recommended",
            "PC media" => "PC medium",
            "PC alta" => "PC high",
            "Alto" | "Alta" => "High",
            "Medio" | "Media" => "Medium",
            "Bajo" | "Baja" => "Low",
            "0 (sin limite)" => "0 (unlimited)",
            "Solo entorno" => "World only",
            "Entorno + Personajes" => "World + characters",
            "Muy alta" => "Very high",
            "Muy cerca" => "Very near",
            "Cerca" => "Near",
            "En paralelo" => "Parallel",
            "De a uno (lento)" => "Serial (slow)",
            "Propio" => "Dedicated",
            "Hilo principal" => "Main thread",
            "Suave" => "Soft",
            "Fuerte" => "Strong",
            "Ninguno" => "None",
            "Vivo" => "Vivid",
            "Contraste" => "Contrast",
            "Sin definir" => "Unset",
            "Personalizadas" | "Personalizado" => "Custom",
            "Bloom (de fabrica)" => "Bloom (default)",
            _ => value,
        }
    }

    fn timing(row: Row) -> &'static str {
        match row {
            Row::Language | Row::Vibration | Row::FrameLimit | Row::FpsCounter => tr("Inmediato", "Immediate"),
            Row::AnimationTasks | Row::Decals => tr("Al guardar", "On save"),
            Row::Distances => tr(
                "Al guardar, pasto al reiniciar",
                "On save, grass on restart",
            ),
            Row::Ambient | Row::AmbientEconomy | Row::Fxaa | Row::Sharpness | Row::ColorStyle => {
                tr("En el proximo cuadro", "Next frame")
            }
            Row::SunShadows => tr(
                "ON/OFF en vivo, nivel al reiniciar",
                "Live on/off, level on restart",
            ),
            Row::Profile => tr("Perfil completo al reiniciar", "Full profile on restart"),
            _ => tr("Al reiniciar", "On restart"),
        }
    }

    fn restarts(row: Row) -> bool {
        matches!(
            row,
            Row::Profile
                | Row::Preset
                | Row::SunShadows
                | Row::Resolution
                | Row::Textures
                | Row::Multisample
                | Row::Anisotropy
                | Row::Water
                | Row::GameThreads
                | Row::DrawingThread
                | Row::ScreenEffects
                | Row::DepthOfField
                | Row::RadialBlur
                | Row::WaterRefractions
                | Row::WaterDisplacement
                | Row::TransparencyMultisample
        ) || EXTRAS.iter().any(|x| x.row == row)
    }

    /// Lo que el panel tiene elegido (el índice de cada fila) y en qué fila está el cursor.
    struct Chosen {
        values: [usize; ROW_COUNT],
        row: usize,
        /// Bloque 28: hay cambios sin guardar (se guardan solos al cerrar o al cambiar de pestaña).
        dirty: [bool; ROW_COUNT],
        // Valores sin entrada en el selector, conservados hasta editar esa fila.
        custom: [Option<String>; ROW_COUNT],
        limit: u32,
    }

    static CHOSEN: Mutex<Option<Chosen>> = Mutex::new(None);
    static OPEN: AtomicBool = AtomicBool::new(false);
    /// Los botones en la lectura anterior (0 arriba, 1 abajo, 2 izquierda, 3 derecha, 4 A, 5 B,
    /// 6 L, 7 R, 8 ZL, 9 ZR y 10 el acorde): el panel anda por flancos, una pulsación cada vez.
    static HELD: Mutex<[bool; 11]> = Mutex::new([false; 11]);
    /// La última línea de estado (lo que dijo el disco al guardar).
    static SAID: Mutex<Option<String>> = Mutex::new(None);
    /// La pestaña que se ve: 0 gráficos, 1 nv-rs (la tabla entera del launcher), 2 mods
    /// (`.esm` / `.esp`), 3 depuración, 4 pruebas. Se cambia con L y R mientras el panel está abierto.
    static TAB: AtomicUsize = AtomicUsize::new(0);
    /// Bloque 27 (port de Switch): las pestañas (gráficos, nv-rs, mods, depuración).
    const TABS: usize = 5;
    /// Columnas y líneas del panel, las mismas en todas las pestañas: el recuadro no salta. A
    /// 1280x720 la letra entra al triple.
    pub(super) const COLUMNS: usize = 64;
    pub(super) const LINES: usize = 25;
    /// La marca de una línea va en su primer carácter y no se dibuja; `>` es la fila elegida.
    pub(super) const TITLE: char = '\u{1}';
    pub(super) const SECTION: char = '\u{2}';
    pub(super) const DIM: char = '\u{3}';

    pub(super) fn style(line: &str) -> char {
        line.chars().next().unwrap_or(' ')
    }

    /// El texto sin las marcas, como se dibuja.
    pub(super) fn plain(text: &str) -> String {
        text.replace([TITLE, SECTION, DIM], " ")
    }

    /// La carga de la batería que leyó el latido del host, en %. `u32::MAX`: todavía no se sabe.
    static BATTERY: AtomicU32 = AtomicU32::new(u32::MAX);

    /// Lo llama el latido, cada 30 s: el menú no le pregunta nada a la consola.
    pub fn set_battery(percent: Option<u32>) {
        BATTERY.store(percent.map_or(u32::MAX, |p| p.min(100)), Ordering::Relaxed);
    }

    /// La última carga que se supo, en %.
    pub fn battery() -> Option<u32> {
        Some(BATTERY.load(Ordering::Relaxed)).filter(|&p| p <= 100)
    }

    /// Lo que va a la derecha del título: vacío si no se sabe la carga.
    fn battery_text(percent: u32) -> String {
        if percent > 100 { String::new() } else { format!("{} {percent}%", tr("Bateria", "Battery")) }
    }

    /// Las dos líneas de arriba: el título con la batería y las pestañas, con la que se ve entre corchetes.
    fn header(tab: usize) -> String {
        let names = tr("Graficos nv-rs Mods Debug Pruebas", "Graphics nv-rs Mods Debug Tests");
        let mut out = format!(
            "{TITLE}{:<30}{:>width$}\n{TITLE}L ",
            tr("AJUSTES - FALLOUT: NEW VEGAS", "SETTINGS - FALLOUT: NEW VEGAS"),
            battery_text(BATTERY.load(Ordering::Relaxed)),
            width = COLUMNS - 31
        );
        for (i, name) in names.split(' ').enumerate() {
            out.push_str(&if i == tab { format!(" [{name}] ") } else { format!("  {name}  ") });
        }
        out.push_str(" R\n\n");
        out
    }

    /// El texto a su tamaño fijo: lo que no entra a lo ancho (una ruta en un error) sigue abajo.
    fn framed(text: &str) -> String {
        let mut lines: Vec<String> = Vec::new();
        for line in text.lines() {
            let c: Vec<char> = line.chars().collect();
            lines.push(c.iter().take(COLUMNS).collect());
            for rest in c.get(COLUMNS..).unwrap_or(&[]).chunks(COLUMNS - 1) {
                lines.push(std::iter::once(&' ').chain(rest).collect());
            }
        }
        lines.resize(LINES, String::new());
        lines.join("\n")
    }

    /// Bloque 27: la tabla de opciones de nv-rs, la misma que lee el host (`host::game_ini`) y
    /// muestra el launcher en la PC: sección, clave, variable, valor de fábrica y comentario.
    const NVRS_TABLE: &str = include_str!("../../host/data/game_ini.tsv");
    /// Las claves que la pestaña nv-rs no muestra: las que ya están en la de gráficos y las que en
    /// la Switch no hacen nada (ventana sin bordes, renderer, prioridad de fondo de Windows y los
    /// shaders preparados del Direct3D 9 real; el launcher también las esconde fuera de Windows).
    const NVRS_HIDDEN: [&str; 13] = [
        "sPreset",
        "bBorderless",
        "sRenderer",
        "iFrameLimit",
        "bShowFrameRate",
        "bAmbientOcclusion",
        "fAmbientOcclusionStrength",
        "bSunShadows",
        "bSunShadowsCharacters",
        "bSteppedThreads",
        "bRenderThread",
        "bNotBackground",
        "bShaderWarm",
    ];
    /// Renglones de la lista de nv-rs, títulos incluidos: abajo van la descripción y el aviso.
    const NVRS_ROWS: usize = 14;
    const MENU_LIMITS: [&str; 4] = ["0", "30", "60", "120"];

    /// Una opción de la pestaña nv-rs y lo que vale ahora (el `Fallout-switch.ini`, o la de
    /// fábrica si el archivo no la nombra).
    struct NvKey {
        section: String,
        key: String,
        value: String,
        /// El valor con el que arrancó el juego.
        base: String,
        changed: bool,
        overridden: bool,
    }

    struct NvRs {
        /// Ordenada por grupo (`ayuda`). Los títulos sólo se dibujan: el cursor nunca cae en uno.
        list: Vec<NvKey>,
        cursor: usize,
    }

    static NVRS: Mutex<Option<NvRs>> = Mutex::new(None);

    /// La fila «Modo prueba», primera de la pestaña nv-rs. Con «si», el arranque siguiente cuenta como prueba: el host
    /// no lee las claves `[nv-rs ...]` y usa sus valores de fábrica. No es una clave del juego: se guarda sola en
    /// `modo-prueba.txt` y ni el `Fallout-switch.ini` ni el `settings.ini` cambian.
    const TEST_MODE: &str = "Modo prueba";
    const TEST_MODE_NAME: &str = "Modo prueba (ignora las opciones de abajo)";
    /// Esta partida ya es una prueba por una variable de `entorno.txt`, diga lo que diga la fila.
    static TEST_BY_SCRIPT: AtomicBool = AtomicBool::new(false);

    fn test_mode_path() -> PathBuf {
        root().join("modo-prueba.txt")
    }

    /// Lo elegido en la fila «Modo prueba». Sin archivo, o con cualquier cosa que no sea `1`: no.
    pub fn test_mode_chosen() -> bool {
        read(&test_mode_path()).trim() == "1"
    }

    /// nvhost avisa, al arrancar, que las variables de `entorno.txt` ya hacen de esta partida una prueba.
    pub fn test_by_script(yes: bool) {
        TEST_BY_SCRIPT.store(yes, Ordering::Relaxed);
    }

    /// La misma selección de perfil e hilos para nvhost y el menú.
    pub fn startup_setting(section: &str, key: &str) -> Option<String> {
        get(&read(&settings_path()), section, key)
            .or_else(|| get(&read(&fallout_path()), section, key))
    }

    fn load_nvrs() -> NvRs {
        let fallout = read(&fallout_path());
        let settings = read(&settings_path());
        let test = u8::from(test_mode_chosen()).to_string();
        let test_mode = NvKey {
            section: TEST_MODE.to_string(),
            key: "bModoPrueba".to_string(),
            base: test.clone(),
            value: test,
            changed: false,
            overridden: false,
        };
        let keys = std::iter::once("nv-rs Switch\tbSaltyNX\tNVSW_SALTYNX\t0")
            .chain(NVRS_TABLE.lines())
            .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
            .filter_map(|line| {
                let mut field = line.split('\t');
                let section = field.next()?;
                let key = field.next()?;
                let variable = field.next()?;
                let default = field.next()?;
                Some((section, key, default, variable))
            })
            .filter(|(_, key, _, _)| !NVRS_HIDDEN.contains(key))
            .map(|(section, key, default, variable)| {
                let value = if section == "nv-rs Switch" {
                    get(&settings, section, key).or_else(|| get(&fallout, section, key))
                } else {
                    get(&fallout, section, key).or_else(|| get(&settings, section, key))
                }.unwrap_or_else(|| default.to_string());
                NvKey {
                    overridden: ENV_KEYS.lock().unwrap_or_else(|e| e.into_inner())
                        .iter().any(|k| k == variable),
                    section: section.to_string(),
                    key: key.to_string(),
                    base: value.clone(),
                    value,
                    changed: false,
                }
            });
        let mut list: Vec<NvKey> = std::iter::once(test_mode).chain(keys).collect();
        list.sort_by_key(|k| ayuda::order(&k.key));
        NvRs { list, cursor: 0 }
    }

    /// Los valores por los que pasa una opción con Izquierda/Derecha: las `b` son sí/no, el límite
    /// de los menús unos pocos números; el resto se ve y no se cambia acá.
    fn nvrs_values(key: &str) -> Option<&'static [&'static str]> {
        if key.starts_with('b') {
            Some(&["0", "1"])
        } else if key == "iMenuFrameLimit" {
            Some(&MENU_LIMITS)
        } else {
            None
        }
    }

    /// Un paso del mando en la pestaña nv-rs: Arriba/Abajo eligen, ZL/ZR saltan una página,
    /// Izquierda/Derecha cambian el valor y A guarda lo cambiado en `Fallout-switch.ini` (el
    /// `Fallout.ini` que nvhost le da al juego, de donde el host lee `[nv-rs ...]`) y en
    /// `settings.ini`. Todo se aplica al reiniciar el juego.
    fn pad_nvrs(pressed: &[bool; 11]) -> bool {
        let mut guard = NVRS.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_none() {
            *guard = Some(load_nvrs());
        }
        let Some(nv) = guard.as_mut() else {
            return false;
        };
        if nv.list.is_empty() {
            return false;
        }
        let last = nv.list.len() - 1;
        if pressed[0] {
            nv.cursor = if nv.cursor == 0 { last } else { nv.cursor - 1 };
        }
        if pressed[1] {
            nv.cursor = if nv.cursor == last { 0 } else { nv.cursor + 1 };
        }
        if pressed[8] {
            nv.cursor = nv.cursor.saturating_sub(MOD_ROWS);
        }
        if pressed[9] {
            nv.cursor = (nv.cursor + MOD_ROWS).min(last);
        }
        if pressed[2] || pressed[3] {
            let entry = &mut nv.list[nv.cursor];
            match nvrs_values(&entry.key) {
                Some(list) => {
                    let at = list.iter().position(|v| *v == entry.value.trim()).unwrap_or(0);
                    let next = if pressed[2] {
                        (at + list.len() - 1) % list.len()
                    } else {
                        (at + 1) % list.len()
                    };
                    entry.value = list[next].to_string();
                    entry.changed = true;
                }
                None => {
                    *SAID.lock().unwrap_or_else(|e| e.into_inner()) = Some(format!(
                        "{}: {}",
                        entry.key,
                        tr("se cambia en el .ini", "edit in the .ini file")
                    ));
                }
            }
        }
        if pressed[4] {
            save_nvrs(nv);
        }
        false
    }

    /// Guarda lo cambiado en la pestaña nv-rs en `Fallout-switch.ini` y en `settings.ini`; la fila «Modo prueba», en su
    /// propio archivo.
    fn save_nvrs(nv: &mut NvRs) {
        let mut test_said = None;
        if let Some(row) = nv.list.iter_mut().find(|k| k.changed && k.section == TEST_MODE) {
            match write(&test_mode_path(), &format!("{}\n", row.value)) {
                Ok(()) => {
                    row.changed = false;
                    test_said = Some(format!(
                        "{}: {} ({})",
                        tr("Modo prueba", "Test mode"),
                        if row.value == "1" {
                            tr("si", "yes")
                        } else {
                            "no"
                        },
                        tr("al reiniciar", "on restart")
                    ));
                }
                Err(e) => {
                    *SAID.lock().unwrap_or_else(|e| e.into_inner()) = Some(format!(
                        "{}: {e}",
                        tr("no guardo el modo prueba", "Could not save test mode")
                    ));
                    return;
                }
            }
        }
        if test_said.is_some() {
            *SAID.lock().unwrap_or_else(|e| e.into_inner()) = test_said;
        }
        let changed: Vec<&NvKey> = nv.list.iter().filter(|k| k.changed).collect();
        if changed.is_empty() {
            return;
        }
        let mut owed = files_guard();
        let files = settle(&mut owed)
            .and_then(|()| editable(&fallout_path()))
            .and_then(|f| editable(&settings_path()).map(|s| (f, s)));
        let (mut fallout, mut settings) = match files {
            Ok(files) => files,
            Err(e) => {
                *SAID.lock().unwrap_or_else(|e| e.into_inner()) =
                    Some(format!("{}: {e}", tr("No se pudo leer", "Could not read")));
                return;
            }
        };
        for k in &changed {
            fallout = set(&fallout, &k.section, &k.key, &k.value);
            settings = set(&settings, &k.section, &k.key, &k.value);
        }
        let n = changed.len();
        let made = write(&fallout_path(), &fallout).and_then(|()| write(&settings_path(), &settings));
        let saved = made.is_ok();
        *SAID.lock().unwrap_or_else(|e| e.into_inner()) = Some(match made {
            Ok(()) => format!(
                "{n} {}",
                tr(
                    "opciones guardadas en Fallout-switch.ini (al reiniciar)",
                    "settings saved to Fallout-switch.ini (on restart)"
                )
            ),
            Err(e) => format!("{}: {e}", tr("no guardo", "Could not save")),
        });
        if saved {
            for k in nv.list.iter_mut() {
                k.changed = false;
            }
        }
    }

    /// Bloque 28: guarda lo que quedó sin guardar en las pestañas de gráficos y nv-rs. Se llama al
    /// cerrar el panel (B o L + R + -) y al cambiar de pestaña: hasta el 27 sólo guardaba la A de
    /// la misma pestaña, y lo elegido en una se perdía si se guardaba en otra.
    fn save_pending() {
        {
            let mut guard = state_guard();
            if let Some(chosen) = guard.as_mut() {
                if chosen.dirty.contains(&true) && save(chosen).is_ok() {
                    chosen.dirty.fill(false);
                }
            }
        }
        let mut guard = NVRS.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(nv) = guard.as_mut() {
            if nv.list.iter().any(|k| k.changed) {
                save_nvrs(nv);
            }
        }
    }

    /// Una fila de la pestaña nv-rs.
    fn nvrs_line(k: &NvKey, cursor: char, by_script: bool) -> String {
        let is_test = k.section == TEST_MODE;
        let value = match (k.key.starts_with('b'), k.value.trim()) {
            _ if is_test && by_script && !k.changed => tr("SI (por guion)", "YES (script)"),
            (true, "1") => tr("si", "yes"),
            (true, _) => "no",
            (false, v) => v,
        };
        let mark = if k.changed { '+' } else { ' ' };
        let env = if k.overridden { '!' } else { ' ' };
        let name: String = if is_test {
            tr(TEST_MODE_NAME, "Test mode (ignore settings below)").to_string()
        } else {
            k.key.chars().take(44).collect()
        };
        format!("{cursor} {name:<44}{value:>6}{mark}{env}\n")
    }

    /// El texto de la pestaña nv-rs.
    fn nvrs_text() -> String {
        let mut guard = NVRS.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_none() {
            *guard = Some(load_nvrs());
        }
        let Some(nv) = guard.as_ref() else {
            return String::new();
        };
        let mut out = String::new();
        out.push_str(&header(1));
        out.push_str(tr(
            "\u{3}Izq/Der cambiar  ZL/ZR pagina  A guardar  B guardar y cerrar\n",
            "\u{3}Left/Right change  ZL/ZR page  A save  B save and close\n",
        ));
        out.push_str(tr(
            "\u{3}Al reiniciar   + sin guardar   ! fijado en entorno.txt\n",
            "\u{3}On restart   + unsaved   ! set by entorno.txt\n",
        ));
        let by_script = TEST_BY_SCRIPT.load(Ordering::Relaxed);
        let mut lines = Vec::with_capacity(nv.list.len() + ayuda::GROUPS.len());
        let (mut at, mut group) = (0, usize::MAX);
        for (i, k) in nv.list.iter().enumerate() {
            let own = ayuda::group(&k.key);
            if own != group {
                group = own;
                let (es, en) = ayuda::GROUPS[own];
                lines.push(format!("{SECTION}{}\n", tr(es, en)));
            }
            if i == nv.cursor {
                at = lines.len();
            }
            lines.push(nvrs_line(k, if i == nv.cursor { '>' } else { ' ' }, by_script));
        }
        let first = at.saturating_sub(NVRS_ROWS / 2).min(lines.len().saturating_sub(NVRS_ROWS));
        out.extend(lines.iter().skip(first).take(NVRS_ROWS).map(String::as_str));
        if let Some(k) = nv.list.get(nv.cursor) {
            out.push('\n');
            out.push_str(&ayuda::two_lines(ayuda::nvrs(&k.key)));
            let fixed = if nvrs_values(&k.key).is_none() {
                tr("   se cambia en el .ini", "   edit in the .ini file")
            } else {
                ""
            };
            out.push_str(&format!(
                "{DIM}{} {} {}{fixed}\n",
                nv.cursor + 1,
                tr("de", "of"),
                nv.list.len()
            ));
        }
        let said = SAID.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(line) = said.as_ref() {
            out.push_str(&format!(" {line}\n"));
        }
        out
    }

    /// Bloque 154: una entrada de la pestaña de depuración (`debug.txt`: `Etiqueta | comando`).
    struct DebugEntry {
        label: String,
        command: String,
    }

    struct Debug {
        list: Vec<DebugEntry>,
        cursor: usize,
        top: usize,
    }

    static DEBUG: Mutex<Option<Debug>> = Mutex::new(None);
    /// Las líneas de consola que pidió la pestaña de depuración, para el host (que las corre en el hilo
    /// principal del juego).
    static DEBUG_PENDING: Mutex<Vec<String>> = Mutex::new(Vec::new());

    /// La lista por defecto: viajes con `coc` (celdas de `FalloutNV.esm` y los DLC) y los comandos de
    /// desarrollador más usados. El jugador la cambia editando `debug.txt` en la SD.
    const MAP_COMMAND: &str = "tmm 1 1 0";
    const MAP_LABEL: &str = "Descubrir todo el mapa (incluye ocultos y viaje rapido)";
    const ACTIONS: &[(&str, &str, &str)] = &[
        (
            "Viaje: Goodsprings",
            "Travel: Goodsprings",
            "coc Goodsprings",
        ),
        ("Viaje: Primm", "Travel: Primm", "coc Primm"),
        ("Viaje: Novac", "Travel: Novac", "coc Novac"),
        (
            "Viaje: Camp McCarran",
            "Travel: Camp McCarran",
            "coc CampMcCarranGate",
        ),
        (
            "Viaje: Freeside (puerta norte)",
            "Travel: Freeside (north gate)",
            "coc FreesideNorthGate",
        ),
        (
            "Viaje: The Strip (puerta)",
            "Travel: The Strip (gate)",
            "coc StripFSGate",
        ),
        (
            "Viaje: Strip - Lucky 38",
            "Travel: Strip - Lucky 38",
            "coc StripLucky38",
        ),
        (
            "Viaje: Lucky 38 casino",
            "Travel: Lucky 38 casino",
            "coc Lucky38CasinoFloor01",
        ),
        (
            "Viaje: Presa Hoover",
            "Travel: Hoover Dam",
            "coc HooverDamExt",
        ),
        (
            "Viaje: Black Mountain",
            "Travel: Black Mountain",
            "coc BlackMountain",
        ),
        (
            "Viaje: HELIOS One",
            "Travel: HELIOS One",
            "coc HELIOSOneTower",
        ),
        (
            "DLC Dead Money: lobby Sierra Madre (puede romper misiones)",
            "DLC Dead Money: Sierra Madre lobby (may break quests)",
            "coc NVDLC01Lobby",
        ),
        (
            "DLC Honest Hearts: campamento Zion (puede romper misiones)",
            "DLC Honest Hearts: Zion camp (may break quests)",
            "coc NVDLC02SecSFCamp",
        ),
        (
            "DLC Old World Blues: X-8 (puede romper misiones)",
            "DLC Old World Blues: X-8 (may break quests)",
            "coc NVDLC03X8Main",
        ),
        ("Modo dios on/off", "God mode on/off", "tgm"),
        ("Atravesar paredes on/off", "No collision on/off", "tcl"),
        ("IA on/off", "AI on/off", "tai"),
        ("Camara libre on/off", "Free camera on/off", "tfc"),
        ("Ocultar interfaz on/off", "Hide interface on/off", "tm"),
        ("Hora: mediodia", "Time: noon", "set gamehour to 12"),
        ("Hora: medianoche", "Time: midnight", "set gamehour to 0"),
        (
            "Tiempo normal (timescale 30)",
            "Normal time (timescale 30)",
            "set timescale to 30",
        ),
        (
            "Tiempo lento (timescale 5)",
            "Slow time (timescale 5)",
            "set timescale to 5",
        ),
        ("+1000 chapas", "+1000 caps", "player.additem f 1000"),
        ("+1000 XP", "+1000 XP", "rewardxp 1000"),
        ("Llenar salud", "Restore health", "player.resethealth"),
        ("Matar enemigos cercanos", "Kill nearby enemies", "killall"),
        (
            MAP_LABEL,
            "Discover all locations (includes hidden and fast travel)",
            MAP_COMMAND,
        ),
    ];

    fn default_debug() -> String {
        let mut text = String::from(
            "# Etiqueta | comando / Label | command\n# Una accion por linea / One action per line. # comment, ; separator\n",
        );
        for (label, _, command) in ACTIONS {
            text.push_str(&format!("{label} | {command}\n"));
        }
        text
    }

    impl DebugEntry {
        fn display(&self) -> &str {
            if english() {
                for &(es, en, command) in ACTIONS {
                    if self.label == es && self.command == command {
                        return en;
                    }
                }
            }
            &self.label
        }
    }

    fn debug_path() -> PathBuf {
        root().join("debug.txt")
    }

    fn load_debug() -> Debug {
        let path = debug_path();
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let text = default_debug();
                let _ = write(&path, &text);
                text
            }
            Err(_) => default_debug(),
        };
        parse_debug(&text)
    }

    fn parse_debug(text: &str) -> Debug {
        let mut list: Vec<_> = text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .filter_map(|l| {
                let (label, command) = l.split_once('|')?;
                let (label, command) = (label.trim(), command.trim());
                (!command.is_empty()).then(|| DebugEntry {
                    label: label.to_string(),
                    command: command.to_string(),
                })
            })
            .collect();
        // Las SD anteriores ya tienen debug.txt. No reescribir acciones del jugador.
        if !list.iter().any(|e| {
            let mut words = e.command.split_whitespace();
            words.next().is_some_and(|w| {
                w.eq_ignore_ascii_case("tmm") || w.eq_ignore_ascii_case("ShowAllMapMarkers")
            }) && words.eq(["1", "1", "0"])
        }) {
            list.push(DebugEntry {
                label: MAP_LABEL.into(),
                command: MAP_COMMAND.into(),
            });
        }
        Debug { list, cursor: 0, top: 0 }
    }

    /// Bloque 154: las líneas de consola que pidió la pestaña de depuración desde la última llamada.
    pub fn debug_take() -> Vec<String> {
        std::mem::take(&mut *DEBUG_PENDING.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// Bloque 154: el resultado de una línea de la pestaña de depuración, en la línea de estado.
    pub fn debug_said(line: String) {
        let line = if english() {
            if let Some(cmd) = line.strip_suffix(": hecho") {
                format!("{cmd}: done")
            } else if let Some(cmd) = line.strip_suffix(": no compilo") {
                format!("{cmd}: command failed")
            } else {
                line
            }
        } else {
            line
        };
        *SAID.lock().unwrap_or_else(|e| e.into_inner()) = Some(line);
    }

    /// Un paso del mando en la pestaña de depuración: Arriba/Abajo eligen, ZL/ZR saltan una página,
    /// A corre la acción (sus comandos, separados por `;`) y el panel queda abierto.
    fn pad_debug(pressed: &[bool; 11]) -> bool {
        let mut guard = DEBUG.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_none() {
            *guard = Some(load_debug());
        }
        let Some(debug) = guard.as_mut() else {
            return false;
        };
        if debug.list.is_empty() {
            return false;
        }
        let last = debug.list.len() - 1;
        if pressed[0] {
            debug.cursor = if debug.cursor == 0 { last } else { debug.cursor - 1 };
        }
        if pressed[1] {
            debug.cursor = if debug.cursor == last { 0 } else { debug.cursor + 1 };
        }
        if pressed[8] {
            debug.cursor = debug.cursor.saturating_sub(MOD_ROWS);
        }
        if pressed[9] {
            debug.cursor = (debug.cursor + MOD_ROWS).min(last);
        }
        if pressed[4] {
            let entry = &debug.list[debug.cursor];
            let mut pending = DEBUG_PENDING.lock().unwrap_or_else(|e| e.into_inner());
            for c in entry.command.split(';').map(str::trim).filter(|c| !c.is_empty()) {
                pending.push(c.to_string());
            }
            *SAID.lock().unwrap_or_else(|e| e.into_inner()) = Some(format!(
                "{}: {}",
                tr("pedido", "requested"),
                entry.display()
            ));
        }
        if debug.cursor < debug.top {
            debug.top = debug.cursor;
        }
        if debug.cursor >= debug.top + MOD_ROWS {
            debug.top = debug.cursor + 1 - MOD_ROWS;
        }
        false
    }

    /// El texto de la pestaña de depuración.
    fn debug_text() -> String {
        let mut guard = DEBUG.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_none() {
            *guard = Some(load_debug());
        }
        let Some(debug) = guard.as_ref() else {
            return String::new();
        };
        let mut out = String::new();
        out.push_str(&header(3));
        out.push_str(tr(
            "\u{3}A ejecutar   ZL/ZR pagina   B cerrar\n",
            "\u{3}A run   ZL/ZR page   B close\n",
        ));
        out.push_str(tr(
            "\u{3}Lista editable en la SD: switch/nv-rs-switch/debug.txt\n",
            "\u{3}Edit commands in switch/nv-rs-switch/debug.txt\n",
        ));
        let end = (debug.top + MOD_ROWS).min(debug.list.len());
        for i in debug.top..end {
            let e = &debug.list[i];
            let cursor = if i == debug.cursor { '>' } else { ' ' };
            let label: String = e.display().chars().take(60).collect();
            out.push_str(&format!("{cursor} {label}\n"));
        }
        if debug.list.len() > MOD_ROWS {
            out.push_str(&format!(
                " {}-{} {} {}\n",
                debug.top + 1,
                end,
                tr("de", "of"),
                debug.list.len()
            ));
        }
        let said = SAID.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(line) = said.as_ref() {
            out.push_str(&format!(" {line}\n"));
        }
        out
    }

    /// La raíz del port en la SD, o `NV_SETTINGS_DIR` (una prueba, una copia).
    fn root() -> PathBuf {
        match std::env::var_os("NV_SETTINGS_DIR") {
            Some(dir) => PathBuf::from(dir),
            None => PathBuf::from("sdmc:/switch/nv-rs-switch"),
        }
    }

    fn settings_path() -> PathBuf {
        root().join("settings.ini")
    }

    /// Bloque 27: el panel escribe en las copias de la Switch que nvhost pone como `Fallout.ini` y
    /// `FalloutPrefs.ini` del juego en cada arranque (bloques 104 y 148). Hasta el 26 escribía en
    /// los del juego, y el arranque siguiente los pisaba: nada de lo guardado llegaba.
    fn fallout_path() -> PathBuf {
        root().join("Fallout-switch.ini")
    }

    fn prefs_path() -> PathBuf {
        root().join("FalloutPrefs-switch.ini")
    }

    /// Los mods y plugins ([`mods_carpeta::Lista`], la misma de la página «Mods» del menú principal)
    /// y en qué fila está el cursor (`top` es la primera que se ve: la lista no cabe en el panel y
    /// se corre con el cursor).
    struct Mods {
        lista: mods_carpeta::Lista,
        cursor: usize,
        top: usize,
    }

    static MODS: Mutex<Option<Mods>> = Mutex::new(None);
    /// Cuántos plugins caben a la vez en el panel.
    const MOD_ROWS: usize = 15;

    /// La lista leída del disco; `None` si esta corrida no usa la carpeta `mods` (`NVSW_MODS=0`).
    fn load_mods() -> Option<Mods> {
        mods_carpeta::Lista::actual().map(|lista| Mods { lista, cursor: 0, top: 0 })
    }

    /// Guarda el orden y los activos en `mods/orden.txt`.
    fn save_mods(mods: &Mods) {
        let said = match mods.lista.guardar() {
            Ok(()) => tr(
                "mods guardados (aplica al reiniciar)",
                "Mods saved (on restart)",
            )
            .to_string(),
            Err(e) => format!("{}: {e}", tr("no guardo los mods", "Could not save mods")),
        };
        *SAID.lock().unwrap_or_else(|e| e.into_inner()) = Some(said);
    }

    /// La pestaña que se ve (0 gráficos, 1 nv-rs, 2 mods, 3 depuración, 4 pruebas).
    pub fn tab() -> usize {
        TAB.load(Ordering::Relaxed)
    }

    /// Los vblanks por frame que pide cada límite: a 30 FPS la cadena espera dos (el present deja
    /// de pelear con el juego por el mismo vblank, que es lo que costó el # 55) y en 40, 60 o sin
    /// límite uno, porque un vblank de menos no cambia nada a 30 y duplica el trabajo a 60.
    pub fn frame_limit_vblanks(limit: u32) -> u32 {
        if limit == 30 {
            2
        } else {
            1
        }
    }

    fn read(path: &std::path::Path) -> String {
        mods_carpeta::recuperar(path);
        std::fs::read(path)
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
            .unwrap_or_default()
    }

    /// El valor de `key` en `section` (sin mayúsculas, sin comillas), como el juego lo lee.
    fn get(text: &str, section: &str, key: &str) -> Option<String> {
        let mut inside = false;
        for line in text.lines() {
            let line = line.trim_start_matches('\u{feff}').trim();
            if line.is_empty() || line.starts_with(';') {
                continue;
            }
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                inside = name.trim().eq_ignore_ascii_case(section);
                continue;
            }
            if !inside {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                if k.trim().eq_ignore_ascii_case(key) {
                    return Some(v.trim().trim_matches('"').to_string());
                }
            }
        }
        None
    }

    /// `text` con `key=value` en `section`: el valor que ya estaba, o la línea nueva detrás de la
    /// última clave de su sección, o la sección entera al final. CRLF, como los INI del juego.
    fn set(text: &str, section: &str, key: &str, value: &str) -> String {
        let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
        let mut inside = false;
        let mut last = None;
        for (i, raw) in lines.iter().enumerate() {
            let line = raw.trim_start_matches('\u{feff}').trim();
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                inside = name.trim().eq_ignore_ascii_case(section);
                if inside {
                    last = Some(i);
                }
                continue;
            }
            if !inside || line.is_empty() || line.starts_with(';') {
                continue;
            }
            if let Some((k, _)) = line.split_once('=') {
                if k.trim().eq_ignore_ascii_case(key) {
                    lines[i] = format!("{key}={value}");
                    return join(&lines);
                }
                last = Some(i);
            }
        }
        match last {
            Some(i) => lines.insert(i + 1, format!("{key}={value}")),
            None => {
                lines.push(format!("[{section}]"));
                lines.push(format!("{key}={value}"));
            }
        }
        join(&lines)
    }

    fn join(lines: &[String]) -> String {
        let mut text = lines.join("\r\n");
        text.push_str("\r\n");
        text
    }

    /// Lo que cambia queda dicho en `log.txt` (b285).
    fn write(path: &std::path::Path, text: &str) -> Result<(), String> {
        let archivo = anotar::nombre(path);
        let antes = archivo.map(|_| read(path)).unwrap_or_default();
        let made = write_file(path, text);
        match (archivo, &made) {
            (Some(archivo), Ok(())) => {
                for line in anotar::cambios(archivo, &antes, text) {
                    crate::sink::line(&line);
                }
            }
            (_, Err(e)) => crate::sink::line(&format!("[ajustes] no se pudo guardar {e}")),
            (None, Ok(())) => {}
        }
        made
    }

    fn write_file(path: &std::path::Path, text: &str) -> Result<(), String> {
        mods_carpeta::escribir(path, text.as_bytes())
    }

    /// Un archivo chico de la carpeta del port que no es de ajustes; vacío si no está.
    pub fn leer_suelto(nombre: &str) -> String {
        read(&root().join(nombre))
    }

    /// Devuelve dónde quedó, para decirlo.
    pub fn escribir_suelto(nombre: &str, texto: &str) -> Result<String, String> {
        let ruta = root().join(nombre);
        write_file(&ruta, texto)?;
        Ok(ruta.display().to_string())
    }

    /// b285: los ajustes guardados con los que arranca esta corrida, para `log.txt`. Lo que `entorno.txt` y los
    /// experimentos pisan va en sus propias líneas. Del `Fallout-switch.ini`, sólo las secciones del port.
    pub fn ajustes_al_arrancar() -> Vec<String> {
        [
            (settings_path(), ""),
            (fallout_path(), "nv-rs"),
            (prefs_path(), ""),
            (controls_path(0), ""),
            (vibration_path(), ""),
            (language_path(), ""),
        ]
        .iter()
        .filter_map(|(path, solo)| Some(anotar::todo(anotar::nombre(path)?, &read(path), solo)))
        .flatten()
        .collect()
    }

    /// Lo que pone cada perfil, en el orden de [`PROFILE`]: «Recomendada» es la que mejor anduvo en la
    /// consola; las otras, `low.ini`, `medium.ini` y `high.ini` del juego. La oclusión y las sombras del
    /// sol no son del juego: apagadas en todas. Las demás filas no son de calidad y quedan como están.
    const PROFILE_ROWS: [(Row, [usize; 4]); 30] = [
        (Row::Preset, [0, 0, 0, 0]),
        (Row::Textures, [0, 1, 0, 0]),
        (Row::Multisample, [0, 0, 0, 2]),
        (Row::Anisotropy, [1, 0, 0, 3]),
        (Row::Ambient, [0, 0, 0, 0]),
        (Row::SunShadows, [0, 0, 0, 0]),
        (Row::Water, [0, 0, 1, 1]),
        (Row::Distances, [4, 1, 2, 5]),
        (Row::ScreenEffects, [2, 1, 2, 2]),
        (Row::DepthOfField, [0, 0, 0, 1]),
        (Row::RadialBlur, [0, 0, 0, 1]),
        (Row::Decals, [1, 1, 2, 3]),
        (Row::WaterRefractions, [0, 0, 1, 1]),
        (Row::WaterDisplacement, [0, 0, 1, 1]),
        (Row::TransparencyMultisample, [0, 0, 0, 1]),
        (Row::ActorShadows, [0, 0, 2, 2]),
        (Row::ShadowResolution, [0, 0, 0, 1]),
        (Row::ShadowFilter, [0, 0, 1, 2]),
        (Row::ShadowDistance, [0, 0, 1, 2]),
        (Row::LightDistance, [0, 0, 1, 2]),
        (Row::SpecularDistance, [0, 0, 1, 2]),
        (Row::TerrainNear, [0, 0, 1, 1]),
        (Row::TerrainDetail, [0, 0, 1, 1]),
        (Row::TreeDistance, [0, 0, 1, 2]),
        (Row::WaterDepth, [0, 0, 1, 1]),
        (Row::WaterReflectionSize, [0, 0, 1, 1]),
        (Row::WaterReflectionDetail, [0, 0, 0, 0]),
        (Row::WaterSilhouettes, [1, 1, 1, 1]),
        (Row::WaterBlur, [0, 0, 0, 1]),
        (Row::WaterMultisample, [0, 0, 0, 1]),
    ];

    /// Lo que «Recomendada» fija además: 1280x720 y 30 cuadros. En el juego no son de la calidad.
    const SWITCH_ROWS: [(Row, usize); 2] = [(Row::Resolution, 0), (Row::FrameLimit, 0)];
    /// Las opciones de la pestaña de pruebas con mejora medida: se encienden al guardar el perfil.
    const SWITCH_OPTIONS: [&str; 2] = ["NVSW_CANALES_VISTA", "NVSW_ETAPAS_RAM"];

    /// Todo lo que pone el perfil `index`.
    fn profile_rows(index: usize) -> impl Iterator<Item = (Row, usize)> {
        let own = if index == 0 { &SWITCH_ROWS[..] } else { &[] };
        PROFILE_ROWS.iter().map(move |&(row, values)| (row, values[index])).chain(own.iter().copied())
    }

    /// Deja en la primera fila el perfil que coincide con lo elegido, o «Personalizado».
    fn name_profile(chosen: &mut Chosen) {
        let now = (0..PROFILE.len()).find(|&index| {
            profile_rows(index).all(|(row, value)| {
                chosen.custom[row as usize].is_none() && chosen.values[row as usize] == value
            })
        });
        let was = chosen.custom[0].is_none().then_some(chosen.values[0]);
        if now != was {
            // Con ninguno, la flecha derecha del panel va al primero.
            chosen.values[0] = now.unwrap_or(PROFILE.len() - 1);
            chosen.custom[0] = now.is_none().then(|| "Personalizado".into());
            chosen.dirty[0] = true;
        }
    }

    /// Pone en el panel el perfil `next`. `saved` es lo que hay en los INI: al pasar de largo por
    /// «Recomendada», las filas que sólo ella fija vuelven a lo guardado.
    fn choose_profile(chosen: &mut Chosen, next: usize, saved: impl FnOnce() -> Chosen) {
        let was_switch = chosen.dirty[0] && chosen.custom[0].is_none() && chosen.values[0] == 0;
        for (row, value) in profile_rows(next).chain([(Row::Profile, next)]) {
            chosen.values[row as usize] = value;
            chosen.custom[row as usize] = None;
            chosen.dirty[row as usize] = true;
        }
        if next != 0 && was_switch {
            let mut saved = saved();
            for (row, _) in SWITCH_ROWS {
                let i = row as usize;
                chosen.values[i] = saved.values[i];
                chosen.custom[i] = saved.custom[i].take();
                chosen.dirty[i] = false;
            }
        }
    }

    // El arranque registra sólo las variables explícitas, antes de abrir el panel.
    static ENV_ROWS: AtomicUsize = AtomicUsize::new(0);

    static ENV_KEYS: Mutex<Vec<String>> = Mutex::new(Vec::new());

    /// Anota el nombre de una variable de entorno.txt para marcar la fila correspondiente.
    pub fn note_override(key: &str) {
        ENV_KEYS.lock().unwrap_or_else(|e| e.into_inner()).push(key.to_owned());
        let row = match key {
            "NV_PRESET" => Row::Preset,
            "NVSW_RES" | "NVSW_DOCKED_SIZE" | "NVSW_HANDHELD_SIZE" => Row::Resolution,
            "NV_FRAME_LIMIT" => Row::FrameLimit,
            "NV_SHOW_FPS" => Row::FpsCounter,
            "NVSW_ANISO_MAX" | "NV_WGPU_ANISOTROPY" => Row::Anisotropy,
            "NV_AO" | "NV_AO_STRENGTH" => Row::Ambient,
            "NV_SUN_SHADOWS" | "NV_SUN_SHADOWS_CHARACTERS" => Row::SunShadows,
            "NV_THREADS" => Row::GameThreads,
            "NV_RENDER_THREAD" => Row::DrawingThread,
            _ => return,
        };
        ENV_ROWS.fetch_or(1 << row as usize, Ordering::Relaxed);
    }

    /// b231: una opción del juego que hace efecto sin reiniciar: su nombre en el motor y el valor.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub enum Live {
        Float(&'static str, f32),
        Int(&'static str, i32),
        Bool(&'static str, bool),
    }

    static LIVE: Mutex<Vec<Live>> = Mutex::new(Vec::new());

    /// Lo guardado desde la última llamada que el juego puede tomar en vivo (`nvhost` lo aplica en su hilo).
    pub fn take_live() -> Vec<Live> {
        std::mem::take(&mut *LIVE.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// Las filas cambiadas que el motor vuelve a leer mientras se juega. Las demás esperan al reinicio.
    fn live_changes(chosen: &Chosen) -> Vec<Live> {
        let v = &chosen.values;
        let changed = |row: Row| chosen.dirty[row as usize];
        let float = |list: &[&str], i: usize| list[i].parse::<f32>().unwrap_or(0.0);
        let mut out = Vec::new();
        if changed(Row::Distances) {
            out.push(Live::Float("fLODFadeOutMultActors:LOD", float(&LOD_ACTORS, v[11])));
            out.push(Live::Float("fLODFadeOutMultObjects:LOD", float(&LOD_OBJECTS, v[11])));
            out.push(Live::Float("fLODFadeOutMultItems:LOD", float(&LOD_ITEMS, v[11])));
        }
        if changed(Row::Decals) {
            out.push(Live::Int("iMaxDecalsPerFrame:Display", DECAL_VALUES[v[17]] as i32));
        }
        if changed(Row::AnimationTasks) {
            out.push(Live::Bool("bTaskletActorSceneGraphUpdates:General", v[21] == 1));
        }
        out
    }

    #[cfg(test)]
    mod live_tests {
        use super::*;

        /// La batería va a la derecha del título y no corre las pestañas de lugar.
        #[test]
        fn bateria_en_la_cabecera() {
            assert_eq!(battery_text(u32::MAX), "");
            assert!(battery_text(83).ends_with(" 83%"));
            for percent in [None, Some(5), Some(100), Some(250)] {
                set_battery(percent);
                let out = header(0);
                let first = plain(out.lines().next().unwrap());
                assert_eq!(first.chars().count(), COLUMNS);
                assert_eq!(first.ends_with('%'), percent.is_some());
                assert_eq!(out.lines().count(), 3);
            }
            set_battery(None);
        }

        fn chosen(cambios: &[(Row, usize)]) -> Chosen {
            let mut c = Chosen {
                values: [0; ROW_COUNT],
                row: 0,
                dirty: [false; ROW_COUNT],
                custom: std::array::from_fn(|_| None),
                limit: 0,
            };
            for &(row, value) in cambios {
                c.values[row as usize] = value;
                c.dirty[row as usize] = true;
            }
            c
        }

        #[test]
        fn rows_are_in_their_own_order() {
            for (i, row) in ROWS.iter().enumerate() {
                assert_eq!(*row as usize, i, "{row:?}");
            }
        }

        #[test]
        fn every_row_is_in_one_section_and_the_cursor_reaches_all() {
            let mut seen: Vec<usize> =
                SECTIONS.iter().flat_map(|s| s.2.iter().map(|&r| r as usize)).collect();
            seen.sort_unstable();
            assert_eq!(seen, (0..ROW_COUNT).collect::<Vec<_>>());
            let mut row = Row::Profile as usize;
            for _ in 0..ROW_COUNT {
                assert_eq!(moved(moved(row, 1), -1), row);
                row = moved(row, 1);
            }
            assert_eq!(row, Row::Profile as usize);
            assert_eq!(next_section(Row::Water as usize, 1), Row::GameThreads as usize);
            assert_eq!(next_section(Row::Preset as usize, -1), Row::Profile as usize);
            assert_eq!(next_section(Row::Profile as usize, -1), Row::GameThreads as usize);
        }

        #[test]
        fn the_launcher_options_read_back_and_keep_foreign_values() {
            for extra in &EXTRAS {
                for i in 0..extra.names.len() {
                    let mut ini = "[Display]\r\niSize W=1280\r\n".to_string();
                    for (key, options) in extra.keys {
                        assert_eq!(options.len(), extra.names.len(), "{key}");
                        if !options[i].is_empty() {
                            ini = set(&ini, extra.section, key, options[i]);
                        }
                    }
                    assert_eq!(extra_value(extra, &ini), (i, None), "{:?}", extra.row);
                }
                assert_eq!(extra_value(extra, "").1.as_deref(), Some("Sin definir"));
            }
            let trees = EXTRAS.iter().find(|x| x.row == Row::TreeDistance).unwrap();
            let ini = "[TerrainManager]\nfTreeLoadDistance=33000.0000\n";
            assert_eq!(extra_value(trees, ini).1.as_deref(), Some("INI 33000.0000"));
        }

        /// El idioma es uno para todo el programa: las pruebas que lo cambian o lo leen van de a una.
        pub(super) static LANGUAGE_TEST: Mutex<()> = Mutex::new(());

        /// Todas las filas en los dos idiomas entran en el recuadro, y el recuadro en la ventana.
        /// Con `NV_PANEL_PREVIEW` deja las imágenes (PPM) en esa carpeta.
        #[test]
        fn the_panel_fits() {
            use crate::frame_rate::{panel_layout, panel_scale, Sitio};
            let _language = LANGUAGE_TEST.lock().unwrap_or_else(|e| e.into_inner());
            let before = english();
            let mut c = chosen(&[(Row::FrameLimit, 0)]);
            for en in [false, true] {
                language().store(en, Ordering::Relaxed);
                for row in 0..ROW_COUNT {
                    c.row = row;
                    for value in 0..values(ROWS[row]).len() {
                        c.values[row] = value;
                        let raw = graphics_text(&c);
                        assert!(raw.lines().count() < LINES, "sin lugar para el aviso de guardado");
                        assert!(raw.lines().any(|l| l.starts_with('>')));
                        for l in raw.lines() {
                            assert!(l.chars().count() <= COLUMNS, "{l}");
                            assert!(l.is_ascii(), "{l}");
                        }
                        assert_eq!(framed(&raw).split('\n').count(), LINES);
                    }
                    c.values[row] = 0;
                }
                for raw in experimentos::every_page() {
                    assert!(raw.lines().count() < LINES, "sin lugar para el aviso");
                    assert_eq!(raw.lines().filter(|l| l.starts_with('>')).count(), 1);
                    for l in raw.lines() {
                        assert!(l.chars().count() <= COLUMNS && l.is_ascii(), "{l}");
                    }
                }
            }
            language().store(false, Ordering::Relaxed);
            c.row = Row::ShadowDistance as usize;
            c.custom[Row::TreeDistance as usize] = Some("INI 33000.0000".into());
            let mut pages = vec![("graficos", framed(&graphics_text(&c))), ("pruebas", framed(&experimentos::text()))];
            language().store(before, Ordering::Relaxed);
            pages.extend(the_nvrs_tab_is_grouped_and_fits());
            for (w, h) in [(1280u32, 720u32), (960, 544), (640, 480), (1600, 900), (1920, 1080)] {
                let (r, k) = panel_scale((COLUMNS as u32, LINES as u32), (w, h));
                let size = ((COLUMNS as u32 * 6 * r) as f32 * k, (LINES as u32 * 8 * r) as f32 * k);
                assert!(size.0 <= w as f32 && size.1 <= h as f32, "{w}x{h}: {size:?}");
                if (w, h) == (1280, 720) {
                    assert_eq!((r, k), (1, 3.0));
                }
                let Some(dir) = std::env::var_os("NV_PANEL_PREVIEW") else { continue };
                for (name, text) in &pages {
                    let styles: Vec<char> = text.split('\n').map(style).collect();
                    assert_eq!(styles.len(), LINES, "un color por linea dibujada");
                    let (iw, ih, px) = crate::bitmap_font::raster(&plain(text), r);
                    let mut img = vec![90u8; (w * h * 3) as usize];
                    for q in panel_layout(&styles, size, (w, h), Sitio::Centro) {
                        let (x0, y0) = ((q[0] + 1.0) / 2.0 * w as f32, (1.0 - q[1] - q[3]) / 2.0 * h as f32);
                        let (qw, qh) = (q[2] / 2.0 * w as f32, q[3] / 2.0 * h as f32);
                        for y in 0..h {
                            for x in 0..w {
                                let (u, v) = ((x as f32 + 0.5 - x0) / qw, (y as f32 + 0.5 - y0) / qh);
                                if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
                                    continue;
                                }
                                let alpha = if q[4] < 0.0 { 1.0 } else {
                                    let (fx, fy) = ((q[4] + u * q[6]) * iw as f32, (q[5] + v * q[7]) * ih as f32);
                                    let at = |x: f32, y: f32| {
                                        let (x, y) = (x.clamp(0.0, iw as f32 - 1.0) as u32, y.clamp(0.0, ih as f32 - 1.0) as u32);
                                        px[((y * iw + x) * 4 + 3) as usize] as f32 / 255.0
                                    };
                                    if k >= 1.0 { at(fx, fy) } else {
                                        let (gx, gy) = (fx - 0.5, fy - 0.5);
                                        let (tx, ty) = (gx - gx.floor(), gy - gy.floor());
                                        let (x, y) = (gx.floor(), gy.floor());
                                        (at(x, y) * (1.0 - tx) + at(x + 1.0, y) * tx) * (1.0 - ty)
                                            + (at(x, y + 1.0) * (1.0 - tx) + at(x + 1.0, y + 1.0) * tx) * ty
                                    }
                                } * q[11];
                                let i = ((y * w + x) * 3) as usize;
                                for c in 0..3 {
                                    img[i + c] = (img[i + c] as f32 * (1.0 - alpha) + q[8 + c] * 255.0 * alpha) as u8;
                                }
                            }
                        }
                    }
                    let mut out = format!("P6 {w} {h} 255\n").into_bytes();
                    out.extend(img);
                    std::fs::write(std::path::Path::new(&dir).join(format!("{name}-{w}.ppm")), out).unwrap();
                }
            }
        }

        #[test]
        fn map_command_is_added_only_when_missing() {
            let fresh = parse_debug(&default_debug());
            assert_eq!(fresh.list.len(), ACTIONS.len());
            assert_eq!(fresh.list.last().unwrap().command, MAP_COMMAND);
            for alias in ["TMM", "ShowAllMapMarkers"] {
                let text = format!("Mi mapa | {alias} 1  1 0");
                let old = parse_debug(&text);
                assert_eq!(old.list.len(), 1);
                assert_eq!(old.list[0].label, "Mi mapa");
            }
            let old = parse_debug("Solo visibles | tmm 1 1 1");
            assert_eq!(old.list.len(), 2);
            assert_eq!(old.list[1].command, MAP_COMMAND);
        }

        /// Cada opción de nv-rs tiene grupo y descripción, y cada página entra en el recuadro.
        /// Devuelve dos páginas para las imágenes. Quien llama tiene `LANGUAGE_TEST`.
        fn the_nvrs_tab_is_grouped_and_fits() -> Vec<(&'static str, String)> {
            let mut pages = Vec::new();
            let before = english();
            let nv = load_nvrs();
            let (total, last) = (nv.list.len(), ayuda::GROUPS.len() - 1);
            for k in &nv.list {
                assert_ne!(ayuda::group(&k.key), last, "sin descripcion: {}", k.key);
            }
            *NVRS.lock().unwrap() = Some(nv);
            let mut down = [false; 11];
            down[1] = true;
            for en in [false, true] {
                language().store(en, Ordering::Relaxed);
                let mut titles = std::collections::BTreeSet::new();
                for i in 0..total {
                    let raw = nvrs_text();
                    assert!(raw.lines().count() < LINES, "sin lugar para el aviso");
                    for l in raw.lines() {
                        assert!(l.chars().count() <= COLUMNS && l.is_ascii(), "{l}");
                    }
                    let key = NVRS.lock().unwrap().as_ref().unwrap().list[i].key.clone();
                    let chosen: Vec<&str> = raw.lines().filter(|l| l.starts_with('>')).collect();
                    assert_eq!(chosen.len(), 1);
                    assert!(i == 0 || chosen[0].contains(&key), "{key}");
                    titles.extend(raw.lines().filter(|l| l.starts_with(SECTION)).map(str::to_string));
                    if !en && (i == 0 || key == "bCrashFixes") {
                        pages.push((if i == 0 { "nvrs" } else { "nvrs-cierres" }, framed(&raw)));
                    }
                    pad_nvrs(&down);
                }
                assert_eq!(titles.len(), last, "cada grupo con titulo, menos el de respaldo");
                assert_eq!(NVRS.lock().unwrap().as_ref().unwrap().cursor, 0);
            }
            assert!(NVRS.lock().unwrap().as_ref().unwrap().list.iter().all(|k| !k.changed));
            *NVRS.lock().unwrap() = None;
            language().store(before, Ordering::Relaxed);
            pages
        }

        /// La única prueba que pone `NV_SETTINGS_DIR`.
        #[test]
        fn test_mode_is_kept_in_its_own_file() {
            let _language = LANGUAGE_TEST.lock().unwrap_or_else(|e| e.into_inner());
            let dir = std::env::temp_dir().join(format!("nv-modo-prueba-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            std::env::set_var("NV_SETTINGS_DIR", &dir);
            let ini = "[nv-rs Fixes]\r\nbHavokRefCounts=1\r\n";
            std::fs::write(fallout_path(), ini).unwrap();
            assert!(!test_mode_chosen());

            let mut nv = load_nvrs();
            assert_eq!((nv.list[0].section.as_str(), nv.list[0].value.as_str()), (TEST_MODE, "0"));
            assert!(nvrs_line(&nv.list[0], '>', false).contains("no"));
            assert!(nvrs_line(&nv.list[0], '>', true).contains("SI (por guion)"));
            for value in ["1", "0", "1"] {
                nv.list[0].value = value.to_string();
                nv.list[0].changed = true;
                save_nvrs(&mut nv);
                assert!(!nv.list[0].changed);
                assert_eq!(test_mode_chosen(), value == "1");
                assert_eq!(load_nvrs().list[0].value, value);
            }
            assert!(nvrs_line(&nv.list[0], '>', false).contains(" si"));
            // Ni los `.ini` ni las demás filas se enteran.
            assert_eq!(std::fs::read_to_string(fallout_path()).unwrap(), ini);
            assert!(!settings_path().exists());
            assert!(nv.list[1..].iter().all(|k| k.section != TEST_MODE && !k.changed));

            // Las filas nuevas: lo guardado se vuelve a leer igual, y lo ajeno no se toca.
            let foreign = "; comentario\r\n[Display]\r\nsAjena=queda\r\n[TerrainManager]\r\nfTreeLoadDistance=33000.0000\r\n";
            std::fs::write(prefs_path(), foreign).unwrap();
            let c = load();
            assert!(c.custom[Row::TreeDistance as usize].is_some());
            save_rows(&c).unwrap();
            assert_eq!(std::fs::read_to_string(prefs_path()).unwrap(), foreign, "sin cambios no se escribe");
            for extra in &EXTRAS {
                for value in 0..extra.names.len() {
                    let row = extra.row as usize;
                    let mut c = load();
                    let before = c.values;
                    c.values[row] = value;
                    c.custom[row] = None;
                    c.dirty[row] = true;
                    save_rows(&c).unwrap();
                    let after = load();
                    assert_eq!((after.values[row], &after.custom[row]), (value, &None), "{:?}", extra.row);
                    // El idioma es global y otra prueba lo cambia a la vez.
                    for other in (1..ROW_COUNT).filter(|&o| o != row && o != Row::Language as usize) {
                        assert_eq!(after.values[other], before[other], "{:?} cambio {:?}", extra.row, ROWS[other]);
                    }
                }
            }
            let mut c = load();
            choose_profile(&mut c, 0, load);
            save_rows(&c).unwrap();
            let after = load();
            for r in ROWS.into_iter().filter(|&r| r != Row::Language) {
                let i = r as usize;
                assert_eq!(after.values[i], c.values[i], "{r:?}");
                assert!(!c.dirty[i] || after.custom[i].is_none(), "{r:?}");
            }
            let end = std::fs::read_to_string(prefs_path()).unwrap();
            assert!(end.starts_with("; comentario\r\n[Display]\r\n") && end.contains("sAjena=queda"));
            assert!(std::fs::read_to_string(fallout_path()).unwrap().contains("bHavokRefCounts=1"));

            pagina::tests::chosen_marked_and_kept();

            std::env::remove_var("NV_SETTINGS_DIR");
            std::fs::remove_dir_all(&dir).unwrap();
        }

        #[test]
        fn the_recommended_profile_is_720p_at_30_and_leaves_the_rest_alone() {
            let row = |r: Row| r as usize;
            let mut c = chosen(&[]);
            c.values = [1; ROW_COUNT];
            c.custom[row(Row::Resolution)] = Some("INI".into());
            choose_profile(&mut c, 0, || panic!("no hace falta leer"));
            assert_eq!(SIZES[c.values[row(Row::Resolution)]], (1280, 720));
            assert_eq!(LIMIT_VALUES[c.values[row(Row::FrameLimit)]], 30);
            assert_eq!(LOD_ACTORS[c.values[row(Row::Distances)]], "9.0");
            assert_eq!(SCREEN_EFFECTS[c.values[row(Row::ScreenEffects)]], "HDR");
            assert_eq!(DECAL_VALUES[c.values[row(Row::Decals)]], 2);
            assert_eq!(MIP_SKIP[c.values[row(Row::Textures)]], 0);
            assert!(c.custom[row(Row::Resolution)].is_none());
            for r in [Row::FpsCounter, Row::GameThreads, Row::DrawingThread, Row::AnimationTasks,
                Row::Language, Row::Vibration, Row::Fxaa, Row::Sharpness, Row::ColorStyle,
                Row::AmbientEconomy] {
                assert!(!c.dirty[row(r)] && c.values[row(r)] == 1, "{r:?}");
            }
            // De largo hacia otro: la resolución y el límite vuelven a lo guardado.
            choose_profile(&mut c, 1, || {
                let mut s = chosen(&[]);
                s.values[row(Row::FrameLimit)] = 2;
                s.custom[row(Row::Resolution)] = Some("INI".into());
                s
            });
            assert_eq!(c.values[row(Row::FrameLimit)], 2);
            assert!(c.custom[row(Row::Resolution)].is_some());
            assert!(SWITCH_ROWS.iter().all(|&(r, _)| !c.dirty[row(r)]));
            choose_profile(&mut c, 2, || panic!("no hace falta leer"));
            assert_eq!(c.values[row(Row::FrameLimit)], 2);
        }

        /// Cada perfil se reconoce solo, y con cualquier fila suya cambiada es «Personalizado».
        #[test]
        fn a_profile_changed_by_hand_is_custom() {
            for index in 0..PROFILE.len() {
                let mut c = chosen(&[]);
                choose_profile(&mut c, index, || panic!("no hace falta leer"));
                for (r, value) in profile_rows(index) {
                    assert!(value < values(r).len(), "{r:?}");
                    c.values[r as usize] = (value + 1) % values(r).len();
                    name_profile(&mut c);
                    assert_eq!(c.custom[0].as_deref(), Some("Personalizado"), "{index} {r:?}");
                    c.values[r as usize] = value;
                    name_profile(&mut c);
                    assert_eq!((c.values[0], &c.custom[0]), (index, &None), "{r:?}");
                }
                // Lo que no es de calidad no lo cambia.
                c.values[Row::FpsCounter as usize] ^= 1;
                name_profile(&mut c);
                assert!(c.custom[0].is_none());
            }
        }

        /// Los perfiles del juego escriben lo mismo que sus INI.
        #[test]
        fn the_games_profiles_are_its_own_files() {
            let of = |r: Row| PROFILE_ROWS.iter().find(|x| x.0 == r).unwrap().1;
            let d = of(Row::Distances);
            assert_eq!([1, 2, 3].map(|i| LOD_ACTORS[d[i]]), ["2.5", "2.5", "6.0"]);
            assert_eq!([1, 2, 3].map(|i| LOD_OBJECTS[d[i]]), ["2.5", "2.5", "7.5"]);
            assert_eq!([1, 2, 3].map(|i| LOD_ITEMS[d[i]]), ["3.0", "3.5", "4.5"]);
            assert_eq!([1, 2, 3].map(|i| GRASS_FADE[d[i]]), ["0.0000", "3000", "5000"]);
            assert_eq!([1, 2, 3].map(|i| DECAL_VALUES[of(Row::Decals)[i]]), [2, 5, 10]);
            for (key, deben) in [
                ("bDrawShadows", ["0", "1", "1"]),
                ("iActorShadowCountInt", ["", "4", "4"]),
                ("iShadowMapResolution", ["256", "256", "512"]),
                ("fShadowLODStartFade", ["100.0000", "200.0000", "460.0000"]),
                ("fLightLODStartFade", ["200.0000", "1000.0000", "2500.0000"]),
                ("fSpecularLODStartFade", ["200.0000", "500.0000", "1000.0000"]),
                ("fBlockLoadDistanceLow", ["25000.0000", "50000.0000", "50000.0000"]),
                ("fSplitDistanceMult", ["0.7500", "1.0000", "1.0000"]),
                ("fTreeLoadDistance", ["0.0000", "25000.0000", "26000.0000"]),
                ("iWaterReflectWidth", ["256", "512", "512"]),
                ("iWaterBlurAmount", ["0", "0", "2"]),
                ("iWaterMultiSamples", ["1", "1", "4"]),
            ] {
                let extra = EXTRAS.iter().find(|x| x.keys.iter().any(|k| k.0 == key)).unwrap();
                let options = extra.keys.iter().find(|k| k.0 == key).unwrap().1;
                assert_eq!([1, 2, 3].map(|i| options[of(extra.row)[i]]), deben, "{key}");
            }
        }

        #[test]
        fn only_changed_rows_go_live() {
            assert!(live_changes(&chosen(&[])).is_empty());
            assert_eq!(live_changes(&chosen(&[(Row::Resolution, 1)])), []);
            assert_eq!(
                live_changes(&chosen(&[(Row::AnimationTasks, 1), (Row::Resolution, 1)])),
                [Live::Bool("bTaskletActorSceneGraphUpdates:General", true)]
            );
        }

        #[test]
        fn distances_grow_and_what_goes_live_needs_no_restart() {
            for list in [&LOD_ACTORS, &LOD_OBJECTS, &LOD_ITEMS] {
                // «PC alta» son los valores del juego de PC: no siguen la escala propia.
                let own = list.iter().enumerate().filter(|(i, _)| DISTANCES[*i] != "PC alta");
                let v: Vec<f32> = own.map(|(_, x)| x.parse().unwrap()).collect();
                assert!(v.windows(2).all(|w| w[0] <= w[1]), "{v:?}");
            }
            assert_eq!(live_changes(&chosen(&[(Row::Distances, 0)]))[1], Live::Float("fLODFadeOutMultObjects:LOD", 1.5));
            for row in ROWS {
                assert!(live_changes(&chosen(&[(row, 0)])).is_empty() || !restarts(row), "{row:?}");
            }
        }
    }

    fn put_finish(values: &[usize; ROW_COUNT]) {
        let level = |row: Row| values[row as usize] as u8;
        crate::frame_rate::set_finish(crate::frame_rate::Finish {
            fxaa: level(Row::Fxaa) == 1,
            sharpness: level(Row::Sharpness),
            color: level(Row::ColorStyle),
            ..Default::default()
        });
        crate::scene_light::set_economy(level(Row::AmbientEconomy) == 1);
    }

    fn apply(chosen: &Chosen, row: Row) {
        let changed = |r: Row| row == Row::Profile || row == r;
        if changed(Row::FpsCounter) {
            crate::frame_rate::show(chosen.values[4] == 1);
        }
        if [Row::Fxaa, Row::Sharpness, Row::ColorStyle, Row::AmbientEconomy].into_iter().any(changed) {
            put_finish(&chosen.values);
        }
        if changed(Row::Ambient) || changed(Row::SunShadows) {
            crate::scene_light::panel_lighting(
                changed(Row::Ambient).then_some(chosen.values[Row::Ambient as usize]),
                changed(Row::SunShadows).then_some(chosen.values[Row::SunShadows as usize] > 0),
            );
        }
        #[cfg(target_os = "horizon")]
        if changed(Row::FrameLimit) {
            wgpu_deko3d::set_present_interval(frame_limit_vblanks(LIMIT_VALUES[chosen.values[3]]));
        }
    }

    /// Guarda las tres copias de las elecciones: `settings.ini` (lo que el host lee), `Fallout.ini`
    /// y `FalloutPrefs.ini` (lo que lee el juego).
    fn save(chosen: &Chosen) -> Result<(), String> {
        let made = save_rows(chosen);
        if made.is_ok() {
            LIVE.lock().unwrap_or_else(|e| e.into_inner()).extend(live_changes(chosen));
        }
        let made = made.and_then(|()| {
            if chosen.dirty[0] && chosen.custom[0].is_none() && chosen.values[0] == 0 { experimentos::enable(&SWITCH_OPTIONS) } else { Ok(()) }
        });
        *SAID.lock().unwrap_or_else(|e| e.into_inner()) = Some(match &made {
            Ok(()) => tr("Cambios guardados", "Changes saved").into(),
            Err(e) => format!(
                "{}: {e}",
                tr("No se guardo todo", "Some changes could not be saved")
            ),
        });
        made
    }

    // Un archivo ausente puede crearse. Si existe y no se puede leer, conservarlo.
    fn editable(path: &std::path::Path) -> Result<String, String> {
        mods_carpeta::recuperar(path);
        match std::fs::read_to_string(path) {
            Ok(text) => Ok(text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    /// Los textos que «Deshacer» no pudo reponer. `None`: no se debe nada.
    type Owed = Option<[String; 3]>;

    /// Un solo hilo a la vez lee, cambia y escribe los tres INI: los tocan el menú del juego y el
    /// rápido. Es siempre el último candado que se toma.
    fn files_guard() -> std::sync::MutexGuard<'static, Owed> {
        static FILES: Mutex<Owed> = Mutex::new(None);
        FILES.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn file_paths() -> [PathBuf; 3] {
        [settings_path(), prefs_path(), fallout_path()]
    }

    /// Repone lo que se debe, y sólo lo que difiere.
    fn settle(owed: &mut Owed) -> Result<(), String> {
        if let Some(texts) = owed {
            for (path, text) in file_paths().iter().zip(texts) {
                if editable(path)? != *text {
                    write(path, text)?;
                }
            }
            *owed = None;
        }
        Ok(())
    }

    fn save_rows(chosen: &Chosen) -> Result<(), String> {
        let mut owed = files_guard();
        settle(&mut owed)?;
        let v = chosen.values;
        let mut settings = editable(&settings_path())?;
        let mut fallout = editable(&fallout_path())?;
        let mut prefs = editable(&prefs_path())?;
        let mut save_settings = false;
        let mut save_prefs = false;
        let ours = [
            (Row::Profile, "nv-rs General", "sProfile",
                chosen.custom[0].clone().unwrap_or_else(|| PROFILE[v[0]].to_string())),
            (Row::Preset, "nv-rs General", "sPreset", PRESET[v[1]].to_string()),
            (Row::FrameLimit, "nv-rs Display", "iFrameLimit", LIMIT_VALUES[v[3]].to_string()),
            (Row::FpsCounter, "nv-rs Display", "bShowFrameRate", u8::from(v[4] == 1).to_string()),
            (Row::Fxaa, "nv-rs Display", "bFxaa", v[Row::Fxaa as usize].to_string()),
            (Row::Sharpness, "nv-rs Display", "iSharpness", v[Row::Sharpness as usize].to_string()),
            (Row::ColorStyle, "nv-rs Display", "iColorStyle", v[Row::ColorStyle as usize].to_string()),
            (Row::AmbientEconomy, "nv-rs Display", "bAmbientEconomy", v[Row::AmbientEconomy as usize].to_string()),
            (Row::Ambient, "nv-rs Display", "bAmbientOcclusion", u8::from(v[8] > 0).to_string()),
            (Row::Ambient, "nv-rs Display",
                "fAmbientOcclusionStrength",
                AMBIENT[v[8].max(1)].to_string(),
            ),
            (Row::SunShadows, "nv-rs Display", "bSunShadows", u8::from(v[9] > 0).to_string()),
            (Row::SunShadows, "nv-rs Display",
                "bSunShadowsCharacters",
                u8::from(v[9] > 1).to_string(),
            ),
            // Bloque 26: las dos filas de hilos (nvhost las lee al arrancar; `entorno.txt` manda).
            (Row::GameThreads, "nv-rs Threads", "bSteppedThreads", u8::from(v[12] == 1).to_string()),
            (Row::DrawingThread, "nv-rs Threads", "bRenderThread", u8::from(v[13] == 0).to_string()),
        ];
        for (row, section, key, value) in &ours {
            if !chosen.dirty[*row as usize] {
                continue;
            }
            save_settings = true;
            settings = set(&settings, section, key, value);
            fallout = set(&fallout, section, key, value);
        }
        // Bloque 27: `bUseThreadedAI`, `iNumHWThreads` e `iMinGrassSize` quedan como los tiene
        // `Fallout-switch.ini` (0, 3 y 80, medidos en la consola); el perfil ya no los pisa.
        let (width, height) = SIZES[v[2]];
        let graphical = [
            (Row::Resolution, "Display", "iSize W", width.to_string()),
            (Row::Resolution, "Display", "iSize H", height.to_string()),
            (Row::Textures, "Display", "iTexMipMapSkip", MIP_SKIP[v[5]].to_string()),
            (Row::Multisample, "Display", "iMultiSample", [0, 2, 4][v[6]].to_string()),
            (Row::Anisotropy, "Display", "iMaxAnisotropy", [1, 2, 4, 8][v[7]].to_string()),
            (Row::Water, "Water", "bUseWaterReflections", u8::from(v[10] == 1).to_string()),
            // Bloque 27: el juego las lee de `[LOD]` y `[Grass]`; en `[Display]` no hacían nada.
            (Row::Distances, "LOD", "fLODFadeOutMultActors", LOD_ACTORS[v[11]].to_string()),
            (Row::Distances, "LOD", "fLODFadeOutMultObjects", LOD_OBJECTS[v[11]].to_string()),
            (Row::Distances, "LOD", "fLODFadeOutMultItems", LOD_ITEMS[v[11]].to_string()),
            (Row::Distances, "Grass", "fGrassStartFadeDistance", GRASS_FADE[v[11]].to_string()),
            // Bloque 219: las opciones de imagen del launcher original.
            (Row::ScreenEffects, "BlurShader", "bUseBlurShader", u8::from(v[14] == 1).to_string()),
            (Row::ScreenEffects, "BlurShaderHDR", "bDoHighDynamicRange", u8::from(v[14] == 2).to_string()),
            (Row::DepthOfField, "Imagespace", "bDoDepthOfField", v[15].to_string()),
            (Row::RadialBlur, "Imagespace", "iRadialBlurLevel", v[16].to_string()),
            (Row::Decals, "Display", "iMaxDecalsPerFrame", DECAL_VALUES[v[17]].to_string()),
            (Row::WaterRefractions, "Water", "bUseWaterRefractions", v[18].to_string()),
            (Row::WaterDisplacement, "Water", "bUseWaterDisplacements", v[19].to_string()),
            (Row::TransparencyMultisample, "Display", "bTransparencyMultisampling", v[20].to_string()),
        ];
        for (row, section, key, value) in &graphical {
            if !chosen.dirty[*row as usize] {
                continue;
            }
            save_prefs = true;
            prefs = set(&prefs, section, key, value);
            fallout = set(&fallout, section, key, value);
        }
        for extra in EXTRAS.iter().filter(|x| chosen.dirty[x.row as usize]) {
            save_prefs = true;
            for (key, options) in extra.keys {
                let value = options[v[extra.row as usize]];
                if !value.is_empty() {
                    prefs = set(&prefs, extra.section, key, value);
                    fallout = set(&fallout, extra.section, key, value);
                }
            }
        }
        // b231: el juego sólo lee ésta de Fallout.ini.
        if chosen.dirty[Row::AnimationTasks as usize] {
            fallout = set(&fallout, "General", "bTaskletActorSceneGraphUpdates", ["0", "1"][v[21]]);
        }
        if save_settings {
            write(&settings_path(), &settings)?;
        }
        if save_prefs {
            write(&prefs_path(), &prefs)?;
        }
        write(&fallout_path(), &fallout)
    }

    /// Lo elegido, leído de los INI la primera vez.
    fn load() -> Chosen {
        let settings = read(&settings_path());
        let fallout = read(&fallout_path());
        let prefs = read(&prefs_path());
        let pick = |section: &str, key: &str, list: &[&str], from: &str| {
            get(from, section, key)
                .and_then(|value| {
                    list.iter()
                        .position(|candidate| candidate.eq_ignore_ascii_case(&value))
                })
                .unwrap_or(0)
        };
        let num = |section: &str, key: &str, list: &[u32], from: &str| {
            get(from, section, key)
                .and_then(|value| value.parse::<u32>().ok())
                .and_then(|value| list.iter().position(|&candidate| candidate == value))
                .unwrap_or(0)
        };
        // nvhost elige perfil e hilos en settings. Para Display el host prefiere Fallout.
        let from = |section: &str, key: &str| {
            let (first, second) = if section == "nv-rs Display" {
                (&fallout, &settings)
            } else {
                (&settings, &fallout)
            };
            if get(first, section, key).is_some() { first.as_str() } else { second.as_str() }
        };
        let mut values = [0; ROW_COUNT];
        let mut custom: [Option<String>; ROW_COUNT] = std::array::from_fn(|_| None);
        values[1] = pick("nv-rs General", "sPreset", &PRESET, from("nv-rs General", "sPreset"));
        let limit = get(from("nv-rs Display", "iFrameLimit"), "nv-rs Display", "iFrameLimit")
            .and_then(|s| s.parse::<u32>().ok());
        values[3] = LIMIT_VALUES.iter().position(|&v| Some(v) == limit).unwrap_or(3);
        if limit != Some(LIMIT_VALUES[values[3]]) {
            custom[3] = Some(limit.map_or_else(|| "Sin definir".into(), |v| v.to_string()));
        }
        let raw = get(from("nv-rs General", "sPreset"), "nv-rs General", "sPreset");
        if !raw.is_some_and(|v| v.eq_ignore_ascii_case(PRESET[values[1]])) {
            custom[1] = Some("Personalizado".into());
        }
        values[4] = num("nv-rs Display", "bShowFrameRate", &[0, 1], from("nv-rs Display", "bShowFrameRate"));
        values[8] = if get(from("nv-rs Display", "bAmbientOcclusion"), "nv-rs Display", "bAmbientOcclusion").as_deref() == Some("1") {
            match get(from("nv-rs Display", "fAmbientOcclusionStrength"), "nv-rs Display", "fAmbientOcclusionStrength").as_deref() {
                Some("0.5") => 1,
                Some("1.0") | Some("1") => 3,
                _ => 2,
            }
        } else {
            0
        };
        values[9] = match get(from("nv-rs Display", "bSunShadows"), "nv-rs Display", "bSunShadows").as_deref() {
            Some("1") => {
                if get(from("nv-rs Display", "bSunShadowsCharacters"), "nv-rs Display", "bSunShadowsCharacters").as_deref() == Some("1") {
                    2
                } else {
                    1
                }
            }
            _ => 0,
        };
        let width = get(&prefs, "Display", "iSize W");
        let height = get(&prefs, "Display", "iSize H");
        if let (Some(w), Some(h)) = (width, height) {
            if let Some(i) = SIZES.iter().position(|&(x, y)| w == x.to_string() && h == y.to_string()) {
                values[2] = i;
            } else {
                custom[2] = Some(format!("{w}x{h}"));
            }
        } else {
            custom[2] = Some("Sin definir".into());
        }
        for (i, key, options) in [
            (5, "iTexMipMapSkip", MIP_SKIP.as_slice()),
            (6, "iMultiSample", &[0, 2, 4][..]),
            (7, "iMaxAnisotropy", &[1, 2, 4, 8][..]),
        ] {
            values[i] = num("Display", key, options, &prefs);
            // Sin suavizado, los INI del juego llevan `iMultiSample=1`.
            let raw = get(&prefs, "Display", key).map(|v| if i == 6 && v == "1" { "0".into() } else { v });
            if raw.as_ref().and_then(|s| s.parse::<u32>().ok()) != Some(options[values[i]]) {
                custom[i] = Some(raw.map_or_else(|| "Sin definir".into(), |v| format!("INI {v}")));
            }
        }
        values[10] = num("Water", "bUseWaterReflections", &[0, 1], &prefs);
        let distances = [
            ("LOD", "fLODFadeOutMultActors", LOD_ACTORS),
            ("LOD", "fLODFadeOutMultObjects", LOD_OBJECTS),
            ("LOD", "fLODFadeOutMultItems", LOD_ITEMS),
            ("Grass", "fGrassStartFadeDistance", GRASS_FADE),
        ];
        let actual = distances.map(|(section, key, _)| {
            get(&prefs, section, key).and_then(|v| v.parse::<f32>().ok())
        });
        if let Some(index) = (0..DISTANCES.len()).find(|&index| {
            distances.iter().zip(actual).all(|((_, _, options), value)| {
                value.is_some_and(|v| options[index].parse::<f32>().is_ok_and(|x| (x - v).abs() < 0.01))
            })
        }) {
            values[11] = index;
        } else {
            custom[11] = Some("Personalizadas".into());
        }
        for (index, section, key) in [
            (4, "nv-rs Display", "bShowFrameRate"),
            (8, "nv-rs Display", "bAmbientOcclusion"),
            (9, "nv-rs Display", "bSunShadows"),
            (10, "Water", "bUseWaterReflections"),
            (12, "nv-rs Threads", "bSteppedThreads"),
            (13, "nv-rs Threads", "bRenderThread"),
        ] {
            let source = if section == "Water" { prefs.as_str() } else { from(section, key) };
            if get(source, section, key).is_none() {
                custom[index] = Some("Sin definir".into());
            }
        }
        values[12] = usize::from(
            get(from("nv-rs Threads", "bSteppedThreads"), "nv-rs Threads", "bSteppedThreads").as_deref() == Some("1"),
        );
        values[13] = usize::from(
            get(from("nv-rs Threads", "bRenderThread"), "nv-rs Threads", "bRenderThread").as_deref() == Some("0"),
        );
        // Bloque 219. Sin `bUseBlurShader` en el INI vale el de `Fallout_default.ini` (1, Bloom).
        values[14] = if get(&prefs, "BlurShaderHDR", "bDoHighDynamicRange").as_deref() == Some("1") {
            2
        } else if get(&prefs, "BlurShader", "bUseBlurShader").as_deref() == Some("0") {
            0
        } else {
            1
        };
        if get(&prefs, "BlurShader", "bUseBlurShader").is_none()
            && get(&prefs, "BlurShaderHDR", "bDoHighDynamicRange").as_deref() != Some("1")
        {
            custom[14] = Some("Bloom (de fabrica)".into());
        }
        for (index, section, key, options) in [
            (15, "Imagespace", "bDoDepthOfField", &[0u32, 1][..]),
            (16, "Imagespace", "iRadialBlurLevel", &[0, 1, 2][..]),
            (17, "Display", "iMaxDecalsPerFrame", &DECAL_VALUES[..]),
            (18, "Water", "bUseWaterRefractions", &[0, 1][..]),
            (19, "Water", "bUseWaterDisplacements", &[0, 1][..]),
            (20, "Display", "bTransparencyMultisampling", &[0, 1][..]),
        ] {
            values[index] = num(section, key, options, &prefs);
            let raw = get(&prefs, section, key);
            if raw.as_ref().and_then(|s| s.parse::<u32>().ok()) != Some(options[values[index]]) {
                custom[index] = Some(raw.map_or_else(|| "Sin definir".into(), |v| format!("INI {v}")));
            }
        }
        match get(&fallout, "General", "bTaskletActorSceneGraphUpdates").as_deref() {
            Some("0") => values[21] = 0,
            Some("1") => values[21] = 1,
            raw => custom[21] = Some(raw.map_or_else(|| "Sin definir".into(), |v| format!("INI {v}"))),
        }
        for extra in &EXTRAS {
            let i = extra.row as usize;
            (values[i], custom[i]) = extra_value(extra, &prefs);
        }
        values[Row::Language as usize] = usize::from(english());
        values[Row::Vibration as usize] = usize::from(vibration());
        for (row, key) in [(Row::Fxaa, "bFxaa"), (Row::Sharpness, "iSharpness"), (Row::ColorStyle, "iColorStyle"),
            (Row::AmbientEconomy, "bAmbientEconomy")] {
            let levels = &[0, 1, 2, 3][..self::values(row).len()];
            values[row as usize] = num("nv-rs Display", key, levels, from("nv-rs Display", key));
        }
        let mut chosen = Chosen {
            values,
            row: 0,
            dirty: [false; ROW_COUNT],
            custom,
            limit: std::env::var("NV_FRAME_LIMIT").ok()
                .and_then(|s| s.trim().parse::<u32>().ok()).or(limit).unwrap_or(0),
        };
        name_profile(&mut chosen);
        chosen.dirty[0] = false;
        chosen
    }

    /// Carga la configuración sin crear archivos ni seleccionar un perfil.
    pub fn load_settings() {
        if let Some(chosen) = state_guard().as_ref() {
            put_finish(&chosen.values);
        }
    }

    /// Si el panel está abierto (el juego no debe ver ningún botón).
    pub fn open() -> bool {
        OPEN.load(Ordering::Relaxed)
    }

    /// `L + R + -` mantenido: abre el panel o lo cierra, una vez por pulsación, y devuelve `true`
    /// mientras el acorde sea suyo: el que lo llamó no manda al juego ni un botón de ese paso (el
    /// `-` que lo abre no puede, además, contar como «cerrar» en el mismo paso).
    pub fn chord(held: bool) -> bool {
        let mut state = HELD.lock().unwrap_or_else(|e| e.into_inner());
        let was = state[10];
        state[10] = held;
        if !held || was {
            return held;
        }
        let now = !OPEN.load(Ordering::Relaxed);
        if !now {
            save_pending();
        }
        OPEN.store(now, Ordering::Relaxed);
        // La página «Mods» del menú principal pudo cambiar la lista: se vuelve a leer.
        *MODS.lock().unwrap_or_else(|e| e.into_inner()) = None;
        true
    }

    /// Un paso del panel con el mando (`held` de cada botón). Devuelve `true` cuando este paso lo
    /// cerró, para que el que lo llamó no deje pasar la misma pulsación al juego.
    #[allow(clippy::too_many_arguments)]
    pub fn pad(
        up: bool,
        down: bool,
        left: bool,
        right: bool,
        a: bool,
        b: bool,
        l: bool,
        r: bool,
        zl: bool,
        zr: bool,
    ) -> bool {
        let mut state = HELD.lock().unwrap_or_else(|e| e.into_inner());
        let held = [up, down, left, right, a, b, l, r, zl, zr];
        let mut pressed = [false; 11];
        for (i, &now) in held.iter().enumerate() {
            pressed[i] = now && !state[i];
            state[i] = now;
        }
        if pressed[5] {
            save_pending();
            OPEN.store(false, Ordering::Relaxed);
            return true;
        }
        if pressed[6] || pressed[7] {
            save_pending();
        }
        // L y R cambian de pestaña.
        if pressed[6] {
            TAB.store((TAB.load(Ordering::Relaxed) + TABS - 1) % TABS, Ordering::Relaxed);
        }
        if pressed[7] {
            TAB.store((TAB.load(Ordering::Relaxed) + 1) % TABS, Ordering::Relaxed);
        }
        if TAB.load(Ordering::Relaxed) == 1 {
            return pad_nvrs(&pressed);
        }
        if TAB.load(Ordering::Relaxed) == 2 {
            return pad_mods(&pressed);
        }
        if TAB.load(Ordering::Relaxed) == 3 {
            return pad_debug(&pressed);
        }
        if TAB.load(Ordering::Relaxed) == 4 {
            return experimentos::pad(&pressed);
        }
        let mut guard = state_guard();
        let Some(chosen) = guard.as_mut() else {
            return false;
        };
        if pressed[0] {
            chosen.row = moved(chosen.row, -1);
        }
        if pressed[1] {
            chosen.row = moved(chosen.row, 1);
        }
        if pressed[8] {
            chosen.row = next_section(chosen.row, -1);
        }
        if pressed[9] {
            chosen.row = next_section(chosen.row, 1);
        }
        if pressed[2] || pressed[3] {
            let row = ROWS[chosen.row];
            let count = values(row).len();
            let at = chosen.values[chosen.row];
            let next = if chosen.custom[chosen.row].is_some() {
                if pressed[2] { count - 1 } else { 0 }
            } else if pressed[2] {
                (at + count - 1) % count
            } else {
                (at + 1) % count
            };
            if row == Row::Language {
                chosen.values[chosen.row] = next;
                change_language(next == 1);
                return false;
            }
            if row == Row::Vibration {
                chosen.values[chosen.row] = next;
                change_vibration(next);
                return false;
            }
            choose_value(chosen, row, next);
        }
        if pressed[4] && chosen.dirty.contains(&true) && save(chosen).is_ok() {
            chosen.dirty.fill(false);
        }
        false
    }

    /// Pone un valor en una fila de gráficos, desde el panel o desde el menú del juego.
    fn choose_value(chosen: &mut Chosen, row: Row, next: usize) {
        let i = row as usize;
        if row == Row::Profile {
            // `was_switch` mira el perfil anterior: `values[0]` todavía es ése.
            choose_profile(chosen, next, load);
        } else {
            chosen.values[i] = next;
            chosen.custom[i] = None;
            chosen.dirty[i] = true;
            name_profile(chosen);
        }
        if matches!(row, Row::Profile | Row::FrameLimit) {
            chosen.limit = LIMIT_VALUES[chosen.values[3]];
        }
        apply(chosen, row);
    }

    /// Un paso del mando en la pestaña de mods: Arriba/Abajo eligen, A activa o desactiva, ZL/ZR
    /// suben y bajan la prioridad. Cada cambio se guarda al momento y vale desde el arranque que viene.
    fn pad_mods(pressed: &[bool; 11]) -> bool {
        let mut guard = MODS.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_none() {
            *guard = load_mods();
        }
        let Some(mods) = guard.as_mut() else {
            return false;
        };
        if mods.lista.entradas.is_empty() {
            return false;
        }
        let last = mods.lista.entradas.len() - 1;
        if pressed[0] {
            mods.cursor = if mods.cursor == 0 { last } else { mods.cursor - 1 };
        }
        if pressed[1] {
            mods.cursor = if mods.cursor == last { 0 } else { mods.cursor + 1 };
        }
        if pressed[8] || pressed[9] {
            if let Some(to) = mods.lista.mover(mods.cursor, !pressed[8]) {
                mods.cursor = to;
                save_mods(mods);
            }
        }
        if pressed[4] {
            if mods.lista.alternar(mods.cursor) {
                save_mods(mods);
            } else {
                *SAID.lock().unwrap_or_else(|e| e.into_inner()) = Some(
                    tr(
                        "FalloutNV.esm se queda activo: el juego no arranca sin el",
                        "FalloutNV.esm must stay enabled for the game to start",
                    )
                    .into(),
                );
            }
        }
        // El cursor se queda a la vista.
        if mods.cursor < mods.top {
            mods.top = mods.cursor;
        }
        if mods.cursor >= mods.top + MOD_ROWS {
            mods.top = mods.cursor + 1 - MOD_ROWS;
        }
        false
    }

    fn state_guard() -> std::sync::MutexGuard<'static, Option<Chosen>> {
        let mut guard = CHOSEN.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_none() {
            let chosen = load();
            pagina::remember(&chosen);
            *guard = Some(chosen);
        }
        guard
    }

    /// El límite de frames pedido, en vivo (0: sin límite).
    pub fn frame_limit() -> u32 {
        let guard = CHOSEN.lock().unwrap_or_else(|e| e.into_inner());
        guard
            .as_ref()
            .map_or(0, |chosen| chosen.limit)
    }

    /// El texto del panel, a su tamaño fijo ([`framed`]).
    pub fn text() -> String {
        framed(&match TAB.load(Ordering::Relaxed) {
            1 => nvrs_text(),
            2 => mods_text(),
            3 => debug_text(),
            4 => experimentos::text(),
            _ => state_guard().as_ref().map_or_else(String::new, graphics_text),
        })
    }

    /// La pestaña de gráficos: una ventana de la lista que sigue al cursor, para qué sirve la fila
    /// elegida y los botones.
    fn graphics_text(chosen: &Chosen) -> String {
        let mut lines = Vec::with_capacity(ROW_COUNT + SECTIONS.len());
        let mut at = 0;
        for (es, en, rows) in SECTIONS {
            lines.push(format!("{SECTION}{}", tr(es, en)));
            for &row in rows {
                let i = row as usize;
                let here = i == chosen.row;
                if here {
                    at = lines.len();
                }
                let env = if ENV_ROWS.load(Ordering::Relaxed) & (1 << i) != 0 { '!' } else { ' ' };
                let star = if restarts(row) { '*' } else { ' ' };
                let value = chosen.custom[i].as_deref().unwrap_or(values(row)[chosen.values[i]]);
                let value: String = display_value(value).chars().take(24).collect();
                let (cursor, value) =
                    if here { ('>', format!("< {value} >")) } else { (' ', format!("{value}  ")) };
                lines.push(format!("{cursor}  {:<29}{value:>29}{star}{env}", title(row)));
            }
        }
        let first = at.saturating_sub(VISIBLE_ROWS / 2).min(lines.len() - VISIBLE_ROWS);
        let mut out = header(0);
        for line in &lines[first..first + VISIBLE_ROWS] {
            out.push_str(line);
            out.push('\n');
        }
        let row = ROWS[chosen.row];
        out.push_str(&format!("\n {}\n", hint(row)));
        let said = SAID.lock().unwrap_or_else(|e| e.into_inner());
        out.push_str(&format!(
            "{DIM}{}: {}\n",
            tr("Se aplica", "Applies"),
            timing(row).to_lowercase()
        ));
        out.push_str(tr(
            "\u{3}* al reiniciar   ! fijado en entorno.txt   ZL/ZR seccion\n",
            "\u{3}* on restart   ! set by entorno.txt   ZL/ZR section\n",
        ));
        out.push_str(tr(
            "\u{3}Izq/Der cambiar   A guardar   B guardar y cerrar\n",
            "\u{3}Left/Right change   A save   B save and close\n",
        ));
        if let Some(line) = said.as_ref() {
            out.push_str(&format!(" {line}\n"));
        }
        out
    }

    /// El texto de la pestaña de mods: la cabecera, los plugins que caben (con `[X]` el activo y
    /// `>` el elegido), cuántos hay de cada clase y el aviso de que se aplica al reiniciar.
    fn mods_text() -> String {
        let mut guard = MODS.lock().unwrap_or_else(|e| e.into_inner());
        if guard.is_none() {
            *guard = load_mods();
        }
        let Some(mods) = guard.as_ref() else {
            return tr(
                " Los mods estan apagados (NVSW_MODS=0)\n",
                " Mods disabled (NVSW_MODS=0)\n",
            )
            .into();
        };
        let mut out = String::new();
        out.push_str(&header(2));
        out.push_str(tr(
            "\u{3}A activar/desactivar   ZL/ZR prioridad   B cerrar\n",
            "\u{3}A enable/disable   ZL/ZR priority   B close\n",
        ));
        let entradas = &mods.lista.entradas;
        let plugins = entradas.iter().filter(|m| m.clase == mods_carpeta::Clase::Plugin).count();
        let active = entradas.iter().filter(|m| m.activo).count();
        out.push_str(&format!(
            " {} {}, {plugins} {}, {active} {}\n",
            entradas.len() - plugins,
            tr("de la carpeta mods", "in mods folder"),
            tr("plugins de Data", "plugins in Data"),
            tr("activos", "active")
        ));
        let end = (mods.top + MOD_ROWS).min(entradas.len());
        for i in mods.top..end {
            let m = &entradas[i];
            let cursor = if i == mods.cursor { '>' } else { ' ' };
            let check = if m.activo { 'X' } else { ' ' };
            // La fuente del overlay es ASCII y el panel es ancho: lo que no entra se corta.
            let name: String = m.nombre.chars().take(44).collect();
            out.push_str(&format!("{cursor} [{check}] {name}\n"));
        }
        if entradas.len() > MOD_ROWS {
            out.push_str(&format!(
                " {}-{} {} {}\n",
                mods.top + 1,
                end,
                tr("de", "of"),
                entradas.len()
            ));
        }
        out.push_str(tr(
            "\u{3}Los cambios se aplican al reiniciar el juego\n",
            "\u{3}Changes take effect when the game restarts\n",
        ));
        let said = SAID.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(line) = said.as_ref() {
            out.push_str(&format!(" {line}\n"));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cada rayita del mismo grosor a cualquier abertura, simétrica alrededor del centro y con su borde debajo.
    #[test]
    fn la_reticula_se_abre_pareja_y_en_pixeles_enteros() {
        let size = (1280u32, 720u32);
        let px = |q: &[f32; QUAD_FLOATS]| {
            let left = (q[0] + 1.0) * 640.0;
            let bottom = (1.0 - q[1]) * 360.0;
            [left, bottom - q[3] * 360.0, q[2] * 640.0, q[3] * 360.0]
        };
        for abertura in [0.0, 0.013, 0.05, 0.31] {
            let r = mando_mano::reticula::Reticula { centro: [0.1, -0.2], abertura, color: [0.2, 0.9, 0.4] };
            let quads = reticle_layout(&r, size);
            for v in quads.iter().flat_map(px) {
                assert!((v - v.round()).abs() < 1e-2, "{v}");
            }
            let [dot, left, right, up, down] = [5, 6, 7, 8, 9].map(|i| px(&quads[i]).map(f32::round));
            assert_eq!([dot[2], dot[3]], [2.0, 2.0]);
            assert_eq!([left[2], left[3], up[2], up[3]], [10.0, 2.0, 2.0, 10.0]);
            assert_eq!(dot[0] - (left[0] + left[2]), right[0] - (dot[0] + dot[2]));
            assert_eq!(dot[1] - (up[1] + up[3]), down[1] - (dot[1] + dot[3]));
            assert!(right[0] - (dot[0] + dot[2]) >= 4.0);
            // El centro pedido: (704, 432) desde arriba a la izquierda.
            assert_eq!([dot[0] + 1.0, dot[1] + 1.0], [704.0, 432.0]);
            let edge = px(&quads[1]).map(f32::round);
            assert_eq!(edge, [left[0] - 1.0, left[1] - 1.0, 12.0, 4.0]);
        }
    }

    fn ms(v: u64) -> Duration {
        Duration::from_millis(v)
    }

    fn text(m: &Meter) -> Option<(String, String)> {
        m.readout()
            .0
            .map(lines)
            .map(|[a, b]| (a.as_str().to_string(), b.as_str().to_string()))
    }

    /// Nothing until the first quarter second is over; then the average over the last two
    /// periods and the slowest frame over the last four, as text.
    #[test]
    fn el_aviso_de_guardado_sale_no_se_repite_enseguida_y_se_puede_dibujar() {
        let ahora = std::time::Instant::now();
        assert!(toca_avisar(None, ahora));
        assert!(!toca_avisar(Some(ahora), ahora + Duration::from_secs(5)));
        assert!(toca_avisar(Some(ahora), ahora + ENTRE_AVISOS));
        avisar_guardado();
        let texto = aviso_guardado().expect("se ve");
        // Entra a lo ancho a 720 y la letra de la Switch tiene todos sus caracteres.
        let (w, _, _) = crate::bitmap_font::raster(texto, crate::bitmap_font::scale(glyph_height(720)));
        assert!(w < 1280 - 64, "{w}");
        assert!(texto.is_ascii());
    }

    #[test]
    fn the_average_and_the_slowest_frame_from_fixed_frame_times() {
        let mut m = Meter::default();
        for _ in 0..24 {
            m.frame(ms(10));
        }
        assert_eq!(text(&m), None, "the first period is not over");
        m.frame(ms(10));
        assert_eq!(text(&m), Some(("100 fps".into(), "max 10.0 ms".into())));
        // A 40 ms stutter among 10 ms frames: the average barely moves, the slowest shows it.
        m.frame(ms(40));
        for _ in 0..22 {
            m.frame(ms(10));
        }
        // The second period ends at 250 ms (22 frames; the last 10 ms frame starts the third):
        // 47 frames in 500 ms.
        assert_eq!(text(&m), Some(("94 fps".into(), "max 40.0 ms".into())));
        // Two more periods of 10 ms frames: the stutter has left the average, not the slowest.
        for _ in 0..50 {
            m.frame(ms(10));
        }
        assert_eq!(text(&m), Some(("100 fps".into(), "max 40.0 ms".into())));
        // A third: still within the last four periods (the last second).
        for _ in 0..25 {
            m.frame(ms(10));
        }
        assert_eq!(text(&m), Some(("100 fps".into(), "max 40.0 ms".into())));
        // A fourth: the stutter's period is the fifth back, out of the last second.
        for _ in 0..25 {
            m.frame(ms(10));
        }
        assert_eq!(text(&m), Some(("100 fps".into(), "max 10.0 ms".into())));
    }

    /// Whole frames a second rounded to the nearest, the slowest frame to a tenth of a ms.
    #[test]
    fn the_numbers_are_rounded_to_whole_frames_and_tenths_of_a_millisecond() {
        let mut m = Meter::default();
        // 6.944 ms frames (144 a second): 37 of them make 256.9 ms.
        for _ in 0..37 {
            m.frame(Duration::from_micros(6_944));
        }
        assert_eq!(text(&m), Some(("144 fps".into(), "max 6.9 ms".into())));
        let mut m = Meter::default();
        // 16.65 ms frames: 16 of them in 266.4 ms, 60.06 a second, show 60; the frame 16.7
        // (16.65 rounds up).
        for _ in 0..16 {
            m.frame(Duration::from_micros(16_650));
        }
        assert_eq!(text(&m), Some(("60 fps".into(), "max 16.7 ms".into())));
        // A long hitch: one frame of 1.5 s.
        let mut m = Meter::default();
        m.frame(ms(1500));
        assert_eq!(text(&m), Some(("1 fps".into(), "max 1500.0 ms".into())));
        let [a, b] = lines(Readout {
            fps: 99_999,
            slowest_tenths_ms: 99_999,
        });
        assert_eq!((a.as_str(), b.as_str()), ("99999 fps", "max 9999.9 ms"));
    }

    /// The meter takes its frames from the presents' times; a reset forgets the time since the
    /// last one (the counter was off), and every readout has a new generation.
    #[test]
    fn presents_make_frames_and_a_reset_forgets_the_gap() {
        let mut m = Meter::default();
        let t0 = Instant::now();
        for i in 0..=25u64 {
            m.presented(t0 + ms(10 * i));
        }
        let (r, g) = m.readout();
        assert_eq!(r.map(|r| r.fps), Some(100));
        m.reset();
        assert_eq!(m.readout(), (None, g + 1));
        // The first present after the reset only starts the clock: the 10 s gap is no frame.
        for i in 0..=25u64 {
            m.presented(t0 + Duration::from_secs(10) + ms(20 * i));
        }
        let (r, g2) = m.readout();
        assert_eq!(
            r,
            Some(Readout {
                fps: 50,
                slowest_tenths_ms: 200
            })
        );
        assert!(g2 > g + 1);
    }

    /// A window that took no frame (minimised) or was away (Alt-Tab): the time until the next
    /// present is not shown as a slow frame; a slow frame the game itself gave still is.
    #[test]
    fn time_away_is_no_frame_but_a_slow_frame_is() {
        let t0 = Instant::now();
        let run = |away: bool| {
            let mut m = Meter::default();
            let mut t = t0;
            for _ in 0..=10 {
                m.presented(t);
                t += ms(10);
            }
            // 8 s without a frame, then 10 ms frames until a period ends.
            if away {
                m.no_frame();
            }
            t += Duration::from_secs(8);
            for _ in 0..=30 {
                m.presented(t);
                t += ms(10);
            }
            m.readout().0.map(|r| r.slowest_tenths_ms)
        };
        assert_eq!(run(true), Some(100), "away: the slowest is a 10 ms frame");
        assert_eq!(
            run(false),
            Some(80_100),
            "a stall the player saw shows in full"
        );
    }

    /// F11 toggles once per press: its repeats while held and its release change nothing, and
    /// every F11 message is taken (the game never sees it); other keys pass and change nothing.
    #[test]
    fn f11_toggles_once_per_press_and_never_reaches_the_game() {
        let _switch = crate::scene_light::SWITCH_TESTS
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        show(false);
        let (down, up, sys_down) = (0x100, 0x101, 0x104);
        let repeat = 1 << 30;
        // No wgpu device on the game's window (the real Direct3D 9 draws): F11 is the game's.
        set_window_device(false);
        assert!(!window_key(down, KEY, 0x0057_0001, false));
        assert!(!window_key(
            up,
            KEY,
            0x0057_0001 | repeat | (1 << 31),
            false
        ));
        assert!(!shown(), "no counter to show");
        set_window_device(true);
        assert!(window_key(down, KEY, 0x0057_0001, false));
        assert!(shown());
        for _ in 0..20 {
            assert!(window_key(down, KEY, 0x0057_0001 | repeat, false));
        }
        assert!(shown(), "held: no flutter");
        assert!(window_key(up, KEY, 0x0057_0001 | repeat | (1 << 31), false));
        assert!(shown(), "the release changes nothing");
        assert!(window_key(sys_down, KEY, 0x0057_0001, false));
        assert!(!shown(), "pressed again (with Alt too): off");
        // F12 (the report), F10, Escape and a character pass, and change nothing.
        for vk in [0x7b, 0x79, 0x1b, 0x41] {
            assert!(!window_key(down, vk, 0x0001_0001, false));
            assert!(!window_key(down, vk, 0x0001_0001, true), "with Shift too");
        }
        // Not a key message.
        assert!(!window_key(0x102, KEY, 0, false));
        assert!(!shown());
        // Another window layer's F11 (by its own key codes): the same rules.
        assert!(key(true, false, false));
        assert!(shown());
        assert!(key(true, true, false) && key(false, true, false));
        assert!(shown(), "held and let go: still on");
        assert!(key(true, false, false));
        assert!(!shown());
        // Shift+F11 while the new lighting cannot be switched (the real Direct3D 9, a test run):
        // the counter's, as F11.
        crate::scene_light::forbid_switch();
        assert!(key(true, false, true));
        assert!(shown());
        assert!(key(true, false, true));
        assert!(!shown());
        set_window_device(false);
        assert!(!key(true, false, false));
        assert!(!shown(), "no wgpu device: the game's key");
    }

    /// Shift+F11 switches the new lighting while it can be switched (its first press only), the
    /// counter untouched; plain F11 is still the counter's; with no wgpu device on the game's
    /// window both are the game's and nothing changes.
    #[test]
    fn shift_f11_switches_the_new_lighting() {
        use crate::scene_light::{allow_switch, forbid_switch, wanted, Parts};
        let _switch = crate::scene_light::SWITCH_TESTS
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let (down, up) = (0x100, 0x101);
        let repeat = 1 << 30;
        show(false);
        set_window_device(true);
        allow_switch(Parts::default());
        assert!(window_key(down, KEY, 0x0057_0001, true));
        assert_eq!(wanted(), Parts::ALL, "from the original's look: all of it");
        assert!(!shown(), "the counter is not touched");
        for _ in 0..5 {
            assert!(window_key(down, KEY, 0x0057_0001 | repeat, true));
        }
        assert!(window_key(up, KEY, 0x0057_0001 | repeat | (1 << 31), true));
        assert_eq!(wanted(), Parts::ALL, "held and let go: one switch");
        // Through another window layer's keys: the next part.
        assert!(key(true, false, true));
        assert_eq!(wanted(), Parts::ALL.next());
        // Plain F11 is the counter's.
        assert!(key(true, false, false));
        assert!(shown());
        assert_eq!(wanted(), Parts::ALL.next());
        assert!(key(true, false, false));
        assert!(!shown());
        // No wgpu device: the game's key, nothing switched.
        set_window_device(false);
        assert!(!key(true, false, true));
        assert_eq!(wanted(), Parts::ALL.next());
        forbid_switch();
    }

    /// The quads: a plate in the top-right corner, then each character right-aligned on its line,
    /// a space drawn as nothing; all inside the window.
    #[test]
    fn the_readout_sits_in_the_top_right_corner() {
        let mut out = [[0.0; QUAD_FLOATS]; MAX_QUADS];
        let l = lines(Readout {
            fps: 144,
            slowest_tenths_ms: 93,
        });
        let n = layout(&l, (1920, 1080), (12, 24), &mut out);
        // "144 fps" has 6 drawn characters, "max 9.3 ms" 8.
        assert_eq!(n, 1 + 6 + 8);
        let px = |q: &[f32; QUAD_FLOATS]| {
            (
                ((q[0] + 1.0) / 2.0 * 1920.0).round(),
                ((1.0 - q[1] - q[3]) / 2.0 * 1080.0).round(),
                (q[2] / 2.0 * 1920.0).round(),
                (q[3] / 2.0 * 1080.0).round(),
            )
        };
        // The plate: 10 characters wide plus 8 pixels each side, 12 pixels from the edges.
        assert_eq!(
            px(&out[0]),
            (1920.0 - 12.0 - 120.0 - 16.0, 12.0, 136.0, 64.0)
        );
        assert!(out[0][4] < 0.0, "the plate takes no glyph");
        // The last character of each line ends 8 pixels inside the plate's right edge.
        assert_eq!(px(&out[6]), (1920.0 - 20.0 - 12.0, 20.0, 12.0, 24.0));
        assert_eq!(px(&out[14]), (1920.0 - 20.0 - 12.0, 44.0, 12.0, 24.0));
        // The 's' of "fps" is the strip's 14th glyph.
        let count = GLYPHS.len() as f32;
        assert_eq!(out[6][4], 13.0 / count);
        assert_eq!(glyph_height(1080), 24);
        assert_eq!(glyph_height(480), 14);
        assert_eq!(glyph_height(2160), 48);
    }

    /// The clock and the battery take the corner, with the counter under them only when it is on.
    #[test]
    fn the_corner_shows_the_time_over_the_counter() {
        let counter = (Some(Readout { fps: 30, slowest_tenths_ms: 400 }), 7);
        let text = |fps| corner_lines(fps, counter).0.map(|l| l.map(|l| l.as_str().to_string()));
        set_corner(Some((9, 5, Some(87))));
        assert_eq!(text(false), Some(["09:05".into(), "87%".into()]));
        assert_eq!(text(true), Some(["09:05 87%".into(), "30 fps".into()]));
        assert!(corner_lines(true, counter).1 > u64::from(u32::MAX));
        assert!("09:05 87% 30 fps".chars().all(|c| c == ' ' || GLYPHS.contains(c)));
        set_corner(None);
        assert!(!corner_shows());
        assert_eq!(corner_lines(true, counter).1, 7);
    }

    /// A note shows until its time is up, and not from then on.
    #[test]
    fn a_note_shows_until_its_time_is_up() {
        let now = std::time::Instant::now();
        let until = now + NOTE_TIME;
        assert!(note_shows(until, now));
        assert!(note_shows(until, until - Duration::from_millis(1)));
        assert!(!note_shows(until, until));
        assert!(!note_shows(until, until + Duration::from_secs(1)));
    }

    /// The note's plate and text sit in the top-right corner, right-aligned with the counter's
    /// plate: in its place while the counter is hidden, a padding under it while it shows; the
    /// text inside the plate at its own size, the plate dark and taking no texture.
    #[test]
    fn the_note_sits_under_the_counter() {
        let px = |q: &[f32; QUAD_FLOATS]| {
            (
                ((q[0] + 1.0) / 2.0 * 1920.0).round(),
                ((1.0 - q[1] - q[3]) / 2.0 * 1080.0).round(),
                (q[2] / 2.0 * 1920.0).round(),
                (q[3] / 2.0 * 1080.0).round(),
            )
        };
        // Glyphs 24 high at 1080 lines: a padding of 8, a margin of 12 (the counter's).
        let alone = note_layout((300, 24), (1920, 1080), 24, false);
        assert_eq!(
            px(&alone[0]),
            (1920.0 - 12.0 - 300.0 - 16.0, 12.0, 316.0, 40.0)
        );
        assert_eq!(px(&alone[1]), (1920.0 - 20.0 - 300.0, 20.0, 300.0, 24.0));
        assert!(alone[0][4] < 0.0, "the plate takes no texture");
        assert_eq!(alone[1][4..8], [0.0, 0.0, 1.0, 1.0], "the whole text image");
        // Under the counter's plate (12 down, 64 high: two lines and their padding), a padding
        // between them.
        let below = note_layout((300, 24), (1920, 1080), 24, true);
        assert_eq!(px(&below[0]).1, 12.0 + 64.0 + 8.0);
        assert_eq!(px(&below[0]).0, px(&alone[0]).0);
        assert_eq!(px(&below[1]).1, px(&below[0]).1 + 8.0);
    }
}
