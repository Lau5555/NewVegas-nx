//! Pruebas en la PC del paso 1: la API de wgpu despacha a este backend y lo grabado llega entero.

use std::sync::atomic::Ordering;

use crate::stats;

/// Todas las futuras de este backend ya están listas: alcanza con un `poll`.
fn listo<F: std::future::Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    match f.as_mut().poll(&mut cx) {
        std::task::Poll::Ready(v) => v,
        std::task::Poll::Pending => panic!("wgpu-dk: una futura no estaba lista"),
    }
}

fn dispositivo() -> (wgpu::Device, wgpu::Queue) {
    let instancia = crate::instance();
    let adaptador = listo(instancia.request_adapter(&wgpu::RequestAdapterOptions::default())).expect("adaptador");
    assert!(adaptador.get_info().name.contains("deko3d"));
    listo(adaptador.request_device(&wgpu::DeviceDescriptor {
        required_features: wgpu::Features::TEXTURE_COMPRESSION_BC,
        ..Default::default()
    }))
    .expect("dispositivo")
}

#[test]
fn una_funcion_que_no_esta_se_rechaza() {
    let adaptador = listo(crate::instance().request_adapter(&Default::default())).unwrap();
    let r = listo(adaptador.request_device(&wgpu::DeviceDescriptor {
        required_features: wgpu::Features::SHADER_F64,
        ..Default::default()
    }));
    assert!(r.is_err());
}

#[test]
fn lote_sin_buffer_nativo_conserva_el_camino_normal() {
    let (device, queue) = dispositivo();
    let b = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 65536,
        usage: wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut lote = crate::LoteCompartido::default();
    let mut bytes = vec![39u8; 65536];
    assert!(!lote.escribir(0, &queue, &b, &mut bytes));
    queue.write_buffer(&b, 0, &bytes);
    assert_eq!(b.as_custom::<crate::objetos::Buffer>().unwrap().0.leer(0..65536), vec![39u8; 65536]);
}

#[test]
fn write_buffer_y_el_mapeo_ven_los_mismos_bytes() {
    let (device, queue) = dispositivo();
    let b = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 16,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&b, 4, &[1, 2, 3, 4]);
    b.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
    let vista = b.slice(..).get_mapped_range().unwrap();
    assert_eq!(&vista[..], &[0, 0, 0, 0, 1, 2, 3, 4, 0, 0, 0, 0, 0, 0, 0, 0]);
    drop(vista);
    b.unmap();
}

#[test]
fn lo_que_se_escribe_mapeado_al_crear_queda_en_el_buffer() {
    let (device, _queue) = dispositivo();
    let b = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 8,
        usage: wgpu::BufferUsages::VERTEX,
        mapped_at_creation: true,
    });
    b.slice(..).get_mapped_range_mut().unwrap().copy_from_slice(&[9; 8]);
    b.unmap();
    let nuestro = b.as_custom::<crate::objetos::Buffer>().unwrap();
    assert_eq!(nuestro.0.leer(0..8), vec![9; 8]);
}

