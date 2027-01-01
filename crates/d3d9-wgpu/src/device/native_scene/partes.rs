//! Union dentro de un solo DrawBatch. No se guardan paquetes, ids ni resultados entre cuadros.
//! Las copias CPU de los buffers son las del mismo ejecutor serial que procesa sus subidas.
use super::super::{Buf, Obj};
use super::{apply_dynamic_constants, write_constant, Device, DrawPacket, ExtractedScene, Handle, PixelConstant};
use super::union::{self, Modo, Motivo, Parte};
use std::sync::Arc;

type Constantes<'a> = std::iter::Peekable<std::slice::Iter<'a, PixelConstant>>;

#[derive(Default)]
pub(super) struct Trabajo {
    cuenta: union::Cuenta,
    bancos: Option<Box<[[u8; 4096]; 2]>>,
    bytes: Vec<u8>,
}

fn compatibles(a: &DrawPacket, b: &DrawPacket) -> Result<(), Motivo> {
    let opaco = |p: &DrawPacket| {
        p.kind == 4 && p.indexed && !p.block.key.index32 && !p.block.copies
            && p.block.depth.is_some() && Device::hold_states(&p.block.key.states).0
            && !p.block.ffp_vs && !p.block.ffp_ps && p.ffp_pixel.is_none()
            && !p.block.link.attributes[0].is_empty()
            && p.block.link.attributes[0].iter().all(|a| {
                a.offset + a.format.size() <= u64::from(p.block.key.strides[0])
            })
            && p.block.link.attributes[1..].iter().all(Vec::is_empty)
    };
    if !opaco(a) || !opaco(b) || a.block.key != b.block.key || a.block.depth != b.block.depth
        || a.viewport != b.viewport || a.scissor != b.scissor || a.stencil != b.stencil || a.blend != b.blend
        || a.atoc != b.atoc || a.planes != b.planes || a.centre.map(f32::to_bits) != b.centre.map(f32::to_bits)
        || a.header.same_parts(&b.header) != [true; 2] || a.block.samplers.as_slice() != b.block.samplers.as_slice()
    {
        return Err(Motivo::Estado);
    }
    if a.sampler_keys != b.sampler_keys || !a.textures.iter().zip(&b.textures).all(|(x, y)| match (x, y) {
        (None, None) => true,
        (Some(x), Some(y)) => Arc::ptr_eq(x, y),
        _ => false,
    }) {
        return Err(Motivo::Texturas);
    }
    Ok(())
}

fn bytes<'a>(d: &'a Device, handle: Handle, buffer: &Arc<Buf>) -> Result<&'a [u8], Motivo> {
    match d.objects.get(&handle) {
        Some(Obj::Buffer(actual, datos)) if Arc::ptr_eq(actual, buffer) => Ok(datos),
        _ => Err(Motivo::Fuentes),
    }
}

fn parte<'a>(d: &'a Device, p: &DrawPacket) -> Result<Parte<'a>, Motivo> {
    let s = &p.sources;
    let (v, offset) = s.streams[0].as_ref().ok_or(Motivo::Fuentes)?;
    let i = s.indices.as_ref().ok_or(Motivo::Fuentes)?;
    if i.index32 {
        return Err(Motivo::Fuentes);
    }
    let vertices = bytes(d, s.bound_streams[0].0, v)?.get(*offset as usize..).ok_or(Motivo::Fuentes)?;
    Ok(Parte {
        vertices,
        indices: bytes(d, s.bound_indices, i)?,
        base: p.base_vertex,
        inicio: p.start,
        n: p.n,
        paso: p.block.key.strides[0] as usize,
    })
}

impl Trabajo {
    pub(super) fn informar(&mut self, cuadro: u64) {
        if let Some(linea) = self.cuenta.linea(cuadro) {
            crate::sink::line(&linea);
        }
    }

    // Solo se anticipa la segunda parte si la primera escribio filas: el bucle siempre
    // recarga la plantilla completa despues de ellas, incluso si el id se repite.
    pub(super) fn intentar(
        &mut self, d: &mut Device, scene: &ExtractedScene, k: usize, p: &DrawPacket,
        constantes: &mut Constantes<'_>, m: Modo,
    ) -> bool {
        if !p.block.decl.elements.iter().any(|e| e.usage == 2) {
            return false;
        }
        let mut copia = (*constantes).clone();
        let r = self.preparar(d, scene, k, p, &mut copia, m);
        if let Some(linea) = self.cuenta.anotar(m, r.map(|_| ())) {
            crate::sink::line(&linea);
        }
        let Ok(n) = r else { return false };
        if m.comparar {
            return false;
        }
        let mut junto = p.clone();
        junto.indexed = false;
        junto.start = 0;
        junto.base_vertex = 0;
        junto.n = n;
        let pasada = d.tipos.as_ref().and_then(|c| c.mezcla.as_ref()).map(|_| scene.pass_types[k]);
        d.execute_draw(&junto, Some(&self.bytes), pasada, true);
        *constantes = copia;
        true
    }

    fn preparar(
        &mut self, d: &Device, scene: &ExtractedScene, k: usize, p: &DrawPacket,
        constantes: &mut Constantes<'_>, m: Modo,
    ) -> Result<u32, Motivo> {
        let j = k + 1;
        let id = scene.template_ids.get(j).ok_or(Motivo::SinPar)?;
        // La tercera parte debe recargar plantilla igual que despues de dos dibujos separados.
        if !constantes.peek().is_some_and(|c| c.draw as usize == j) {
            return Err(Motivo::SinPar);
        }
        if scene.pass_types[k] != scene.pass_types[j] || scene.flags[k] != scene.flags[j]
            || d.counting.is_some() || d.draw_digests.is_some() || d.merge_draws
        {
            return Err(Motivo::Estado);
        }
        if d.sun.as_ref().is_some_and(|s| s.recording(d.presents)) {
            return Err(Motivo::Sombra);
        }
        let b = d.native_templates.get(id).ok_or(Motivo::SinPar)?;
        compatibles(p, &b.packet)?;
        let (v, f) = (b.vsf.len(), b.psf.len());
        if d.regs.vsi != b.vsi || d.regs.psi != b.psi || d.regs.vsb != b.vsb || d.regs.psb != b.psb {
            return Err(Motivo::Constantes);
        }
        let [vs, ps] = self.bancos.get_or_insert_with(|| Box::new([[0; 4096]; 2])).as_mut();
        vs[..v].copy_from_slice(&b.vsf);
        ps[..f].copy_from_slice(&b.psf);
        apply_dynamic_constants(
            &scene.frame, &b.dynamic, &b.base_sun_diffuse, &b.base_sun_ambient, scene.flags[j],
            &scene.world_rot[j], &scene.world_pos_scale[j], &scene.world_bound[j], v, f, vs, ps, &mut [false; 2],
        );
        while let Some(c) = constantes.next_if(|c| c.draw as usize == j) {
            write_constant((vs, v), (ps, f), c);
        }
        if vs[..v] != d.regs.vsf[..v] || ps[..f] != d.regs.psf[..f] {
            return Err(Motivo::Constantes);
        }
        let (a, b) = (parte(d, p)?, parte(d, &b.packet)?);
        union::unir(a, b, &mut self.bytes, m.comparar)?;
        Ok(a.n + b.n)
    }
}
