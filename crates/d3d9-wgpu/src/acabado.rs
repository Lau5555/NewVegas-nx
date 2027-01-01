//! El acabado del port: suavizado de bordes (FXAA), nitidez y color, en la misma pasada que copia
//! el cuadro del juego a la ventana ([`crate::device::Device`], `present`). Con todo apagado no se
//! usa nada de acá: queda la copia de siempre.
//!
//! El suavizado sigue la idea publicada de FXAA (Timothy Lottes, NVIDIA, 2009): donde el brillo
//! salta entre vecinos, promediar a lo largo del borde. Es la forma corta: cinco lecturas por punto
//! y cuatro más sólo en los bordes, sin bucles. La nitidez mira esas mismas cinco lecturas y afloja
//! donde ya hay contraste, así no deja halos; en un borde suavizado no actúa. El grano de una
//! textura no cuenta como borde: el brillo cambia ahí sin rumbo. El color va después y
//! el brillo del juego ([`crate::ramp`]) al final, como sin acabado.
//!
//! Actúa sobre la imagen terminada: también toca los textos y el visor del juego. No toca lo que el
//! port dibuja encima (retícula, contador, panel, pantalla de carga).

use crate::frame_rate::Finish;
use crate::fxhash::Map;

/// Los números que lee [`SHADER`]: tamaño del punto, suavizado y nitidez; después el tinte y la
/// saturación; el contraste y los de «Comodidad»; al final, qué partes hacen falta.
pub(crate) const PARAMS: usize = 16;

/// Cuánto resta cada vecino en cada nivel de nitidez.
const SHARPNESS: [f32; 4] = [0.0, 0.05, 0.09, 0.14];

/// Tinte (rojo, verde, azul), saturación y contraste de cada estilo de color.
const STYLES: [[f32; 5]; 4] = [
    [1.0, 1.0, 1.0, 1.0, 0.0],
    // Vivo.
    [1.0, 1.0, 1.0, 1.2, 0.1],
    // Natural: afloja el tono anaranjado del desierto.
    [0.96, 1.0, 1.07, 1.05, 0.0],
    // Contraste.
    [1.0, 1.0, 1.0, 1.0, 0.3],
];

/// `ramp`: el juego puso un brillo. Lo que no hace falta no se calcula en cada punto: daría el mismo
/// color (3,5 ms de placa por cuadro en la b290 con todo puesto siempre).
pub(crate) fn params(finish: Finish, (width, height): (u32, u32), ramp: bool) -> [f32; PARAMS] {
    let style = STYLES[usize::from(finish.color).min(STYLES.len() - 1)];
    let [r, g, b, saturation, contrast] = style;
    let on = |yes: bool| f32::from(u8::from(yes));
    [
        1.0 / width.max(1) as f32,
        1.0 / height.max(1) as f32,
        on(finish.fxaa),
        SHARPNESS[usize::from(finish.sharpness).min(SHARPNESS.len() - 1)],
        r,
        g,
        b,
        saturation,
        contrast,
        f32::from(finish.brightness) * 0.18,
        f32::from(finish.contrast) * 0.1,
        0.0,
        on(ramp),
        on(style != STYLES[0]),
        0.0,
        0.0,
    ]
}