#[test]
fn la_pasada_grabada_llega_con_sus_dibujos_al_submit() {
    let (device, queue) = dispositivo();
    let textura = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: 640, height: 480, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let vista = textura.create_view(&Default::default());
    let antes = stats::CUENTA[stats::DRAWS].load(Ordering::Relaxed);
    let mut enc = device.create_command_encoder(&Default::default());
    {
        let mut pasada = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("menú"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &vista,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pasada.set_viewport(0.0, 0.0, 640.0, 480.0, 0.0, 1.0);
        pasada.draw(0..3, 0..1);
        pasada.draw(0..6, 0..1);
    }
    let indice = queue.submit([enc.finish()]);
    let _ = indice;
    assert!(stats::CUENTA[stats::DRAWS].load(Ordering::Relaxed) >= antes + 2);
    assert!(device.poll(wgpu::PollType::wait_indefinitely()).is_ok());
}

/// Paso 3: `write_texture` reacomoda las filas del juego a filas alineadas a 256 B, por capa, y la
/// región va en texels enteros de bloque.
#[test]
fn write_texture_reacomoda_las_filas_por_bloque() {
    use crate::grabacion::CopiaDeTextura;
    use crate::memoria::{self, Escritura};
    use crate::objetos::TextureDk;
    let textura = std::sync::Arc::new(TextureDk {
        tam: wgpu::Extent3d { width: 8, height: 8, depth_or_array_layers: 2 },
        mips: 1,
        muestras: 1,
        dimension: wgpu::TextureDimension::D2,
        formato: wgpu::TextureFormat::Bc1RgbaUnorm,
        uso: wgpu::TextureUsages::COPY_DST,
        de_la_pantalla: None,
        nativa: 0,
        propia: false,
    });
    let destino = CopiaDeTextura { textura, mip: 0, origen: wgpu::Origin3d { x: 0, y: 0, z: 1 }, aspecto: wgpu::TextureAspect::All };
    // 2 bloques por fila (16 B útiles) con filas de 20 B, 2 filas de bloques por capa + 1 de relleno,
    // 2 capas, y 4 B de desplazamiento.
    let (fila, filas) = (20usize, 3usize);
    let mut data = vec![0xEEu8; 4 + 2 * filas * fila];
    for c in 0..2 {
        for r in 0..2 {
            let s = 4 + (c * filas + r) * fila;
            for b in 0..16 {
                data[s + b] = (c * 64 + r * 16 + b) as u8;
            }
        }
    }
    let layout = wgpu::TexelCopyBufferLayout { offset: 4, bytes_per_row: Some(fila as u32), rows_per_image: Some(filas as u32) };
    let tam = wgpu::Extent3d { width: 8, height: 8, depth_or_array_layers: 2 };
    let Some(Escritura::Textura { fila: f, filas: n, datos, destino, .. }) = memoria::textura(destino, &data, layout, tam) else {
        panic!("tenía que armar la escritura");
    };
    assert_eq!((f, n, datos.len()), (256, 2, 256 * 2 * 2));
    for c in 0..2 {
        for r in 0..2 {
            let d = (c * 2 + r) * 256;
            assert_eq!(datos[d], (c * 64 + r * 16) as u8);
            assert_eq!(datos[d + 15], (c * 64 + r * 16 + 15) as u8);
            assert_eq!(datos[d + 16], 0, "el relleno de la fila alineada queda en cero");
        }
    }
    let multi = memoria::preparar_textura(destino.clone(), std::borrow::Cow::Owned(data.clone()), layout, tam, true).unwrap();
    assert_eq!(multi.bytes(), datos.len());
    let Escritura::Textura { datos: otras, .. } = multi else { unreachable!() };
    assert_eq!(otras, datos);
    // Un mip de 2x2 de BC1 se copia como el bloque entero de 4x4.
    let r = memoria::region(&destino, wgpu::Extent3d { width: 2, height: 2, depth_or_array_layers: 1 });
    assert_eq!((r.z, r.width, r.height, r.depth), (1, 4, 4, 1));
    // Datos cortos: no se arma nada.
    assert!(memoria::textura(destino, &data[..30], layout, tam).is_none());
}

/// Paso 4: WGSL → naga → ranuras de la disposición → GLSL 450, con la textura combinada en su ranura.
#[test]
fn el_wgsl_sale_en_glsl_con_sus_ranuras() {
    use crate::objetos::DisposicionDk;
    use crate::shaders;
    let wgsl = r#"
        struct U { m: mat4x4<f32>, c: vec4<f32> }
        @group(0) @binding(0) var<uniform> u: U;
        @group(1) @binding(0) var t: texture_2d<f32>;
        @group(1) @binding(1) var s: sampler;
        struct V { @builtin(position) p: vec4<f32>, @location(0) uv: vec2<f32> }
        @vertex fn vs(@location(0) p: vec3<f32>, @location(1) uv: vec2<f32>) -> V {
            return V(u.m * vec4(p, 1.0), uv);
        }
        @fragment fn fs(v: V) -> @location(0) vec4<f32> { return textureSample(t, s, v.uv) * u.c; }
    "#;
    let m = shaders::parsear(wgsl).expect("valida");
    let e = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
    let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
    let g0 = DisposicionDk {
        solo_lectura: false,
        entradas: vec![e(0, vf, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None })],
    };
    let g1 = DisposicionDk {
        solo_lectura: false,
        entradas: vec![
            e(0, wgpu::ShaderStages::FRAGMENT, wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            }),
            e(1, wgpu::ShaderStages::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
        ],
    };
    let r = shaders::ranuras(&[Some(std::sync::Arc::new(g0)), Some(std::sync::Arc::new(g1))], 0);
    assert!(!r.excedida);
    let atajo = std::env::var("NVSW_GRUPO_TEXTURAS").as_deref() == Ok("1");
    assert_eq!(r.muestras[0], 0);
    assert_eq!(r.muestras[1], if atajo { 0b11 } else { 0 });
    assert_eq!(r.grupos[0][0].ranuras, [Some(0), Some(0), None]);
    assert_eq!(r.grupos[1][0].ranuras, [None, Some(0), None], "la textura sólo en el fragmento, ranura 0");
    let v = shaders::glsl(&m, Some("vs"), naga::ShaderStage::Vertex, &r.mapas[0]).expect("GLSL de vértices");
    assert!(v.texto.starts_with("#version 450"));
    assert!(v.texturas.is_empty());
    let f = shaders::glsl(&m, None, naga::ShaderStage::Fragment, &r.mapas[1]).expect("GLSL de fragmento (entrada única)");
    assert_eq!(f.texturas.len(), 1);
    assert_eq!(f.texturas[0].ranura, 0);
    assert_eq!(f.texturas[0].muestreador, Some(naga::ResourceBinding { group: 1, binding: 1 }));
    assert!(f.texto.contains("binding = 0"), "{}", f.texto);
}

/// Paso 6: las reglas de la barrera (lectura tras escritura, escritura tras lectura, escrituras de
/// motores distintos) y las pasadas seguidas sobre el mismo adjunto, que no la piden.
#[test]
fn la_barrera_va_solo_donde_hay_riesgo() {
    use crate::riesgos::{Accesos, Riesgos};
    let (t, u, b) = (1usize, 2usize, 3usize);
    let mut r = Riesgos::default();
    let pasada_t = || Accesos { lee: vec![b], escribe: vec![(t, true)], copia: false };
    r.anotar(pasada_t());
    assert!(!r.choca(&pasada_t()), "otra pasada sobre el mismo adjunto: sin barrera");
    r.anotar(pasada_t());
    let muestrea_t = Accesos { lee: vec![t], escribe: vec![(u, true)], copia: false };
    assert!(r.choca(&muestrea_t), "leer lo que dibujó la pasada anterior");
    r.barrera();
    r.anotar(muestrea_t);
    let copia_a_t = Accesos { lee: vec![], escribe: vec![(t, false)], copia: false };
    assert!(r.choca(&copia_a_t), "copiar sobre una textura que se está leyendo");
    r.barrera();
    r.anotar(Accesos { lee: vec![], escribe: vec![(u, false)], copia: false });
    assert!(r.choca(&Accesos { lee: vec![], escribe: vec![(u, true)], copia: false }), "dibujar sobre lo que acaba de escribir una copia");
    let otra = Accesos { lee: vec![b], escribe: vec![(t, true)], copia: false };
    assert!(!r.choca(&otra), "recursos distintos: sin barrera");
}

