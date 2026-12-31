//! Un maestro del juego con los textos de otro idioma.
//!
//! Los maestros de cada idioma no son iguales en todo lo demás: el de español de New Vegas usa para
//! textos del menú 568 números que en el de inglés son objetos puestos en el mundo. Cambiar un
//! maestro por otro le mueve cosas a una partida. Acá se copia el original y se le cambian sólo los
//! textos, registro por registro (mismo número y mismo tipo).
//!
//! Los textos del menú (`GMST`) van por nombre, y los que el original no tiene, porque los lleva el
//! ejecutable, se agregan con números que nadie usa.
//!
//! Se lee y se escribe de corrido: en la consola no hay lugar para un maestro entero en memoria.

use esm::inflate::zlib_decompress;
use std::collections::HashMap;
use std::io::{self, Read, Seek, SeekFrom, Write};

const CABECERA: usize = 24;
const COMPRIMIDO: u32 = 0x4_0000;
const VENTANA: usize = 1 << 20;
/// Los números de los `GMST` agregados empiezan acá; los maestros del juego no llegan a 0x200000.
const NUMEROS: u32 = 0x00f0_0000;

type Tag = [u8; 4];

#[derive(Debug)]
pub enum Error {
    Archivo(io::Error),
    /// El archivo no tiene la forma de un maestro.
    Forma(&'static str),
    Cancelado,
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Error {
        Error::Archivo(e)
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Archivo(e) => write!(f, "{e}"),
            Error::Forma(que) => write!(f, "no es un maestro que se pueda leer: {que}"),
            Error::Cancelado => write!(f, "cancelado"),
        }
    }
}

type Resultado<T> = Result<T, Error>;

/// Lo que se cambió.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Cuenta {
    pub registros: u32,
    pub agregados: u32,
    /// Con otra cantidad de textos: quedan como en el original.
    pub distintos: u32,
}

/// Si el subregistro `sub` de un registro `tipo` es un texto que se ve.
fn es_texto(tipo: &Tag, sub: &Tag) -> bool {
    match sub {
        b"FULL" => tipo != b"ALOC",
        b"DESC" => true,
        b"XATO" => matches!(tipo, b"REFR" | b"ACHR" | b"ACRE" | b"ACTI" | b"TACT" | b"PGRE"),
        b"NAM1" => tipo == b"INFO",
        b"RNAM" => matches!(tipo, b"INFO" | b"TERM"),
        b"TDUM" => tipo == b"DIAL",
        b"ITXT" => matches!(tipo, b"TERM" | b"MESG"),
        b"TNAM" => tipo == b"NOTE",
        b"NNAM" | b"CNAM" => tipo == b"QUST",
        b"ONAM" | b"QNAM" => tipo == b"AMMO",
        b"ANAM" => tipo == b"AVIF",
        b"BPTN" => tipo == b"BPTD",
        b"MNAM" | b"FNAM" => tipo == b"FACT",
        b"RDMP" => tipo == b"REGN",
        _ => false,
    }
}

/// Los registros que nunca llevan texto y son muchos o muy grandes.
fn sin_textos(tipo: &Tag) -> bool {
    matches!(tipo, b"LAND" | b"NAVM" | b"NAVI" | b"PGRD" | b"SCPT" | b"PACK" | b"IDLE" | b"STAT" | b"SOUN" | b"TES4")
}

/// Termina en cero. Una nota de voz lleva en `TNAM` un número de cuatro bytes, que casi nunca lo hace
/// con todo lo demás imprimible.
fn parece_texto(d: &[u8]) -> bool {
    match d {
        [] => true,
        [antes @ .., 0] => antes.iter().all(|&b| b >= 0x20 || matches!(b, 9 | 10 | 13)),
        _ => false,
    }
}

