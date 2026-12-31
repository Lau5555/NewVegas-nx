//! Un único escritor entre el latido y el cierre normal.
use std::io::{self, Write};
use std::time::{Duration, Instant};

const INTERVALO: Duration = Duration::from_secs(30);

pub struct Registro {
    desde: Instant,
    intento: Instant,
    frame: u64,
    pendiente: Vec<u8>,
    avisado: bool,
    cerrado: bool,
}

impl Registro {
    pub fn nuevo(ahora: Instant) -> Self {
        Self {
            desde: ahora,
            intento: ahora,
            frame: 0,
            pendiente: Vec::new(),
            avisado: false,
            cerrado: false,
        }
    }

    // Un error de apertura deja las muestras en el motor. Si ya se tomó el tramo,
    // conservar sólo lo que falta escribir. La memoria queda limitada a una línea.
    pub fn revisar<W: Write, const N: usize>(
        &mut self,
        ahora: Instant,
        finalizando: bool,
        abrir: impl FnOnce() -> io::Result<W>,
        muestra: impl FnOnce() -> (u64, u64, [(f64, u64); N]),
        nombres: &[&str; N],
    ) -> Option<io::Error> {
        if self.cerrado || (!finalizando && ahora.duration_since(self.intento) < INTERVALO) {
            return None;
        }
        self.intento = ahora;
        let resultado = (|| {
            let mut archivo = abrir()?;
            self.enviar(&mut archivo)?;
            let (frame, presentados, valores) = muestra();
            let cuadros = frame.saturating_sub(self.frame);
            if finalizando && cuadros == 0 && valores.iter().all(|&v| v == (0.0, 0)) {
                return Ok(());
            }
            let n = cuadros.max(1) as f64;
            let segundos = ahora.duration_since(self.desde).as_secs_f64();
            self.desde = ahora;
            self.frame = frame;
            write!(self.pendiente, "frame {frame} ({cuadros} frames):")?;
            for (nombre, (us, llamadas)) in nombres.iter().zip(valores) {
                if us > 0.0 || llamadas > 0 {
                    let ms = us / 1000.0 / n;
                    let veces = llamadas as f64 / n;
                    write!(self.pendiente, " {nombre}={ms:.2}ms/{veces:.1}")?;
                }
            }
            writeln!(
                self.pendiente,
                " segundos={segundos:.3} presentados={presentados}"
            )?;
            self.enviar(&mut archivo)
        })();
        // Si falló, otro aviso de cierre lo vuelve a intentar.
        self.cerrado = finalizando && resultado.is_ok();
        match resultado {
            Err(error) if !self.avisado => {
                self.avisado = true;
                Some(error)
            }
            _ => None,
        }
    }

    fn enviar(&mut self, archivo: &mut impl Write) -> io::Result<()> {
        while !self.pendiente.is_empty() {
            match archivo.write(&self.pendiente) {
                Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
                Ok(n) => {
                    self.pendiente.drain(..n);
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn reloj_y_cierre_sin_duplicar() {
        let inicio = Instant::now();
        let mut r = Registro::nuevo(inicio);
        let mut salida = Vec::new();
        let pasos = [(29, false), (32, false), (61, false), (63, false)];
        for (s, fin) in pasos.into_iter().chain([(65, true), (99, false)]) {
            let error = r.revisar(
                inicio + Duration::from_secs(s),
                fin,
                || Ok(&mut salida),
                || (s, s + 100, [(2000.0, 2)]),
                &["st_u"],
            );
            assert!(error.is_none());
        }
        let texto = String::from_utf8(salida).unwrap();
        assert_eq!(texto.lines().count(), 3);
        assert!(
            texto.contains("frame 63 (31 frames): st_u=0.06ms/0.1 segundos=31.000 presentados=163")
        );
        assert!(texto
            .ends_with("frame 65 (2 frames): st_u=1.00ms/1.0 segundos=2.000 presentados=165\n"));
    }

    #[test]
    fn abrir_antes_de_vaciar_y_cerrar_sin_cuadros() {
        let inicio = Instant::now();
        let mut r = Registro::nuevo(inicio);
        let error = r.revisar(
            inicio + INTERVALO,
            false,
            || Err::<Vec<u8>, _>(io::ErrorKind::PermissionDenied.into()),
            || panic!("no debe consumir los datos"),
            &["st_u"],
        );
        assert_eq!(error.unwrap().kind(), io::ErrorKind::PermissionDenied);
        let mut salida = Vec::new();
        for fin in [false, true] {
            let error = r.revisar(
                inicio + INTERVALO * 2,
                fin,
                || Ok(&mut salida),
                || (0, 5, [(0.0, 0)]),
                &["st_u"],
            );
            assert!(error.is_none());
        }
        assert_eq!(
            salida,
            b"frame 0 (0 frames): segundos=60.000 presentados=5\n"
        );
    }

    #[test]
    fn reintenta_el_resto_y_avisa_una_vez() {
        let inicio = Instant::now();
        let mut r = Registro::nuevo(inicio);
        let mut parte = [0; 7];
        let mut salida = Vec::new();
        for s in [30, 35, 60, 90] {
            let error = r.revisar(
                inicio + Duration::from_secs(s),
                false,
                || match s {
                    30 => Ok(Box::new(&mut parte[..]) as Box<dyn Write>),
                    60 => Err(io::ErrorKind::PermissionDenied.into()),
                    90 => Ok(Box::new(&mut salida)),
                    _ => panic!("reintento prematuro"),
                },
                || (s, s, [(30000.0, 30)]),
                &["st_u"],
            );
            assert_eq!(error.is_some(), s == 30);
        }
        let texto = String::from_utf8([&parte[..], &salida].concat()).unwrap();
        assert_eq!(texto, "frame 30 (30 frames): st_u=1.00ms/1.0 segundos=30.000 presentados=30\nframe 90 (60 frames): st_u=0.50ms/0.5 segundos=60.000 presentados=90\n");
    }
}
