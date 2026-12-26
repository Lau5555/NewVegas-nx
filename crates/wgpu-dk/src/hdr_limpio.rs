//! `NVSW_HDR_LIMPIO`: las texturas HDR o comprimidas nuevas, ¿nacen con basura? (la imagen rota del refugio, b259).
//! Con la b261 la falla apareció sólo con la compresión del color: por eso abarca todas las comprimidas.
//!
//! wgpu promete texturas nuevas en cero; este backend no lo cumplía: `bridge.c` da el bloque como viene,
//! sea uno guardado o uno del montón. Si el juego carga (`LoadOp::Load`) o lee una textura de color en coma
//! flotante antes de escribirla entera, ve lo que había. Apagado por defecto:
//! - `mira`: sólo anota cómo venía la memoria de cada una;
//! - `1`: además la limpia a cero al principio del envío siguiente, antes de cualquier uso.

use std::sync::{Arc, LazyLock, Mutex};

use crate::grabacion::{AdjuntoDeColor, Comando, Pasada};
use crate::objetos::{TextureDk, VistaDk};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Modo {
    Apagado,
    Mira,
    Limpia,
}

pub(crate) fn modo_de(valor: Option<&str>) -> Modo {
    match valor.map(str::trim) {
        Some("1") => Modo::Limpia,
        Some("mira") => Modo::Mira,
        _ => Modo::Apagado,
    }
}

fn modo() -> Modo {
    static MODO: LazyLock<Modo> = LazyLock::new(|| modo_de(std::env::var("NVSW_HDR_LIMPIO").ok().as_deref()));
    *MODO
}

/// Las que interesan: todas las comprimidas y, con o sin compresión, los destinos de color 2D en coma flotante.
pub(crate) fn corresponde(
    uso: wgpu::TextureUsages,
    dimension: wgpu::TextureDimension,
    formato: wgpu::TextureFormat,
    compresion: bool,
) -> bool {
    (compresion && crate::objetos::comprimible(uso, dimension, formato)) || es_hdr(uso, dimension, formato)
}

fn es_hdr(uso: wgpu::TextureUsages, dimension: wgpu::TextureDimension, formato: wgpu::TextureFormat) -> bool {
    use wgpu::TextureFormat as F;
    uso.contains(wgpu::TextureUsages::RENDER_ATTACHMENT)
        && dimension == wgpu::TextureDimension::D2
        && matches!(
            formato,
            F::R16Float | F::Rg16Float | F::Rgba16Float | F::R32Float | F::Rg32Float | F::Rgba32Float | F::Rg11b10Ufloat
        )
}

/// Las creadas desde el último envío que faltan limpiar.
static NUEVAS: Mutex<Vec<Arc<TextureDk>>> = Mutex::new(Vec::new());

/// Una textura recién creada.
pub(crate) fn creada(t: &Arc<TextureDk>) {
    let modo = modo();
    if modo == Modo::Apagado || t.nativa == 0 || !corresponde(t.uso, t.dimension, t.formato, crate::objetos::compresion()) {
        return;
    }
    #[cfg(target_os = "horizon")]
    anotar(t, modo);
    if modo == Modo::Limpia {
        NUEVAS.lock().unwrap().push(t.clone());
    }
}

/// Cómo venía la memoria: una muestra leída por la CPU, antes de que la use la GPU. Con tope de líneas.
#[cfg(target_os = "horizon")]
fn anotar(t: &TextureDk, modo: Modo) {
    use std::sync::atomic::{AtomicU32, Ordering};
    // Cada grupo con su tope: que las comunes no dejen sin líneas a las HDR.
    static LINEAS: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];
    let hdr = es_hdr(t.uso, t.dimension, t.formato);
    if LINEAS[usize::from(hdr)].fetch_add(1, Ordering::Relaxed) >= 200 {
        return;
    }
    let mut m = [0u32; 4];
    unsafe { crate::ffi::dkp_texture_sample(crate::nativo::ptr(t.nativa), m.as_mut_ptr()) };
    // «inválidos» mira medios flotantes: en los demás formatos no dice nada.
    crate::marca(&format!(
        "[hdr-limpio] nueva {}x{} {:?}: bloque {}, {} de {} muestras con basura, {} inválidas (f16); {}",
        t.tam.width,
        t.tam.height,
        t.formato,
        if m[0] != 0 { "reutilizado" } else { "nuevo" },
        m[2],
        m[1],
        m[3],
        if modo == Modo::Limpia { "se limpia" } else { "sólo se mira" }
    ));
}

/// Los clears pendientes, uno por nivel y capa. Quien los graba los suelta después de enviar, como al
/// resto de los comandos. Hay que pedirlos después de tomar las escrituras de la cola: así toda escritura
/// tomada tiene su textura en esta lista o ya limpia.
pub(crate) fn tomar() -> Vec<Comando> {
    if modo() != Modo::Limpia {
        return Vec::new();
    }
    let nuevas = std::mem::take(&mut *NUEVAS.lock().unwrap());
    nuevas.iter().flat_map(clears).collect()
}

pub(crate) fn clears(t: &Arc<TextureDk>) -> Vec<Comando> {
    let capas = t.tam.depth_or_array_layers.max(1);
    (0..t.mips.max(1))
        .flat_map(|mip| (0..capas).map(move |capa| (mip, capa)))
        .map(|(mip, capa)| {
            Comando::Pasada(Pasada {
                etiqueta: Some("limpiar textura nueva".into()),
                colores: vec![Some(AdjuntoDeColor {
                    vista: Arc::new(VistaDk::de_un_nivel(t, mip, capa)),
                    resolver_en: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                })],
                profundidad: None,
                ordenes: Vec::new(),
            })
        })
        .collect()
}
