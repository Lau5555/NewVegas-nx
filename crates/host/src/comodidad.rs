//! Lo de la página «Comodidad» que va por cuadro: los avisos (batería, tarjeta SD, peso, latidos y
//! radiación), la radio en el mando, el guardado por tiempo o por batería, el HUD, las novedades, los mensajes
//! y el reporte, la hora en los menús y la imagen según dónde se ve. Cada uno se
use crate::uncap::{screen, Screen};
use engine_core::{args, Engine};
use menu_mods::mando_mano::comodidad::{
    hubo_autoguardado, imagen, pedir_por_bateria, puesta, radiacion, tomar, tomar_por_bateria, valor, Bateria, Calma,
    Geiger, Latidos, Opcion, Reloj, Umbral, BATERIAS, MINUTOS,
};
use menu_mods::mando_mano::radio::{self, Pulso};
use menu_mods::mando_mano::vibracion::{sentir, Suceso};
use menu_mods::mando_mano::{reporte, vistos};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const JUGADOR: u32 = 0x011d_ea3c;
/// `ActorValueOwner` del jugador; su tabla da el valor de ahora en `0xc` y el entero en `0x14`.
const VALORES: u32 = 0xa4;
const AHORA: u32 = 0xc;
const ENTERO: u32 = 0x14;
const PA: u32 = 12;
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
const TIENE_ARMA_EN_MANO: u32 = 0x008a_16d0;
/// El `HUDMainMenu` y, en él, qué partes deja ver: la 1 son los PA con la munición; la 2, la vida.
const HUD: u32 = 0x011d_96c0;
const PARTES: u32 = 0x1c0;
const VIDA_Y_PA: u32 = 3;
/// Rearma el HUD; con 1, elige solo cómo según dónde se esté.
const MODO_DEL_HUD: u32 = 0x0077_1700;
/// Distinto de cero dentro del V.A.T.S.
const VATS: u32 = 0x011f_2250 + 8;
/// La radio del Pip-Boy: si está prendida, y las dos manijas por las que puede sonar.
const RADIO_PRENDIDA: u32 = 0x011d_d434;
const RADIOS: [u32; 2] = [0x011d_d5bc, 0x011d_d638];
const SUENA: u32 = 0x00ad_8930;
const RADIO_MS: f32 = 30.0;
/// El menú principal: dónde está, sus marcas (la 1, abierto en la partida), su número y quién dice cuál está
/// arriba.
const PRINCIPAL: u32 = 0x011d_aac0;
const SUS_MARCAS: u32 = 0x1a8;
const MENU_PRINCIPAL: u32 = 0x3f5;
const MENU_DE_ARRIBA: u32 = 0x0070_23c0;
/// Cuánto tiene que llevar a la vista para contar las novedades.
const QUIETO: Duration = Duration::from_secs(1);
/// El número de la última versión que contó sus novedades.
const NOVEDADES: &str = "novedades.txt";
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
    inventario: menu_mods::inventario::Inventario,
    /// Cuándo se miró la hora; `None`, no se está viendo.
    hora: Option<Instant>,
    por_bateria: Bateria,
    calma: Calma,
    /// La vida y los PA están escondidos.
    tapado: bool,
    pulso: Pulso,
    radio_ms: f32,
    novedades: Novedades,
}

enum Novedades {
    SinMirar,
    /// Faltan; desde cuándo se ve el menú principal.
    Faltan(Option<Instant>),
    Listo,
}

