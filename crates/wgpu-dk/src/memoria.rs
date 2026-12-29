//! Paso 3: lo que la cola escribe en la GPU (`write_buffer`, `write_texture` y el cero de los
//! buffers nuevos) y las regiones de copia de las texturas.
//!
//! Como en wgpu-core, lo escrito por la cola queda pendiente y se ejecuta al principio del próximo
//! envío, antes de sus listas: así una escritura no pisa lo que la GPU todavía está leyendo de un
//! frame anterior. Los bytes van a **un** intermedio por envío (memoria sin caché de GPU), que se
//! libera cuando la GPU termina ese envío. Si lo pendiente pasa de [`TOPE`] (la carga sube muchas
//! texturas sin enviar nada), se envía solo, para no juntar cientos de MB.

use std::sync::{Arc, Mutex};

use crate::grabacion::CopiaDeTextura;
use crate::objetos::BufferDk;

/// Bytes pendientes que fuerzan un envío de las escrituras solas.
const TOPE: usize = 32 << 20;

/// Alineación de cada escritura dentro del intermedio (la de filas de copia de wgpu).
const ALINEACION: usize = 256;

/// Tanto las escrituras prestadas como las del lote tienen datos inmutables hasta
/// copiarlos al intermedio de la GPU. Compartir el Vec evita copiar su contenido.
#[derive(Debug)]
pub(crate) enum DatosBuffer {
    Copia(Vec<u8>),
    Lote(Arc<Vec<u8>>),
}

impl std::ops::Deref for DatosBuffer {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        match self {
            Self::Copia(v) => v,
            Self::Lote(v) => v,
        }
    }
}

#[derive(Debug)]
pub(crate) enum Escritura {
    /// wgpu promete buffers en cero; los que la CPU no escribe al crearse se limpian en la GPU.
    Cero { buffer: Arc<BufferDk> },
    Buffer { buffer: Arc<BufferDk>, desde: u64, datos: DatosBuffer },
    /// `fila` es el paso de GPU. En RAM los niveles compactos omiten el relleno.
    Textura { destino: CopiaDeTextura, fila: u32, filas: u32, tam: wgpu::Extent3d, datos: Vec<u8> },
}

impl Escritura {
    pub(crate) fn bytes(&self) -> usize {
        match self {
            Escritura::Cero { .. } => 0,
            Escritura::Buffer { datos, .. } => datos.len(),
            // Contar siempre el espacio de GPU, también para decidir cuándo vaciar la cola.
            Escritura::Textura { fila, filas, tam, .. } => *fila as usize * *filas as usize * tam.depth_or_array_layers as usize,
        }
    }
}

static PENDIENTES: Mutex<(Vec<Escritura>, usize)> = Mutex::new((Vec::new(), 0));

/// Anota `e` para el próximo envío. Devuelve `true` si lo pendiente pasó el tope (el que llama
/// tiene que enviar, sin candados tomados).
pub(crate) fn anotar(e: Escritura) -> bool {
    let mut p = PENDIENTES.lock().unwrap();
    p.1 += alinear(e.bytes(), ALINEACION);
    p.0.push(e);
    p.1 > TOPE
}

/// Lo pendiente, para grabarlo al principio de un envío.
pub(crate) fn tomar() -> Vec<Escritura> {
    let mut p = PENDIENTES.lock().unwrap();
    p.1 = 0;
    std::mem::take(&mut p.0)
}

pub(crate) fn alinear(n: usize, a: usize) -> usize {
    n.div_ceil(a) * a
}

/// Arma la escritura de un `write_texture`: reacomoda las filas del juego a filas alineadas.
/// `None` si los datos no alcanzan o el formato no tiene tamaño de bloque copiable.
pub(crate) fn textura(destino: CopiaDeTextura, data: &[u8], layout: wgpu::TexelCopyBufferLayout, tam: wgpu::Extent3d) -> Option<Escritura> {
    preparar_textura(destino, std::borrow::Cow::Borrowed(data), layout, tam, false)
}

pub(crate) fn preparar_textura(
    destino: CopiaDeTextura,
    data: std::borrow::Cow<'_, [u8]>,
    layout: wgpu::TexelCopyBufferLayout,
    tam: wgpu::Extent3d,
    compacto: bool,
) -> Option<Escritura> {
    let f = destino.textura.formato;
    let (bw, bh) = f.block_dimensions();
    let bloque = f.block_copy_size(Some(destino.aspecto)).or_else(|| f.block_copy_size(None))? as usize;
    let (cols, filas, capas) = (tam.width.div_ceil(bw) as usize, tam.height.div_ceil(bh) as usize, tam.depth_or_array_layers as usize);
    let util = cols * bloque;
    let fila = alinear(util, ALINEACION);
    let src_fila = layout.bytes_per_row.map_or(util, |r| r as usize);
    let src_filas = layout.rows_per_image.map_or(filas, |r| r as usize);
    if src_fila < util || src_filas < filas {
        return None;
    }
    let total = fila.checked_mul(filas)?.checked_mul(capas)?;
    let paso = u32::try_from(fila).ok()?;
    // Sólo niveles exactos. Una subregión con desplazamiento o relleno de origen
    // necesita el recorrido habitual. El vector propio se mueve, no se duplica.
    if compacto && capas == 1 && total > 0 && layout.offset == 0 && src_fila == util
        && src_filas == filas && data.len() == util * filas
    {
        return Some(Escritura::Textura { destino, fila: paso, filas: filas as u32, tam, datos: data.into_owned() });
    }
    let mut datos = vec![0u8; total];
    for c in 0..capas {
        for r in 0..filas {
            let s = layout.offset as usize + (c * src_filas + r) * src_fila;
            let d = (c * filas + r) * fila;
            datos[d..d + util].copy_from_slice(data.get(s..s + util)?);
        }
    }
    Some(Escritura::Textura { destino, fila: paso, filas: filas as u32, tam, datos })
}

