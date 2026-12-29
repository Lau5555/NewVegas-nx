//! Paso 3: lo que la cola escribe en la GPU (`write_buffer`, `write_texture` y el cero de los
//! buffers nuevos) y las regiones de copia de las texturas.
//!
//! Como en wgpu-core, lo escrito por la cola queda pendiente y se ejecuta al principio del próximo
//! envío, antes de sus listas: así una escritura no pisa lo que la GPU todavía está leyendo de un
//! frame anterior. Los bytes van directo a los trozos fijos de [`crate::trozos`]; si se acaban, se
//! envía lo pendiente y se espera a la GPU.
//!
//! Sin trozos (`NVSW_TROZOS=0`, o no hubo memoria para ninguno) los bytes quedan en RAM y van a
//! **un** intermedio por envío, que se libera cuando la GPU termina ese envío. Si lo pendiente pasa
//! de [`TOPE`] (la carga sube muchas texturas sin enviar nada), se envía solo.

use std::sync::{Arc, Mutex};

use crate::grabacion::CopiaDeTextura;
use crate::objetos::BufferDk;
use crate::trozos::{Reparto, Trozo};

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
    /// Los bytes ya están en un trozo, en `gpu`.
    BufferEnTrozo { buffer: Arc<BufferDk>, desde: u64, gpu: u64, n: usize },
    TexturaEnTrozo { destino: CopiaDeTextura, fila: u32, filas: u32, tam: wgpu::Extent3d, gpu: u64 },
}

impl Escritura {
    /// Lo que ocupa en el intermedio del envío.
    pub(crate) fn bytes(&self) -> usize {
        match self {
            Escritura::Cero { .. } | Escritura::BufferEnTrozo { .. } | Escritura::TexturaEnTrozo { .. } => 0,
            Escritura::Buffer { datos, .. } => datos.len(),
            // Contar siempre el espacio de GPU, también para decidir cuándo vaciar la cola.
            Escritura::Textura { fila, filas, tam, .. } => *fila as usize * *filas as usize * tam.depth_or_array_layers as usize,
        }
    }
}

/// Lo que espera al próximo envío, en orden, y los trozos donde están sus bytes. Un solo candado
/// para las dos cosas: un envío nunca toma una escritura a medio copiar.
pub(crate) struct Pendientes {
    escrituras: Vec<Escritura>,
    /// Lo que va a pedir el intermedio.
    bytes: usize,
    trozos: Reparto,
    /// Cuántos trozos puede haber; baja si no hay memoria para otro.
    maximo: usize,
    esperas: u64,
    sin_lugar: u64,
}

/// Lo que se lleva un envío.
pub(crate) struct Tomado {
    pub escrituras: Vec<Escritura>,
    pub trozos: Vec<Trozo>,
}

impl Pendientes {
    pub(crate) const fn nuevo() -> Self {
        Self { escrituras: Vec::new(), bytes: 0, trozos: Reparto::nuevo(), maximo: crate::trozos::MAXIMO, esperas: 0, sin_lugar: 0 }
    }

    pub(crate) fn sumar(&mut self, t: Trozo) {
        self.trozos.sumar(t);
    }

    pub(crate) fn soltar(&mut self, t: Trozo) {
        self.trozos.soltar(t);
    }

    pub(crate) fn hay_libre(&self) -> bool {
        self.trozos.hay_libre()
    }

    fn anotar(&mut self, e: Escritura) -> bool {
        self.bytes += alinear(e.bytes(), ALINEACION);
        self.escrituras.push(e);
        self.bytes > TOPE
    }

    pub(crate) fn tomar(&mut self) -> Tomado {
        self.bytes = 0;
        Tomado { escrituras: std::mem::take(&mut self.escrituras), trozos: self.trozos.tomar_llenos() }
    }

    /// Lo que un envío no pudo grabar vuelve adelante de lo anotado después.
    pub(crate) fn devolver(&mut self, mut t: Tomado) {
        self.bytes += t.escrituras.iter().map(|e| alinear(e.bytes(), ALINEACION)).sum::<usize>();
        t.escrituras.append(&mut self.escrituras);
        self.escrituras = t.escrituras;
        self.trozos.devolver_llenos(t.trozos);
    }

