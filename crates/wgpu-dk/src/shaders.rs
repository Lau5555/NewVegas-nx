//! Paso 4: los shaders. WGSL de d3d9-wgpu → naga (una vez, al crear el módulo) → GLSL 450 por
//! etapa y pipeline → DKSH con UAM en la consola, con caché en la SD (`shader_cache`).
//!
//! Lo que decide el GLSL (las opciones de naga y las ranuras de cada recurso) es lo mismo que en el
//! puente del port anterior (`wgpu_deko3d/src/shader.rs` y `create_pipeline_layout`), a propósito:
//! con el mismo GLSL las claves de la caché coinciden y los programas que ya compiló la A sirven.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use naga::back::glsl;

use crate::objetos::DisposicionDk;
use crate::desglose::{tomar, Desglose};

/// b200: la versión de la traducción de WGSL a GLSL, que entra en la clave de la caché previa
/// (`shader_cache::TRADUCTOR`). **Subirla cuando cambie el GLSL que sale de [`glsl`]**: si no, la
/// consola usa DKSH guardados con la traducción anterior. Los cambios que no tocan el GLSL
/// (diagnóstico, candados, la compilación con UAM) no la cambian. La prueba
/// `la_traduccion_no_cambio_sin_subir_la_version` (tests.rs) guarda la huella del GLSL de
/// referencia y falla cuando cambia.
pub(crate) const TRADUCCION: u32 = 1;

/// Un módulo WGSL ya validado.
#[derive(Debug)]
pub(crate) struct Modulo {
    pub module: naga::Module,
    pub info: naga::valid::ModuleInfo,
}

/// Parsea y valida el WGSL (una vez por módulo).
pub(crate) fn parsear(wgsl: &str) -> Result<Modulo, String> {
    let fuente = profundidad_como_float(wgsl);
    let wgsl: &str = &fuente;
    let module = naga::front::wgsl::parse_str(wgsl).map_err(|e| e.emit_to_string(wgsl))?;
    let info = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all())
        .validate(&module)
        .map_err(|e| e.emit_to_string(wgsl))?;
    Ok(Modulo { module, info })
}

// ------------------------------------------------------------------------------------------------
// Plan 6b, E2b: la profundidad leída como textura float.
//
// naga no escribe en GLSL un `textureLoad` de una textura de profundidad (GLSL no tiene `texelFetch`
// para samplers de sombra), y por eso la luz de escena de d3d9-wgpu estaba apagada en la consola.
// Pero el hardware lee una imagen de profundidad con un `sampler2D` común: `texelFetch` da la
// profundidad en `.r`. Así que antes de naga, cada variable `texture_depth_2d` o
// `texture_depth_multisampled_2d` que sólo se usa con `textureLoad`, `textureDimensions` y
// `textureNumSamples` pasa a ser `texture_2d<f32>` / `texture_multisampled_2d<f32>`, y cada
// `textureLoad` de ella toma `.x`. Una que se usa de otra forma (comparaciones, muestreo, pasada a
// una función) queda como está.

/// Si `NVSW_PROFUNDIDAD_FLOAT=0` no apaga la reescritura (por omisión prendida).
pub fn profundidad_legible() -> bool {
    static SI: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::var("NVSW_PROFUNDIDAD_FLOAT").map_or(true, |v| v.trim() != "0"));
    *SI
}

fn es_ident(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

/// Las posiciones de `nombre` como identificador entero en `s`.
fn apariciones(s: &str, nombre: &str) -> Vec<usize> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut desde = 0;
    while let Some(i) = s[desde..].find(nombre) {
        let i = desde + i;
        let fin = i + nombre.len();
        if (i == 0 || !es_ident(b[i - 1])) && (fin >= b.len() || !es_ident(b[fin])) {
            out.push(i);
        }
        desde = fin;
    }
    out
}

/// Si en `i` (una aparición de una variable) está el primer argumento de una llamada: el nombre de
/// la función y la posición de su `(`.
fn llamada_que_la_recibe(s: &str, i: usize) -> Option<(&str, usize)> {
    let antes = s[..i].trim_end();
    let antes = antes.strip_suffix('(')?;
    let paren = antes.len();
    let antes = antes.trim_end();
    let b = antes.as_bytes();
    let mut ini = b.len();
    while ini > 0 && es_ident(b[ini - 1]) {
        ini -= 1;
    }
    Some((&antes[ini..], paren))
}

