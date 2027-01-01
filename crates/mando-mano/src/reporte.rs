//! El archivo de «Reportar un problema»: los ajustes y el principio y el final del registro, sin datos de nadie.

use std::collections::VecDeque;
use std::sync::Mutex;

/// Dónde queda, en la carpeta del port. Cada uno pisa al anterior.
pub const ARCHIVO: &str = "reporte.txt";
/// Del registro, las primeras (versión, consola, mods) y las últimas.
const PRIMERAS: usize = 80;
const ULTIMAS: usize = 300;
/// Lo que se guarda de cada línea.
const LARGO: usize = 400;

/// Las líneas del registro se guardan acá al decirlas: así no hay que abrir `log.txt`, que puede estar tomado.
struct Registro {
    primeras: Vec<String>,
    ultimas: VecDeque<String>,
    faltan: bool,
}

static REGISTRO: Mutex<Registro> = Mutex::new(Registro::NUEVO);

/// Una línea más del registro. No espera ni insiste: si otro hilo está anotando, o no hay memoria, ésta no entra.
pub fn anotar(linea: &str) {
    use std::sync::TryLockError::{Poisoned, WouldBlock};
    match REGISTRO.try_lock() {
        Ok(mut r) => r.sumar(linea),
        Err(Poisoned(r)) => r.into_inner().sumar(linea),
        Err(WouldBlock) => {}
    }
}

pub fn armar(ajustes: &[String]) -> String {
    REGISTRO.lock().unwrap_or_else(std::sync::PoisonError::into_inner).armar(ajustes)
}

impl Registro {
    const NUEVO: Self = Self { primeras: Vec::new(), ultimas: VecDeque::new(), faltan: false };

    fn sumar(&mut self, linea: &str) {
        let linea = linea.trim_end();
        let mut largo = linea.len().min(LARGO);
        while !linea.is_char_boundary(largo) {
            largo -= 1;
        }
        // Al llegar al tope se usa otra vez el lugar de la más vieja.
        let llena = self.primeras.len() == PRIMERAS;
        let mut nueva = match self.ultimas.pop_front() {
            Some(vieja) if llena && self.ultimas.len() + 1 == ULTIMAS => {
                self.faltan = true;
                vieja
            }
            Some(vieja) => {
                self.ultimas.push_front(vieja);
                String::new()
            }
            None => String::new(),
        };
        nueva.clear();
        let lugar = if llena { self.ultimas.try_reserve(1) } else { self.primeras.try_reserve(1) };
        if lugar.is_err() || nueva.try_reserve(largo).is_err() {
            return;
        }
        nueva.push_str(&linea[..largo]);
        if llena {
            self.ultimas.push_back(nueva);
        } else {
            self.primeras.push(nueva);
        }
    }

    fn armar(&self, ajustes: &[String]) -> String {
        let corte = self.faltan.then_some("[...]");
        let titulos = ["== Ajustes ==", "== Registro =="];
        [titulos[0]]
            .into_iter()
            .chain(ajustes.iter().map(String::as_str))
            .chain([titulos[1]])
            .chain(self.primeras.iter().map(String::as_str))
            .chain(corte)
            .chain(self.ultimas.iter().map(String::as_str))
            .map(|linea| limpiar(linea) + "\n")
            .collect()
    }
}

/// Una línea sin partidas, carpetas de usuario, claves, correos, direcciones ni identificadores.
pub fn limpiar(linea: &str) -> String {
    let linea = sin_partidas(linea);
    let linea = sin_usuario(&linea);
    let linea = sin_claves(linea);
    let linea = tramos(&linea, |c| c.is_alphanumeric() || "@._%+-".contains(c), |t| {
        let (antes, despues) = t.split_once('@')?;
        (!antes.is_empty() && despues.contains('.')).then_some("[correo]")
    });
    let linea = tramos(&linea, |c| c.is_ascii_hexdigit() || c == ':', |t| {
        // La de una placa de red, o una IPv6; no una hora ni un `mod::otro` de Rust.
        let partes: Vec<&str> = t.split(':').collect();
        let numero = t.contains(|c: char| c.is_ascii_digit());
        let placa = partes.len() == 6 && partes.iter().all(|p| p.len() == 2);
        let larga = partes.len() >= if t.contains("::") { 3 } else { 4 };
        (placa || numero && larga && partes.iter().all(|p| p.len() <= 4)).then_some("[direccion]")
    });
    let linea = tramos(&linea, |c| c.is_ascii_digit() || c == '.', |t| {
        let t = t.trim_matches('.');
        (t.split('.').count() == 4 && t.split('.').all(|p| p.parse::<u8>().is_ok())).then_some("[direccion]")
    });
    tramos(&linea, |c| c.is_ascii_alphanumeric() || c == '-', |t| {
        let largo = t.chars().filter(char::is_ascii_hexdigit).count();
        let solo_hex = t.chars().all(|c| c == '-' || c.is_ascii_hexdigit());
        // Una dirección de memoria (`0x…`) no entra: la `x` no es hexadecimal.
        (solo_hex && largo >= 16 && t.contains(|c: char| c.is_ascii_digit())).then_some("[id]")
    })
}