pub(crate) const SHADER: &str = "
struct Params { size: vec4<f32>, tint: vec4<f32>, more: vec4<f32>, parts: vec4<f32> }
@group(0) @binding(0) var t: texture_2d<f32>;
@group(0) @binding(1) var s: sampler;
@group(0) @binding(2) var<uniform> p: Params;
@group(0) @binding(3) var<uniform> ramp: array<vec4<u32>, 256>;
struct V { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> }
@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
    let c = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var v: V;
    v.pos = vec4<f32>(c.x * 2.0 - 1.0, 1.0 - c.y * 2.0, 0.0, 1.0);
    v.uv = c;
    return v;
}
fn luma(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.299, 0.587, 0.114)); }
fn at(uv: vec2<f32>) -> vec3<f32> { return textureSampleLevel(t, s, uv, 0.0).rgb; }
@fragment fn fs(v: V) -> @location(0) vec4<f32> {
    let d = p.size.xy;
    let whole = textureSampleLevel(t, s, v.uv, 0.0);
    let m = whole.rgb;
    var c = m;
    if (p.size.z + p.size.w > 0.0) {
        let a0 = at(v.uv + vec2<f32>(-d.x, -d.y));
        let a1 = at(v.uv + vec2<f32>(d.x, -d.y));
        let a2 = at(v.uv + vec2<f32>(-d.x, d.y));
        let a3 = at(v.uv + d);
        if (p.size.w > 0.0) {
            let lo = min(m, min(min(a0, a1), min(a2, a3)));
            let hi = max(m, max(max(a0, a1), max(a2, a3)));
            let room = sqrt(saturate(min(lo, vec3<f32>(1.0) - hi) / max(hi, vec3<f32>(0.001))));
            let k = room * p.size.w;
            c = saturate((m - (a0 + a1 + a2 + a3) * k) / (vec3<f32>(1.0) - 4.0 * k));
        }
        if (p.size.z > 0.0) {
            let l = vec4<f32>(luma(a0), luma(a1), luma(a2), luma(a3));
            let lm = luma(m);
            let low = min(lm, min(min(l.x, l.y), min(l.z, l.w)));
            let high = max(lm, max(max(l.x, l.y), max(l.z, l.w)));
            let range = high - low;
            // Por debajo de esto el borde vale cero: casi toda la imagen termina acá.
            if (range > 0.05) {
                // El grano de una textura cambia sin rumbo; un borde, hacia un lado. Sólo el borde se suaviza.
                let across = vec2<f32>((l.z + l.w) - (l.x + l.y), (l.x + l.z) - (l.y + l.w));
                let edge = smoothstep(0.2, 0.7, max(abs(across.x), abs(across.y)) / range)
                    * smoothstep(0.05, 0.15, range);
                if (edge > 0.0) {
                    let soft = max((l.x + l.y + l.z + l.w) * 0.03125, 0.0078125);
                    let along = clamp(across / (min(abs(across.x), abs(across.y)) + soft),
                        vec2<f32>(-8.0), vec2<f32>(8.0)) * d;
                    let near = 0.5 * (at(v.uv - along / 6.0) + at(v.uv + along / 6.0));
                    let wide = 0.5 * near + 0.25 * (at(v.uv - along * 0.5) + at(v.uv + along * 0.5));
                    let lw = luma(wide);
                    c = mix(c, select(wide, near, lw < low || lw > high), edge);
                }
            }
        }
    }
    if (p.parts.y > 0.0) {
        c = c * p.tint.rgb;
        c = saturate(mix(vec3<f32>(luma(c)), c, p.tint.w));
        c = mix(c, c * c * (vec3<f32>(3.0) - 2.0 * c), p.more.x);
    }
    // Brillo (una curva: el negro y el blanco no se mueven) y contraste, los de la página «Comodidad».
    if (p.more.y != 0.0 || p.more.z != 0.0) {
        c = pow(c, vec3<f32>(exp2(-p.more.y)));
        c = saturate((c - vec3<f32>(0.5)) * (1.0 + p.more.z) + vec3<f32>(0.5));
    }
    // Sin un brillo del juego la tabla devuelve el mismo nivel.
    if (p.parts.x <= 0.0) { return vec4<f32>(saturate(c), whole.a); }
    let k = min(vec3<u32>(round(saturate(c) * 255.0)), vec3<u32>(255u));
    let w = vec3<u32>(ramp[k.r].x, ramp[k.g].y, ramp[k.b].z);
    let level = (w * 255u + vec3<u32>(32767u)) / vec3<u32>(65535u);
    return vec4<f32>(vec3<f32>(level) / 255.0, whole.a);
}
";

/// La tabla de brillo que no cambia nada, con la forma de la del juego (`Ramp::uniform_bytes`).
fn plain_ramp() -> Vec<u8> {
    (0..256u32)
        .flat_map(|i| [i * 257, i * 257, i * 257, 0])
        .flat_map(u32::to_le_bytes)
        .collect()
}