/// La posición del `)` que cierra el `(` de `abre`.
fn cierre(s: &str, abre: usize) -> Option<usize> {
    let mut nivel = 0i32;
    for (k, c) in s.as_bytes()[abre..].iter().enumerate() {
        match c {
            b'(' => nivel += 1,
            b')' => {
                nivel -= 1;
                if nivel == 0 {
                    return Some(abre + k);
                }
            }
            _ => {}
        }
    }
    None
}

pub(crate) fn profundidad_como_float(wgsl: &str) -> std::borrow::Cow<'_, str> {
    if !profundidad_legible() || !wgsl.contains("texture_depth_") {
        return std::borrow::Cow::Borrowed(wgsl);
    }
    let mut s = wgsl.to_string();
    for (depth, float) in [
        ("texture_depth_multisampled_2d", "texture_multisampled_2d<f32>"),
        ("texture_depth_2d", "texture_2d<f32>"),
    ] {
        // Las declaraciones `var NOMBRE: <depth>;` de este tipo.
        let mut buscar = 0;
        while let Some(k) = s[buscar..].find(depth) {
            let k = buscar + k;
            buscar = k + depth.len();
            // Que sea el tipo entero (no `texture_depth_2d_array`).
            if s.as_bytes().get(k + depth.len()).is_some_and(|&c| es_ident(c)) {
                continue;
            }
            let antes = s[..k].trim_end();
            let Some(antes) = antes.strip_suffix(':') else { continue };
            let antes = antes.trim_end();
            let b = antes.as_bytes();
            let mut ini = b.len();
            while ini > 0 && es_ident(b[ini - 1]) {
                ini -= 1;
            }
            let nombre = antes[ini..].to_string();
            if !antes[..ini].trim_end().ends_with("var") {
                continue;
            }
            // Todos sus usos, aparte de la declaración: primer argumento de una función permitida.
            let usos: Vec<usize> = apariciones(&s, &nombre).into_iter().filter(|&i| i != ini).collect();
            let mut cargas = Vec::new();
            let mut sirve = !usos.is_empty();
            for &i in &usos {
                match llamada_que_la_recibe(&s, i) {
                    Some(("textureLoad", paren)) => cargas.push(paren),
                    Some(("textureDimensions" | "textureNumSamples", _)) => {}
                    _ => {
                        sirve = false;
                        break;
                    }
                }
            }
            if !sirve {
                continue;
            }
            let mut cierres = Vec::new();
            for &p in &cargas {
                match cierre(&s, p) {
                    Some(c) => cierres.push(c),
                    None => {
                        sirve = false;
                        break;
                    }
                }
            }
            if !sirve {
                continue;
            }
            // Todas las ediciones de atrás para adelante, así las posiciones de antes siguen
            // valiendo (WGSL deja declarar la variable después de usarla).
            let mut ediciones: Vec<(usize, Option<usize>)> = cierres.into_iter().map(|c| (c + 1, None)).collect();
            ediciones.push((k, Some(depth.len())));
            ediciones.sort_unstable_by_key(|e| std::cmp::Reverse(e.0));
            for (en, reemplazo) in ediciones {
                match reemplazo {
                    Some(largo) => s.replace_range(en..en + largo, float),
                    None => s.insert_str(en, ".x"),
                }
            }
            // La declaración ya no dice `depth`: se sigue buscando desde el principio.
            buscar = 0;
        }
    }
    std::borrow::Cow::Owned(s)
}

/// Si cada punto de entrada de `wgsl` llega a GLSL con este traductor (cada recurso en su propia
/// ranura): para que un efecto pregunte antes de armar pipelines que se rechazarían (un pipeline
/// rechazado tira el frame entero). El motivo del primer rechazo en el error.
pub fn llega_a_glsl(wgsl: &str) -> Result<(), String> {
    let m = parsear(wgsl)?;
    let mut mapa = glsl::BindingMap::default();
    let mut n = 0u8;
    for (_, v) in m.module.global_variables.iter() {
        if let Some(b) = &v.binding {
            mapa.entry(b.clone()).or_insert_with(|| {
                n = n.wrapping_add(1);
                n - 1
            });
        }
    }
    mapa.insert(INMEDIATOS, n);
    for e in &m.module.entry_points {
        glsl(&m, Some(&e.name), e.stage, &mapa)?;
    }
    Ok(())
}

