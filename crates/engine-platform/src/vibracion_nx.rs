//! Un solo consumidor de HID. El juego publica las dos intensidades sin esperar al servicio.
use mando_mano::vibracion::{self, Mano, QUIETA};
use std::sync::{
    Mutex, OnceLock,
    atomic::{AtomicU8, AtomicU32, AtomicU64, Ordering},
};
use std::time::{Duration, Instant};

// Publicar juntas la hora y la intensidad. Una orden idéntica renueva el plazo.
static MOTORES: AtomicU64 = AtomicU64::new(0);
const PLAZO_MS: u32 = 2000;

fn ahora_ms() -> u32 {
    static INICIO: OnceLock<Instant> = OnceLock::new();
    INICIO.get_or_init(Instant::now).elapsed().as_millis() as u32
}

fn vigente(motores: &AtomicU64, reloj: impl FnOnce() -> u32) -> u32 {
    let orden = motores.load(Ordering::Acquire);
    let valor = orden as u32;
    if valor == 0 || reloj().wrapping_sub((orden >> 32) as u32) < PLAZO_MS {
        return valor;
    }
    // No borrar una renovación que haya llegado durante el control.
    let _ = motores.compare_exchange(orden, 0, Ordering::AcqRel, Ordering::Acquire);
    0
}
// Los tres bits bajos son el estilo de salida. El resto distingue reconexiones
// al mismo estilo entre dos vueltas del emisor de 20 ms.
const ESTILO: u32 = 7;
static TIPO: AtomicU32 = AtomicU32::new(0);
// Diagnóstico de la última muestra, sin E/S en nv-pad. Sólo se leen No1 y Handheld.
static MUESTRA: AtomicU64 = AtomicU64::new(0);
static HILO: Mutex<Option<std::thread::JoinHandle<()>>> = Mutex::new(None);
const SALIR: u32 = u32::MAX;

unsafe extern "C" {
    fn hidInitializeVibrationDevices(handles: *mut u32, count: i32, id: u32, style: u32) -> u32;
    fn hidSendVibrationValues(handles: *const u32, values: *const [f32; 4], count: i32) -> u32;
    fn atexit(f: extern "C" fn()) -> i32;
}

pub fn publicar(v: [u8; 4]) {
    if matches!(TIPO.load(Ordering::Acquire) & ESTILO, 1 | 4) {
        let orden = (u64::from(ahora_ms()) << 32) | u64::from(u32::from_le_bytes(v));
        MOTORES.store(orden, Ordering::Release);
    }
}

fn externo(ids: u8, estilos: u32) -> u32 {
    // padUpdate suma Handheld (2) aunque No1 también esté conectado.
    // Descartar estilos ambiguos o no soportados en vez de pasarlos a HID.
    match estilos & !2 {
        tipo @ (1 | 4) if ids & 1 != 0 => tipo,
        _ => 0,
    }
}

fn siguiente(previo: u32, tipo: u32) -> u32 {
    if previo == SALIR || previo & ESTILO == tipo {
        previo
    } else {
        (previo & !ESTILO).wrapping_add(8) | tipo
    }
}

pub fn mando(ids: u8, integrado: bool, estilos: u32, habilitado: bool) {
    let tipo = if habilitado { externo(ids, estilos) } else { 0 };
    let previo = TIPO.load(Ordering::Acquire);
    let nuevo = siguiente(previo, tipo);
    if nuevo != previo {
        MOTORES.store(0, Ordering::Release);
        vibracion::poner_lista(tipo != 0);
        let _ = TIPO.compare_exchange(previo, nuevo, Ordering::AcqRel, Ordering::Acquire);
    }
    let muestra =
        (1u64 << 63) | (u64::from(integrado) << 40) | (u64::from(ids) << 32) | u64::from(estilos);
    MUESTRA.store(muestra, Ordering::Release);
}

#[cfg(target_os = "horizon")]
use crate::log_mark;
#[cfg(not(target_os = "horizon"))]
fn log_mark(linea: &str) {
    eprintln!("{linea}");
}

extern "C" fn cerrar() {
    TIPO.store(SALIR, Ordering::Release);
    if let Ok(mut hilo) = HILO.lock() {
        if let Some(h) = hilo.take() {
            let _ = h.join();
        }
    }
}

pub fn iniciar() -> bool {
    // b275: siempre lista; si vibra o no lo decide la opción del juego (`xinput::RUMBLE_SETTING`).
    if std::env::var("NVSW_VIBRACION").as_deref() == Ok("0") {
        log_mark("[vibracion] desactivada por entorno");
        return false;
    }
    let Ok(mut hilo) = HILO.lock() else {
        log_mark("[vibracion] fallo al tomar el bloqueo");
        return false;
    };
    if unsafe { atexit(cerrar) } != 0 {
        log_mark("[vibracion] fallo al registrar el cierre");
        return false;
    }
    *hilo = std::thread::Builder::new()
        .name("nv-rumble".into())
        .spawn(ejecutar)
        .map_err(|e| log_mark(&format!("[vibracion] fallo al iniciar hilo {e}")))
        .ok();
    hilo.is_some()
}