/// b254: la barrera ligera no va si copió algo desde la última barrera, ni antes de una copia.
#[test]
fn la_barrera_ligera_no_toca_las_copias() {
    use crate::riesgos::{Accesos, Riesgos};
    let dibuja = |t| Accesos { lee: vec![], escribe: vec![(t, true)], copia: false };
    let lee = |t| Accesos { lee: vec![t], escribe: vec![(9, true)], copia: false };
    let copia = |t| Accesos { lee: vec![], escribe: vec![(t, false)], copia: true };
    let mut r = Riesgos::default();
    r.anotar(dibuja(1));
    assert!(r.choca(&lee(1)) && r.alcanza_ligera(&lee(1)), "de una pasada a una textura");
    assert!(!r.alcanza_ligera(&copia(1)), "copiar lo recién dibujado");
    // Una copia sin relación con lo que choca también la pide: `bridge.c` va a esperarla igual.
    r.anotar(copia(5));
    assert!(!r.choca(&lee(7)) && r.choca(&lee(1)) && !r.alcanza_ligera(&lee(1)));
    r.barrera();
    r.anotar(dibuja(1));
    assert!(r.alcanza_ligera(&lee(1)), "pasada la completa, vuelve a alcanzar");
}

/// Plan 6b, E2b: la profundidad cargada con `textureLoad` llega a GLSL (como en la luz de escena).
#[test]
fn profundidad_cargada_llega_a_glsl() {
    use crate::shaders;
    let wgsl = "
fn depth_at(xy: vec2<i32>) -> f32 {
    let c = clamp(xy, vec2<i32>(0), vec2<i32>(textureDimensions(depth_tex)) - 1);
    return textureLoad(depth_tex, c, 0);
}
@group(0) @binding(1) var depth_tex: texture_depth_2d;
@group(0) @binding(2) var ms_tex: texture_depth_multisampled_2d;
@group(0) @binding(3) var sombra: texture_depth_2d;
@group(0) @binding(4) var cmp: sampler_comparison;
@fragment fn fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let q = vec2<i32>(p.xy);
    let s = textureSampleCompareLevel(sombra, cmp, p.xy, 0.5);
    let n = f32(textureNumSamples(ms_tex));
    return vec4<f32>(depth_at(q), textureLoad(ms_tex, q, (0)), s, n);
}
";
    let fuente = shaders::profundidad_como_float(wgsl);
    assert!(fuente.contains("var depth_tex: texture_2d<f32>;"), "{fuente}");
    assert!(fuente.contains("var ms_tex: texture_multisampled_2d<f32>;"), "{fuente}");
    assert!(fuente.contains("var sombra: texture_depth_2d;"), "la de comparación queda: {fuente}");
    assert!(fuente.contains("textureLoad(depth_tex, c, 0).x"), "{fuente}");
    assert!(fuente.contains("textureLoad(ms_tex, q, (0)).x"), "{fuente}");

    let m = shaders::parsear(wgsl).expect("valida en naga");
    let mut mapa = naga::back::glsl::BindingMap::default();
    for (b, n) in [(1, 0u8), (2, 1), (3, 2), (4, 2)] {
        mapa.insert(naga::ResourceBinding { group: 0, binding: b }, n);
    }
    let g = shaders::glsl(&m, None, naga::ShaderStage::Fragment, &mapa).expect("GLSL");
    assert!(g.texto.contains("texelFetch"), "{}", g.texto);
    assert!(g.texto.contains("sampler2DMS"), "{}", g.texto);

    // Sin profundidad, el texto queda igual (sin copia).
    assert!(matches!(shaders::profundidad_como_float("fn f() {}"), std::borrow::Cow::Borrowed(_)));
}

/// b200: la huella del GLSL que sale de los shaders de referencia de arriba. Si cambia, cambió la
/// traducción: subir `shaders::TRADUCCION` (la clave de la caché previa) y anotar la huella nueva.
#[test]
fn la_traduccion_no_cambio_sin_subir_la_version() {
    use crate::shaders;
    const ESPERADA: (u32, u64) = (1, 16567105378134141330);
    let wgsl = r#"
        struct U { m: mat4x4<f32>, c: vec4<f32> }
        @group(0) @binding(0) var<uniform> u: U;
        @group(1) @binding(0) var t: texture_2d<f32>;
        @group(1) @binding(1) var s: sampler;
        struct V { @builtin(position) p: vec4<f32>, @location(0) uv: vec2<f32> }
        @vertex fn vs(@location(0) p: vec3<f32>, @location(1) uv: vec2<f32>) -> V {
            return V(u.m * vec4(p, 1.0), uv);
        }
        @fragment fn fs(v: V) -> @location(0) vec4<f32> {
            let d = textureDimensions(t);
            return textureSample(t, s, v.uv) * u.c + vec4<f32>(f32(d.x));
        }
        @compute @workgroup_size(8, 8) fn cs(@builtin(global_invocation_id) i: vec3<u32>) {}
    "#;
    let m = shaders::parsear(wgsl).expect("valida");
    let mut mapa = naga::back::glsl::BindingMap::default();
    mapa.insert(naga::ResourceBinding { group: 0, binding: 0 }, 0);
    mapa.insert(naga::ResourceBinding { group: 1, binding: 0 }, 0);
    mapa.insert(naga::ResourceBinding { group: 1, binding: 1 }, 0);
    let mut texto = String::new();
    for (entrada, etapa) in [
        ("vs", naga::ShaderStage::Vertex),
        ("fs", naga::ShaderStage::Fragment),
        ("cs", naga::ShaderStage::Compute),
    ] {
        let g = shaders::glsl(&m, Some(entrada), etapa, &mapa).expect("GLSL");
        texto.push_str(&g.texto);
        for c in &g.texturas {
            texto.push_str(&format!("|{} {:?} {:?}", c.ranura, c.textura, c.muestreador));
        }
    }
    let huella = texto.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3));
    assert_eq!(
        (shaders::TRADUCCION, huella),
        ESPERADA,
        "cambió el GLSL de referencia: si es a propósito, subí shaders::TRADUCCION y poné acá la huella nueva"
    );
}