// ------------------------------------------------------------------------------------------------
// Ranuras de deko3d por etapa (como `create_pipeline_layout` del puente)

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Clase {
    Uniforme,
    Almacen,
    Textura,
    Muestreador,
    Imagen,
}

/// La ranura de una entrada de la disposición en cada etapa que la ve (vértice, fragmento, cómputo).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Ranura {
    pub binding: u32,
    pub clase: Clase,
    pub ranuras: [Option<u8>; 3],
}

/// Cero obliga al recorrido de siempre. La opción se consulta al crear grupos
/// y disposiciones, nunca dentro del bucle de dibujos.
pub(crate) fn mascara_muestras(entradas: impl Iterator<Item = (u32, bool)>) -> u32 {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let on = *ON.get_or_init(|| std::env::var("NVSW_GRUPO_TEXTURAS").as_deref() == Ok("1"));
    if on { bits_muestras(entradas) } else { 0 }
}

fn bits_muestras(mut entradas: impl Iterator<Item = (u32, bool)>) -> u32 {
    entradas.try_fold(0u32, |bits, (binding, muestra)| {
        if !muestra { return None; }
        let bit = 1u32.checked_shl(binding)?;
        (bits & bit == 0).then_some(bits | bit)
    }).unwrap_or(0)
}

/// Base de una serie consecutiva, calculada después de ordenar el vector inmutable.
/// MAX también usa el camino original para una entrada única con ese binding.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Indice(u32);

impl Default for Indice {
    fn default() -> Self {
        Self(u32::MAX)
    }
}

impl Indice {
    pub fn nuevo(bindings: impl Iterator<Item = u32>) -> Self {
        static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if *ON.get_or_init(|| std::env::var("NVSW_BINDING_DIRECTO").is_ok_and(|v| v.trim() == "1")) {
            let indice = Self::serie(bindings);
            if indice.0 != u32::MAX {
                static MARCA: std::sync::Once = std::sync::Once::new();
                MARCA.call_once(|| crate::marca("[binding] serie consecutiva preparada"));
            }
            indice
        } else {
            Self::default()
        }
    }

    fn serie(mut bindings: impl Iterator<Item = u32>) -> Self {
        let Some(base) = bindings.next() else { return Self::default() };
        let mut anterior = base;
        for b in bindings {
            if anterior.checked_add(1) != Some(b) {
                return Self::default();
            }
            anterior = b;
        }
        Self(base)
    }

    #[inline]
    pub fn buscar<T>(self, entradas: &[T], binding: u32, clave: impl Fn(&T) -> u32) -> Option<&T> {
        if self.0 == u32::MAX {
            return entradas.binary_search_by_key(&binding, clave).ok().map(|i| &entradas[i]);
        }
        let entrada = entradas.get(binding.checked_sub(self.0)? as usize)?;
        debug_assert_eq!(clave(entrada), binding);
        Some(entrada)
    }
}

/// Las ranuras de una disposición de pipeline.
#[derive(Debug, Default)]
pub(crate) struct Ranuras {
    /// Por grupo, sus entradas ordenadas por `binding`.
    pub grupos: Vec<Vec<Ranura>>,
    /// Bits de bindings de los ocho grupos que Estado puede preparar.
    pub muestras: [u32; 8],
    pub indices: [Indice; 8],
    pub mapas: [glsl::BindingMap; 3],
    /// Los inmediatos van a un uniform buffer: su ranura por etapa.
    pub inmediatos: [Option<u8>; 3],
    /// La disposición pide más ranuras de las que tiene deko3d.
    pub excedida: bool,
}

const ETAPAS: [wgpu::ShaderStages; 3] = [wgpu::ShaderStages::VERTEX, wgpu::ShaderStages::FRAGMENT, wgpu::ShaderStages::COMPUTE];

/// El binding al que se reescriben los inmediatos: un uniform buffer que el encoder llena por dibujo.
pub(crate) const INMEDIATOS: naga::ResourceBinding = naga::ResourceBinding { group: u32::MAX, binding: 0 };

