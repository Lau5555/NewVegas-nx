use super::*;
use std::io::Cursor;

fn sub(tag: &[u8; 4], d: &[u8]) -> Vec<u8> {
    let mut v = tag.to_vec();
    v.extend((d.len() as u16).to_le_bytes());
    v.extend(d);
    v
}

fn registro(tipo: &[u8; 4], numero: u32, partes: &[Vec<u8>]) -> Vec<u8> {
    let d = partes.concat();
    let mut v = tipo.to_vec();
    v.extend((d.len() as u32).to_le_bytes());
    v.extend([0; 4]);
    v.extend(numero.to_le_bytes());
    v.extend([0; 8]);
    v.extend(d);
    v
}

fn grupo(etiqueta: &[u8; 4], tipo: u32, partes: &[Vec<u8>]) -> Vec<u8> {
    let d = partes.concat();
    let mut v = b"GRUP".to_vec();
    v.extend((d.len() as u32 + 24).to_le_bytes());
    v.extend(etiqueta);
    v.extend(tipo.to_le_bytes());
    v.extend([0; 8]);
    v.extend(d);
    v
}

/// Un maestro chico: textos del menú, un arma, un mundo con su tabla de celdas y diálogos.
fn maestro(ajustes: &[(&str, &str)], arma: &str, celda: &str, dicho: &str) -> Vec<u8> {
    let z = |t: &str| [t.as_bytes(), &[0]].concat();
    let ajustes: Vec<_> = (0x100..)
        .zip(ajustes)
        .map(|(n, (e, t))| registro(b"GMST", n, &[sub(b"EDID", &z(e)), sub(b"DATA", &z(t))]))
        .collect();
    let mut hedr = 1.34f32.to_le_bytes().to_vec();
    hedr.extend(10u32.to_le_bytes());
    hedr.extend([0; 4]);
    let celdas = [
        registro(b"CELL", 0x301, &[sub(b"FULL", &z(celda))]),
        registro(b"CELL", 0x302, &[sub(b"DATA", &[1])]),
    ];
    let largo_mundo = 24 + 6 + 12;
    let primera = largo_mundo + 24;
    let tabla = [primera, 0, primera + celdas[0].len() as u32].map(u32::to_le_bytes).concat();
    let mundo = [registro(b"WRLD", 0x300, &[sub(b"OFST", &tabla)]), grupo(&[0, 3, 0, 0], 1, &celdas)];
    [
        registro(b"TES4", 0, &[sub(b"HEDR", &hedr)]),
        grupo(b"GMST", 0, &ajustes),
        grupo(b"WEAP", 0, &[registro(b"WEAP", 0x200, &[sub(b"EDID", &z("Arma")), sub(b"FULL", &z(arma)), sub(b"DATA", &[7; 9])])]),
        grupo(b"WRLD", 0, &mundo),
        grupo(b"DIAL", 0, &[registro(b"INFO", 0x400, &[sub(b"NAM1", &z(dicho))])]),
    ]
    .concat()
}

fn combinar(a: &[u8], b: &[u8]) -> (Vec<u8>, textos::Cuenta) {
    let mut sale = Cursor::new(Vec::new());
    let c = textos::combinar(Cursor::new(a), Cursor::new(b), &mut sale, |_, _| true).unwrap();
    (sale.into_inner(), c)
}

#[test]
fn quedan_los_datos_de_uno_y_los_textos_del_otro() {
    let a = maestro(&[("sHola", "Hello"), ("sSolo", "Only")], "Gun", "Town", "Hi");
    let b = maestro(&[("sNuevo", "Nuevo"), ("SHOLA", "Hola")], "Pistola larga", "Pueblo grande", "Buenas");
    let (sale, cuenta) = combinar(&a, &b);
    // Lo mismo que escribirlo a mano: los tamaños de los grupos y la tabla de celdas incluidos.
    let mut espera = maestro(&[("sHola", "Hola"), ("sSolo", "Only"), ("sNuevo", "Nuevo")], "Pistola larga", "Pueblo grande", "Buenas");
    let en = |v: &[u8], que: &[u8]| v.windows(que.len()).position(|w| w == que).unwrap();
    let nuevo = en(&espera, b"sNuevo") - 30;
    espera[nuevo + 12..nuevo + 16].copy_from_slice(&0x00f0_0000u32.to_le_bytes());
    espera[nuevo + 20] = 15;
    let hedr = en(&espera, b"HEDR") + 10;
    espera[hedr] = 11;
    assert_eq!(sale, espera);
    assert_eq!((cuenta.agregados, cuenta.distintos), (1, 0));
}