/// b276: 0 suave, 1 media, 2 fuerte (la de la b274, tal cual la pide el juego).
static NIVEL: AtomicU8 = AtomicU8::new(1);

pub fn nivel(n: u8) {
    NIVEL.store(n.min(2), Ordering::Relaxed);
}

fn valor(v: u32, nivel: u8) -> [f32; 4] {
    let (grave, agudo) = ((v & 65535) as f32 / 65535., (v >> 16) as f32 / 65535.);
    // En suave y media lo debil baja mas que lo fuerte, y las frecuencias salen de la resonancia
    // del motor (160 y 320 Hz), donde el golpe es mas seco.
    let (tope, bajo, alto) = match nivel {
        0 => (0.35, 130., 260.),
        1 => (0.6, 140., 280.),
        _ => return [grave, 160., agudo, 320.],
    };
    [tope * grave * grave.sqrt(), bajo, tope * agudo * agudo.sqrt(), alto]
}

/// Sube de golpe y, salvo en fuerte, se apaga en unos 100 ms en vez de cortar en seco.
fn paso(antes: [f32; 4], destino: [f32; 4], nivel: u8) -> [f32; 4] {
    let baja = |a: f32, d: f32| {
        let cola = a * 0.6;
        if nivel >= 2 || cola <= d.max(0.02) { d } else { cola }
    };
    [baja(antes[0], destino[0]), destino[1], baja(antes[2], destino[2]), destino[3]]
}

fn quieto(v: [f32; 4]) -> bool {
    v[0] == 0. && v[2] == 0.
}

fn fallo(avisado: &mut bool, operacion: &str, estilo: u32, rc: u32) {
    if !*avisado && TIPO.load(Ordering::Acquire) != SALIR {
        *avisado = true;
        log_mark(&format!(
            "[vibracion] fallo {operacion} estilo={estilo} rc={rc:#010x}"
        ));
    }
}

/// Entre dos envíos: con un efecto por mano sonando, y sin él.
const SEGUIDO: Duration = Duration::from_millis(5);
const TRANQUILO: Duration = Duration::from_millis(20);
/// Sin un mando que vibre.
const SIN_MANDO: Duration = Duration::from_millis(100);

/// Manda el silencio y, si el servicio falla, insiste: el motor seguiría con lo último.
fn parar(handles: &[u32; 2]) -> u32 {
    let mut rc = 0;
    for _ in 0..3 {
        rc = unsafe { hidSendVibrationValues(handles.as_ptr(), [QUIETA; 2].as_ptr(), 2) };
        if rc == 0 {
            break;
        }
        std::thread::sleep(SEGUIDO);
    }
    rc
}

fn ejecutar() {
    let mut muestra = 0;
    let mut avisado = false;
    let mut tipo = 0;
    // Lo último que se mandó a cada mano, y lo que pidió el juego para las dos.
    let mut anterior = [QUIETA; 2];
    let mut del_juego = QUIETA;
    let mut handles = [0u32; 2];
    let mut suena = false;
    let mut antes = Instant::now();
    let mut desde_el_juego = Duration::ZERO;
    loop {
        if suena {
            std::thread::sleep(SEGUIDO);
        } else {
            vibracion::esperar(if tipo & ESTILO == 0 { SIN_MANDO } else { TRANQUILO });
        }
        let paso_el_tiempo = antes.elapsed();
        antes = Instant::now();
        let actual = MUESTRA.load(Ordering::Acquire);
        let destino = TIPO.load(Ordering::Acquire);
        if tipo != destino {
            if anterior.iter().any(|&v| !quieto(v)) {
                let rc = parar(&handles);
                if rc != 0 {
                    fallo(&mut avisado, "parar", tipo & ESTILO, rc);
                }
            }
            tipo = 0;
            (anterior, del_juego, suena) = ([QUIETA; 2], QUIETA, false);
            if destino == SALIR {
                return;
            }
        }
        if actual != muestra && destino != SALIR {
            muestra = actual;
            avisado = false;
            let ids = (actual >> 32) as u8;
            let integrado = (actual >> 40) & 1;
            let estilos = actual as u32;
            log_mark(&format!(
                "[vibracion] activa ids={ids:#x} handheld={integrado} estilos={estilos:#x} externo={} destino={}",
                externo(ids, estilos),
                destino & ESTILO
            ));
        }
        if tipo != destino {
            let estilo = destino & ESTILO;
            if estilo == 0 {
                tipo = destino;
                continue;
            }
            // No1, sólo Pro Controller o Joy-Con dobles. No seleccionar el mando integrado.
            let rc = unsafe { hidInitializeVibrationDevices(handles.as_mut_ptr(), 2, 0, estilo) };
            if rc != 0 {
                fallo(&mut avisado, "iniciar", estilo, rc);
                std::thread::sleep(Duration::from_millis(200));
                continue;
            }
            tipo = destino;
        }
        if tipo & ESTILO == 0 {
            continue;
        }
        let nivel = NIVEL.load(Ordering::Relaxed);
        // La del juego se apaga de a poco cada 20 ms, también mientras suena un efecto.
        desde_el_juego += paso_el_tiempo;
        if desde_el_juego >= TRANQUILO {
            desde_el_juego = Duration::ZERO;
            del_juego = paso(del_juego, valor(vigente(&MOTORES, ahora_ms), nivel), nivel);
        }
        // Un efecto que recién llega empieza por su principio.
        let ms = if suena { paso_el_tiempo.as_secs_f32() * 1000. } else { 0. };
        let efectos = vibracion::paso(ms, nivel);
        suena = efectos.is_some();
        let v: [Mano; 2] = efectos.unwrap_or([QUIETA; 2]).map(|mano| vibracion::juntar(mano, del_juego));
        let callados = v.iter().chain(&anterior).all(|&mano| quieto(mano));
        if v != anterior && !callados && TIPO.load(Ordering::Acquire) == tipo {
            let rc = unsafe { hidSendVibrationValues(handles.as_ptr(), v.as_ptr(), 2) };
            if rc == 0 {
                avisado = false;
                anterior = v;
            } else {
                parar(&handles);
                fallo(&mut avisado, "enviar", tipo & ESTILO, rc);
                tipo = 0;
                (anterior, del_juego, suena) = ([QUIETA; 2], QUIETA, false);
                std::thread::sleep(Duration::from_millis(200));
            }
        }
    }
}