/// Las ranuras cuentan hacia arriba por etapa y por clase a lo largo de los grupos 0..n, así las del
/// grupo i dependen sólo de los grupos 0..=i: un grupo sirve en disposiciones compatibles.
pub(crate) fn ranuras(grupos: &[Option<Arc<DisposicionDk>>], inmediatos: u32) -> Ranuras {
    let mut contadores = [[0u32; 5]; 3];
    let mut r = Ranuras::default();
    for (g, disp) in grupos.iter().enumerate() {
        let Some(disp) = disp else {
            r.grupos.push(Vec::new());
            continue;
        };
        let mut entradas: Vec<Ranura> = disp
            .entradas
            .iter()
            .map(|e| {
                let clase = match e.ty {
                    wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, .. } => Clase::Uniforme,
                    wgpu::BindingType::Buffer { .. } => Clase::Almacen,
                    wgpu::BindingType::Texture { .. } => Clase::Textura,
                    wgpu::BindingType::StorageTexture { .. } => Clase::Imagen,
                    _ => Clase::Muestreador,
                };
                let mut ranuras = [None; 3];
                for (etapa, mascara) in ETAPAS.iter().enumerate() {
                    if e.visibility.contains(*mascara) {
                        let c = &mut contadores[etapa][clase as usize];
                        let n = (*c).min(255) as u8;
                        ranuras[etapa] = Some(n);
                        r.mapas[etapa].insert(naga::ResourceBinding { group: g as u32, binding: e.binding }, n);
                        *c += 1;
                    }
                }
                Ranura { binding: e.binding, clase, ranuras }
            })
            .collect();
        entradas.sort_by_key(|e| e.binding);
        if let Some(bits) = r.muestras.get_mut(g) {
            r.indices[g] = Indice::nuevo(entradas.iter().map(|e| e.binding));
            *bits = mascara_muestras(entradas.iter().map(|e| {
                (e.binding, matches!(e.clase, Clase::Textura | Clase::Muestreador))
            }));
        }
        r.grupos.push(entradas);
    }
    if inmediatos != 0 {
        for (etapa, c) in contadores.iter_mut().enumerate() {
            let u = &mut c[Clase::Uniforme as usize];
            r.inmediatos[etapa] = Some((*u).min(255) as u8);
            r.mapas[etapa].insert(INMEDIATOS, (*u).min(255) as u8);
            *u += 1;
        }
    }
    // Los topes de deko3d por etapa: 16 uniform buffers, 16 storage, 32 texturas, 8 imágenes.
    let topes = [16, 16, 32, 255, 8];
    r.excedida = contadores.iter().any(|c| c.iter().zip(topes).any(|(&n, t)| n > t));
    r
}

// ------------------------------------------------------------------------------------------------
// GLSL

/// Una textura combinada de GLSL: la ranura de textura que ocupa y los recursos de WGSL que junta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Combinada {
    pub ranura: u8,
    pub textura: naga::ResourceBinding,
    pub muestreador: Option<naga::ResourceBinding>,
}

#[derive(Debug)]
pub(crate) struct Glsl {
    pub texto: String,
    pub texturas: Vec<Combinada>,
}

