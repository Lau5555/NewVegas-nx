//! Lo de la página «Comodidad» que va por cuadro: los avisos (batería, tarjeta SD, peso, latidos y
//! radiación), el guardado por tiempo, la hora en los menús y la imagen según dónde se ve. Cada uno se
//! apaga en el menú; con todos apagados no se lee nada del juego.
use crate::uncap::{screen, Screen};
use engine_core::{args, Engine};
use menu_mods::mando_mano::comodidad::{
    hubo_autoguardado, imagen, puesta, radiacion, valor, Geiger, Latidos, Opcion, Reloj, Umbral, BATERIAS,
    MINUTOS,
};
use menu_mods::mando_mano::vibracion::{sentir, Suceso};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const JUGADOR: u32 = 0x011d_ea3c;
/// `ActorValueOwner` del jugador; su tabla da el valor de ahora en `0xc` y el entero en `0x14`.
const VALORES: u32 = 0xa4;
const AHORA: u32 = 0xc;
const ENTERO: u32 = 0x14;
const CARGA: u32 = 13;
const VIDA: u32 = 16;
const PESO: u32 = 0x2e;
/// La opción «Vibración» del juego.
const VIBRA: u32 = 0x011e_0854;
/// El mensaje de arriba a la izquierda: texto, sonido, ícono, 0, segundos, 0.
const MENSAJE: u32 = 0x0070_52f0;
const SEGUNDOS: f32 = 4.0;
/// Cada cuánto se miran los valores del juego, y cuánto se espera al entrar a la partida.
const CADA_MS: f32 = 250.0;
const ESPERA_MS: f32 = 5000.0;
/// Con menos que esto en la SD pueden fallar las partidas guardadas.
const SD_MINIMO: i64 = 300 << 20;
/// El `BGSSaveLoadManager`; con este byte en 1, el juego hace su autoguardado apenas puede.
const PARTIDAS: u32 = 0x011d_e134;
const PIDE_AUTOGUARDADO: u32 = 0x0f;
/// Distinto de cero mientras el jugador pelea.
const EN_COMBATE: u32 = 0xdf0;
/// Cada cuánto se vuelve a mirar la hora con un menú abierto.
const HORA: Duration = Duration::from_secs(1);

struct Estado {
    antes: Option<Instant>,
    jugando: f32,
    falta: f32,
    /// La vida de la última lectura, de 0 a 1.
    vida: f32,
    bateria: Umbral,
    peso: Umbral,
    latidos: Latidos,
    geiger: Geiger,
    sd_mirada: bool,
    reloj: Reloj,
    en_menu: bool,
    /// Cuándo se miró la hora; `None`, no se está viendo.
    hora: Option<Instant>,
}

static ESTADO: Mutex<Option<Estado>> = Mutex::new(None);
/// Lo libre en la SD, del hilo que lo pregunta; negativo: nada que avisar.
static SD_LIBRE: AtomicI64 = AtomicI64::new(-1);
static SD_LISTA: AtomicBool = AtomicBool::new(false);

/// Una vez por cuadro, con `main` detenido entre dos cuadros.
pub(crate) fn cuadro(e: &mut Engine) {
    let mut guarda = ESTADO.lock().unwrap_or_else(|p| p.into_inner());
    let s = guarda.get_or_insert_with(|| Estado {
        antes: None,
        jugando: 0.0,
        falta: 0.0,
        vida: 1.0,
        bateria: Umbral::default(),
        peso: Umbral::default(),
        latidos: Latidos::default(),
        geiger: Geiger::default(),
        sd_mirada: false,
        reloj: Reloj::default(),
        en_menu: false,
        hora: None,
    });
    let donde = screen(e);
    pantalla(s, donde);
    let jugador = e.mem.u32(JUGADOR);
    if jugador == 0 {
        s.reloj.reiniciar();
    }
    if donde != Screen::Play || jugador == 0 {
        s.en_menu = donde == Screen::Menu;
        s.antes = None;
        s.falta = 0.0;
        return;
    }
    if puesta(Opcion::Botin) {
        menu_mods::rotular_botin();
    }
    let ahora = Instant::now();
    let ms = s.antes.map_or(0.0, |a| (ahora - a).as_secs_f32() * 1000.0).min(CADA_MS);
    s.antes = Some(ahora);
    s.jugando = (s.jugando + ms).min(ESPERA_MS);
    s.falta -= ms;
    let leer = s.falta <= 0.0;
    if leer {
        s.falta = CADA_MS;
    }
    sensaciones(e, s, jugador, ms, leer);
    guardado(e, s, jugador, ms);
    if leer && s.jugando >= ESPERA_MS {
        avisos(e, s, jugador);
    }
}