fn u32_en(d: &[u8], en: usize) -> u32 {
    d.get(en..en + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn tag_en(d: &[u8], en: usize) -> Tag {
    d.get(en..en + 4).map_or([0; 4], |b| [b[0], b[1], b[2], b[3]])
}

/// Un archivo leído por unas pocas ventanas: el otro idioma no trae todo en el mismo orden, y con una
/// sola se volvía a leer casi dos veces.
struct Entrada<R> {
    r: R,
    largo: u64,
    /// Desde dónde y qué; primero la usada último.
    ventanas: Vec<(u64, Vec<u8>)>,
}

const VENTANAS: usize = 4;

impl<R: Read + Seek> Entrada<R> {
    fn nueva(mut r: R) -> io::Result<Entrada<R>> {
        let largo = r.seek(SeekFrom::End(0))?;
        Ok(Entrada { r, largo, ventanas: Vec::new() })
    }

    fn ver(&mut self, en: u64, n: usize) -> Resultado<&[u8]> {
        let fin = en.checked_add(n as u64).filter(|&f| f <= self.largo).ok_or(Error::Forma("está cortado"))?;
        let esta = |(desde, v): &(u64, Vec<u8>)| en >= *desde && fin <= desde + v.len() as u64;
        match self.ventanas.iter().position(esta) {
            Some(0) => {}
            Some(i) => self.ventanas[..=i].rotate_right(1),
            None => {
                let mut v = if self.ventanas.len() == VENTANAS {
                    self.ventanas.pop().map_or_else(Vec::new, |(_, v)| v)
                } else {
                    Vec::new()
                };
                let desde = en - en % (VENTANA as u64 / 8);
                let cuanto = ((fin - desde).max(VENTANA as u64)).min(self.largo - desde);
                v.resize(cuanto as usize, 0);
                self.r.seek(SeekFrom::Start(desde))?;
                self.r.read_exact(&mut v)?;
                self.ventanas.insert(0, (desde, v));
            }
        }
        let (desde, v) = &self.ventanas[0];
        let i = (en - desde) as usize;
        Ok(&v[i..i + n])
    }

    fn cabecera(&mut self, en: u64) -> Resultado<[u8; CABECERA]> {
        let mut c = [0; CABECERA];
        c.copy_from_slice(self.ver(en, CABECERA)?);
        Ok(c)
    }

    /// Los subregistros de un registro, ya sin comprimir.
    fn datos(&mut self, en: u64, cabecera: &[u8; CABECERA]) -> Resultado<Vec<u8>> {
        let d = self.ver(en + CABECERA as u64, u32_en(cabecera, 4) as usize)?;
        if u32_en(cabecera, 8) & COMPRIMIDO == 0 {
            return Ok(d.to_vec());
        }
        let resto = d.get(4..).ok_or(Error::Forma("un registro comprimido vacío"))?;
        // El tamaño lo dice el archivo: con uno roto no se piden gigas.
        let tamano = (u32_en(d, 0) as usize).min(64 << 20);
        zlib_decompress(resto, Some(tamano)).map_err(|_| Error::Forma("un registro comprimido roto"))
    }
}

/// Lo que se escribe, con los últimos megas a mano: los tamaños de los grupos se corrigen al
/// terminarlos y casi siempre están ahí.
struct Salida<W> {
    w: W,
    desde: u64,
    v: Vec<u8>,
    despues: Vec<(u64, Vec<u8>)>,
}

const SALIDA: usize = 4 << 20;

impl<W: Write + Seek> Salida<W> {
    fn donde(&self) -> u64 {
        self.desde + self.v.len() as u64
    }

    fn poner(&mut self, d: &[u8]) -> io::Result<()> {
        self.v.extend_from_slice(d);
        if self.v.len() >= 2 * SALIDA {
            self.w.write_all(&self.v[..SALIDA])?;
            self.v.drain(..SALIDA);
            self.desde += SALIDA as u64;
        }
        Ok(())
    }

    fn corregir(&mut self, en: u64, d: &[u8]) {
        match en.checked_sub(self.desde) {
            Some(i) => self.v[i as usize..i as usize + d.len()].copy_from_slice(d),
            None => self.despues.push((en, d.to_vec())),
        }
    }

    fn terminar(mut self) -> io::Result<()> {
        self.w.write_all(&self.v)?;
        self.despues.sort_by_key(|c| c.0);
        // Uno puede haber quedado a caballo de lo ya escrito: se escribe entero igual.
        for (en, d) in &self.despues {
            self.w.seek(SeekFrom::Start(*en))?;
            self.w.write_all(d)?;
        }
        self.w.flush()
    }
}

/// Los subregistros: nombre y tramo dentro de `d`.
fn partir(d: &[u8]) -> Resultado<Vec<(Tag, std::ops::Range<usize>)>> {
    let mut partes = Vec::new();
    let (mut p, mut grande) = (0, None);
    while p < d.len() {
        if p + 6 > d.len() {
            return Err(Error::Forma("un subregistro cortado"));
        }
        let tag = tag_en(d, p);
        let corto = usize::from(u16::from_le_bytes([d[p + 4], d[p + 5]]));
        p += 6;
        let largo = grande.take().unwrap_or(corto);
        let fin = p.checked_add(largo).filter(|&f| f <= d.len()).ok_or(Error::Forma("un subregistro cortado"))?;
        if &tag == b"XXXX" {
            grande = Some(u32_en(d, p) as usize);
        } else {
            partes.push((tag, p..fin));
        }
        p = fin;
    }
    Ok(partes)
}

fn subregistro(a: &mut Vec<u8>, tag: &Tag, d: &[u8]) {
    let corto = u16::try_from(d.len()).unwrap_or(0);
    if d.len() > usize::from(u16::MAX) {
        a.extend(b"XXXX\x04\x00");
        a.extend((d.len() as u32).to_le_bytes());
    }
    a.extend(tag);
    a.extend(corto.to_le_bytes());
    a.extend(d);
}

/// `suyo` con los textos de `otro`; `None` si queda igual. El segundo dato: si algún texto quedó como
/// estaba por no haber la misma cantidad.
fn con_textos(tipo: &Tag, suyo: &[u8], otro: &[u8]) -> Resultado<(Option<Vec<u8>>, bool)> {
    let (a, b) = (partir(suyo)?, partir(otro)?);
    let mut por_tag: HashMap<Tag, Vec<&[u8]>> = HashMap::new();
    for (tag, r) in b {
        if es_texto(tipo, &tag) {
            por_tag.entry(tag).or_default().push(&otro[r]);
        }
    }
    let mut distinto = false;
    let mut cuantos: HashMap<Tag, usize> = HashMap::new();
    for (tag, _) in &a {
        *cuantos.entry(*tag).or_default() += 1;
    }
    por_tag.retain(|tag, textos| {
        let igual = cuantos.get(tag) == Some(&textos.len());
        distinto |= !igual;
        igual
    });
    let mut vistos: HashMap<Tag, usize> = HashMap::new();
    let mut nuevo = Vec::with_capacity(suyo.len() + 64);
    let mut cambio = false;
    for (tag, r) in a {
        let mut d = &suyo[r];
        if let Some(textos) = por_tag.get(&tag) {
            let i = vistos.entry(tag).or_default();
            let t = textos[*i];
            *i += 1;
            if t != d && parece_texto(t) && parece_texto(d) {
                d = t;
                cambio = true;
            }
        }
        subregistro(&mut nuevo, &tag, d);
    }
    Ok((cambio.then_some(nuevo), distinto))
}

/// El nombre y el valor de un `GMST` de texto.
fn ajuste(d: &[u8]) -> Resultado<Option<(Vec<u8>, Vec<u8>)>> {
    let (mut nombre, mut valor) = (None, None);
    for (tag, r) in partir(d)? {
        match &tag {
            b"EDID" => nombre = Some(d[r].to_ascii_lowercase()),
            b"DATA" => valor = Some(d[r].to_vec()),
            _ => {}
        }
    }
    Ok(nombre.zip(valor).filter(|(n, v)| n.first() == Some(&b's') && parece_texto(v)))
}

struct Ajuste {
    /// El registro del otro idioma, para copiarlo si falta en el original.
    datos: Vec<u8>,
    valor: Vec<u8>,
    usado: bool,
}

/// Los registros con texto del otro idioma: (número, tipo) → dónde está. Los `GMST`, por nombre.
struct Indice {
    donde: Vec<(u32, Tag, u32)>,
    ajustes: HashMap<Vec<u8>, Ajuste>,
}

fn indice<R: Read + Seek>(otro: &mut Entrada<R>, avisar: &mut dyn FnMut(u64) -> bool) -> Resultado<Indice> {
    let mut i = Indice { donde: Vec::new(), ajustes: HashMap::new() };
    let mut en = 0;
    let mut aviso = 0;
    while en < otro.largo {
        if en >= aviso {
            aviso = en + VENTANA as u64;
            if !avisar(en) {
                return Err(Error::Cancelado);
            }
        }
        let c = otro.cabecera(en)?;
        let tipo = tag_en(&c, 0);
        if &tipo == b"GRUP" {
            // Un grupo principal de los que no llevan texto se saltea entero.
            let salta = u32_en(&c, 12) == 0 && sin_textos(&tag_en(&c, 8));
            en += if salta { u64::from(u32_en(&c, 4)).max(CABECERA as u64) } else { CABECERA as u64 };
            continue;
        }
        if &tipo == b"GMST" {
            let datos = otro.datos(en, &c)?;
            if let Some((nombre, valor)) = ajuste(&datos)? {
                i.ajustes.insert(nombre, Ajuste { datos, valor, usado: false });
            }
        } else if !sin_textos(&tipo) {
            let donde = u32::try_from(en).map_err(|_| Error::Forma("más de 4 GB"))?;
            i.donde.push((u32_en(&c, 12), tipo, donde));
        }
        en += CABECERA as u64 + u64::from(u32_en(&c, 4));
    }
    if en != otro.largo {
        return Err(Error::Forma("está cortado"));
    }
    i.donde.sort_unstable();
    Ok(i)
}

/// La tabla de celdas (`OFST`) de un mundo: dónde quedó escrita y qué decía.
struct Tabla {
    mundo: (u64, u64),
    en: u64,
    celdas: Vec<u32>,
    /// Dónde estaba y dónde quedó cada celda, desde el registro del mundo.
    movidas: HashMap<u32, u32>,
}

impl Tabla {
    fn poner<W: Write + Seek>(self, sale: &mut Salida<W>) -> Resultado<()> {
        let mut d = Vec::with_capacity(self.celdas.len() * 4);
        for celda in &self.celdas {
            let nueva = match celda {
                0 => 0,
                c => *self.movidas.get(c).ok_or(Error::Forma("una celda que no está"))?,
            };
            d.extend(nueva.to_le_bytes());
        }
        sale.corregir(self.en, &d);
        Ok(())
    }
}

/// Dónde está la tabla de celdas en los datos de un `WRLD`.
fn tabla_de_celdas(d: &[u8]) -> Resultado<Option<std::ops::Range<usize>>> {
    Ok(partir(d)?.into_iter().find(|(t, r)| t == b"OFST" && !r.is_empty()).map(|(_, r)| r))
}

/// Escribe en `sale` el maestro `original` con los textos de `otro`. `avisar` recibe lo hecho y el
/// total, en bytes; con `false` se corta.
pub fn combinar<A: Read + Seek, B: Read + Seek, W: Write + Seek>(
    original: A,
    otro: B,
    sale: W,
    mut avisar: impl FnMut(u64, u64) -> bool,
) -> Resultado<Cuenta> {
    let mut original = Entrada::nueva(original)?;
    let mut otro = Entrada::nueva(otro)?;
    // Leer el otro para el índice; después, los dos de corrido y escribir.
    let (primero, total) = (otro.largo, otro.largo + 3 * original.largo);
    let mut indice = indice(&mut otro, &mut |hecho| avisar(hecho, total))?;
    let mut sale = Salida { w: sale, desde: 0, v: Vec::with_capacity(2 * SALIDA), despues: Vec::new() };
    let mut cuenta = Cuenta::default();
    // Los grupos abiertos: dónde quedó cada uno, dónde termina en el original y si es el de `GMST`.
    let mut grupos: Vec<(u64, u64, bool)> = Vec::new();
    let mut tabla: Option<Tabla> = None;
    let mut maestros = 0u32;
    // Dónde quedó la cantidad de registros que dice la cabecera, y cuántos decía.
    let mut cantidad: Option<(u64, u32)> = None;
    let (mut en, mut aviso) = (0u64, 0u64);
    loop {
        while let Some(&(donde, fin, de_ajustes)) = grupos.last() {
            if en < fin {
                break;
            }
            if en > fin {
                return Err(Error::Forma("un grupo que no cierra"));
            }
            if de_ajustes {
                let faltan = &mut indice.ajustes;
                let mut nombres: Vec<Vec<u8>> =
                    faltan.iter().filter(|(_, a)| !a.usado).map(|(n, _)| n.clone()).collect();
                nombres.sort_unstable();
                for (n, nombre) in (0u32..).zip(nombres) {
                    let datos = &faltan[&nombre].datos;
                    let mut c = [0u8; CABECERA];
                    c[..4].copy_from_slice(b"GMST");
                    c[4..8].copy_from_slice(&(datos.len() as u32).to_le_bytes());
                    c[12..16].copy_from_slice(&(maestros << 24 | (NUMEROS + n)).to_le_bytes());
                    c[20..22].copy_from_slice(&15u16.to_le_bytes());
                    sale.poner(&c)?;
                    sale.poner(datos)?;
                    cuenta.agregados += 1;
                }
            }
            let largo = u32::try_from(sale.donde() - donde).map_err(|_| Error::Forma("más de 4 GB"))?;
            sale.corregir(donde + 4, &largo.to_le_bytes());
            grupos.pop();
        }
        if en >= original.largo {
            break;
        }
        if en >= aviso {
            aviso = en + VENTANA as u64;
            if !avisar(primero + 3 * en, total) {
                return Err(Error::Cancelado);
            }
        }
        let mut c = original.cabecera(en)?;
        let tipo = tag_en(&c, 0);
        let largo = u32_en(&c, 4);
        if &tipo == b"GRUP" {
            if largo < CABECERA as u32 {
                return Err(Error::Forma("un grupo más chico que su cabecera"));
            }
            if u32_en(&c, 12) == 0 {
                if let Some(t) = tabla.take() {
                    t.poner(&mut sale)?;
                }
            }
            let de_ajustes = u32_en(&c, 12) == 0 && &tag_en(&c, 8) == b"GMST";
            grupos.push((sale.donde(), en + u64::from(largo), de_ajustes));
            sale.poner(&c)?;
            en += CABECERA as u64;
            continue;
        }
        let sigue = en + CABECERA as u64 + u64::from(largo);
        let numero = u32_en(&c, 12);
        if &tipo == b"TES4" {
            let d = original.datos(en, &c)?;
            let partes = partir(&d)?;
            maestros = partes.iter().filter(|(t, _)| t == b"MAST").count() as u32;
            cantidad = partes.iter().find(|(t, r)| t == b"HEDR" && r.len() >= 8).map(|(_, r)| {
                (sale.donde() + (CABECERA + r.start + 4) as u64, u32_en(&d, r.start + 4))
            });
        }
        let mut nuevo = None;
        if &tipo == b"GMST" {
            let d = original.datos(en, &c)?;
            if let Some((nombre, valor)) = ajuste(&d)? {
                if let Some(a) = indice.ajustes.get_mut(&nombre) {
                    a.usado = true;
                    if a.valor != valor {
                        let mut v = Vec::new();
                        for (tag, r) in partir(&d)? {
                            subregistro(&mut v, &tag, if &tag == b"DATA" { &a.valor } else { &d[r] });
                        }
                        nuevo = Some(v);
                    }
                }
            }
        } else if !sin_textos(&tipo) {
            let clave = (numero, tipo);
            let i = indice.donde.partition_point(|x| (x.0, x.1) < clave);
            if let Some(&(.., suyo)) = indice.donde.get(i).filter(|x| (x.0, x.1) == clave) {
                let suya = otro.cabecera(suyo.into())?;
                let iguales = u32_en(&suya, 4) == largo && {
                    let b = otro.ver(u64::from(suyo) + CABECERA as u64, largo as usize)?;
                    original.ver(en + CABECERA as u64, largo as usize)? == b
                };
                if !iguales {
                    let a = original.datos(en, &c)?;
                    let b = otro.datos(suyo.into(), &suya)?;
                    let (con, distinto) = con_textos(&tipo, &a, &b)?;
                    nuevo = con;
                    cuenta.distintos += u32::from(distinto);
                }
            }
        }
        let donde = sale.donde();
        if &tipo == b"WRLD" {
            if let Some(t) = tabla.take() {
                t.poner(&mut sale)?;
            }
            let datos = match &nuevo {
                Some(d) => d.clone(),
                None => original.datos(en, &c)?,
            };
            if let Some(r) = tabla_de_celdas(&datos)? {
                let celdas = datos[r.clone()].chunks_exact(4).map(|b| u32_en(b, 0)).collect();
                let en_sale = donde + (CABECERA + r.start) as u64;
                tabla = Some(Tabla { mundo: (en, donde), en: en_sale, celdas, movidas: HashMap::new() });
                // La tabla se escribe en su lugar: este registro no puede ir comprimido.
                nuevo = Some(datos);
            }
        } else if &tipo == b"CELL" {
            if let Some(t) = &mut tabla {
                t.movidas.insert((en - t.mundo.0) as u32, (donde - t.mundo.1) as u32);
            }
        }
        match nuevo {
            Some(d) => {
                let largo = u32::try_from(d.len()).map_err(|_| Error::Forma("más de 4 GB"))?;
                let banderas = u32_en(&c, 8) & !COMPRIMIDO;
                c[4..8].copy_from_slice(&largo.to_le_bytes());
                c[8..12].copy_from_slice(&banderas.to_le_bytes());
                sale.poner(&c)?;
                sale.poner(&d)?;
                cuenta.registros += 1;
            }
            None => {
                sale.poner(&c)?;
                sale.poner(original.ver(en + CABECERA as u64, largo as usize)?)?;
            }
        }
        en = sigue;
    }
    if let Some(t) = tabla.take() {
        t.poner(&mut sale)?;
    }
    if let Some((donde, decia)) = cantidad {
        sale.corregir(donde, &decia.saturating_add(cuenta.agregados).to_le_bytes());
    }
    sale.terminar()?;
    Ok(cuenta)
}