/// El GLSL de una etapa, con las mismas opciones que el puente (sin `DKP_SIN_LIMITES`).
pub(crate) fn glsl(m: &Modulo, entrada: Option<&str>, etapa: naga::ShaderStage, mapa: &glsl::BindingMap) -> Result<Glsl, String> {
    let entrada = match entrada {
        Some(e) => e.to_string(),
        None => {
            let mut de_la_etapa = m.module.entry_points.iter().filter(|e| e.stage == etapa);
            match (de_la_etapa.next(), de_la_etapa.next()) {
                (Some(e), None) => e.name.clone(),
                _ => return Err(format!("sin punto de entrada único de {etapa:?}")),
            }
        }
    };
    let (mut module, mut info) =
        naga::back::pipeline_constants::process_overrides(&m.module, &m.info, Some((etapa, &entrada)), &Default::default())
            .map_err(|e| format!("constantes de pipeline: {e}"))?;

    // deko3d no tiene push constants: los inmediatos pasan a un uniform buffer.
    if module.global_variables.iter().any(|(_, v)| v.space == naga::AddressSpace::Immediate) {
        let propio = module.to_mut();
        for (_, v) in propio.global_variables.iter_mut() {
            if v.space == naga::AddressSpace::Immediate {
                v.space = naga::AddressSpace::Uniform;
                v.binding = Some(INMEDIATOS);
            }
        }
        let validado = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all())
            .validate(propio)
            .map_err(|e| format!("inmediatos como uniform buffer: {}", e.emit_to_string("")))?;
        info = std::borrow::Cow::Owned(validado);
    }

    let opciones = glsl::Options {
        version: glsl::Version::Desktop(450),
        // El device de deko3d usa las convenciones de wgpu (origen arriba a la izquierda, z 0..1).
        writer_flags: glsl::WriterFlags::DRAW_PARAMETERS,
        binding_map: mapa.clone(),
        zero_initialize_workgroup_memory: true,
    };
    let pipeline = glsl::PipelineOptions { shader_stage: etapa, entry_point: entrada.clone(), multiview: None };
    let limites = naga::proc::BoundsCheckPolicies {
        index: naga::proc::BoundsCheckPolicy::Restrict,
        buffer: naga::proc::BoundsCheckPolicy::ReadZeroSkipWrite,
        image_load: naga::proc::BoundsCheckPolicy::ReadZeroSkipWrite,
        binding_array: naga::proc::BoundsCheckPolicy::Restrict,
    };
    let mut texto = String::new();
    let reflejo = glsl::Writer::new(&mut texto, &module, &info, &opciones, &pipeline, limites)
        .and_then(|mut w| w.write())
        .map_err(|e| format!("GLSL de {entrada}: {e}"))?;

    let mut texturas: Vec<Combinada> = Vec::new();
    for m in reflejo.texture_mapping.values() {
        let var = &module.global_variables[m.texture];
        // Las imágenes de almacenamiento van por sus propias ranuras.
        if matches!(module.types[var.ty].inner, naga::TypeInner::Image { class: naga::ImageClass::Storage { .. }, .. }) {
            continue;
        }
        let binding = |h: naga::Handle<naga::GlobalVariable>| module.global_variables[h].binding.clone();
        let Some(textura) = binding(m.texture) else {
            continue;
        };
        let muestreador = m.sampler.and_then(binding);
        let Some(&ranura) = mapa.get(&textura) else {
            return Err(format!("{entrada}: textura sin ranura en la disposición"));
        };
        if let Some(otra) = texturas.iter().find(|t| t.ranura == ranura) {
            if otra.muestreador != muestreador {
                return Err(format!("{entrada}: una textura con dos muestreadores"));
            }
            continue;
        }
        texturas.push(Combinada { ranura, textura, muestreador });
    }
    Ok(Glsl { texto, texturas })
}

/// El programa de fragmento de los pipelines sin uno (pasadas de sólo profundidad).
pub(crate) const FRAGMENTO_VACIO: &str = "#version 450\nvoid main() {}\n";

// ------------------------------------------------------------------------------------------------
// DKSH

/// El GLSL más grande que se le da a UAM (el puente se quedó sin memoria con uno patológico).
const MAX_GLSL: usize = 192 << 10;

/// Los DKSH ya hechos en esta corrida, por etapa y GLSL (muchos pipelines comparten programa).
static HECHOS: Mutex<Option<HashMap<(i32, u64, usize), Arc<[u8]>>>> = Mutex::new(None);

fn huella(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))
}

/// El DKSH de `glsl` para la etapa de UAM `etapa`: de esta corrida, de la SD o compilado ahora.
/// `des`: el desglose del pipeline que lo pide (b199).
pub(crate) fn dksh(etapa: i32, glsl: &str, des: Option<&Desglose>) -> Result<Arc<[u8]>, String> {
    let clave = (etapa, huella(glsl), glsl.len());
    if let Some(d) = tomar(&HECHOS, des).get_or_insert_with(HashMap::new).get(&clave) {
        if let Some(des) = des {
            Desglose::uno(&des.dksh_mem);
        }
        return Ok(d.clone());
    }
    if glsl.len() > MAX_GLSL {
        return Err(format!("{} KiB de GLSL, más de los {} KiB que se le dan a UAM", glsl.len() >> 10, MAX_GLSL >> 10));
    }
    let d = crate::shader_cache::get_or_compile(etapa, glsl, des, || compilar(etapa, glsl, des))?;
    tomar(&HECHOS, des).get_or_insert_with(HashMap::new).insert(clave, d.clone());
    Ok(d)
}

