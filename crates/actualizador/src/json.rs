//! Lo justo para leer la respuesta de GitHub: un valor JSON entero, sin dependencias.

#[derive(Debug, PartialEq)]
pub enum Json {
    /// `null`, `true`, `false`.
    Otro(Option<bool>),
    Numero(f64),
    Texto(String),
    Lista(Vec<Json>),
    Objeto(Vec<(String, Json)>),
}

/// Más hondo que esto no es una respuesta de GitHub, y agotaría la pila del hilo.
const HONDO: u32 = 32;

impl Json {
    pub fn leer(texto: &str) -> Option<Json> {
        let mut l = Lector { b: texto.as_bytes(), i: 0 };
        let valor = l.valor(0)?;
        l.blancos();
        (l.i == l.b.len()).then_some(valor)
    }

    pub fn campo(&self, nombre: &str) -> Option<&Json> {
        match self {
            Json::Objeto(v) => v.iter().find(|(n, _)| n == nombre).map(|(_, j)| j),
            _ => None,
        }
    }

    pub fn texto(&self, nombre: &str) -> Option<&str> {
        match self.campo(nombre)? {
            Json::Texto(t) => Some(t),
            _ => None,
        }
    }

    pub fn numero(&self, nombre: &str) -> Option<f64> {
        match self.campo(nombre)? {
            Json::Numero(n) => Some(*n),
            _ => None,
        }
    }

    pub fn lista(&self) -> &[Json] {
        match self {
            Json::Lista(v) => v,
            _ => &[],
        }
    }
}

struct Lector<'a> {
    b: &'a [u8],
    i: usize,
}

impl Lector<'_> {
    fn blancos(&mut self) {
        while self.b.get(self.i).is_some_and(|c| c.is_ascii_whitespace()) {
            self.i += 1;
        }
    }

    /// Salta blancos y consume `c` si es lo que sigue.
    fn sigue(&mut self, c: u8) -> bool {
        self.blancos();
        let es = self.b.get(self.i) == Some(&c);
        self.i += usize::from(es);
        es
    }

    fn palabra(&mut self, p: &str, valor: Option<bool>) -> Option<Json> {
        self.b[self.i..].starts_with(p.as_bytes()).then(|| {
            self.i += p.len();
            Json::Otro(valor)
        })
    }

    fn valor(&mut self, hondo: u32) -> Option<Json> {
        if hondo > HONDO {
            return None;
        }
        self.blancos();
        match *self.b.get(self.i)? {
            b'"' => self.cadena().map(Json::Texto),
            b'[' => {
                self.i += 1;
                let mut v = Vec::new();
                if self.sigue(b']') {
                    return Some(Json::Lista(v));
                }
                loop {
                    v.push(self.valor(hondo + 1)?);
                    if self.sigue(b']') {
                        return Some(Json::Lista(v));
                    }
                    self.sigue(b',').then_some(())?;
                }
            }
            b'{' => {
                self.i += 1;
                let mut v = Vec::new();
                if self.sigue(b'}') {
                    return Some(Json::Objeto(v));
                }
                loop {
                    self.blancos();
                    let nombre = self.cadena()?;
                    self.sigue(b':').then_some(())?;
                    v.push((nombre, self.valor(hondo + 1)?));
                    if self.sigue(b'}') {
                        return Some(Json::Objeto(v));
                    }
                    self.sigue(b',').then_some(())?;
                }
            }
            b't' => self.palabra("true", Some(true)),
            b'f' => self.palabra("false", Some(false)),
            b'n' => self.palabra("null", None),
            _ => {
                let desde = self.i;
                while self.b.get(self.i).is_some_and(|c| b"+-.eE0123456789".contains(c)) {
                    self.i += 1;
                }
                std::str::from_utf8(&self.b[desde..self.i]).ok()?.parse().ok().map(Json::Numero)
            }
        }
    }

    fn cadena(&mut self) -> Option<String> {
        (self.b.get(self.i) == Some(&b'"')).then_some(())?;
        self.i += 1;
        let mut v = Vec::new();
        loop {
            let c = *self.b.get(self.i)?;
            self.i += 1;
            match c {
                b'"' => return String::from_utf8(v).ok(),
                b'\\' => {
                    let c = *self.b.get(self.i)?;
                    self.i += 1;
                    let letra = match c {
                        b'n' => '\n',
                        b't' => '\t',
                        b'r' => '\r',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'u' => self.unicode()?,
                        b'"' | b'\\' | b'/' => c as char,
                        _ => return None,
                    };
                    v.extend_from_slice(letra.encode_utf8(&mut [0; 4]).as_bytes());
                }
                _ => v.push(c),
            }
        }
    }

    fn cuatro(&mut self) -> Option<u32> {
        let t = std::str::from_utf8(self.b.get(self.i..self.i + 4)?).ok()?;
        self.i += 4;
        u32::from_str_radix(t, 16).ok()
    }

    /// `\uXXXX`, y los pares de los caracteres que no entran en uno (los emoji del changelog).
    fn unicode(&mut self) -> Option<char> {
        let a = self.cuatro()?;
        if !(0xd800..0xdc00).contains(&a) {
            return Some(char::from_u32(a).unwrap_or('\u{fffd}'));
        }
        if !self.b[self.i..].starts_with(b"\\u") {
            return Some('\u{fffd}');
        }
        self.i += 2;
        let b = self.cuatro()?;
        let junto = 0x1_0000 + ((a - 0xd800) << 10) + (b.wrapping_sub(0xdc00) & 0x3ff);
        Some(char::from_u32(junto).unwrap_or('\u{fffd}'))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_lo_que_manda_github() {
        let j = Json::leer(
            r#" [ {"a":"x\n\"\u00f1\ud83c\udfae\/","n":-1.5e2,"v":[],"o":{},"t":true,"z":null} ] "#,
        )
        .unwrap();
        let o = &j.lista()[0];
        assert_eq!(o.texto("a"), Some("x\n\"ñ🎮/"));
        assert_eq!(o.numero("n"), Some(-150.0));
        assert_eq!(o.campo("t"), Some(&Json::Otro(Some(true))));
        assert_eq!(o.campo("z"), Some(&Json::Otro(None)));
        assert_eq!(o.campo("falta"), None);
    }

    #[test]
    fn lo_roto_no_se_lee_ni_se_cuelga() {
        for t in ["", "[", "[1", "[1,]", "{\"a\"}", "{\"a\":1", "\"a", "\"\\u12", "\"\\ud800\\u1\"", "tru", "1 2", "-"] {
            assert_eq!(Json::leer(t), None, "{t}");
        }
        assert_eq!(Json::leer(&"[".repeat(100_000)), None);
    }
}