/// La prueba de alfa pedida vale sólo mientras se crea el pipeline.
#[test]
fn el_alfa_vale_solo_adentro() {
    assert_eq!(crate::alfa(), None);
    crate::con_alfa(crate::dk::DkCompareOp_Gequal, 0.5, || {
        assert_eq!(crate::alfa(), Some((crate::dk::DkCompareOp_Gequal, 0.5)));
        crate::con_alfa(crate::dk::DkCompareOp_Never, 0.0, || assert_eq!(crate::alfa(), Some((1, 0.0))));
        assert_eq!(crate::alfa(), Some((7, 0.5)));
    });
    assert_eq!(crate::alfa(), None);
}

/// El orden de canales pedido vale sólo mientras se crea la vista, y vuelve al anterior.
#[test]
fn los_canales_valen_solo_adentro() {
    assert_eq!(crate::canales(), [2, 3, 4, 5]);
    crate::con_canales([2, 1, 1, 1], || {
        assert_eq!(crate::canales(), [2, 1, 1, 1]);
        crate::con_canales([0, 0, 0, 2], || assert_eq!(crate::canales(), [0, 0, 0, 2]));
        assert_eq!(crate::canales(), [2, 1, 1, 1]);
    });
    assert_eq!(crate::canales(), [2, 3, 4, 5]);
}

/// `NVSW_HDR_LIMPIO`: sólo «1» limpia: los destinos de color 2D en coma flotante y, con compresión, todos los comprimidos.
#[test]
fn hdr_limpio_modos_y_formatos() {
    use crate::hdr_limpio::{corresponde, modo_de, Modo};
    use wgpu::{TextureDimension as D, TextureFormat as F, TextureUsages as U};
    assert_eq!(modo_de(None), Modo::Apagado);
    assert_eq!(modo_de(Some("0")), Modo::Apagado);
    assert_eq!(modo_de(Some("mira")), Modo::Mira);
    assert_eq!(modo_de(Some(" 1 ")), Modo::Limpia);
    let destino = U::RENDER_ATTACHMENT | U::TEXTURE_BINDING;
    use crate::objetos::Compresion as C;
    for compresion in [C::No, C::SinHdr, C::Todo] {
        assert!(corresponde(destino, D::D2, F::Rgba16Float, compresion));
        // La de cómputo no se comprime, pero sigue siendo HDR.
        assert!(corresponde(destino | U::STORAGE_BINDING, D::D2, F::Rgba16Float, compresion));
        assert!(!corresponde(U::TEXTURE_BINDING, D::D2, F::Rgba16Float, compresion));
        assert!(!corresponde(destino, D::D3, F::Rgba16Float, compresion));
        assert!(!corresponde(destino, D::D2, F::Depth32Float, compresion));
        assert!(!corresponde(destino | U::STORAGE_BINDING, D::D2, F::Bgra8Unorm, compresion));
        assert_eq!(corresponde(destino, D::D2, F::Bgra8Unorm, compresion), compresion != C::No);
    }
}

/// `NVSW_COMPRESION`: sin valor comprime todo, como antes; «sin-hdr» deja fuera sólo los destinos en coma flotante.
#[test]
fn compresion_modos_y_formatos() {
    use crate::objetos::Compresion as C;
    use wgpu::{TextureDimension as D, TextureFormat as F, TextureUsages as U};
    for v in [None, Some("1"), Some("")] {
        assert_eq!(C::de(v), C::Todo);
    }
    assert_eq!(C::de(Some(" 0 ")), C::No);
    assert_eq!(C::de(Some(" sin-hdr ")), C::SinHdr);
    let destino = U::RENDER_ATTACHMENT | U::TEXTURE_BINDING;
    for (modo, comun, hdr) in [(C::No, false, false), (C::SinHdr, true, false), (C::Todo, true, true)] {
        assert_eq!(modo.abarca(destino, D::D2, F::Bgra8Unorm), comun);
        assert_eq!(modo.abarca(destino, D::D2, F::Rgba16Float), hdr);
        assert_eq!(modo.abarca(destino, D::D2, F::Rg11b10Ufloat), hdr);
        assert!(!modo.abarca(destino, D::D2, F::Depth32Float));
        assert!(!modo.abarca(destino | U::STORAGE_BINDING, D::D2, F::Bgra8Unorm));
        assert!(!modo.abarca(destino, D::D3, F::Bgra8Unorm));
        assert!(!modo.abarca(U::TEXTURE_BINDING, D::D2, F::Bgra8Unorm));
    }
}

/// Un clear por nivel y capa, cada uno sobre su nivel y su capa.
#[test]
fn hdr_limpio_un_clear_por_nivel_y_capa() {
    use crate::grabacion::Comando;
    use crate::objetos::TextureDk;
    let t = std::sync::Arc::new(TextureDk {
        tam: wgpu::Extent3d { width: 64, height: 32, depth_or_array_layers: 2 },
        mips: 3,
        muestras: 1,
        dimension: wgpu::TextureDimension::D2,
        formato: wgpu::TextureFormat::Rgba16Float,
        uso: wgpu::TextureUsages::RENDER_ATTACHMENT,
        de_la_pantalla: None,
        nativa: 0,
        propia: true,
    });
    let vistos: Vec<_> = crate::hdr_limpio::clears(&t)
        .iter()
        .map(|c| {
            let Comando::Pasada(p) = c else { panic!("no es una pasada") };
            let a = p.colores[0].as_ref().unwrap();
            assert!(matches!(a.ops.load, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)));
            assert!(p.ordenes.is_empty() && p.profundidad.is_none());
            (a.vista.desc.base_mip_level, a.vista.desc.base_array_layer)
        })
        .collect();
    assert_eq!(vistos, [(0, 0), (0, 1), (1, 0), (1, 1), (2, 0), (2, 1)]);
}