/// Escribe todos los bytes del intermedio, incluido el relleno de la última fila.
/// El bloque de deko3d no necesita estar inicializado.
#[cfg(any(target_os = "horizon", test))]
pub(crate) fn copiar_filas(datos: &[u8], fila: usize, salida: &mut [std::mem::MaybeUninit<u8>]) {
    if datos.len() == salida.len() {
        salida.write_copy_of_slice(datos);
        return;
    }
    let filas = salida.len() / fila;
    let util = datos.len() / filas;
    assert!(util > 0 && util < fila && util * filas == datos.len() && fila * filas == salida.len());
    for (src, dst) in datos.chunks_exact(util).zip(salida.chunks_exact_mut(fila)) {
        dst[..util].write_copy_of_slice(src);
        dst[util..].fill(std::mem::MaybeUninit::new(0));
    }
}

/// La región de una copia de textura en los términos de deko3d: capas (o rebanadas 3D) son
/// profundidad, y el tamaño va en texels enteros de bloque (el «tamaño físico» de wgpu-core).
pub(crate) fn region(c: &CopiaDeTextura, tam: wgpu::Extent3d) -> crate::ffi::Region {
    let (bw, bh) = c.textura.formato.block_dimensions();
    crate::ffi::Region {
        mip: c.mip,
        x: c.origen.x,
        y: c.origen.y,
        z: c.origen.z,
        width: tam.width.div_ceil(bw) * bw,
        height: tam.height.div_ceil(bh) * bh,
        depth: tam.depth_or_array_layers,
    }
}

/// Los pasos de fila y de capa del lado del buffer, en bytes (0: apretado). `rows_per_image` ya
/// cuenta filas de bloques.
pub(crate) fn pasos(d: &wgpu::TexelCopyBufferLayout) -> (u32, u32) {
    let fila = d.bytes_per_row.unwrap_or(0);
    (fila, d.rows_per_image.map_or(0, |r| r * fila))
}

/// Graba `esc` en `cmd`: primero los ceros, una barrera, y después las copias desde un intermedio
/// nuevo. Devuelve el intermedio, que se libera cuando la GPU termine este envío.
#[cfg(target_os = "horizon")]
pub(crate) fn grabar(cmd: crate::nativo::Nat, esc: &[Escritura], cuenta: &mut crate::ejecutar::Cuenta) -> Option<crate::nativo::Basura> {
    use crate::ffi;
    use crate::nativo::{self, Basura};
    let c = nativo::ptr(cmd);
    let mut ceros = false;
    for e in esc {
        if let Escritura::Cero { buffer } = e {
            if buffer.direccion != 0 {
                unsafe { ffi::dkp_clear_buffer(c, buffer.direccion, alinear(buffer.tam as usize, 4) as u64) };
                ceros = true;
            }
        }
    }
    if ceros {
        unsafe { ffi::dkp_barrier(c, crate::dk::DkInvalidateFlags_L2Cache) };
    }
    let total: usize = esc.iter().map(|e| alinear(e.bytes(), ALINEACION)).sum();
    if total == 0 {
        return None;
    }
    let medir = crate::subidas::activo();
    let reciclar = crate::subidas::reciclar(total as u64);
    let reserva = if medir || reciclar {
        crate::subidas::reservar(total as u64, reciclar, medir)
    } else {
        nativo::buffer(total as u64, true)
    };
    let Some((inter, gpu, cpu)) = reserva else {
        if medir {
            let perdidas = esc.iter().filter(|e| e.bytes() != 0).count();
            crate::marca(&format!("[subidas] sin intermedio copias={perdidas} bytes={total}"));
        }
        crate::objetos::sin_soporte_pub("intermedio de las escrituras de la cola (sin memoria)");
        return None;
    };
    let mut off = 0usize;
    for e in esc {
        let n = e.bytes();
        match e {
            Escritura::Cero { .. } => continue,
            Escritura::Buffer { buffer, desde, datos } => {
                unsafe { std::ptr::copy_nonoverlapping(datos.as_ptr(), (cpu + off) as *mut u8, n) };
                if buffer.direccion != 0 && n != 0 {
                    unsafe { ffi::dkp_copy_buffer(c, gpu + off as u64, buffer.direccion + desde, n as u64) };
                }
            }
            Escritura::Textura { destino, fila, filas, tam, datos } => {
                if datos.len() == n {
                    unsafe { std::ptr::copy_nonoverlapping(datos.as_ptr(), (cpu + off) as *mut u8, n) };
                } else {
                    // SAFETY: el intermedio tiene total bytes, off y n se calcularon
                    // con la misma alineación. Región exclusiva hasta el envío.
                    let salida = unsafe { std::slice::from_raw_parts_mut((cpu + off) as *mut std::mem::MaybeUninit<u8>, n) };
                    copiar_filas(datos, *fila as usize, salida);
                }
                let nat = destino.textura.nativa;
                if nat != 0 {
                    let r = region(destino, *tam);
                    unsafe { ffi::dkp_copy_buffer_image(c, true, gpu + off as u64, *fila, fila * filas, nativo::ptr(nat), &r) };
                }
            }
        }
        cuenta.escrituras += 1;
        cuenta.bytes += n as u64;
        off += alinear(n, ALINEACION);
    }
    Some(if medir { Basura::Subida(inter) } else { Basura::Buffer(inter) })
}
