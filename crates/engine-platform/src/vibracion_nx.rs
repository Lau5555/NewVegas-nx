//! Un solo consumidor de HID. El juego publica las dos intensidades sin esperar al servicio.
use std::sync::{
    Mutex,
    atomic::{AtomicU32, Ordering},
};
use std::time::Duration;

static MOTORES: AtomicU32 = AtomicU32::new(0);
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
        MOTORES.store(u32::from_le_bytes(v), Ordering::Release);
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
        let v = MOTORES.load(Ordering::Acquire);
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