fn hdr_de_prueba(ancho: u32, uso: wgpu::TextureUsages) -> std::sync::Arc<crate::objetos::TextureDk> {
    std::sync::Arc::new(crate::objetos::TextureDk {
        tam: wgpu::Extent3d { width: ancho, height: 720, depth_or_array_layers: 1 },
        mips: 1,
        muestras: 1,
        dimension: wgpu::TextureDimension::D2,
        formato: wgpu::TextureFormat::Rgba16Float,
        uso,
        de_la_pantalla: None,
        nativa: 0,
        propia: false,
    })
}

/// El rastro HDR anota en orden lo que toca texturas HDR, con número propio para cada una, y sólo eso.
#[test]
fn el_rastro_hdr_anota_copias_pasadas_y_lecturas() {
    use crate::grabacion::{AdjuntoDeColor, Comando, CopiaDeTextura, OrdenDePasada, Pasada};
    use crate::objetos::{BindGroupDk, DisposicionDk, Ligado, TextureDk, VistaDk};
    use std::sync::Arc;
    let uso = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
    let (a, b) = (hdr_de_prueba(1280, uso), hdr_de_prueba(640, uso));
    let comun = hdr_de_prueba(64, wgpu::TextureUsages::TEXTURE_BINDING);
    let lado = |t: &Arc<TextureDk>| CopiaDeTextura { textura: t.clone(), mip: 0, origen: wgpu::Origin3d::ZERO, aspecto: wgpu::TextureAspect::All };
    let copia = |o: &Arc<TextureDk>, d: &Arc<TextureDk>| Comando::CopiarTexturaATextura { origen: lado(o), destino: lado(d), tam: wgpu::Extent3d::default() };
    let pasada = |destino: &Arc<TextureDk>, lee: &Arc<TextureDk>| {
        let grupo = Arc::new(BindGroupDk {
            indice: Default::default(),
            muestras: 0,
            disposicion: Arc::new(DisposicionDk { entradas: Vec::new(), solo_lectura: false }),
            entradas: vec![(0, Ligado::Vista(Arc::new(VistaDk::de_un_nivel(lee, 0, 0))))],
            dinamicos: vec![false],
        });
        let ata = || OrdenDePasada::BindGroup { indice: 0, grupo: Some(grupo.clone()), desplazamientos: crate::grabacion::Desplazamientos::grabar(&[]) };
        Comando::Pasada(Pasada {
            etiqueta: Some("escena".into()),
            colores: vec![Some(AdjuntoDeColor {
                vista: Arc::new(VistaDk::de_un_nivel(destino, 0, 0)),
                resolver_en: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            profundidad: None,
            ordenes: vec![ata(), OrdenDePasada::Dibujar { vertices: 0..3, instancias: 0..1 }, ata()],
        })
    };
    let mut r = crate::rastro_hdr::Rastro::default();
    r.nueva(&a);
    r.nueva(&b);
    r.comando(&copia(&comun, &comun), true);
    r.comando(&copia(&a, &b), true);
    r.comando(&pasada(&a, &b), false);
    r.comando(&pasada(&b, &b), false);
    r.cuadro(7);
    let s = r.juzgado(7, &[(1280, 720, 5)]);
    let l: Vec<_> = s.iter().filter(|l| l.starts_with("B ") || l.starts_with("- ")).collect();
    assert_eq!(l.len(), 3, "{s:#?}");
    assert!(l[0].starts_with("B copia") && l[0].contains("T1:1280x720") && l[0].contains("-> T2:640x720"), "{}", l[0]);
    assert!(l[1].contains("-> T1:") && l[1].contains("(carga)") && l[1].contains("; 1 dibujos"), "{}", l[1]);
    assert_eq!(l[1].matches("ata T2:").count(), 1, "{}", l[1]);
    assert!(!l[1].contains("ES SU DESTINO") && l[2].contains("ES SU DESTINO"), "{}\n{}", l[1], l[2]);
}

/// Escribe sólo al pasar de sano a inválido, desde el último sano, y a lo sumo tres veces.
#[test]
fn el_rastro_hdr_vuelca_solo_al_empezar_la_falla() {
    let mut r = crate::rastro_hdr::Rastro::default();
    (1..=40).for_each(|n| r.cuadro(n));
    assert!(r.juzgado(30, &[(1280, 720, 0)]).is_empty());
    assert!(r.juzgado(31, &[]).is_empty());
    let s = r.juzgado(32, &[(1280, 720, 0), (640, 360, 9)]);
    let cuadros: Vec<_> = s.iter().filter(|l| l.starts_with("== cuadro")).map(|l| l[10..13].trim().to_string()).collect();
    assert_eq!(cuadros, ["30:", "31:", "32:"]);
    assert!(s[0].contains("el último leído sano, 30"), "{}", s[0]);
    assert!(r.juzgado(33, &[(1280, 720, 9)]).is_empty());
    assert!(r.juzgado(34, &[]).is_empty() && r.juzgado(35, &[(1, 1, 1)]).is_empty());
    let volcados = (0..5).filter(|_| r.juzgado(36, &[(1, 1, 0)]).is_empty() && !r.juzgado(37, &[(1, 1, 1)]).is_empty()).count();
    assert_eq!(volcados, 2);
}

#[test]
fn mip_compacto_conserva_los_bytes_y_el_tamano_del_envio() {
    use crate::grabacion::CopiaDeTextura;
    use crate::memoria::{self, Escritura};
    use crate::objetos::TextureDk;
    use std::borrow::Cow;
    use wgpu::TextureFormat::*;

    let mut semilla = 0xa17b8f21u32;
    let mut siguiente = || {
        semilla = semilla.wrapping_mul(1664525).wrapping_add(1013904223);
        semilla
    };
    for formato in [Bc1RgbaUnorm, Bc3RgbaUnorm, Rgba8Unorm, R8Unorm, Rgba16Float] {
        let (bw, bh) = formato.block_dimensions();
        let bloque = formato.block_copy_size(None).unwrap();
        for i in 0..80 {
            let (w, h) = if i < 11 {
                (1024 >> i, 1024 >> i)
            } else {
                (1 + siguiente() % 271, 1 + siguiente() % 113)
            };
            let tam = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
            let destino = CopiaDeTextura {
                textura: std::sync::Arc::new(TextureDk {
                    tam, mips: 1, muestras: 1, dimension: wgpu::TextureDimension::D2,
                    formato, uso: wgpu::TextureUsages::COPY_DST, de_la_pantalla: None, nativa: 0, propia: false,
                }),
                mip: 0, origen: wgpu::Origin3d::ZERO, aspecto: wgpu::TextureAspect::All,
            };
            let util = w.div_ceil(bw) * bloque;
            let filas = h.div_ceil(bh);
            let extra = if i >= 11 && i % 3 == 0 { 5 } else { 0 };
            let layout = wgpu::TexelCopyBufferLayout {
                offset: u64::from(extra), bytes_per_row: Some(util + extra), rows_per_image: Some(filas),
            };
            let n = extra + (filas - 1) * (util + extra) + util;
            let fuente: Vec<u8> = (0..n).map(|_| (siguiente() >> 24) as u8).collect();
            let normal = memoria::textura(destino.clone(), &fuente, layout, tam).unwrap();
            let Escritura::Textura { datos: referencia, fila, .. } = &normal else { unreachable!() };
            for origen in [Cow::Borrowed(fuente.as_slice()), Cow::Owned(fuente.clone())] {
                let original = origen.as_ptr();
                let propio = matches!(&origen, Cow::Owned(_));
                let e = memoria::preparar_textura(destino.clone(), origen, layout, tam, true).unwrap();
                assert_eq!(e.bytes(), normal.bytes());
                assert_eq!(e.bytes(), referencia.len());
                let Escritura::Textura { datos, fila: paso, filas: alto, .. } = &e else { unreachable!() };
                assert_eq!((*paso, *alto), (*fila, filas));
                if extra == 0 {
                    assert_eq!(datos.len(), fuente.len());
                    if propio {
                        assert_eq!(datos.as_ptr(), original);
                    }
                }
                let mut salida = vec![std::mem::MaybeUninit::new(0xa5); e.bytes()];
                memoria::copiar_filas(datos, *paso as usize, &mut salida);
                // SAFETY: todo el vector ya se inicializó a 0xa5 antes de la copia.
                let salida = unsafe { salida.assume_init_ref() };
                assert_eq!(salida, referencia.as_slice(), "{formato:?} {w}x{h}");
            }
            let corta = Cow::Borrowed(&fuente[..fuente.len() - 1]);
            assert!(memoria::preparar_textura(destino, corta, layout, tam, true).is_none());
        }
    }
}

#[test]
fn desplazamientos_conservan_orden_y_propiedad() {
    use crate::grabacion::Desplazamientos as D;
    assert_eq!(std::mem::size_of::<D>(), std::mem::size_of::<Vec<u32>>());
    for n in [0, 1, 2, 3, 4, 5, 12, 13] {
        for local in [false, true] {
            let mut datos: Vec<u32> = (0..n).map(|i| u32::MAX - i * 256).collect();
            let esperado = datos.clone();
            let orden = D::copiar(&datos, local);
            datos.fill(0);
            assert_eq!(&*orden, esperado.as_slice());
            assert_eq!(matches!(orden, D::Uno(_) | D::Dos(_) | D::Cuatro(_)), local && matches!(n, 1 | 2 | 4));
        }
    }
}

#[test]
fn grupos_de_lectura_conservan_los_accesos_y_las_escrituras_mixtas() {
    use crate::grabacion::{Comando, OrdenDeComputo};
    use crate::objetos::{BindGroupDk, DisposicionDk, Ligado, VistaDk};
    use crate::riesgos::{Riesgos, de_textura, solo_lectura};
    use std::sync::Arc;
    let entrada = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding, ty, visibility: wgpu::ShaderStages::COMPUTE, count: None,
    };
    let buffer = |read_only| entrada(17, wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Storage { read_only },
        has_dynamic_offset: false, min_binding_size: None,
    });
    assert!(solo_lectura(&[buffer(true)]));
    assert!(!solo_lectura(&[buffer(true), buffer(false)]));
    let textura = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    };
    let almacen = wgpu::BindingType::StorageTexture {
        access: wgpu::StorageTextureAccess::ReadOnly,
        format: wgpu::TextureFormat::Rgba8Unorm,
        view_dimension: wgpu::TextureViewDimension::D2,
    };
    let t = hdr_de_prueba(64, wgpu::TextureUsages::TEXTURE_BINDING);
    let id = de_textura(&t);
    for mixta in [false, true] {
        for activa in [false, true] {
            let entradas = vec![entrada(9, if mixta { almacen } else { textura }), entrada(1, textura)];
            assert_eq!(solo_lectura(&entradas), !mixta);
            let grupo = BindGroupDk {
                indice: Default::default(),
                muestras: 0,
                disposicion: Arc::new(DisposicionDk {
                    solo_lectura: activa && solo_lectura(&entradas), entradas,
                }),
                entradas: [1, 9].map(|b| (b, Ligado::Vista(Arc::new(VistaDk::de_un_nivel(&t, 0, 0))))).into(),
                dinamicos: vec![false; 2],
            };
            let cmd = Comando::Computo(vec![OrdenDeComputo::BindGroup {
                indice: 0, grupo: Some(Arc::new(grupo)), desplazamientos: vec![],
            }]);
            let a = Riesgos::inicio(false).comando(&cmd);
            assert_eq!(a.lee, [id, id]);
            assert_eq!(a.escribe, if mixta { vec![(id, false)] } else { vec![] });
        }
    }
}

