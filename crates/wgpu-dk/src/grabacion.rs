//! Lo que graban los encoders: listas propias, ejecutadas en deko3d recién al `submit`.
//!
//! Cada comando guarda `Arc` de los recursos que toca, así que un recurso que el juego suelta
//! mientras su comando espera en la lista sigue vivo hasta que la lista se ejecuta (el trabajo que
//! en wgpu-core hace el *tracker*). Las barreras no se graban: las decide quien ejecuta, mirando
//! qué escribe cada comando y qué lee el siguiente.

// Los campos los lee la ejecución en deko3d (pasos 2 a 5 del plan).
#![allow(dead_code)]

use std::ops::Range;
use std::sync::Arc;

use crate::objetos::{BindGroupDk, BufferDk, PipelineDk, QuerySetDk, TextureDk, VistaDk};

#[derive(Debug)]
pub(crate) enum Comando {
    CopiarBuffer {
        origen: Arc<BufferDk>,
        desde: u64,
        destino: Arc<BufferDk>,
        hasta: u64,
        tam: u64,
    },
    CopiarBufferATextura {
        origen: Arc<BufferDk>,
        disposicion: wgpu::TexelCopyBufferLayout,
        destino: CopiaDeTextura,
        tam: wgpu::Extent3d,
    },
    CopiarTexturaABuffer {
        origen: CopiaDeTextura,
        destino: Arc<BufferDk>,
        disposicion: wgpu::TexelCopyBufferLayout,
        tam: wgpu::Extent3d,
    },
    CopiarTexturaATextura {
        origen: CopiaDeTextura,
        destino: CopiaDeTextura,
        tam: wgpu::Extent3d,
    },
    LimpiarBuffer {
        buffer: Arc<BufferDk>,
        desde: u64,
        tam: Option<u64>,
    },
    LimpiarTextura {
        textura: Arc<TextureDk>,
        rango: wgpu::ImageSubresourceRange,
    },
    Pasada(Pasada),
    Computo(Vec<OrdenDeComputo>),
    Timestamp {
        consultas: Arc<QuerySetDk>,
        indice: u32,
    },
    ResolverConsultas {
        consultas: Arc<QuerySetDk>,
        primera: u32,
        cuantas: u32,
        destino: Arc<BufferDk>,
        desde: u64,
    },
}

#[derive(Debug, Clone)]
pub(crate) struct CopiaDeTextura {
    pub textura: Arc<TextureDk>,
    pub mip: u32,
    pub origen: wgpu::Origin3d,
    pub aspecto: wgpu::TextureAspect,
}

#[derive(Debug)]
pub(crate) struct AdjuntoDeColor {
    pub vista: Arc<VistaDk>,
    pub resolver_en: Option<Arc<VistaDk>>,
    pub ops: wgpu::Operations<wgpu::Color>,
}

#[derive(Debug)]
pub(crate) struct AdjuntoDeProfundidad {
    pub vista: Arc<VistaDk>,
    pub profundidad: Option<wgpu::Operations<f32>>,
    pub stencil: Option<wgpu::Operations<u32>>,
}

/// Una pasada de render: sus adjuntos y lo que se grabó adentro, en orden.
#[derive(Debug, Default)]
pub(crate) struct Pasada {
    pub etiqueta: Option<String>,
    pub colores: Vec<Option<AdjuntoDeColor>>,
    pub profundidad: Option<AdjuntoDeProfundidad>,
    pub ordenes: Vec<OrdenDePasada>,
}

// El grupo del anillo lleva cuatro desplazamientos. La orden debe ser
// dueña de los datos hasta que la cola los consuma, incluso si se muda.
#[derive(Debug)]
pub(crate) enum Desplazamientos {
    Uno([u32; 1]),
    Dos([u32; 2]),
    Cuatro([u32; 4]),
    Lista(Vec<u32>),
}

impl Desplazamientos {
    pub(crate) fn grabar(datos: &[u32]) -> Self {
        static LOCAL: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let local = *LOCAL.get_or_init(|| {
            std::env::var("NVSW_OFFSETS_LOCAL").is_ok_and(|v| v.trim() == "1")
        });
        if local && datos.len() == 4 {
            static PRIMERA: std::sync::Once = std::sync::Once::new();
            PRIMERA.call_once(|| crate::marca("[offsets] cuatro desplazamientos locales"));
        }
        Self::copiar(datos, local)
    }

    pub(crate) fn copiar(datos: &[u32], local: bool) -> Self {
        match (local, datos) {
            (true, [a]) => Self::Uno([*a]),
            (true, [a, b]) => Self::Dos([*a, *b]),
            (true, [a, b, c, d]) => Self::Cuatro([*a, *b, *c, *d]),
            _ => Self::Lista(datos.to_vec()),
        }
    }
}

impl std::ops::Deref for Desplazamientos {
    type Target = [u32];

    fn deref(&self) -> &[u32] {
        match self {
            Self::Uno(v) => v,
            Self::Dos(v) => v,
            Self::Cuatro(v) => v,
            Self::Lista(v) => v,
        }
    }
}

#[derive(Debug)]
pub(crate) enum OrdenDePasada {
    Pipeline(Arc<PipelineDk>),
    BindGroup {
        indice: u32,
        grupo: Option<Arc<BindGroupDk>>,
        desplazamientos: Desplazamientos,
    },
    Indices {
        buffer: Arc<BufferDk>,
        formato: wgpu::IndexFormat,
        desde: u64,
        tam: Option<u64>,
    },
    Vertices {
        ranura: u32,
        buffer: Option<Arc<BufferDk>>,
        desde: u64,
        tam: Option<u64>,
    },
    Inmediatos {
        desde: u32,
        datos: Vec<u8>,
    },
    ConstanteDeMezcla(wgpu::Color),
    Recorte {
        x: u32,
        y: u32,
        ancho: u32,
        alto: u32,
    },
    Viewport {
        x: f32,
        y: f32,
        ancho: f32,
        alto: f32,
        z_min: f32,
        z_max: f32,
    },
    ReferenciaDeStencil(u32),
    Dibujar {
        vertices: Range<u32>,
        instancias: Range<u32>,
    },
    DibujarIndexado {
        indices: Range<u32>,
        vertice_base: i32,
        instancias: Range<u32>,
    },
    Timestamp {
        consultas: Arc<QuerySetDk>,
        indice: u32,
    },
}

#[derive(Debug)]
pub(crate) enum OrdenDeComputo {
    Pipeline(Arc<PipelineDk>),
    BindGroup {
        indice: u32,
        grupo: Option<Arc<BindGroupDk>>,
        desplazamientos: Vec<u32>,
    },
    Despachar([u32; 3]),
}

impl Comando {
    /// Cuántos dibujos trae (para los contadores y los tests).
    pub(crate) fn dibujos(&self) -> u64 {
        match self {
            Comando::Pasada(p) => p
                .ordenes
                .iter()
                .filter(|o| matches!(o, OrdenDePasada::Dibujar { .. } | OrdenDePasada::DibujarIndexado { .. }))
                .count() as u64,
            _ => 0,
        }
    }
}
