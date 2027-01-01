//! El tamaño de las listas del menú según lo que dicen.
//!
//! El XML del juego les da un ancho fijo, y el fondo de las páginas de opciones ocupa la pantalla de arriba
//! abajo. Acá se mide el texto con la letra del juego y se ajustan el ancho, el lugar de las flechas y el
//! fondo. Los archivos del juego no se tocan.

use super::idioma::{LISTA_SETTINGS, TILE_DEL_MENU};
use super::*;

const FUENTES: u32 = 0x005b_d5b0;
const MEDIR: u32 = 0x00a1_b020;
const TILE_GET_STRING: u32 = 0x00a0_11f0;

const X: u32 = 0xfa1;
const Y: u32 = 0xfa2;
const ALTO: u32 = 0xfb0;
const ANCHO: u32 = 0xfb1;
const USER_4: u32 = 0x1008;

/// De la opción con valor: cuántos y sus textos.
const CANTIDAD: u32 = 0x20;
const VALORES: u32 = 0x28;

const TILE_PRINCIPAL: u32 = 0x28;
const TILE_SETTINGS: u32 = 0x2c;
const TILE_OPCIONES: u32 = 0x30;

/// Lo que mide una fila si no lo dice (`_item_height`).
const FILA: f32 = 48.0;
/// Donde empieza el texto en las filas simples y en las que tienen valor.
const SANGRIA: f32 = 20.0;
const SANGRIA_CON_VALOR: f32 = 10.0;
/// El valor está corrido del centro de la página.
const CORRIDO: f32 = 10.0;
const FLECHA: f32 = 13.0;
/// Lo que mide cada posición de una barra.
const PASO_DE_BARRA: f32 = 8.0;
const HUECO: f32 = 24.0;
/// Entre el valor y su flecha.
const AIRE: f32 = 14.0;
/// Entre el centro de un botón y el borde derecho de la fila, y la mitad de su ícono.
const BOTON: f32 = 80.0;
const MEDIO_ICONO: f32 = 32.0;
/// Entre una lista y el texto de la de al lado. El fondo sale 50 para cada lado.
const ENTRE_LISTAS: f32 = 40.0;
const ENTRE_FONDO: f32 = 70.0;
/// Lo que sale el fondo arriba y abajo de las filas.
const BORDE: f32 = 40.0;
const MINIMO_OPCIONES: f32 = 260.0;
const ORILLA: f32 = 60.0;

pub(super) struct Medidas {
    /// La página medida.
    firma: u64,
    /// El `y` y el alto que el fondo trae del XML.
    fondo: Option<[i32; 2]>,
    /// El alto que la lista de opciones trae del XML.
    alto_opciones: Option<f32>,
    fijas: Vec<Fija>,
    /// Las de la página abierta.
    de_pagina: Vec<Fija>,
}

/// Un número que el menú tiene que conservar aunque el juego lo recalcule.
type Fija = (u32, u32, i32);

impl Medidas {
    pub(super) const fn nuevo() -> Medidas {
        Medidas {
            firma: 0,
            fondo: None,
            alto_opciones: None,
            fijas: Vec::new(),
            de_pagina: Vec::new(),
        }
    }
}

/// Después de crear el menú: «Settings» muestra todas sus filas y las dos listas miden lo que su texto.
pub fn acomodar_menu(e: &mut Engine, menu: u32) {
    con_estado(|s| s.acomodar_menu(e, menu));
}

/// Después de `DoIdle` y de lo que cambie las filas.
pub fn cuadro_medidas(e: &mut Engine) {
    con_estado(|s| s.cuadro_medidas(e));
}

fn numero(e: &mut Engine, tile: u32, rasgo: u32) -> f32 {
    e.call(TILE_GET_FLOAT, &args![tile, rasgo]).f32()
}

fn poner(e: &mut Engine, (tile, rasgo, valor): Fija) {
    if numero(e, tile, rasgo) as i32 != valor {
        set_int(e, tile, rasgo, valor);
    }
}