#[cfg(test)]
#[test]
fn intensidades() {
    assert_eq!(valor(65535, 2), [1., 160., 0., 320.]);
    assert_eq!(valor(0xffff0000, 2), [0., 160., 1., 320.]);
    assert_eq!(valor(0, 2), QUIETA);
    for n in 0..3 {
        assert!(quieto(valor(0, n)));
    }
    for v in [6553, 32768, 65535] {
        let a = [0, 1, 2].map(|n| valor(v, n)[0]);
        assert!(a[0] < a[1] && a[1] < a[2], "{a:?}");
    }
    // Lo debil se achica mas que lo fuerte.
    assert!(valor(6553, 1)[0] / valor(6553, 2)[0] < 0.25);
}

#[cfg(test)]
#[test]
fn se_apaga_de_a_poco_y_llega_a_cero() {
    let fuerte = valor(u32::MAX, 1);
    assert_eq!(paso(QUIETA, fuerte, 1), fuerte);
    let (mut v, mut pasos) = (fuerte, 0);
    while !quieto(v) {
        v = paso(v, valor(0, 1), 1);
        pasos += 1;
        assert!(pasos <= 8);
    }
    assert!(pasos >= 4);
    assert!(quieto(paso(valor(u32::MAX, 2), valor(0, 2), 2)));
}

#[cfg(test)]
#[test]
fn corta_sin_renovacion_y_respeta_el_desborde() {
    let inicio = u32::MAX - 100;
    let orden = AtomicU64::new((u64::from(inicio) << 32) | 7);
    assert_eq!(vigente(&orden, || inicio.wrapping_add(1999)), 7);
    assert_eq!(vigente(&orden, || inicio.wrapping_add(2000)), 0);
    assert_eq!(orden.load(Ordering::Acquire), 0);
}

#[cfg(test)]
#[test]
fn una_orden_nueva_no_se_borra_al_vencer_la_anterior() {
    let orden = AtomicU64::new(7);
    let v = vigente(&orden, || {
        orden.store((2000u64 << 32) | 7, Ordering::Release);
        2000
    });
    assert_eq!(v, 0);
    assert_eq!(vigente(&orden, || 2001), 7);
}

#[cfg(test)]
#[test]
fn seleccion_y_cambios_de_mando() {
    let casos = [
        (0, 2, 0), // Lite sola o Joy-Con acoplados
        (1, 6, 4), // Lite con par separado
        (1, 4, 4),
        (1, 1, 1),
        (1, 3, 1),
        (1, 8, 0),
        (1, 16, 0),
        (1, 10, 0),
        (1, 18, 0),
        (0, 0, 0),
        (0, 4, 0),
        (2, 1, 0),
        (1, 5, 0),
        (1, 0x104, 0),
    ];
    for (ids, estilos, esperado) in casos {
        let tipo = externo(ids, estilos);
        assert_eq!(tipo, esperado, "ids={ids} estilos={estilos}");
        for (_, _, anterior) in casos {
            let nuevo = siguiente(anterior, tipo);
            assert_eq!(nuevo & ESTILO, esperado);
            assert_eq!(nuevo == anterior, anterior == esperado);
        }
    }
}

#[cfg(test)]
#[test]
fn reconexion_rapida_y_cierre() {
    for tipo in [1, 4] {
        let activo = siguiente(0, tipo);
        let vuelta = siguiente(siguiente(activo, 0), tipo);
        assert_ne!(activo, vuelta);
        assert_eq!(vuelta & ESTILO, tipo);
        assert_eq!(siguiente(SALIR, tipo), SALIR);
        assert_eq!(siguiente(u32::MAX & !ESTILO, tipo), tipo);
    }
}