static ESTADO: Mutex<Option<Estado>> = Mutex::new(None);
/// Lo libre en la SD, del hilo que lo pregunta; negativo: nada que avisar.
static SD_LIBRE: AtomicI64 = AtomicI64::new(-1);
static SD_LISTA: AtomicBool = AtomicBool::new(false);
/// Lo que dejó el hilo del reporte para mostrar.
static REPORTE: Mutex<Option<String>> = Mutex::new(None);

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
        inventario: Default::default(),
        hora: None,
        por_bateria: Bateria::default(),
        calma: Calma::default(),
        tapado: false,
        pulso: Pulso::default(),
        radio_ms: 0.0,
        novedades: Novedades::SinMirar,
    });
    let donde = screen(e);
    pantalla(s, donde);
    if let Some(vistos) = vistos::por_guardar() {
        aparte("sd-vistos", move || {
            if let Err(error) = d3d9_wgpu::frame_rate::panel::escribir_suelto(vistos::ARCHIVO, &vistos) {
                eprintln!("comodidad: no se pudieron anotar los videos vistos: {error}");
            }
        });
    }
    if donde == Screen::Menu {
        para_leer(e);
        if puesta(Opcion::Inventario) && !d3d9_wgpu::frame_rate::panel::open() {
            s.inventario.cuadro(e, crate::teclado::buscar);
        } else if !puesta(Opcion::Inventario) {
            s.inventario.cerrar();
        }
    } else if s.en_menu {
        s.inventario.cerrar();
    }
    novedades(e, s);
    // En el V.A.T.S. los PA se ven siempre.
    if s.tapado && e.mem.u32(VATS) != 0 {
        destapar(e, s);
    }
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
    la_radio(e, s, ms, leer);
    if leer {
        el_hud(e, s, jugador);
    }
    if leer && s.jugando >= ESPERA_MS {
        avisos(e, s, jugador);
        por_bateria(e, s, jugador);
    }
}

/// Lo que se elige en «Comodidad» y contesta con un cuadro: los últimos mensajes y el reporte.
fn para_leer(e: &mut Engine) {
    if tomar(Opcion::Mensajes) {
        menu_mods::cuadro_de_mensaje(e, &menu_mods::mensajes_para_leer());
        return;
    }
    if tomar(Opcion::Reportar) {
        aparte("sd-reporte", || {
            use d3d9_wgpu::frame_rate::panel::{ajustes_al_arrancar, escribir_suelto};
            let hecho = escribir_suelto(reporte::ARCHIVO, &reporte::armar(&ajustes_al_arrancar()));
            if let Err(error) = &hecho {
                eprintln!("comodidad: no se pudo escribir el reporte: {error}");
            }
            let dice = menu_mods::aviso_de_reporte(hecho.ok().as_deref());
            *REPORTE.lock().unwrap_or_else(|p| p.into_inner()) = Some(dice);
        });
        return;
    }
    let dice = REPORTE.try_lock().ok().and_then(|mut r| r.take());
    if let Some(dice) = dice {
        menu_mods::cuadro_de_mensaje(e, &menu_mods::para_cuadro(&dice));
    }
}

/// La primera vez que se abre una versión, sobre el menú principal.
fn novedades(e: &mut Engine, s: &mut Estado) {
    use d3d9_wgpu::frame_rate::panel::{escribir_suelto, leer_suelto};
    let desde = match s.novedades {
        Novedades::Listo => return,
        Novedades::SinMirar => {
            let vista = leer_suelto(NOVEDADES).trim().parse().unwrap_or(0);
            let faltan = vista < menu_mods::NOVEDADES_DE;
            s.novedades = if faltan { Novedades::Faltan(None) } else { Novedades::Listo };
            return;
        }
        Novedades::Faltan(desde) => desde,
    };
    let menu = e.mem.u32(PRINCIPAL);
    let a_la_vista = puesta(Opcion::Novedades)
        && menu != 0
        && e.mem.u32(menu + SUS_MARCAS) & 1 == 0
        && e.call(MENU_DE_ARRIBA, &[]).u32() == MENU_PRINCIPAL;
    if !a_la_vista {
        s.novedades = Novedades::Faltan(None);
        return;
    }
    let desde = desde.unwrap_or_else(Instant::now);
    if desde.elapsed() < QUIETO {
        s.novedades = Novedades::Faltan(Some(desde));
        return;
    }
    s.novedades = Novedades::Listo;
    menu_mods::cuadro_de_mensaje(e, &menu_mods::para_cuadro(menu_mods::novedades()));
    aparte("sd-novedades", || {
        if let Err(error) = escribir_suelto(NOVEDADES, &format!("{}\n", menu_mods::NOVEDADES_DE)) {
            eprintln!("comodidad: no se pudo anotar la versión vista: {error}");
        }
    });
}