/// Lo que la pasada necesita, hecho la primera vez que se usa.
pub(crate) struct Acabado {
    layout: wgpu::BindGroupLayout,
    pipelines: Map<wgpu::TextureFormat, wgpu::RenderPipeline>,
    sampler: wgpu::Sampler,
    plain: wgpu::Buffer,
    /// Los números de la última vez: se rehacen sólo si cambian.
    params: Option<([f32; PARAMS], wgpu::Buffer)>,
}

fn uniform(device: &wgpu::Device, bytes: &[u8]) -> wgpu::Buffer {
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("finish"),
        size: bytes.len() as u64,
        usage: wgpu::BufferUsages::UNIFORM,
        mapped_at_creation: true,
    });
    if let Ok(mut mapped) = buffer.slice(..).get_mapped_range_mut() {
        mapped.copy_from_slice(bytes);
    }
    buffer.unmap();
    buffer
}

impl Acabado {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let buffer = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("finish"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                buffer(2),
                buffer(3),
            ],
        });
        Self {
            layout,
            pipelines: Map::default(),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("finish"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            plain: uniform(device, &plain_ramp()),
            params: None,
        }
    }

    /// La pipeline hacia `format` y los enlaces para leer `source` (`size`) con lo elegido, a través
    /// de `ramp` si el juego puso un brillo.
    pub(crate) fn prepare(
        &mut self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        source: &wgpu::TextureView,
        size: (u32, u32),
        finish: Finish,
        ramp: Option<&wgpu::Buffer>,
    ) -> (wgpu::RenderPipeline, wgpu::BindGroup) {
        let pipeline = self
            .pipelines
            .entry(format)
            .or_insert_with(|| pipeline(device, &self.layout, format))
            .clone();
        let wanted = params(finish, size, ramp.is_some());
        if self.params.as_ref().is_none_or(|(now, _)| *now != wanted) {
            let bytes: Vec<u8> = wanted.iter().flat_map(|v| v.to_le_bytes()).collect();
            self.params = Some((wanted, uniform(device, &bytes)));
        }
        let numbers = self
            .params
            .as_ref()
            .map_or(&self.plain, |(_, buffer)| buffer);
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("finish"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(source),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: numbers.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: ramp.unwrap_or(&self.plain).as_entire_binding(),
                },
            ],
        });
        (pipeline, group)
    }
}

fn pipeline(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("finish"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("finish"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shader_is_valid() {
        let module = naga::front::wgsl::parse_str(SHADER).expect("WGSL");
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .expect("válido");
    }

    #[test]
    fn off_changes_nothing() {
        assert_eq!(
            params(Finish::default(), (1280, 720), false)[2..],
            [0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
        );
        // Lo que se saltea sin brillo del juego: la tabla pareja devuelve cada nivel como estaba.
        assert!((0..256u32).all(|k| (k * 257 * 255 + 32767) / 65535 == k));
        let ramp = plain_ramp();
        assert_eq!(ramp.len(), 4096);
        assert_eq!(ramp[255 * 16..255 * 16 + 4], 65535u32.to_le_bytes());
    }

    #[test]
    fn brightness_and_contrast_keep_black_and_white_apart() {
        for (brightness, contrast) in [(-2, 0), (2, 0), (0, -2), (0, 2)] {
            let p = params(Finish { brightness, contrast, ..Finish::default() }, (1280, 720), false);
            assert_eq!(p[9].total_cmp(&0.0) as i8, brightness.signum());
            assert_eq!(p[10].total_cmp(&0.0) as i8, contrast.signum());
            assert!(p[10] > -0.5 && p[9].abs() < 0.5);
        }
    }

    #[test]
    fn a_value_out_of_the_lists_is_the_last_one() {
        let much = Finish {
            fxaa: true,
            sharpness: 9,
            color: 9,
            ..Finish::default()
        };
        let most = Finish {
            fxaa: true,
            sharpness: 3,
            color: 3,
            ..Finish::default()
        };
        assert_eq!(params(much, (1, 1), true), params(most, (1, 1), true));
    }
}
