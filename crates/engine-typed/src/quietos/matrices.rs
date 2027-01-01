//! Solo el caso de tres registros sin multiplicacion final por mundo.
//! Ningun puntero de la captura sobrevive a la llamada. El origen viene de la misma vista que write_rows.
use super::tabla::{Cuenta, Id, Modo, Motivo, Opcion, Tabla};
use super::{aviso, comparar, leer, mundo};
use engine_core::Engine;

static OPCION: Opcion = Opcion::nueva(["NVSW_FILAS_PIEL", "NVSW_FILAS_CUENTA", "NVSW_FILAS_COMPARA"]);
static CUENTA: Cuenta = Cuenta::nueva();
static FILAS: Tabla<Version, [u8; 48], 8192> = Tabla::nueva();

pub(super) fn vaciar() {
    FILAS.vaciar();
}

pub(super) fn informar() {
    if let Some(m) = OPCION.modo() {
        aviso(&CUENTA, "filas", m);
    }
}

pub(crate) struct Piel {
    modo: &'static Modo,
    zona: u64,
    piel: u32,
    datos: u32,
    origen: [u32; 3],
    control: u16,
}

#[derive(PartialEq, Eq)]
struct Version {
    nodo: u32,
    control: u16,
    origen: [u32; 3],
    transformacion: [u8; 52],
    enlace: [u8; 52],
}

pub(crate) struct Pendiente {
    id: Id,
    version: Version,
    comprobar: Option<[u8; 48]>,
}

impl Piel {
    #[inline]
    pub(crate) fn nueva(
        e: &Engine,
        piel: u32,
        datos: u32,
        compatible: bool,
        origen: impl FnOnce() -> [u32; 3],
    ) -> Option<Self> {
        let modo = OPCION.modo()?;
        if !compatible || !crate::dispatch::math::registers_ok(e)
            || !e.typed_direct(crate::dispatch::FAMILY, 0x0062_c250)
            || !crate::dispatch::math::compose_direct(e)
        {
            CUENTA.anotar(modo, Motivo::Otro);
            return None;
        }
        Some(Self {
            modo,
            zona: mundo(),
            piel,
            datos,
            origen: origen(),
            control: engine_core::x87::control_word(),
        })
    }

    // Ok contiene las tres filas ya calculadas. Err conserva las entradas, nunca memoria del motor.
    pub(crate) fn buscar(&self, e: &Engine, nodo: u32, imagen: u32, enlace: u32) -> Result<[u8; 48], Pendiente> {
        let id = Id(self.zona, self.piel, self.datos, enlace);
        let version = Version {
            nodo,
            control: self.control,
            origen: self.origen,
            transformacion: leer(e, imagen.wrapping_add(0x68)),
            enlace: leer(e, enlace),
        };
        let comprobar = match FILAS.buscar(id, &version) {
            Ok(filas) => {
                CUENTA.anotar(self.modo, Motivo::Acierto);
                if !self.modo.comprobar {
                    return Ok(filas);
                }
                Some(filas)
            }
            Err(motivo) => {
                CUENTA.anotar(self.modo, motivo);
                None
            }
        };
        Err(Pendiente { id, version, comprobar })
    }

    pub(crate) fn guardar(&self, e: &Engine, inicio: u32, p: Pendiente) {
        let filas = leer(e, inicio);
        if let Some(corto) = p.comprobar {
            comparar(self.modo, "filas", p.id, &corto, &filas, &CUENTA);
        } else {
            let _ = FILAS.poner(p.id, p.version, filas);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nueva_piel_hueso_origen_o_enlace() {
        let t = Tabla::<Version, [u8; 48], 1>::nueva();
        let id = Id(3, 16, 32, 64);
        let base = || Version {
            nodo: 128, control: 0, origen: [0; 3], transformacion: [0; 52], enlace: [0; 52],
        };
        let _ = t.poner(id, base(), [4; 48]);
        assert_eq!(t.buscar(id, &base()), Ok([4; 48]));
        for i in 0..5 {
            let mut k = base();
            match i {
                0 => k.nodo += 4,
                1 => k.control = 1,
                2 => k.origen[2] = 1 << 31,
                3 => k.transformacion[51] = 1,
                _ => k.enlace[4] = 1,
            }
            assert_eq!(t.buscar(id, &k), Err(Motivo::Version));
        }
        for otro in [Id(4, 16, 32, 64), Id(3, 16, 36, 64), Id(3, 16, 32, 68)] {
            assert_eq!(t.buscar(otro, &base()), Err(Motivo::Reemplazo));
        }
    }
}
