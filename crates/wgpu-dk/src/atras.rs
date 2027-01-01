//! b293: la lejanía detrás de lo cercano (`NVSW_LEJANIA_ATRAS=1`; apagada de fábrica). El juego dibuja
//! primero el terreno y los objetos lejanos, así que la GPU los sombrea aunque después los tape lo
//! cercano. Acá los primeros dibujos de la pasada, si son de la lejanía, pasan a después de los opacos
//! que los siguen.
//!
//! La imagen no cambia: todos escriben profundidad y los mismos canales, sin mezclar y sin stencil, así
//! que en cada píxel queda el más cercano en cualquier orden. En un empate ganaba el último, que era el
//! cercano: por eso la lejanía se compara con `Less` al ir después. El bloque termina en el primer
//! dibujo que no cumple.
//!
//! Reemplaza al cielo atrás de la b292: en la pantalla el juego ya lo dibuja después del mundo, y sólo
//! se movía en el reflejo de 256x256.

/// Qué papel puede tener un pipeline. Los números son los canales de color que escribe.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Papel {
    /// Corta el bloque.
    #[default]
    Otro,
    Lejos(u32),
    Cerca(u32),
}

/// La lejanía son los dibujos de `..corte` y lo cercano los de `corte..fin`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Plan {
    pub corte: usize,
    pub fin: usize,
}

/// `pasos` trae el papel de cada dibujo, o `None` en las órdenes que sólo cambian un estado.
pub(crate) fn plan(pasos: impl Iterator<Item = Option<Papel>>) -> Option<Plan> {
    let mut canales = None;
    let (mut corte, mut fin) = (0, 0);
    for (i, paso) in pasos.enumerate() {
        match paso {
            None => {}
            Some(Papel::Lejos(c)) if fin == 0 && canales.map_or(true, |v| v == c) => {
                canales = Some(c);
                corte = i + 1;
            }
            // Una lejanía suelta entre lo cercano queda en su lugar: conmuta igual.
            Some(Papel::Cerca(c) | Papel::Lejos(c)) if fin != 0 || corte != 0 => {
                if canales != Some(c) {
                    break;
                }
                fin = i + 1;
            }
            Some(_) => break,
        }
    }
    (fin != 0).then_some(Plan { corte, fin })
}

fn activa() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("NVSW_LEJANIA_ATRAS").is_ok_and(|v| v.trim() == "1"))
}

pub(crate) fn papel(p: &crate::objetos::PipelineDk) -> Papel {
    if !activa() {
        return Papel::Otro;
    }
    let (Some(ds), Some(f), [Some(destino)]) = (&p.profundidad, &p.fragmento, p.destinos.as_slice()) else {
        return Papel::Otro;
    };
    if ds.stencil.is_enabled()
        || p.multimuestreo.count != 1
        || destino.blend.is_some()
        || !ds.depth_write_enabled.unwrap_or(false)
        || ds.depth_compare != Some(wgpu::CompareFunction::LessEqual)
        || f.modulo.wgsl.contains("read_write")
    {
        return Papel::Otro;
    }
    let canales = destino.write_mask.bits();
    if crate::informe::clase(f.modulo.etiqueta()) == crate::informe::Clase::Lejania {
        Papel::Lejos(canales)
    } else {
        Papel::Cerca(canales)
    }
}

/// El plan de una pasada. Cada 600 pasadas, en el registro, cuántas movieron su lejanía.
#[cfg(target_os = "horizon")]
pub(crate) fn de(ordenes: &[crate::grabacion::OrdenDePasada]) -> Option<Plan> {
    use crate::grabacion::OrdenDePasada as O;
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    if !activa() {
        return None;
    }
    let mut actual = Papel::Otro;
    let plan = plan(ordenes.iter().map(|o| match o {
        O::Pipeline(p) => {
            actual = if p.nativo.nativa == 0 { Papel::Otro } else { p.papel };
            None
        }
        O::Dibujar { .. } | O::DibujarIndexado { .. } => Some(actual),
        _ => None,
    }));
    static N: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
    if let Some(p) = plan {
        let dibuja = |o: &&O| matches!(o, O::Dibujar { .. } | O::DibujarIndexado { .. });
        let dibujos = |r: &[O]| r.iter().filter(dibuja).count();
        N[1].fetch_add(1, Relaxed);
        N[2].fetch_add(dibujos(&ordenes[..p.corte]) as u64, Relaxed);
        N[3].fetch_add(dibujos(&ordenes[p.corte..p.fin]) as u64, Relaxed);
    }
    if N[0].fetch_add(1, Relaxed) % 600 == 599 {
        let [con, lejos, cerca] = [1, 2, 3].map(|i: usize| N[i].swap(0, Relaxed));
        crate::marca(&format!(
            "[wgpu-dk] lejanía atrás: {con} de 600 pasadas, {lejos} dibujos lejanos detrás de {cerca} cercanos"
        ));
    }
    plan
}