fn hijo(e: &mut Engine, tile: u32, nombre: &str) -> u32 {
    con_texto(e, nombre.as_bytes(), |e, nombre| e.call(TILE_HIJO, &args![tile, nombre]).u32())
}

fn ancho_de(e: &mut Engine, texto: u32) -> f32 {
    if texto == 0 || e.mem.u8(texto) == 0 {
        return 0.0;
    }
    e.with_stack(12, |e, salida| {
        let fuentes = e.call(FUENTES, &args![]).u32();
        // El quinto es el ancho máximo: pasado eso corta el renglón y mide sólo el pedazo más largo.
        e.call(MEDIR, &args![fuentes, salida, texto, LETRA_LISTA, f32::MAX, 0u32]);
        e.mem.f32(salida.addr())
    })
}

fn texto_de(e: &mut Engine, tile: u32, rasgo: u32) -> u32 {
    e.call(TILE_GET_STRING, &args![tile, rasgo]).u32()
}

/// Los tiles de una lista, con la opción de cada uno.
fn filas(e: &Engine, lista: u32) -> Vec<(u32, u32)> {
    let mut todas = Vec::new();
    let mut nodo = lista + 4;
    while nodo != 0 && todas.len() < 512 {
        let item = e.mem.u32(nodo);
        if item != 0 {
            todas.push((e.mem.u32(item), e.mem.u32(item + 4)));
        }
        nodo = e.mem.u32(nodo + 4);
    }
    todas.retain(|f| f.0 != 0);
    todas
}

fn alto_de(e: &mut Engine, filas: &[(u32, u32)]) -> f32 {
    let altos = filas.iter().map(|f| Some(numero(e, f.0, ALTO)).filter(|&a| a > 0.0).unwrap_or(FILA));
    altos.sum()
}

/// El alto de las filas que entran enteras: la última no sale cortada.
fn alto_entero(e: &mut Engine, filas: &[(u32, u32)], alto: f32) -> f32 {
    let mut suma = 0.0;
    for &fila in filas {
        let con_esta = suma + alto_de(e, &[fila]);
        if con_esta > alto {
            break;
        }
        suma = con_esta;
    }
    if suma > 0.0 { suma } else { alto }
}

/// Lo que una lista le saca a sus filas: la barra de desplazamiento y el borde.
fn sobra(e: &mut Engine, lista: u32, fila: u32) -> f32 {
    (numero(e, lista, ANCHO) - numero(e, fila, ANCHO)).clamp(0.0, 80.0)
}

fn mas_largo(e: &mut Engine, filas: &[(u32, u32)]) -> f32 {
    let mut largo = 0.0f32;
    for f in filas {
        let texto = texto_de(e, f.0, STRING);
        largo = largo.max(ancho_de(e, texto));
    }
    largo
}

/// Lo que ocupa cada fila de una página, para ponerles a todas el mismo ancho.
#[derive(Default)]
struct Pagina {
    nombre: f32,
    /// Medio valor, sin la flecha.
    valor: f32,
    /// Media barra, sin la flecha.
    barra: f32,
    /// El ancho de las filas sin valor.
    simple: f32,
    con_flechas: Vec<u32>,
}