    /// Copia a los trozos lo que entre de `datos[desde..]`; devuelve hasta dónde llegó.
    fn copiar_buffer(&mut self, buffer: &Arc<BufferDk>, destino: u64, datos: &[u8], mut desde: usize) -> usize {
        while let Some(h) = self.trozos.lugar(datos.len() - desde, 1, ALINEACION) {
            // SAFETY: `h` son `n` bytes de un trozo vivo que nadie más escribe ni lee todavía.
            unsafe { std::ptr::copy_nonoverlapping(datos[desde..].as_ptr(), h.cpu as *mut u8, h.n) };
            self.escrituras.push(Escritura::BufferEnTrozo { buffer: buffer.clone(), desde: destino + desde as u64, gpu: h.gpu, n: h.n });
            desde += h.n;
        }
        desde
    }

    /// Lo mismo con una textura, de a filas enteras. `desde` cuenta filas de todas las capas.
    fn copiar_textura(&mut self, t: &FilasDeTextura, mut desde: usize) -> usize {
        while desde < t.total() {
            let en_capa = desde % t.filas;
            let Some(h) = self.trozos.lugar((t.filas - en_capa) * t.fila, t.fila, ALINEACION) else { break };
            let n = h.n / t.fila;
            // SAFETY: igual que en `copiar_buffer`.
            let salida = unsafe { std::slice::from_raw_parts_mut(h.cpu as *mut std::mem::MaybeUninit<u8>, h.n) };
            copiar_filas(&t.datos[desde * t.util..(desde + n) * t.util], t.fila, salida);
            let (destino, tam) = t.pedazo(desde / t.filas, en_capa, n);
            self.escrituras.push(Escritura::TexturaEnTrozo { destino, fila: t.fila as u32, filas: n as u32, tam, gpu: h.gpu });
            desde += n;
        }
        desde
    }
}

/// Una escritura de textura vista como filas de bloques.
struct FilasDeTextura<'a> {
    destino: &'a CopiaDeTextura,
    tam: wgpu::Extent3d,
    datos: &'a [u8],
    /// El paso en la GPU y los bytes por fila en `datos` (iguales si trae el relleno).
    fila: usize,
    util: usize,
    filas: usize,
}

impl FilasDeTextura<'_> {
    fn total(&self) -> usize {
        self.filas * self.tam.depth_or_array_layers as usize
    }

    /// El destino y el tamaño de `n` filas de una capa.
    fn pedazo(&self, capa: usize, primera: usize, n: usize) -> (CopiaDeTextura, wgpu::Extent3d) {
        let bh = self.destino.textura.formato.block_dimensions().1;
        let y = primera as u32 * bh;
        let mut destino = self.destino.clone();
        destino.origen.y += y;
        destino.origen.z += capa as u32;
        // La última fila de bloques puede estar cortada: conserva el alto real.
        let height = (n as u32 * bh).min(self.tam.height - y);
        (destino, wgpu::Extent3d { width: self.tam.width, height, depth_or_array_layers: 1 })
    }
}

/// Escribe `datos` en `buffer` desde `destino`. `conseguir` se llama sin candados cuando no queda
/// lugar y dice si vale la pena reintentar; si no, el resto queda en RAM, detrás de lo ya escrito.
/// Devuelve `true` si lo que quedó en RAM pasó el tope.
pub(crate) fn escribir_buffer(cola: &Mutex<Pendientes>, conseguir: &mut dyn FnMut() -> bool, buffer: &Arc<BufferDk>, destino: u64, datos: &[u8]) -> bool {
    let mut hecho = 0;
    loop {
        hecho = cola.lock().unwrap().copiar_buffer(buffer, destino, datos, hecho);
        if hecho == datos.len() {
            return false;
        }
        if !conseguir() {
            let mut p = cola.lock().unwrap();
            p.sin_lugar += 1;
            let resto = DatosBuffer::Copia(datos[hecho..].to_vec());
            return p.anotar(Escritura::Buffer { buffer: buffer.clone(), desde: destino + hecho as u64, datos: resto });
        }
    }
}