/// Las órdenes de estado que siguen valiendo al final de `ordenes`, en su orden.
#[cfg(target_os = "horizon")]
pub(crate) fn vigentes(ordenes: &[crate::grabacion::OrdenDePasada]) -> Vec<&crate::grabacion::OrdenDePasada> {
    use crate::grabacion::OrdenDePasada as O;
    let mut vistas: Vec<(u8, u32)> = Vec::with_capacity(32);
    let mut quedan: Vec<&O> = Vec::with_capacity(32);
    for o in ordenes.iter().rev() {
        let clave = match o {
            O::Pipeline(_) => (0, 0),
            O::BindGroup { indice, .. } => (1, *indice),
            O::Indices { .. } => (2, 0),
            O::Vertices { ranura, .. } => (3, *ranura),
            O::ConstanteDeMezcla(_) => (4, 0),
            O::Recorte { .. } => (5, 0),
            O::Viewport { .. } => (6, 0),
            O::ReferenciaDeStencil(_) => (7, 0),
            // Cada una escribe un pedazo: van todas.
            O::Inmediatos { .. } => {
                quedan.push(o);
                continue;
            }
            O::Dibujar { .. } | O::DibujarIndexado { .. } | O::Timestamp { .. } => continue,
        };
        if !vistas.contains(&clave) {
            vistas.push(clave);
            quedan.push(o);
        }
    }
    quedan.reverse();
    quedan
}

#[cfg(test)]
mod pruebas {
    use super::{plan, Papel, Papel::*, Plan};

    fn de(p: &[Option<Papel>]) -> Option<Plan> {
        plan(p.iter().copied())
    }

    #[test]
    fn la_lejania_va_despues_de_lo_cercano() {
        let p = [
            None,
            Some(Lejos(7)),
            None,
            Some(Lejos(7)),
            None,
            Some(Cerca(7)),
            Some(Cerca(7)),
            None,
            Some(Otro),
            Some(Cerca(7)),
        ];
        assert_eq!(de(&p), Some(Plan { corte: 4, fin: 7 }));
    }

    #[test]
    fn sin_lejania_al_principio_o_sin_cercanos_no_hay_nada_que_mover() {
        assert_eq!(de(&[Some(Cerca(7)), Some(Lejos(7)), Some(Cerca(7))]), None);
        assert_eq!(de(&[Some(Otro), Some(Lejos(7)), Some(Cerca(7))]), None);
        assert_eq!(de(&[Some(Lejos(7)), Some(Otro), Some(Cerca(7))]), None);
        assert_eq!(de(&[Some(Lejos(7)), None]), None);
        assert_eq!(de(&[]), None);
    }

    #[test]
    fn otros_canales_cortan() {
        assert_eq!(de(&[Some(Lejos(7)), Some(Cerca(15))]), None);
        assert_eq!(
            de(&[Some(Lejos(7)), Some(Cerca(7)), Some(Cerca(15))]),
            Some(Plan { corte: 1, fin: 2 })
        );
        assert_eq!(de(&[Some(Lejos(7)), Some(Lejos(15)), Some(Cerca(7))]), None);
    }

    /// Cada dibujo es (papel, profundidad); el resultado de un píxel es el índice que queda.
    #[test]
    fn el_pixel_queda_igual_en_cualquier_orden() {
        const N: usize = 5;
        for caso in 0..6usize.pow(N as u32) {
            let d: Vec<(Papel, usize)> = (0..N)
                .map(|i| caso / 6usize.pow(i as u32) % 6)
                .map(|v| (if v < 3 { Lejos(7) } else { Cerca(7) }, v % 3))
                .collect();
            let Some(p) = plan(d.iter().map(|d| Some(d.0))) else {
                continue;
            };
            // Dos lejanos a la misma profundidad: el orden entre ellos no se conserva.
            let lejos = &d[..p.corte];
            if (1..lejos.len()).any(|i| lejos[..i].iter().any(|o| o.1 == lejos[i].1)) {
                continue;
            }
            let pinta = |orden: &mut dyn Iterator<Item = (usize, bool)>| {
                orden.fold((9, 9), |(z, quien), (i, menor)| {
                    let pasa = if menor { d[i].1 < z } else { d[i].1 <= z };
                    if pasa { (d[i].1, i) } else { (z, quien) }
                })
            };
            let antes = pinta(&mut (0..N).map(|i| (i, false)));
            let orden = (p.corte..p.fin).map(|i| (i, false));
            let orden = orden.chain((0..p.corte).map(|i| (i, true)));
            let ahora = pinta(&mut orden.chain((p.fin..N).map(|i| (i, false))));
            assert_eq!(antes, ahora, "{d:?}");
        }
    }
}