/// El brillo y el contraste de donde se ve la imagen, y la hora con la batería mientras hay un menú.
fn pantalla(s: &mut Estado, donde: Screen) {
    extern "C" {
        /// libnx: 0 en portátil, 1 en la base. Es un valor guardado, no una pregunta al sistema.
        fn appletGetOperationMode() -> u32;
    }
    // SAFETY: no recibe nada y sólo lee lo que libnx ya sabe.
    let en_la_tele = unsafe { appletGetOperationMode() } == 1;
    d3d9_wgpu::frame_rate::set_light(imagen(en_la_tele));
    if donde != Screen::Menu || !puesta(Opcion::Esquina) {
        if s.hora.take().is_some() {
            d3d9_wgpu::frame_rate::set_corner(None);
        }
    } else if s.hora.map_or(true, |h| h.elapsed() >= HORA) {
        s.hora = Some(Instant::now());
        let bateria = d3d9_wgpu::frame_rate::panel::battery();
        d3d9_wgpu::frame_rate::set_corner(hora_de_la_consola().map(|(h, m)| (h, m, bateria)));
    }
}

fn guardado(e: &mut Engine, s: &mut Estado, jugador: u32, ms: f32) {
    let sale_de_un_menu = std::mem::take(&mut s.en_menu);
    if hubo_autoguardado() {
        s.reloj.reiniciar();
    }
    let minutos = MINUTOS[usize::from(valor(Opcion::CadaTanto as usize)).min(MINUTOS.len() - 1)];
    let combate = minutos != 0 && e.mem.u8(jugador + EN_COMBATE) != 0;
    if s.reloj.paso(ms, minutos, sale_de_un_menu, combate) {
        let partidas = e.mem.u32(PARTIDAS);
        if partidas != 0 {
            e.mem.set_u8(partidas + PIDE_AUTOGUARDADO, 1);
        }
    }
}

fn sensaciones(e: &mut Engine, s: &mut Estado, jugador: u32, ms: f32, leer: bool) {
    let (late, cuenta) = (puesta(Opcion::Latidos), puesta(Opcion::Geiger));
    if !(late || cuenta) || e.mem.u8(VIBRA) == 0 {
        return;
    }
    if late {
        if leer {
            let entera = del_jugador(e, jugador, ENTERO, VIDA);
            s.vida = if entera > 0.0 { del_jugador(e, jugador, AHORA, VIDA) / entera } else { 1.0 };
        }
        if let Some(fuerza) = s.latidos.paso(s.vida, ms) {
            sentir(Suceso::Latido { fuerza });
        }
    }
    if cuenta && s.geiger.paso(radiacion(), ms) {
        sentir(Suceso::Geiger);
    }
}