/// Los trozos con memoria común: la «dirección de GPU» es la de CPU, y `aplicar` hace de GPU.
mod trozos {
    use std::sync::{Arc, Mutex};

    use crate::grabacion::CopiaDeTextura;
    use crate::memoria::{self, Escritura, Pendientes, Tomado};
    use crate::objetos::{BufferDk, TextureDk};
    use crate::trozos::{Reparto, TAM, Trozo};

    fn trozo(id: usize) -> Trozo {
        // Alineado a página, como los bloques de deko3d. Vive hasta el final de las pruebas.
        let m = unsafe { std::alloc::alloc_zeroed(std::alloc::Layout::from_size_align(TAM, 4096).unwrap()) } as usize;
        assert!(m != 0);
        Trozo { nativa: id, gpu: m as u64, cpu: m }
    }

    fn cola(trozos: usize) -> Mutex<Pendientes> {
        let mut p = Pendientes::nuevo();
        (1..=trozos).for_each(|i| p.sumar(trozo(i)));
        Mutex::new(p)
    }

    fn datos(n: usize, semilla: usize) -> Vec<u8> {
        (0..n).map(|i| (i.wrapping_mul(31) ^ (i >> 8).wrapping_mul(17) ^ semilla) as u8).collect()
    }

    fn aplicar(esc: &[Escritura], buffer: &mut [u8]) {
        for e in esc {
            match e {
                Escritura::BufferEnTrozo { desde, gpu, n, .. } => {
                    assert_eq!((gpu % 4, n % 4, desde % 4), (0, 0, 0));
                    let v = unsafe { std::slice::from_raw_parts(*gpu as *const u8, *n) };
                    buffer[*desde as usize..][..*n].copy_from_slice(v);
                }
                Escritura::Buffer { desde, datos, .. } => buffer[*desde as usize..][..datos.len()].copy_from_slice(datos),
                _ => unreachable!(),
            }
        }
    }