impl Pagina {
    fn medir(e: &mut Engine, filas: &[(u32, u32)]) -> Pagina {
        let mut p = Pagina::default();
        for &(tile, opcion) in filas {
            let texto = texto_de(e, tile, STRING);
            let nombre = ancho_de(e, texto);
            if opcion != 0 && hijo(e, tile, "lb_toggle_value") != 0 {
                p.nombre = p.nombre.max(nombre);
                for i in 0..e.mem.u32(opcion + CANTIDAD).min(256) {
                    let valor = e.mem.u32(e.mem.u32(opcion + VALORES) + 4 * i);
                    p.valor = p.valor.max(ancho_de(e, valor) / 2.0 + AIRE);
                }
                p.con_flechas.push(tile);
            } else if hijo(e, tile, "lb_meter_hotrect") != 0 {
                p.nombre = p.nombre.max(nombre);
                p.barra = p.barra.max(numero(e, tile, USER_3) * PASO_DE_BARRA / 2.0 + 10.0);
            } else {
                let boton = match numero(e, tile, USER_0) as i32 {
                    1 => {
                        let texto = texto_de(e, tile, USER_1);
                        HUECO + BOTON + (ancho_de(e, texto) / 2.0).max(MEDIO_ICONO)
                    }
                    2 => HUECO + BOTON + MEDIO_ICONO,
                    _ => SANGRIA,
                };
                p.simple = p.simple.max(SANGRIA + nombre + boton);
            }
        }
        p
    }

    fn con_valor(&self) -> bool {
        !self.con_flechas.is_empty() || self.barra > 0.0
    }

    /// El `_center_x` del menú.
    fn centro(&self) -> f32 {
        let izquierda = (self.valor - CORRIDO).max(self.barra) + FLECHA;
        (SANGRIA_CON_VALOR + self.nombre + HUECO + izquierda).ceil()
    }

    fn ancho(&self) -> f32 {
        let derecha = (self.valor + CORRIDO).max(self.barra) + FLECHA + CORRIDO;
        let con_valor = if self.con_valor() { self.centro() + derecha } else { 0.0 };
        con_valor.max(self.simple).ceil()
    }
}