/// Como [`escribir_buffer`], para `Escritura::Textura`.
pub(crate) fn escribir_textura(cola: &Mutex<Pendientes>, conseguir: &mut dyn FnMut() -> bool, e: Escritura) -> bool {
    let Escritura::Textura { destino, fila, filas, tam, datos } = &e else {
        return cola.lock().unwrap().anotar(e);
    };
    let total = *filas as usize * tam.depth_or_array_layers as usize;
    if total == 0 || datos.is_empty() || *fila as usize > crate::trozos::TAM {
        return cola.lock().unwrap().anotar(e);
    }
    let t = FilasDeTextura { destino, tam: *tam, datos, fila: *fila as usize, util: datos.len() / total, filas: *filas as usize };
    let mut hecho = 0;
    loop {
        hecho = cola.lock().unwrap().copiar_textura(&t, hecho);
        if hecho == total {
            return false;
        }
        if !conseguir() {
            // Entera y al final: repetir las filas ya copiadas deja el mismo resultado.
            let mut p = cola.lock().unwrap();
            p.sin_lugar += 1;
            return p.anotar(e);
        }
    }
}

static PENDIENTES: Mutex<Pendientes> = Mutex::new(Pendientes::nuevo());

/// Anota un cero para el próximo envío.
pub(crate) fn anotar(e: Escritura) -> bool {
    PENDIENTES.lock().unwrap().anotar(e)
}

fn con_trozos() -> bool {
    PENDIENTES.lock().unwrap().trozos.total() != 0
}

/// `write_buffer`. Sin candados tomados: puede enviar y esperar a la GPU.
pub(crate) fn encolar_buffer(buffer: &Arc<BufferDk>, desde: u64, datos: &[u8]) {
    let pasado = if con_trozos() {
        escribir_buffer(&PENDIENTES, &mut conseguir, buffer, desde, datos)
    } else {
        anotar(Escritura::Buffer { buffer: buffer.clone(), desde, datos: DatosBuffer::Copia(datos.to_vec()) })
    };
    if pasado {
        crate::ejecutar::vaciar();
    }
}

/// Una escritura con sus datos en RAM (el lote compartido y las texturas). Sin candados tomados.
pub(crate) fn encolar(e: Escritura) {
    let pasado = match e {
        Escritura::Buffer { buffer, desde, datos } if con_trozos() => escribir_buffer(&PENDIENTES, &mut conseguir, &buffer, desde, &datos),
        e if con_trozos() => escribir_textura(&PENDIENTES, &mut conseguir, e),
        e => anotar(e),
    };
    if pasado {
        crate::ejecutar::vaciar();
    }
}

/// Reserva los trozos al abrir deko3d, con la memoria todavía entera.
pub(crate) fn reservar_trozos() {
    #[cfg(target_os = "horizon")]
    if crate::trozos::pedidos() {
        while con_cuantos() < crate::trozos::INICIALES && crecer() {}
        crate::marca(&format!("[trozos] {} de 1 MiB reservados (NVSW_TROZOS)", con_cuantos()));
    }
}

#[cfg(target_os = "horizon")]
fn con_cuantos() -> usize {
    PENDIENTES.lock().unwrap().trozos.total()
}

/// Suma un trozo si no se llegó al máximo y hay memoria.
#[cfg(target_os = "horizon")]
fn crecer() -> bool {
    {
        let p = PENDIENTES.lock().unwrap();
        if p.trozos.total() >= p.maximo {
            return false;
        }
    }
    let nuevo = crate::nativo::buffer(crate::trozos::TAM as u64, true);
    let mut p = PENDIENTES.lock().unwrap();
    match nuevo {
        Some((nativa, gpu, cpu)) => p.sumar(Trozo { nativa, gpu, cpu }),
        // No insistir: cada pedido fallido suelta los guardados y escribe en el registro.
        None => p.maximo = p.trozos.total(),
    }
    nuevo.is_some()
}