    /// Envía y espera: aplica lo pendiente y suelta los trozos cerrados.
    fn enviar(cola: &Mutex<Pendientes>, buffer: &mut [u8]) {
        let t = cola.lock().unwrap().tomar();
        aplicar(&t.escrituras, buffer);
        let mut p = cola.lock().unwrap();
        for t in t.trozos {
            // Pisar lo soltado: nadie puede necesitarlo ya.
            unsafe { std::ptr::write_bytes(t.cpu as *mut u8, 0xDD, TAM) };
            p.soltar(t);
        }
    }

    #[test]
    fn un_buffer_grande_se_reparte_y_llega_entero() {
        // Los tamaños que fallaron en la b270, y los bordes de un trozo.
        for n in [4, TAM - 4, TAM, TAM + 4, 2 * TAM, 5_053_440, 9_961_472] {
            let (cola, b) = (cola(12), BufferDk::de_prueba(n as u64 + 8));
            let (d, mut gpu) = (datos(n, 1), vec![0; n + 8]);
            assert!(!memoria::escribir_buffer(&cola, &mut || panic!("había lugar"), &b, 8, &d));
            enviar(&cola, &mut gpu);
            assert!(gpu[..8] == [0; 8] && gpu[8..] == d[..], "{n}");
        }
    }

    #[test]
    fn sin_trozos_libres_envia_espera_y_no_pierde_nada() {
        let n = 5 * TAM + 12;
        for trozos in [1, 2, 3] {
            let (cola, b, d) = (cola(trozos), BufferDk::de_prueba(n as u64), datos(n, 7));
            let (mut gpu, mut veces) = (vec![0; n], 0);
            memoria::escribir_buffer(&cola, &mut || { veces += 1; enviar(&cola, &mut gpu); true }, &b, 0, &d);
            enviar(&cola, &mut gpu);
            assert!(gpu == d && veces >= 5 / trozos, "{trozos}: {veces}");
        }
    }

    #[test]
    fn si_no_se_consigue_lugar_el_resto_queda_en_ram_y_en_orden() {
        let n = 3 * TAM;
        let (cola, b) = (cola(1), BufferDk::de_prueba(n as u64));
        let (primero, encima) = (datos(n, 3), datos(TAM, 9));
        memoria::escribir_buffer(&cola, &mut || false, &b, 0, &primero);
        memoria::escribir_buffer(&cola, &mut || false, &b, TAM as u64 / 2, &encima);
        let mut gpu = vec![0; n];
        enviar(&cola, &mut gpu);
        let mut espera = primero;
        espera[TAM / 2..][..TAM].copy_from_slice(&encima);
        assert!(gpu == espera);
    }

    #[test]
    fn las_escrituras_encimadas_quedan_en_orden() {
        let n = 2 * TAM;
        let (cola, b) = (cola(3), BufferDk::de_prueba(n as u64));
        let (mut gpu, mut espera) = (vec![0; n], vec![0; n]);
        for i in 0..200 {
            let desde = (i * 77_777) % (n - 300_000) / 4 * 4;
            let d = datos((i * 1_237) % 300_000 / 4 * 4 + 4, i);
            memoria::escribir_buffer(&cola, &mut || { enviar(&cola, &mut gpu); true }, &b, desde as u64, &d);
            espera[desde..][..d.len()].copy_from_slice(&d);
        }
        enviar(&cola, &mut gpu);
        assert!(gpu == espera);
    }