/// La SD puede tardar: lo que se escribe va en su hilo.
fn aparte(nombre: &str, hace: impl FnOnce() + Send + 'static) {
    if let Err(error) = std::thread::Builder::new().name(nombre.into()).spawn(hace) {
        eprintln!("comodidad: no arrancó {nombre}: {error}");
    }
}

fn la_radio(e: &mut Engine, s: &mut Estado, ms: f32, leer: bool) {
    if leer {
        let va = puesta(Opcion::Radio) && e.mem.u8(VIBRA) != 0 && e.mem.u8(RADIO_PRENDIDA) != 0;
        let cual = RADIOS.into_iter().find(|&r| va && e.call(SUENA, &args![r]).u8() != 0);
        radio::seguir(cual.map(|r| e.mem.u32(r)));
    }
    s.radio_ms += ms;
    let buffer = radio::buffer();
    if buffer == 0 || s.radio_ms < RADIO_MS {
        return;
    }
    let nivel = engine_platform::dsound::nivel(e, buffer).unwrap_or(0.0);
    if let Some(fuerza) = s.pulso.paso(nivel, std::mem::take(&mut s.radio_ms)) {
        sentir(Suceso::Radio { fuerza });
    }
}

fn el_hud(e: &mut Engine, s: &mut Estado, jugador: u32) {
    if !puesta(Opcion::HudJusto) {
        if s.tapado {
            destapar(e, s);
        }
        return;
    }
    let mut falta = |cual| del_jugador(e, jugador, AHORA, cual) < del_jugador(e, jugador, ENTERO, cual) - 0.5;
    let hace_falta = falta(VIDA)
        || falta(PA)
        || e.mem.u8(jugador + EN_COMBATE) != 0
        || e.mem.u32(VATS) != 0
        || e.call(TIENE_ARMA_EN_MANO, &args![jugador]).u8() != 0;
    if s.calma.se_ve(hace_falta, CADA_MS) {
        if s.tapado {
            destapar(e, s);
        }
        return;
    }
    // Se mira el HUD y no `tapado`: al cargar otra partida puede ser uno nuevo.
    let hud = e.mem.u32(HUD);
    if hud != 0 && e.mem.u32(hud + PARTES) & VIDA_Y_PA != 0 {
        s.tapado = true;
        e.mem.set_u32(hud + PARTES, e.mem.u32(hud + PARTES) & !VIDA_Y_PA);
        e.call(MODO_DEL_HUD, &args![1u32]);
    }
}

fn destapar(e: &mut Engine, s: &mut Estado) {
    s.tapado = false;
    let hud = e.mem.u32(HUD);
    if hud != 0 {
        e.mem.set_u32(hud + PARTES, e.mem.u32(hud + PARTES) | VIDA_Y_PA);
        e.call(MODO_DEL_HUD, &args![1u32]);
    }
}

/// Guarda en su propia partida, una vez por bajada y fuera de combate; el juego espera a que se pueda.
fn por_bateria(e: &mut Engine, s: &mut Estado, jugador: u32) {
    if !puesta(Opcion::GuardarBateria) {
        return;
    }
    let Some(queda) = d3d9_wgpu::frame_rate::panel::battery() else { return };
    let combate = e.mem.u8(jugador + EN_COMBATE) != 0;
    let partidas = e.mem.u32(PARTIDAS);
    // El juego todavía no pudo y empezó una pelea: se retira el pedido.
    if partidas != 0 && combate && tomar_por_bateria() {
        e.mem.set_u8(partidas + PIDE_AUTOGUARDADO, 0);
        s.por_bateria.otra_vez();
    }
    if partidas != 0 && s.por_bateria.paso(queda, limite_de_bateria(), combate) {
        pedir_por_bateria();
        e.mem.set_u8(partidas + PIDE_AUTOGUARDADO, 1);
    }
}

/// 0: el aviso está apagado.
fn limite_de_bateria() -> u32 {
    BATERIAS[usize::from(valor(Opcion::Bateria as usize)).min(BATERIAS.len() - 1)]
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
    let limite = limite_de_bateria();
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