#[test]
fn con_el_mismo_idioma_no_cambia_nada() {
    let a = maestro(&[("sHola", "Hello")], "Gun", "Town", "Hi");
    assert_eq!(combinar(&a, &a).0, a);
}

#[test]
fn uno_roto_o_cancelado_es_un_error() {
    let a = maestro(&[("sHola", "Hello")], "Gun", "Town", "Hi");
    for corte in [10, 30, 100, a.len() - 1] {
        let sale = Cursor::new(Vec::new());
        assert!(textos::combinar(Cursor::new(&a[..corte]), Cursor::new(&a), sale, |_, _| true).is_err());
        let sale = Cursor::new(Vec::new());
        assert!(textos::combinar(Cursor::new(&a), Cursor::new(&a[..corte]), sale, |_, _| true).is_err());
    }
    let r = textos::combinar(Cursor::new(&a), Cursor::new(&a), Cursor::new(Vec::new()), |_, _| false);
    assert!(matches!(r, Err(textos::Error::Cancelado)));
}

struct Carpeta(PathBuf);

impl Carpeta {
    fn nueva(nombre: &str) -> Carpeta {
        let c = std::env::temp_dir().join(format!("idiomas-{nombre}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&c);
        std::fs::create_dir_all(c.join("Data")).unwrap();
        Carpeta(c)
    }
    fn poner(&self, ruta: &str, d: &[u8]) {
        let r = self.0.join(ruta);
        std::fs::create_dir_all(r.parent().unwrap()).unwrap();
        std::fs::write(r, d).unwrap();
    }
    fn leer(&self) -> Idiomas {
        Idiomas::leer(&self.0.join("Data"))
    }
    /// La ruta de uno de `Data` como la pide el juego.
    fn pedida(&self, nombre: &str) -> Vec<u8> {
        [b"z:", &mods_carpeta::donde(&self.0.join("Data"))[..], b"\\", nombre.as_bytes()].concat()
    }
}

impl Drop for Carpeta {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const INGLES: &str = "The man and the dog: what have you with this and that of the ";
const ESPANOL: &str = "Los perros y las casas, pero el camino por eso es muy para esto ";

fn con_dos_idiomas(nombre: &str) -> Carpeta {
    let c = Carpeta::nueva(nombre);
    c.poner("Data/FalloutNV.esm", &maestro(&[], "Gun", "Town", &INGLES.repeat(40)));
    c.poner("Data/Fallout - Voices1.bsa", b"en");
    c.poner("Data/Fallout - Meshes.bsa", b"en");
    c.poner("Data/Video/Intro.bik", b"en");
    c.poner("idiomas/uno/Data/falloutnv.esm", &maestro(&[], "Pistola", "Pueblo", &ESPANOL.repeat(40)));
    c.poner("idiomas/uno/Data/Fallout - Voices1.bsa", b"es!");
    c.poner("idiomas/uno/Data/Fallout - Meshes.bsa", b"es!");
    c.poner("idiomas/uno/Data/video/intro.bik", b"es!");
    c.poner("idiomas/solo voces/fallout - voices1.bsa", b"fr!!");
    c.poner("idiomas/vacia/leeme.txt", b"nada");
    c
}

#[test]
fn se_ofrecen_los_que_estan() {
    let c = con_dos_idiomas("ofrecer");
    let i = c.leer();
    let nombres = |cual| -> Vec<String> { i.lugares(cual).iter().map(|&n| i.todos[n].nombre.clone()).collect() };
    assert_eq!(nombres(Cual::Textos), ["English", "Español"]);
    assert_eq!(nombres(Cual::Voces), ["English", "solo voces", "Español"]);
    let otros = [Lengua::Frances, Lengua::Italiano, Lengua::Aleman];
    assert_eq!((i.faltan(Cual::Textos), i.faltan(Cual::Voces)), (otros.to_vec(), otros.to_vec()));
    assert_eq!(i.en_uso, (0, 0));
    assert!(i.capa.is_none());
}

#[test]
fn voces_de_uno_y_textos_de_otro() {
    let c = con_dos_idiomas("mezcla");
    let i = c.leer();
    let uno = i.todos.iter().position(|i| i.carpeta == "uno").unwrap();
    // Sólo voces: nada que preparar, y lo que no es de voces sigue siendo de `Data`.
    i.elegir(0, uno).unwrap();
    let i = c.leer();
    let capa = i.capa.as_ref().unwrap();
    assert!(!i.faltaba && capa.real(&c.pedida("falloutnv.esm")).is_none());
    assert!(capa.real(&c.pedida("fallout - meshes.bsa")).is_none());
    assert_eq!(std::fs::read(capa.real(&c.pedida("video\\intro.bik")).unwrap()).unwrap(), b"es!");
    let voces = capa.real(&c.pedida("fallout - voices1.bsa")).unwrap();
    let original = c.0.join("Data/Fallout - Voices1.bsa");
    assert_eq!(capa.original(&voces), Some(&original as &Path));
    assert_eq!(capa.servido(&original), Some(&voces as &Path));
    // Textos: hasta que están preparados se usa el original.
    i.elegir(uno, 0).unwrap();
    let i = c.leer();
    assert!(i.faltaba && i.capa.is_none());
    assert!(matches!(i.preparar(uno, |_| false), Err(textos::Error::Cancelado)));
    assert!(c.leer().faltaba);
    i.preparar(uno, |p| p <= 100).unwrap();
    let i = c.leer();
    assert!(!i.faltaba);
    let capa = i.capa.as_ref().unwrap();
    let listo = std::fs::read(capa.real(&c.pedida("falloutnv.esm")).unwrap()).unwrap();
    assert!(listo.windows(7).any(|w| w == b"Pistola"));
    assert!(capa.real(&c.pedida("fallout - voices1.bsa")).is_none());
    // Si el maestro del jugador cambia, lo preparado no sirve más.
    c.poner("Data/FalloutNV.esm", &maestro(&[], "Shotgun", "Town", &INGLES.repeat(40)));
    assert!(c.leer().faltaba);
}

/// Las voces de las expansiones vienen en «… - Main.bsa»; el resto de sus archivos no es de voces.
#[test]
fn las_voces_de_las_expansiones() {
    let c = con_dos_idiomas("expansiones");
    for n in ["DeadMoney - Main.bsa", "DeadMoney - Textures.bsa"] {
        c.poner(&format!("Data/{n}"), b"en");
        c.poner(&format!("idiomas/uno/Data/{n}"), b"es!");
    }
    let i = c.leer();
    let uno = i.todos.iter().position(|i| i.carpeta == "uno").unwrap();
    i.elegir(0, uno).unwrap();
    let i = c.leer();
    let capa = i.capa.as_ref().unwrap();
    assert_eq!(std::fs::read(capa.real(&c.pedida("deadmoney - main.bsa")).unwrap()).unwrap(), b"es!");
    assert!(capa.real(&c.pedida("deadmoney - textures.bsa")).is_none());
}

/// Sin nada en `idiomas` se sabe igual cuál es el del jugador y cuáles faltan.
#[test]
fn los_que_faltan() {
    let c = Carpeta::nueva("faltan");
    c.poner("Data/FalloutNV.esm", &maestro(&[], "Gun", "Town", &INGLES.repeat(40)));
    c.poner("Data/Fallout - Voices1.bsa", b"en");
    let i = c.leer();
    assert_eq!((i.todos.len(), i.todos[0].nombre.as_str()), (1, "English"));
    assert_eq!(i.faltan(Cual::Textos), Lengua::TODAS[1..]);
    c.poner("idiomas/FRANÇAIS/fallout - voices1.bsa", b"fr");
    let i = c.leer();
    assert_eq!(i.faltan(Cual::Textos), Lengua::TODAS[1..]);
    assert!(!i.faltan(Cual::Voces).contains(&Lengua::Frances));
}

#[test]
fn los_archivos_de_un_mod_no_son_voces_del_juego() {
    for n in ["fallout - voices1.bsa", "lonesomeroad - main.bsa", "deadmoney - sounds.bsa", "video\\intro.bik"] {
        assert!(es_de_voces(n), "{n}");
    }
    for n in ["a world of pain - main.bsa", "mod - sounds.bsa", "npc voices.bsa", "fallout - sound.bsa"] {
        assert!(!es_de_voces(n), "{n}");
    }
}

#[test]
fn una_eleccion_que_ya_no_esta_es_el_original() {
    let c = con_dos_idiomas("falta");
    c.poner("idiomas/idioma.txt", b"textos=solo voces\r\nvoces = UNO\r\n");
    let i = c.leer();
    // El que no tiene textos no puede ser el de los textos.
    assert_eq!((i.en_uso.0, i.todos[i.en_uso.1].carpeta.as_str()), (0, "uno"));
}

#[test]
fn uno_que_no_se_reconoce_lleva_el_nombre_de_su_carpeta() {
    let c = con_dos_idiomas("polaco");
    c.poner("idiomas/Polski/FalloutNV.esm", &maestro(&[], "Bron", "Miasto", &"nie jest to co mam ".repeat(90)));
    c.poner("idiomas/viejo/FalloutNV.esm", &maestro(&[], "Gun", "Town", &INGLES.repeat(40)));
    let nombres: Vec<_> = c.leer().todos.into_iter().map(|i| i.nombre).collect();
    assert_eq!(nombres, ["English", "Polski", "solo voces", "Español", "English (viejo)"]);
}
