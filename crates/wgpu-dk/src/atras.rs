//! b292: el fondo detrás de lo opaco (`NVSW_CIELO_ATRAS=1`; apagada de fábrica). El cielo se dibuja
//! primero y sin escribir profundidad, así que la GPU lo sombrea entero aunque después lo tape el
//! terreno. Acá los dibujos del principio de la pasada que no escriben profundidad pasan a después del
//! primer bloque opaco, y sólo donde la profundidad quedó como la dejó la limpieza.
//!
//! La imagen no cambia: la pasada limpia la profundidad en 1, los dibujos del bloque escriben color y
//! profundidad sin mezclar, y el bloque termina en el primer dibujo que no cumple. Un píxel con
//! profundidad menor que 1 ya lo había tapado un opaco, y en los demás el fondo cae igual que antes.

/// Qué papel puede tener un pipeline. Los números son los canales de color que escribe.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Papel {
    /// Ni fondo ni opaco: corta el bloque.
    #[default]
    Otro,
    Fondo(u32),
    Tapa(u32),
}

/// Lo que importa de cada orden de la pasada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Paso {
    /// Cambia un estado que no importa acá.
    Nada,
    /// El viewport; `true` si toda su profundidad es 1.
    Vista(bool),
    Dibujo(Papel),
}

/// El fondo son los dibujos de `..corte` y el bloque opaco los de `corte..fin`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Plan {
    pub corte: usize,
    pub fin: usize,
}

pub(crate) fn plan(pasos: impl Iterator<Item = Paso>) -> Option<Plan> {
    let mut canales = 0;
    let (mut corte, mut fin) = (0, 0);
    let mut lejana = false;
    for (i, paso) in pasos.enumerate() {
        match paso {
            Paso::Nada => {}
            Paso::Vista(l) => lejana = l,
            Paso::Dibujo(Papel::Fondo(c)) if fin == 0 => {
                canales |= c;
                corte = i + 1;
            }
            Paso::Dibujo(Papel::Tapa(c)) if corte != 0 && !lejana && c & canales == canales => fin = i + 1,
            Paso::Dibujo(_) => break,
        }
    }
    (fin != 0).then_some(Plan { corte, fin })
}

fn activa() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("NVSW_CIELO_ATRAS").is_ok_and(|v| v.trim() == "1"))
}

pub(crate) fn papel(p: &crate::objetos::PipelineDk) -> Papel {
    use wgpu::CompareFunction as C;
    if !activa() {
        return Papel::Otro;
    }
    let (Some(ds), Some(f), [Some(destino)]) = (&p.profundidad, &p.fragmento, p.destinos.as_slice()) else {
        return Papel::Otro;
    };
    if ds.stencil.is_enabled()
        || p.multimuestreo.count != 1
        || f.modulo.wgsl.contains("frag_depth")
        || f.modulo.wgsl.contains("read_write")
    {
        return Papel::Otro;
    }
    let canales = destino.write_mask.bits();
    let compara = ds.depth_compare.unwrap_or(C::Always);
    if !ds.depth_write_enabled.unwrap_or(false) {
        let pasa = matches!(compara, C::Always | C::LessEqual) && !ds.bias.is_enabled();
        return if pasa { Papel::Fondo(canales) } else { Papel::Otro };
    }
    if matches!(compara, C::Less | C::LessEqual) && destino.blend.is_none() {
        Papel::Tapa(canales)
    } else {
        Papel::Otro
    }
}

/// El plan de una pasada que empieza limpiando la profundidad en 1. Cada 600 pasadas, en el registro,
/// cuántas movieron su fondo.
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
            Paso::Nada
        }
        O::Viewport { z_min, z_max, .. } => Paso::Vista(*z_min >= 1.0 || *z_max > 1.0),
        O::Dibujar { .. } | O::DibujarIndexado { .. } => Paso::Dibujo(actual),
        _ => Paso::Nada,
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
        let [con, fondo, opacos] = [1, 2, 3].map(|i: usize| N[i].swap(0, Relaxed));
        crate::marca(&format!(
            "[wgpu-dk] cielo atrás: {con} de 600 pasadas, {fondo} dibujos de fondo detrás de {opacos} opacos"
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
    use super::{plan, Papel::*, Paso::*, Plan};

    #[test]
    fn el_fondo_va_despues_del_bloque_opaco() {
        let p = [
            Nada,
            Dibujo(Fondo(7)),
            Nada,
            Dibujo(Fondo(7)),
            Nada,
            Dibujo(Tapa(15)),
            Dibujo(Tapa(7)),
            Nada,
            Dibujo(Otro),
            Dibujo(Tapa(7)),
        ];
        assert_eq!(plan(p.into_iter()), Some(Plan { corte: 4, fin: 7 }));
    }

    #[test]
    fn sin_fondo_o_sin_opacos_no_hay_nada_que_mover() {
        assert_eq!(plan([Dibujo(Tapa(7)), Dibujo(Fondo(7))].into_iter()), None);
        assert_eq!(
            plan([Dibujo(Fondo(7)), Dibujo(Otro), Dibujo(Tapa(7))].into_iter()),
            None
        );
        assert_eq!(
            plan([Dibujo(Otro), Dibujo(Fondo(7)), Dibujo(Tapa(7))].into_iter()),
            None
        );
        assert_eq!(plan(std::iter::empty()), None);
    }

    #[test]
    fn un_opaco_que_no_tapa_todos_los_canales_corta() {
        assert_eq!(plan([Dibujo(Fondo(15)), Dibujo(Tapa(7))].into_iter()), None);
        let p = [Dibujo(Fondo(8)), Dibujo(Fondo(7)), Dibujo(Tapa(15)), Dibujo(Tapa(7))];
        assert_eq!(plan(p.into_iter()), Some(Plan { corte: 2, fin: 3 }));
    }

    #[test]
    fn un_opaco_a_profundidad_uno_corta() {
        let p = [Vista(true), Dibujo(Fondo(7)), Dibujo(Tapa(7))];
        assert_eq!(plan(p.into_iter()), None);
        let p = [
            Vista(true),
            Dibujo(Fondo(7)),
            Vista(false),
            Dibujo(Tapa(7)),
            Vista(true),
            Dibujo(Tapa(7)),
        ];
        assert_eq!(plan(p.into_iter()), Some(Plan { corte: 2, fin: 4 }));
    }

    #[test]
    fn un_fondo_entre_los_opacos_corta() {
        let p = [Dibujo(Fondo(7)), Dibujo(Tapa(7)), Dibujo(Fondo(7)), Dibujo(Tapa(7))];
        assert_eq!(plan(p.into_iter()), Some(Plan { corte: 1, fin: 2 }));
    }
}