/// Cambia cada tramo seguido de letras que `es` acepta por lo que diga `cambio`.
fn tramos(
    linea: &str,
    es: impl Fn(char) -> bool,
    cambio: impl Fn(&str) -> Option<&'static str>,
) -> String {
    let mut sale = String::with_capacity(linea.len());
    let mut resto = linea;
    while let Some(desde) = resto.find(&es) {
        sale.push_str(&resto[..desde]);
        resto = &resto[desde..];
        let hasta = resto.find(|c| !es(c)).unwrap_or(resto.len());
        let nuevo = cambio(&resto[..hasta]);
        sale.push_str(nuevo.unwrap_or(&resto[..hasta]));
        resto = &resto[hasta..];
    }
    sale + resto
}

/// El nombre de una partida trae el del personaje y el lugar, con espacios: se va todo desde la carpeta o la comilla.
fn sin_partidas(linea: &str) -> String {
    let mut sale = linea.to_string();
    for extension in [".fos", ".nvse"] {
        let mut desde = 0;
        while let Some(i) = sale[desde..].to_ascii_lowercase().find(extension) {
            let fin = desde + i;
            let principio = sale[desde..fin].rfind(['/', '\\', '"', '\'', '=', ':', '«', '`', '(']);
            let principio = principio.map_or(desde, |p| {
                desde + p + sale[desde + p..].chars().next().map_or(1, char::len_utf8)
            });
            sale.replace_range(principio..fin, "[partida]");
            desde = principio + "[partida]".len() + extension.len();
        }
    }
    sale
}

fn sin_usuario(linea: &str) -> String {
    let mut sale = linea.to_string();
    for carpeta in ["/home/", "/users/", "\\users\\", "\\\\users\\\\"] {
        let mut desde = 0;
        while let Some(i) = sale[desde..].to_ascii_lowercase().find(carpeta) {
            let principio = desde + i + carpeta.len();
            let largo = sale[principio..].find(['/', '\\', '"', '\'']).unwrap_or(sale.len() - principio);
            sale.replace_range(principio..principio + largo, "[usuario]");
            desde = principio + "[usuario]".len();
        }
    }
    sale
}

fn sin_claves(linea: String) -> String {
    let Some((clave, _)) = linea.split_once(['=', ':']) else { return linea };
    let minuscula = clave.to_ascii_lowercase();
    let secreta = ["token", "password", "passwd", "secret", "contrase", "nickname", "apodo"];
    if secreta.iter().any(|s| minuscula.contains(s)) {
        return format!("{clave}=[oculto]");
    }
    linea
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn no_queda_nada_de_nadie() {
        for (entra, sale) in [
            ("avisar a pepe.perez+x@correo.com.ar, ya", "avisar a [correo], ya"),
            ("servidor 192.168.0.12:5000.", "servidor [direccion]:5000."),
            ("red aa:bb:cc:dd:ee:ff lista", "red [direccion] lista"),
            ("red AA:BB:CC:DD:EE:FF y fe80::1", "red [direccion] y [direccion]"),
            ("ruta /home/pepe/fnv/x.esm", "ruta /home/[usuario]/fnv/x.esm"),
            ("C:\\Users\\Pepe Perez\\Saves", "C:\\Users\\[usuario]\\Saves"),
            ("save 'Save 12  Pepe  Goodsprings  01.02.03.fos' ok", "save '[partida].fos' ok"),
            ("Saves\\Pepé 1.fos y Saves\\Pepé 1.nvse", "Saves\\[partida].fos y Saves\\[partida].nvse"),
            ("Pepe 3.FOS", "[partida].FOS"),
            ("cuenta 0123456789abcdef0123456789abcdef", "cuenta [id]"),
            ("id 01234567-89ab-cdef-0123-456789abcdef", "id [id]"),
            ("github_token = abc", "github_token =[oculto]"),
        ] {
            assert_eq!(limpiar(entra), sale);
        }
    }

    #[test]
    fn lo_util_queda_igual() {
        for linea in [
            "b288 a las 12:34:56, 30.0 FPS, 3.1 GB",
            "pc=0x0000008012345678 en 0x0085_0a40",
            "FalloutNV.esm 1.4.0.525 ----------------",
            "mods: Yukichigai Unofficial Patch - YUP.esm",
            "Perfil: Recomendada",
            "panic en alloc::dec::b a las 12:34",
            "",
        ] {
            assert_eq!(limpiar(linea), linea);
        }
    }

    #[test]
    fn lleva_el_principio_y_el_final_una_sola_vez() {
        let ajustes = ["a=1".to_string()];
        let con = |n: usize| {
            let mut r = Registro::NUEVO;
            (0..n).for_each(|n| r.sumar(&format!("linea {n}.\n")));
            r.armar(&ajustes)
        };
        for n in [0, 79, 80, 81, 380] {
            let sale = con(n);
            assert_eq!(sale.lines().count(), 3 + n);
            assert!((0..n).all(|n| sale.matches(&format!("linea {n}.")).count() == 1));
        }
        let sale = con(5000);
        assert!(sale.contains("linea 79.\n[...]\nlinea 4700.\n") && sale.ends_with("linea 4999.\n"));
        assert_eq!(sale.lines().count(), 3 + PRIMERAS + 1 + ULTIMAS);
        let mut r = Registro::NUEVO;
        r.sumar(&"ñ".repeat(999));
        assert!(r.primeras[0].len() <= LARGO);
    }
}
