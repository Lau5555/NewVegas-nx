use super::*;
use std::cell::RefCell;
use std::path::PathBuf;

/// Una carpeta de prueba que se borra sola.
pub struct Carpeta(PathBuf);

impl Carpeta {
    pub fn nueva(nombre: &str) -> Carpeta {
        let dir = std::env::temp_dir().join(format!("actualizador-{}-{nombre}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Carpeta(dir)
    }

    pub fn rutas(&self, nro: &str) -> Rutas {
        Rutas::de(self.0.join(nro).to_str().unwrap()).unwrap()
    }
}

impl Drop for Carpeta {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `CANCELAR` es de todos: de a una las pruebas que bajan.
static TURNO: Mutex<()> = Mutex::new(());

fn nro(bytes: usize) -> Vec<u8> {
    let mut v: Vec<u8> = (0..bytes).map(|i| (i * 7) as u8).collect();
    v[0x10..0x14].copy_from_slice(b"NRO0");
    v
}

fn publicada(datos: &[u8]) -> Publicacion {
    let mut h = Sha256::new();
    h.update(datos);
    Publicacion { version: 281, url: "u".into(), bytes: datos.len() as u64, sha256: h.hex(), notas: String::new() }
}

/// Baja `datos` como si fueran `p`; `fin` es cómo termina la red. Devuelve el resultado, las
/// etapas y lo que quedó en el lugar del NRO.
fn correr(nombre: &str, p: &Publicacion, datos: &[u8], fin: Result<(), Falla>) -> (Result<(), Falla>, Vec<Etapa>, String) {
    let _turno = TURNO.lock().unwrap_or_else(PoisonError::into_inner);
    CANCELAR.store(false, Ordering::Relaxed);
    let c = Carpeta::nueva(nombre);
    let r = c.rutas("nv.nro");
    std::fs::write(&r.nro, "vieja").unwrap();
    let etapas = RefCell::new(Vec::new());
    let hecho = poner(
        p,
        &r,
        &mut |url, recibir, _| {
            assert_eq!(url, "u");
            match datos.chunks(1000).all(|t| recibir(t)) {
                true => fin,
                false => Err(Falla::SinRed),
            }
        },
        &|e| etapas.borrow_mut().push(e),
    );
    assert!(!r.nuevo.exists(), "no queda nada a medias");
    assert_eq!(r.anterior.exists(), hecho.is_ok());
    let queda = std::fs::read(&r.nro).unwrap();
    let queda = if queda == datos { "nueva".into() } else { String::from_utf8_lossy(&queda).into_owned() };
    (hecho, etapas.into_inner(), queda)
}

#[test]
fn baja_comprueba_y_cambia() {
    let datos = nro(1_300_000);
    let (hecho, etapas, queda) = correr("bien", &publicada(&datos), &datos, Ok(()));
    assert_eq!((hecho, queda.as_str()), (Ok(()), "nueva"));
    assert_eq!(etapas.len(), 101, "un aviso por cada por ciento y uno al comprobar");
    assert_eq!(etapas[99..], [Etapa::Bajando(100), Etapa::Comprobando]);
}

#[test]
fn lo_que_no_es_lo_publicado_no_entra() {
    let datos = nro(5000);
    let buena = publicada(&datos);
    let mut tocados = datos.clone();
    tocados[4000] ^= 1;
    let sin_marca = vec![7u8; 5000];
    let larga = nro(5001);
    let casos: [(&str, &Publicacion, &[u8]); 4] = [
        ("tocada", &buena, &tocados),
        ("corta", &buena, &datos[..4999]),
        ("larga", &buena, &larga),
        ("marca", &publicada(&sin_marca), &sin_marca),
    ];
    for (nombre, p, datos) in casos {
        let (hecho, _, queda) = correr(nombre, p, datos, Ok(()));
        assert_eq!((hecho, queda.as_str()), (Err(Falla::Danada), "vieja"), "{nombre}");
    }
}

#[test]
fn si_se_corta_la_red_queda_la_que_estaba() {
    let datos = nro(5000);
    let (hecho, _, queda) = correr("corte", &publicada(&datos), &datos[..2000], Err(Falla::SinRed));
    assert_eq!((hecho, queda.as_str()), (Err(Falla::SinRed), "vieja"));
}

#[test]
fn si_no_entra_en_la_tarjeta_no_baja_nada() {
    let mut p = publicada(&nro(100));
    // Más de lo que admite cualquier sistema de archivos.
    p.bytes = u64::MAX;
    let (hecho, etapas, queda) = correr("lugar", &p, &[], Ok(()));
    assert_eq!((hecho, queda.as_str()), (Err(Falla::SinEspacio), "vieja"));
    assert!(etapas.is_empty());
}

#[test]
fn cancelar_corta_en_el_trozo_siguiente() {
    let _turno = TURNO.lock().unwrap_or_else(PoisonError::into_inner);
    CANCELAR.store(false, Ordering::Relaxed);
    let datos = nro(100_000);
    let c = Carpeta::nueva("cancela");
    let mut trozos = 0;
    let hecho = guardar(
        &publicada(&datos),
        &c.rutas("nv.nro").nuevo,
        &mut |_, recibir, _| {
            for t in datos.chunks(1000) {
                trozos += 1;
                if trozos == 3 {
                    cancelar();
                }
                if !recibir(t) {
                    return Err(Falla::SinRed);
                }
            }
            Ok(())
        },
        &|_| {},
    );
    assert_eq!((hecho, trozos), (Err(Falla::SinRed), 3));
    CANCELAR.store(false, Ordering::Relaxed);
}

#[test]
fn una_lista_sin_fin_se_corta() {
    let _turno = TURNO.lock().unwrap_or_else(PoisonError::into_inner);
    let trozo = vec![b'['; 1 << 20];
    let mut n = 0;
    let r = preguntar(280, &mut |url, recibir, _| {
        assert_eq!(url, LISTA);
        while recibir(&trozo) {
            n += 1;
        }
        Err(Falla::SinRed)
    });
    assert_eq!((r, n), (Err(Falla::SinRed), 4));
}

/// Contra GitHub de verdad, con el curl de la PC (`ACTUALIZADOR_CURL_PC`).
#[cfg(con_curl)]
#[test]
#[ignore = "usa la red"]
fn de_verdad() {
    let _turno = TURNO.lock().unwrap_or_else(PoisonError::into_inner);
    CANCELAR.store(false, Ordering::Relaxed);
    assert_eq!(preguntar(100_000, &mut red::traer).unwrap().0, None);
    let p = preguntar(270, &mut red::traer).unwrap().0.expect("la b279 está publicada");
    println!("b{} {} B", p.version, p.bytes);
    for l in novedades(&p.notas, 38, 60) {
        println!("|{l}");
    }
    let c = Carpeta::nueva("verdad");
    let r = c.rutas("nv.nro");
    std::fs::write(&r.nro, "vieja").unwrap();
    assert_eq!(poner(&p, &r, &mut red::traer, &|_| {}), Ok(()));
    assert_eq!(std::fs::metadata(&r.nro).unwrap().len(), p.bytes);
    // Un certificado vencido, una dirección sin cifrar y una dirección que no existe.
    for (url, espera) in [
        ("https://expired.badssl.com/", Falla::SinRed),
        ("http://github.com/", Falla::SinRed),
        ("https://github.com/Lau5555/NewVegas-nx/releases/download/switch-b1/x", Falla::GitHub(404)),
    ] {
        assert_eq!(red::traer(url, &mut |_| true, &|| true), Err(espera), "{url}");
    }
}
