//! `NVSW_INFORME=1` (medición, no comportamiento del juego): un renglón en `perf.txt` por ventana de
//! cuadros que junta la placa, repartida por tipo de dibujo, con el procesador, y dice quién frena.
//! La idea de mirar las dos cosas en el mismo cuadro es de Eule.
//!
//! Lo de acá es sólo cuenta y texto; las marcas de la GPU las pone `tiempos.rs`, en la consola. Las
//! marcas van después de cada dibujo y también cuestan: sirve para comparar partes, no para medir FPS.

mod tabla;

/// El tipo de trabajo de la placa. La ropa usa los mismos shaders que el mundo: `Piel` es sólo piel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Clase {
    Mundo,
    Piel,
    Vegetacion,
    Lejania,
    Agua,
    Cielo,
    Humo,
    Pantalla,
    Menus,
    /// Las pasadas propias del port (con nombre, pero no del juego).
    Port,
    /// Un shader que no está en los paquetes: de un mod, o sin fragmento.
    Otros,
    Copias,
    Computo,
}

const CLASES: usize = Clase::Computo as usize + 1;
const NOMBRES: [&str; CLASES] = [
    "mundo",
    "piel",
    "vegetacion",
    "lejania",
    "agua",
    "cielo",
    "humo y luces",
    "efectos de pantalla",
    "menus",
    "port",
    "otros",
    "copias",
    "computo",
];

/// La clase de un módulo por su nombre: `ps:` y la huella del bytecode (lo pone `d3d9-wgpu`).
pub fn clase(nombre: Option<&str>) -> Clase {
    let Some(nombre) = nombre else {
        return Clase::Otros;
    };
    let Some(huella) = nombre.strip_prefix("ps:") else {
        return Clase::Port;
    };
    let Ok(huella) = u64::from_str_radix(huella, 16) else {
        return Clase::Otros;
    };
    tabla::TABLA.iter().find(|(_, v)| v.binary_search(&huella).is_ok()).map_or(Clase::Otros, |(c, _)| *c)
}

/// Lo que hizo la placa desde el último renglón.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Placa {
    ns: [u64; CLASES],
    dibujos: [u64; CLASES],
    /// De la primera a la última marca de cada envío, sumado.
    pub total: u64,
    /// El envío más largo.
    pub peor: u64,
    pub envios: u64,
}

impl Placa {
    pub const fn nueva() -> Self {
        Self { ns: [0; CLASES], dibujos: [0; CLASES], total: 0, peor: 0, envios: 0 }
    }

    pub fn sumar(&mut self, c: Clase, ns: u64, dibujos: u64) {
        self.ns[c as usize] += ns;
        self.dibujos[c as usize] += dibujos;
    }

    pub fn envio(&mut self, ns: u64) {
        self.total += ns;
        self.peor = self.peor.max(ns);
        self.envios += 1;
    }
}

/// El procesador en la misma ventana, en ms por cuadro.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Procesador {
    /// Lo que duró el cuadro.
    pub cuadro: f64,
    /// El hilo del juego, sin lo que esperó al de dibujo.
    pub juego: f64,
    /// Lo que de verdad corrió el hilo de dibujo; `None` en la primera ventana.
    pub dibujo: Option<f64>,
}

/// Con un cuadro de hasta esto, llega a 30.
const META: f64 = 34.0;
/// Quien ocupa esta parte del cuadro es quien lo frena.
const LLENO: f64 = 0.85;

/// Quién frena el cuadro.
pub fn veredicto(placa: f64, p: &Procesador) -> &'static str {
    if p.cuadro <= META {
        return "llega a 30";
    }
    let lleno = |ms: f64| ms >= p.cuadro * LLENO;
    let dibujo = p.dibujo.unwrap_or(0.0);
    match (lleno(placa), lleno(p.juego.max(dibujo))) {
        (true, true) => "parejo: placa y procesador",
        (true, false) => "frena la placa",
        (false, true) if p.juego >= dibujo => "frena el procesador (juego)",
        (false, true) => "frena el procesador (dibujo)",
        (false, false) => "ninguno lleno: esperas entre hilos",
    }
}

