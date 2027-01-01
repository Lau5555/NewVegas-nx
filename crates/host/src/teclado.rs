//! El teclado de la consola en el menú de texto del juego (`TextEditMenu`, `007e6320`): el nombre del personaje y lo
//! demás que se escribe. Se abre solo al aparecer el menú, con la pregunta y el texto que tenga; al aceptar, el texto
//! entra por las teclas del propio menú y se acepta como con Enter. Al cancelar, el menú queda como estaba, y X o Y lo
//! vuelven a abrir. El menú de texto de JIP LN NVSE reemplaza el cierre de éste: ahí no se toca nada.
use engine_core::Engine;
use engine_core::extend::Hook;
use engine_platform::teclado_nx::{self as nx, Estado, Paso, Respuesta};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// El menú de texto abierto (0: ninguno), y en él la ficha de la pregunta y el editor.
const MENU: u32 = 0x011d_aec4;
const PREGUNTA: u32 = 0x30;
const EDITOR: u32 = 0x34;
const TEXTO_DE_FICHA: u32 = 0x00a0_11f0;
const RASGO_TEXTO: i32 = 0xfc4;
const EDITOR_ACTIVO: u32 = 0x0071_6ae0;
const EDITOR_TEXTO: u32 = 0x0045_8b50;
const TECLA_DEL_MENU: u32 = 0x007e_6620;
/// Hasta 32 letras la consola lo muestra en un renglón y con la pregunta arriba.
const MAXIMO: u32 = 32;

fn activo() -> bool {
    static ACTIVO: OnceLock<bool> = OnceLock::new();
    *ACTIVO.get_or_init(|| !std::env::var("NVSW_TECLADO").is_ok_and(|v| v.trim() == "0"))
}

/// Una vez por cuadro, con `main` detenido entre dos cuadros.
pub(crate) fn cuadro(e: &mut Engine) {
    static PASO: Mutex<Paso> = Mutex::new(Paso::nuevo());
    let mut menu = e.mem.u32(MENU);
    if menu != 0
        && (!activo()
            || e.hook_users(Hook::TextInputClose) != 0
            || !e.call(EDITOR_ACTIVO, &engine_core::args![menu + EDITOR]).bool())
    {
        menu = 0;
    }
    let estado = if menu == 0 { Estado::Libre } else { Estado::Menu };
    let pedido = nx::pedido();
    if nx::estado() != estado {
        nx::poner(estado);
    }
    if PASO.lock().unwrap_or_else(|p| p.into_inner()).cuadro(menu, pedido) {
        escribir(e, menu);
    }
}

fn texto(e: &Engine, a: u32) -> Vec<u8> {
    if a == 0 { Vec::new() } else { e.mem.cstr(a) }
}

fn escribir(e: &mut Engine, menu: u32) {
    let ficha = e.mem.u32(menu + PREGUNTA);
    let pregunta = if ficha == 0 {
        Vec::new()
    } else {
        let a = e.call(TEXTO_DE_FICHA, &engine_core::args![ficha, RASGO_TEXTO]).u32();
        texto(e, a)
    };
    let a = e.call(EDITOR_TEXTO, &engine_core::args![menu + EDITOR]).u32();
    let antes = texto(e, a);

    if !pantalla_quieta() {
        engine_core::avisos::dejar("[teclado280] no se abrió: quedaban cuadros por presentar (X o Y reintentan)".into());
        return;
    }
    nx::poner(Estado::Teclado);
    let desde = Instant::now();
    let respuesta = nx::abrir(&nx::de_1252(&pregunta), &nx::de_1252(&antes), MAXIMO);
    nx::poner(Estado::Menu);
    let s = desde.elapsed().as_secs_f64();
    // Lo escrito no va al registro: puede ser el nombre de quien juega.
    let como = match &respuesta {
        Respuesta::Aceptado(t) => {
            let nuevo = nx::a_1252(t);
            for tecla in nx::codigos(antes.len(), &nuevo) {
                e.call(TECLA_DEL_MENU, &engine_core::args![menu, tecla]);
            }
            let aceptado = e.call(TECLA_DEL_MENU, &engine_core::args![menu, nx::ACEPTAR]).bool();
            format!("{} letras, {}", nuevo.len(), if aceptado { "aceptado" } else { "el juego no lo aceptó" })
        }
        Respuesta::Cancelado => "cancelado".into(),
        Respuesta::SinMemoria(libre) => format!("no se abrió: quedan {} KiB de la memoria del sistema", libre >> 10),
        Respuesta::Fallo(rc) => format!("no se abrió: error {rc:#x}"),
    };
    engine_core::avisos::dejar(format!("[teclado280] {como} ({s:.1} s)"));
}

/// Espera a que salga a la pantalla todo lo que ya estaba pedido: presentar con el teclado abierto deja la consola
/// congelada para siempre (visto en renut_nx, en este mismo menú). `main` está detenido acá: no llega nada nuevo.
fn pantalla_quieta() -> bool {
    const QUIETA: Duration = Duration::from_millis(100);
    let limite = Instant::now() + Duration::from_secs(2);
    let mut visto = (d3d9_wgpu::latido::presentados(), Instant::now());
    while Instant::now() < limite {
        std::thread::sleep(Duration::from_millis(5));
        let ahora = d3d9_wgpu::latido::presentados();
        if ahora != visto.0 {
            visto = (ahora, Instant::now());
        } else if visto.1.elapsed() >= QUIETA {
            // El último cuadro puede estar esperando a la cola para recién ahí tomar su imagen: dos veces.
            let vacia = || d3d9_wgpu::device::drain_queues_at_exit(Duration::from_secs(1));
            return vacia() && {
                std::thread::sleep(QUIETA);
                vacia()
            };
        }
    }
    false
}

/// Entre cuadros, con las mismas barreras y el mismo bloqueo del mando que TextEditMenu.
pub(crate) fn buscar(titulo: &str, inicial: &str) -> Result<Option<String>, ()> {
    if !activo() || nx::estado() != Estado::Libre || !pantalla_quieta() {
        return Err(());
    }
    nx::poner(Estado::Teclado);
    let resultado = nx::abrir(titulo, inicial, MAXIMO);
    nx::poner(Estado::Libre);
    match resultado {
        Respuesta::Aceptado(s) => Ok(Some(s)),
        Respuesta::Cancelado => Ok(None),
        Respuesta::SinMemoria(_) | Respuesta::Fallo(_) => Err(()),
    }
}