/// b199: el turno de UAM, tomado acá antes de llamar al puente. `dkp_uam.cpp` ya serializa con su
/// propio candado (UAM no es reentrante); tomarlo antes en Rust separa la espera de la compilación
/// sin tocar la biblioteca nativa. Éste es el único llamador de `dkp_uam_compile`.
#[cfg(target_os = "horizon")]
static TURNO_UAM: Mutex<()> = Mutex::new(());

#[cfg(target_os = "horizon")]
fn compilar(etapa: i32, glsl: &str, des: Option<&Desglose>) -> Result<Arc<[u8]>, String> {
    let fuente = std::ffi::CString::new(glsl).map_err(|_| "el GLSL tiene un NUL".to_string())?;
    let mut tam = 0;
    let esperando = std::time::Instant::now();
    let turno = TURNO_UAM.lock().unwrap_or_else(|e| e.into_inner());
    let compilando = std::time::Instant::now();
    let raw = unsafe { crate::ffi::dkp_uam_compile(etapa, fuente.as_ptr(), &mut tam) };
    drop(turno);
    if let Some(des) = des {
        Desglose::sumar(&des.uam_espera, compilando - esperando);
        Desglose::sumar(&des.uam, compilando.elapsed());
        Desglose::uno(&des.dksh_uam);
    }
    if raw.is_null() {
        return Err("UAM rechazó el GLSL".into());
    }
    let d: Arc<[u8]> = Arc::from(unsafe { std::slice::from_raw_parts(raw, tam) });
    unsafe { crate::ffi::dkp_uam_free(raw.cast()) };
    Ok(d)
}

#[cfg(not(target_os = "horizon"))]
fn compilar(_etapa: i32, _glsl: &str, _des: Option<&Desglose>) -> Result<Arc<[u8]>, String> {
    Err("UAM sólo corre en la consola".into())
}

#[test]
fn grupos_de_muestras_equivalen_a_marcar_texturas_sucias() {
    let bits = |v: &[(u32, bool)]| bits_muestras(v.iter().copied());
    for v in [vec![], vec![(0, true), (1, false)], vec![(32, true)],
              vec![(u32::MAX, true)], vec![(7, true), (7, true)]] {
        assert_eq!(bits(&v), 0);
    }
    assert_eq!(bits(&[(31, true), (0, true)]), 0x8000_0001);
    // Grupos con huecos y disposiciones diferentes, incluso sin intersección.
    let grupo = |m: u32| (0..8).filter(|i| m & (1 << i) != 0)
        .map(|i| (i, true)).collect::<Vec<_>>();
    let grupos: Vec<_> = (0..256).map(grupo).collect();
    for recursos in &grupos {
        for ranuras in &grupos {
            let mut sucias = false;
            for (b, _) in recursos {
                if ranuras.binary_search_by_key(b, |r| r.0).is_ok() {
                    sucias = true;
                }
            }
            assert_eq!(bits(recursos) & bits(ranuras) != 0, sucias);
        }
    }
}

#[test]
fn indices_consecutivos_huecos_duplicados_y_extremos() {
    fn comprobar(claves: &[u32], directa: bool) {
        let entradas: Vec<_> = claves.iter().copied().enumerate().collect();
        let indice = Indice::serie(claves.iter().copied());
        assert_eq!(indice.0 != u32::MAX, directa);
        for b in (0..72).chain([u32::MAX - 2, u32::MAX - 1, u32::MAX]) {
            let original = entradas.binary_search_by_key(&b, |e| e.1).ok().map(|k| &entradas[k]);
            assert_eq!(indice.buscar(&entradas, b, |e| e.1), original);
            assert_eq!(Indice::default().buscar(&entradas, b, |e| e.1), original);
        }
    }
    comprobar(&[], false);
    comprobar(&[0, 1, 2, 3], true);
    comprobar(&[32, 33, 34, 35], true);
    comprobar(&[0, 1, 4, 5], false);
    comprobar(&[0, 1, 1, 2], false);
    comprobar(&[u32::MAX], false);
    comprobar(&[u32::MAX - 1, u32::MAX], true);
    for mascara in 0u32..4096 {
        let claves: Vec<u32> = (0..12).filter(|b| mascara & (1 << b) != 0).collect();
        comprobar(&claves, !claves.is_empty() && claves.windows(2).all(|w| w[0] + 1 == w[1]));
    }
}