/// Consigue un trozo libre: los que la GPU ya soltó, uno nuevo o, si no, enviar y esperar.
fn conseguir() -> bool {
    #[cfg(target_os = "horizon")]
    {
        let libre = || PENDIENTES.lock().unwrap().hay_libre();
        crate::nativo::recoger_basura();
        if libre() || crecer() {
            return true;
        }
        PENDIENTES.lock().unwrap().esperas += 1;
        // Sin llamar a los avisos: el que escribe puede tener candados del juego.
        crate::ejecutar::vaciar_sin_avisos();
        while !libre() {
            if !crate::nativo::esperar_trozo() {
                return libre();
            }
        }
        true
    }
    #[cfg(not(target_os = "horizon"))]
    false
}

/// La GPU terminó con un trozo.
#[cfg(target_os = "horizon")]
pub(crate) fn soltar_trozo(t: Trozo) {
    PENDIENTES.lock().unwrap().soltar(t);
}

/// Para el registro: `(trozos, pico ocupado, esperas a la GPU, escrituras sin lugar)`.
#[cfg(target_os = "horizon")]
pub(crate) fn resumen_trozos() -> (usize, usize, u64, u64) {
    let p = PENDIENTES.lock().unwrap();
    (p.trozos.total(), p.trozos.pico, p.esperas, p.sin_lugar)
}

/// Lo pendiente, para grabarlo al principio de un envío.
pub(crate) fn tomar() -> Tomado {
    PENDIENTES.lock().unwrap().tomar()
}

pub(crate) fn devolver(t: Tomado) {
    PENDIENTES.lock().unwrap().devolver(t);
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
/// nuevo o desde los trozos, en el orden en que se anotaron. Devuelve el intermedio, que se libera
/// cuando la GPU termine este envío, y cuántas escrituras grabó: sin memoria para el intermedio se
/// corta en la primera que lo necesita (saltearla dejaría pasar adelante a las que siguen).
#[cfg(target_os = "horizon")]
pub(crate) fn grabar(cmd: crate::nativo::Nat, esc: &[Escritura], cuenta: &mut crate::ejecutar::Cuenta) -> (Option<crate::nativo::Basura>, usize) {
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
    let medir = crate::subidas::activo();
    let mut hasta = esc.len();
    let mut intermedio = None;
    if total != 0 {
        let reciclar = crate::subidas::reciclar(total as u64);
        intermedio = if medir || reciclar {
            crate::subidas::reservar(total as u64, reciclar, medir)
        } else {
            nativo::buffer(total as u64, true)
        };
        if intermedio.is_none() {
            hasta = esc.iter().position(|e| e.bytes() != 0).unwrap_or(hasta);
            crate::marca(&format!("[wgpu-dk] sin intermedio de {total} B: {} escrituras quedan para el próximo envío", esc.len() - hasta));
        }
    }
    let (inter, gpu, cpu) = intermedio.unwrap_or((0, 0, 0));
    let mut off = 0usize;
    for e in &esc[..hasta] {
        let n = e.bytes();
        match e {
            Escritura::Cero { .. } => continue,
            Escritura::BufferEnTrozo { buffer, desde, gpu, n: bytes } => {
                if buffer.direccion != 0 {
                    unsafe { ffi::dkp_copy_buffer(c, *gpu, buffer.direccion + desde, *bytes as u64) };
                }
                cuenta.escrituras += 1;
                cuenta.bytes += *bytes as u64;
                continue;
            }
            Escritura::TexturaEnTrozo { destino, fila, filas, tam, gpu } => {
                let nat = destino.textura.nativa;
                if nat != 0 {
                    let r = region(destino, *tam);
                    unsafe { ffi::dkp_copy_buffer_image(c, true, *gpu, *fila, fila * filas, nativo::ptr(nat), &r) };
                }
                cuenta.escrituras += 1;
                cuenta.bytes += u64::from(*fila) * u64::from(*filas);
                continue;
            }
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
    let basura = intermedio.map(|_| if medir { Basura::Subida(inter) } else { Basura::Buffer(inter) });
    (basura, hasta)
}