/// Distinta si cambió alguna fila de la página.
fn firma(e: &mut Engine, filas: &[(u32, u32)]) -> u64 {
    let mut n = 0xcbf2_9ce4_8422_2325u64;
    for &(tile, opcion) in filas {
        for dato in [tile, opcion, texto_de(e, tile, STRING)] {
            n = (n ^ u64::from(dato)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    n.max(1)
}

impl Estado {
    fn acomodar_menu(&mut self, e: &mut Engine, menu: u32) {
        self.medidas = Medidas::nuevo();
        let [principal, settings] = [TILE_PRINCIPAL, TILE_SETTINGS].map(|t| e.mem.u32(menu + t));
        if principal == 0 || settings == 0 {
            return;
        }
        let del_menu = filas(e, menu + LISTA_PRINCIPAL);
        let de_settings = filas(e, menu + LISTA_SETTINGS);
        let mut fijas = Vec::new();
        // El juego fija el alto con la primera fila, cuando todavía no sabe cuántas van a ser.
        let alto = alto_de(e, &de_settings) as i32;
        if alto > numero(e, settings, ALTO) as i32 {
            fijas.push((settings, ALTO, alto));
        }
        let [largo, largo_settings] = [&del_menu, &de_settings].map(|f| mas_largo(e, f));
        if largo > 0.0 && largo_settings > 0.0 {
            // La lista de partidas se apoya en el borde izquierdo de la principal: se queda donde está.
            let tile = e.mem.u32(menu + TILE_DEL_MENU);
            let partidas = if tile == 0 { 0 } else { hijo(e, tile, "saveload_container") };
            if partidas != 0 {
                fijas.push((partidas, X, numero(e, partidas, X) as i32));
            }
            let derecha = numero(e, principal, X) + numero(e, principal, ANCHO);
            let ancho = (largo + 2.0 * SANGRIA + sobra(e, principal, del_menu[0].0)).ceil();
            fijas.push((principal, ANCHO, ancho as i32));
            fijas.push((principal, X, (derecha - ancho) as i32));
            let ancho_settings =
                (largo_settings + 2.0 * SANGRIA + sobra(e, settings, de_settings[0].0)).ceil();
            fijas.push((settings, ANCHO, ancho_settings as i32));
            fijas.push((settings, X, (derecha - ancho - ENTRE_LISTAS / 2.0 - ancho_settings) as i32));
        }
        for &f in &fijas {
            poner(e, f);
        }
        self.medidas.fijas = fijas;
    }

    fn cuadro_medidas(&mut self, e: &mut Engine) {
        let menu = e.global::<u32>(START_MENU);
        if menu == 0 || self.medidas.fijas.is_empty() {
            return;
        }
        for &f in &self.medidas.fijas {
            poner(e, f);
        }
        let opciones = e.mem.u32(menu + TILE_OPCIONES);
        let abierta = opciones != 0 && numero(e, opciones, VISIBLE) != 0.0;
        let todas = if abierta { filas(e, menu + LISTA_OPCIONES) } else { Vec::new() };
        if todas.is_empty() {
            self.soltar_pagina(e);
            return;
        }
        let firma = firma(e, &todas);
        if firma != self.medidas.firma {
            self.medidas.firma = firma;
            self.medir_pagina(e, menu, opciones, &todas);
        }
        for &f in &self.medidas.de_pagina {
            poner(e, f);
        }
    }

    /// El fondo es también el de la lista de partidas: vuelve a como estaba.
    fn soltar_pagina(&mut self, e: &mut Engine) {
        if std::mem::take(&mut self.medidas.firma) == 0 {
            return;
        }
        self.medidas.de_pagina.clear();
        let menu = e.global::<u32>(START_MENU);
        let fondo = fondo(e, menu);
        if let Some([y, alto]) = self.medidas.fondo.filter(|_| fondo != 0) {
            poner(e, (fondo, Y, y));
            poner(e, (fondo, ALTO, alto));
        }
    }

    fn medir_pagina(&mut self, e: &mut Engine, menu: u32, opciones: u32, todas: &[(u32, u32)]) {
        let pagina = Pagina::medir(e, todas);
        let mut fijas = Vec::new();
        let tile = e.mem.u32(menu + TILE_DEL_MENU);
        if pagina.con_valor() && tile != 0 {
            let rasgo = self.rasgo(e, "_center_x");
            fijas.push((tile, rasgo, pagina.centro() as i32));
            fijas.extend(pagina.con_flechas.iter().map(|&t| (t, USER_4, pagina.valor.ceil() as i32)));
        }
        // Hasta donde empieza el texto de «Settings», que sigue a la vista.
        let settings = e.mem.u32(menu + TILE_SETTINGS);
        let borde = numero(e, settings, X) + SANGRIA - ENTRE_FONDO;
        let libre = (borde - ORILLA).max(MINIMO_OPCIONES);
        let ancho = (pagina.ancho() + sobra(e, opciones, todas[0].0)).clamp(MINIMO_OPCIONES, libre);
        fijas.push((opciones, ANCHO, ancho as i32));
        fijas.push((opciones, X, (borde - ancho).max(ORILLA) as i32));
        let alto_xml = numero(e, opciones, ALTO);
        let alto_xml = *self.medidas.alto_opciones.get_or_insert(alto_xml);
        let alto = alto_entero(e, todas, alto_xml);
        let desplaza = alto_de(e, todas) > alto_xml;
        fijas.push((opciones, ALTO, if desplaza { alto } else { alto_xml } as i32));
        let fondo = fondo(e, menu);
        if fondo != 0 {
            let suyo = [numero(e, fondo, Y) as i32, numero(e, fondo, ALTO) as i32];
            self.medidas.fondo.get_or_insert(suyo);
            fijas.push((fondo, Y, (numero(e, opciones, Y) - BORDE) as i32));
            fijas.push((fondo, ALTO, (alto + 2.0 * BORDE) as i32));
        }
        self.medidas.de_pagina = fijas;
    }
}

fn fondo(e: &mut Engine, menu: u32) -> u32 {
    let tile = e.mem.u32(menu + TILE_DEL_MENU);
    if tile == 0 { 0 } else { hijo(e, tile, "container_background") }
}

#[cfg(test)]
#[path = "pruebas_medidas.rs"]
mod pruebas;
