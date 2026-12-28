//! Un solo consumidor de HID. El juego publica las dos intensidades sin esperar al servicio.
use std::sync::{
    Mutex, OnceLock,
    atomic::{AtomicU32, AtomicU64, Ordering},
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
static TIPO: AtomicU32 = AtomicU32::new(0);
static HILO: Mutex<Option<std::thread::JoinHandle<()>>> = Mutex::new(None);
const SALIR: u32 = u32::MAX;

unsafe extern "C" {
    fn hidInitializeVibrationDevices(handles: *mut u32, count: i32, id: u32, style: u32) -> u32;
    fn hidSendVibrationValues(handles: *const u32, values: *const [f32; 4], count: i32) -> u32;
    fn atexit(f: extern "C" fn()) -> i32;
}

pub fn publicar(v: [u8; 4]) {
    if matches!(TIPO.load(Ordering::Acquire), 1 | 4) {
        let orden = (u64::from(ahora_ms()) << 32) | u64::from(u32::from_le_bytes(v));
        MOTORES.store(orden, Ordering::Release);
    }
}

pub fn mando(estilo: u32) {
    let tipo = if matches!(estilo, 1 | 4) { estilo } else { 0 };
    let previo = TIPO.load(Ordering::Acquire);
    if tipo != previo && previo != SALIR {
        MOTORES.store(0, Ordering::Release);
        let _ = TIPO.compare_exchange(previo, tipo, Ordering::AcqRel, Ordering::Acquire);
    }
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
    if std::env::var("NVSW_VIBRACION").as_deref() != Ok("1") {
        return false;
    }
    let Ok(mut hilo) = HILO.lock() else {
        return false;
    };
    if unsafe { atexit(cerrar) } != 0 {
        return false;
    }
    *hilo = std::thread::Builder::new()
        .name("nv-rumble".into())
        .spawn(ejecutar)
        .ok();
    hilo.is_some()
}

fn valor(v: u32) -> [f32; 4] {
    [
        (v & 65535) as f32 / 65535.,
        160.,
        (v >> 16) as f32 / 65535.,
        320.,
    ]
}

fn ejecutar() {
    let mut tipo = 0;
    let mut anterior = 0;
    let mut handles = [0u32; 2];
    loop {
        std::thread::sleep(Duration::from_millis(20));
        let destino = TIPO.load(Ordering::Acquire);
        if tipo != destino {
            if anterior != 0 {
                unsafe {
                    hidSendVibrationValues(handles.as_ptr(), [valor(0); 2].as_ptr(), 2);
                }
            }
            tipo = 0;
            anterior = 0;
            if destino == SALIR {
                return;
            }
            if destino == 0 {
                continue;
            }
            // No1, sólo Pro Controller o Joy-Con dobles. No seleccionar el mando integrado.
            if unsafe { hidInitializeVibrationDevices(handles.as_mut_ptr(), 2, 0, destino) } != 0 {
                std::thread::sleep(Duration::from_millis(200));
                continue;
            }
            tipo = destino;
        }
        if tipo == 0 {
            continue;
        }
        let v = vigente(&MOTORES, ahora_ms);
        if v != anterior && TIPO.load(Ordering::Acquire) == tipo {
            if unsafe { hidSendVibrationValues(handles.as_ptr(), [valor(v); 2].as_ptr(), 2) } == 0 {
                anterior = v;
            } else {
                unsafe {
                    hidSendVibrationValues(handles.as_ptr(), [valor(0); 2].as_ptr(), 2);
                }
                tipo = 0;
                anterior = 0;
                std::thread::sleep(Duration::from_millis(200));
            }
        }
    }
}

#[cfg(test)]
#[test]
fn intensidades() {
    assert_eq!(valor(65535), [1., 160., 0., 320.]);
    assert_eq!(valor(0xffff0000), [0., 160., 1., 320.]);
    assert_eq!(valor(0), [0., 160., 0., 320.]);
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