/// El renglón, en ms por cuadro, con las clases de mayor a menor.
pub fn linea(g: &Placa, p: &Procesador, cuadros: f64) -> String {
    let ms = |ns: u64| ns as f64 / 1e6 / cuadros.max(1.0);
    let dibujo = p.dibujo.map_or("sin dato".to_owned(), |d| format!("{d:.1}"));
    let cabeza = format!("  informe: cuadro {:.1}, juego {:.1}, dibujo {dibujo}", p.cuadro, p.juego);
    if g.envios == 0 {
        return format!("{cabeza}, placa sin dato\n");
    }
    let mut orden: Vec<usize> = (0..CLASES).filter(|&i| g.ns[i] > 0).collect();
    orden.sort_by_key(|&i| std::cmp::Reverse(g.ns[i]));
    let mut partes: Vec<String> = orden
        .iter()
        .map(|&i| {
            let n = g.dibujos[i] as f64 / cuadros.max(1.0);
            let n = if g.dibujos[i] > 0 { format!(" ({n:.0})") } else { String::new() };
            format!("{} {:.1}{n}", NOMBRES[i], ms(g.ns[i]))
        })
        .collect();
    // Abrir pasadas y lo que no es de ningún dibujo.
    let resto = g.total.saturating_sub(g.ns.iter().sum());
    if resto > 0 {
        partes.push(format!("resto {:.1}", ms(resto)));
    }
    format!(
        "{cabeza}, placa {:.1} (peor envio {:.1}) => {}; placa por tipo, ms (dibujos): {}\n",
        ms(g.total),
        g.peor as f64 / 1e6,
        veredicto(ms(g.total), p),
        partes.join(", ")
    )
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn p(cuadro: f64, juego: f64, dibujo: Option<f64>) -> Procesador {
        Procesador { cuadro, juego, dibujo }
    }

    #[test]
    fn la_tabla_esta_en_orden_y_sin_repetidos() {
        let mut vistas = std::collections::HashSet::new();
        for (_, v) in tabla::TABLA {
            assert!(v.windows(2).all(|w| w[0] < w[1]));
            assert!(v.iter().all(|h| vistas.insert(*h)));
        }
        assert!(vistas.len() > 1000);
    }

    #[test]
    fn la_clase_sale_del_nombre() {
        for (c, v) in tabla::TABLA {
            assert_eq!(clase(Some(&format!("ps:{:016x}", v[0]))), *c);
        }
        assert_eq!(clase(Some("ps:0000000000000001")), Clase::Otros);
        assert_eq!(clase(Some("ps:no")), Clase::Otros);
        assert_eq!(clase(Some("escalado")), Clase::Port);
        assert_eq!(clase(None), Clase::Otros);
    }

    #[test]
    fn dice_quien_frena() {
        assert_eq!(veredicto(33.0, &p(33.3, 33.0, None)), "llega a 30");
        assert_eq!(veredicto(46.0, &p(50.0, 20.0, Some(25.0))), "frena la placa");
        assert_eq!(veredicto(20.0, &p(50.0, 48.0, Some(25.0))), "frena el procesador (juego)");
        assert_eq!(veredicto(20.0, &p(50.0, 20.0, Some(49.0))), "frena el procesador (dibujo)");
        assert_eq!(veredicto(45.0, &p(50.0, 20.0, Some(49.0))), "parejo: placa y procesador");
        assert_eq!(veredicto(20.0, &p(50.0, 20.0, None)), "ninguno lleno: esperas entre hilos");
    }

    #[test]
    fn el_renglon_ordena_y_suma() {
        let mut g = Placa::nueva();
        g.sumar(Clase::Mundo, 20_000_000, 400);
        g.sumar(Clase::Humo, 60_000_000, 10);
        g.sumar(Clase::Copias, 2_000_000, 0);
        g.envio(50_000_000);
        g.envio(40_000_000);
        assert_eq!(
            linea(&g, &p(50.0, 20.0, Some(25.0)), 2.0),
            "  informe: cuadro 50.0, juego 20.0, dibujo 25.0, placa 45.0 (peor envio 50.0) => frena la placa; \
             placa por tipo, ms (dibujos): humo y luces 30.0 (5), mundo 10.0 (200), copias 1.0, resto 4.0\n"
        );
    }

    #[test]
    fn sin_placa_lo_dice() {
        let l = linea(&Placa::nueva(), &p(50.0, 20.0, None), 120.0);
        assert_eq!(l, "  informe: cuadro 50.0, juego 20.0, dibujo sin dato, placa sin dato\n");
    }
}