fn avisos(e: &mut Engine, s: &mut Estado, jugador: u32) {
    let limite = BATERIAS[usize::from(valor(Opcion::Bateria as usize)).min(BATERIAS.len() - 1)];
    if limite != 0 {
        if let Some(queda) = d3d9_wgpu::frame_rate::panel::battery() {
            if s.bateria.pasa(queda <= limite, queda > limite + 3) {
                mostrar(e, &menu_mods::aviso_de_bateria(queda));
            }
        }
    }
    if puesta(Opcion::Sobrepeso) {
        let tope = del_jugador(e, jugador, AHORA, CARGA);
        let lleva = del_jugador(e, jugador, AHORA, PESO);
        if s.peso.pasa(tope > 0.0 && lleva >= tope * 0.9, lleva < tope * 0.85) {
            mostrar(e, &menu_mods::aviso_de_peso(lleva, tope));
        }
    }
    if puesta(Opcion::SdLlena) {
        if !s.sd_mirada {
            s.sd_mirada = true;
            // Preguntarle a la tarjeta puede tardar: no en el cuadro.
            let hilo = std::thread::Builder::new().name("sd-libre".into()).spawn(|| {
                if let Some(libre) = libre_en_la_sd().filter(|&l| l < SD_MINIMO) {
                    SD_LIBRE.store(libre, Relaxed);
                    SD_LISTA.store(true, std::sync::atomic::Ordering::Release);
                }
            });
            if let Err(error) = hilo {
                eprintln!("comodidad: no se pudo mirar el espacio de la SD: {error}");
            }
        }
        if SD_LISTA.swap(false, std::sync::atomic::Ordering::Acquire) {
            mostrar(e, &menu_mods::aviso_de_sd(SD_LIBRE.load(Relaxed) >> 20));
        }
    }
}

fn del_jugador(e: &mut Engine, jugador: u32, cual: u32, valor: u32) -> f32 {
    e.vcall(jugador + VALORES, cual, &args![valor]).f32()
}

fn mostrar(e: &mut Engine, texto: &str) {
    // El juego lee Latin-1; las frases no salen de ahí (lo prueba menu-mods).
    let mut bytes: Vec<u8> = texto.chars().map(|c| u8::try_from(u32::from(c)).unwrap_or(b'?')).collect();
    bytes.push(0);
    e.with_stack(bytes.len() as u32, |e, lugar| {
        e.mem.write(lugar.addr(), &bytes);
        e.call(MENSAJE, &args![lugar, 0u32, 0u32, 0u32, SEGUNDOS, 0u32]);
    });
}

fn hora_de_la_consola() -> Option<(u8, u8)> {
    /// libnx: `TimeCalendarTime`.
    #[repr(C)]
    #[derive(Default)]
    struct Calendario {
        anio: u16,
        mes: u8,
        dia: u8,
        hora: u8,
        minuto: u8,
        segundo: u8,
        pad: u8,
    }
    extern "C" {
        fn timeGetCurrentTime(tipo: i32, segundos: *mut u64) -> u32;
        fn timeToCalendarTimeWithMyRule(segundos: u64, hora: *mut Calendario, zona: *mut [u32; 6]) -> u32;
    }
    let (mut segundos, mut c, mut zona) = (0u64, Calendario::default(), [0u32; 6]);
    // SAFETY: las tres salidas son de este marco; `TimeCalendarAdditionalInfo` ocupa 24 bytes, los de `zona`. 0 es
    // `TimeType_UserSystemClock`, la hora que muestra la consola.
    let bien = unsafe {
        timeGetCurrentTime(0, &mut segundos) == 0 && timeToCalendarTimeWithMyRule(segundos, &mut c, &mut zona) == 0
    };
    bien.then_some((c.hora, c.minuto))
}

fn libre_en_la_sd() -> Option<i64> {
    use std::ffi::{c_char, c_void};
    extern "C" {
        fn fsdevGetDeviceFileSystem(name: *const c_char) -> *mut c_void;
        fn fsFsGetFreeSpace(fs: *mut c_void, path: *const c_char, out: *mut i64) -> u32;
    }
    let mut libre = 0i64;
    // SAFETY: las dos son de libnx; los textos terminan en cero y `libre` vive durante la llamada.
    let resultado = unsafe {
        let fs = fsdevGetDeviceFileSystem(b"sdmc\0".as_ptr().cast());
        if fs.is_null() {
            return None;
        }
        fsFsGetFreeSpace(fs, b"/\0".as_ptr().cast(), &mut libre)
    };
    (resultado == 0).then_some(libre)
}