    #[test]
    fn un_envio_que_falla_devuelve_todo_adelante() {
        let n = 2 * TAM;
        let (cola, b) = (cola(4), BufferDk::de_prueba(n as u64));
        let (a, c) = (datos(n, 1), datos(400, 2));
        let mut nada = || panic!("había lugar");
        memoria::escribir_buffer(&cola, &mut nada, &b, 0, &a);
        let Tomado { escrituras, trozos } = cola.lock().unwrap().tomar();
        memoria::escribir_buffer(&cola, &mut nada, &b, 0, &c);
        cola.lock().unwrap().devolver(Tomado { escrituras, trozos });
        let mut gpu = vec![0; n];
        enviar(&cola, &mut gpu);
        assert!(gpu[..400] == c[..] && gpu[400..] == a[400..]);
    }

    #[test]
    fn varios_hilos_escriben_mientras_otro_envia() {
        const PARTE: usize = 700_000;
        let (cola, b) = (cola(3), BufferDk::de_prueba(4 * PARTE as u64));
        let gpu = Mutex::new(vec![0; 4 * PARTE]);
        // Tomar y aplicar van juntos, como con el candado de envíos.
        let envio = || enviar(&cola, &mut gpu.lock().unwrap());
        std::thread::scope(|s| {
            for h in 0..4 {
                let (cola, b, envio) = (&cola, &b, &envio);
                s.spawn(move || {
                    for v in 0..20 {
                        memoria::escribir_buffer(cola, &mut || { envio(); true }, b, (h * PARTE) as u64, &datos(PARTE, h * 40 + v));
                    }
                });
            }
        });
        envio();
        let gpu = gpu.into_inner().unwrap();
        for h in 0..4 {
            assert!(gpu[h * PARTE..][..PARTE] == datos(PARTE, h * 40 + 19)[..], "hilo {h}");
        }
    }

    #[test]
    fn los_envios_chicos_no_gastan_un_trozo_cada_uno() {
        let mut r = Reparto::nuevo();
        r.sumar(trozo(1));
        r.sumar(trozo(2));
        for _ in 0..100 {
            assert_eq!(r.lugar(64, 1, 256).unwrap().n, 64);
            assert!(r.tomar_llenos().is_empty());
        }
        assert!(r.hay_libre() && r.pico == 1);
    }

    #[test]
    fn una_textura_se_corta_por_filas_enteras() {
        // Con bloques y alto no múltiplo de 4, sin relleno en RAM y con él, y en capas.
        for (formato, ancho, alto, capas, compacto) in [
            (wgpu::TextureFormat::Bc3RgbaUnorm, 2046, 2046, 1, true),
            (wgpu::TextureFormat::Bc1RgbaUnorm, 1000, 1500, 1, true),
            (wgpu::TextureFormat::Rgba8Unorm, 700, 600, 3, false),
        ] {
            let tam = wgpu::Extent3d { width: ancho, height: alto, depth_or_array_layers: capas };
            let textura = Arc::new(TextureDk {
                tam,
                mips: 1,
                muestras: 1,
                dimension: wgpu::TextureDimension::D2,
                formato,
                uso: wgpu::TextureUsages::COPY_DST,
                de_la_pantalla: None,
                nativa: 0,
                propia: false,
            });
            let origen = wgpu::Origin3d { x: 0, y: 8, z: 1 };
            let destino = CopiaDeTextura { textura, mip: 0, origen, aspecto: wgpu::TextureAspect::All };
            let (bw, bh) = formato.block_dimensions();
            let util = (ancho.div_ceil(bw) * formato.block_copy_size(None).unwrap()) as usize;
            let (filas, fila) = (alto.div_ceil(bh) as usize, util.next_multiple_of(256));
            let fuente = datos(util * filas * capas as usize, 5);
            let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(util as u32), rows_per_image: None };
            let e = memoria::preparar_textura(destino, (&fuente[..]).into(), layout, tam, compacto).unwrap();

            let cola = cola(2);
            let mut listas = vec![false; filas * capas as usize];
            let mut pedazos = 0;
            let mut enviar = || {
                let t = cola.lock().unwrap().tomar();
                for e in &t.escrituras {
                    let Escritura::TexturaEnTrozo { destino, fila: paso, filas: n, tam, gpu } = e else { unreachable!() };
                    let (capa, y) = (destino.origen.z - 1, destino.origen.y - 8);
                    assert_eq!((*paso as usize, tam.width, y % bh, gpu % 256), (fila, ancho, 0, 0));
                    assert_eq!((tam.height.div_ceil(bh), tam.depth_or_array_layers), (*n, 1));
                    assert!(y + tam.height <= alto && (y + tam.height == alto || tam.height % bh == 0));
                    let v = unsafe { std::slice::from_raw_parts(*gpu as *const u8, fila * *n as usize) };
                    for (i, f) in v.chunks(fila).enumerate() {
                        let k = capa as usize * filas + (y / bh) as usize + i;
                        assert!(!std::mem::replace(&mut listas[k], true));
                        assert!(f[..util] == fuente[k * util..][..util]);
                    }
                    pedazos += 1;
                }
                t.trozos.into_iter().for_each(|t| cola.lock().unwrap().soltar(t));
            };
            memoria::escribir_textura(&cola, &mut || { enviar(); true }, e);
            enviar();
            assert!(listas.iter().all(|&l| l) && pedazos >= fila * filas * capas as usize / TAM);
        }
    }
}
