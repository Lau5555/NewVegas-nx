//! La lista del Pip-Boy entre cuadros. Sólo se conservan identidades para comparar,
//! nunca se desreferencian punteros de un cuadro anterior.
use engine_core::{args, Engine};
use idiomas::Lengua;
use mando_mano::inventario::{self as inv, Fila, Orden, Pedido, Vista};
use std::collections::{HashMap, HashSet};

const MENU: u32 = 0x011d_9ea4;
const ACTUAL: u32 = 0x011d_9ea8;
const JUGADOR: u32 = 0x011d_ea3c;
const LISTA: u32 = 0xb8;
const FILTRAR: u32 = 0x0073_0bb0;
const ORDENAR: u32 = 0x0073_0b80;
const COMPARAR: u32 = 0x0078_24e0;
const LIMPIAR_FICHA: u32 = 0x0078_1b10;
const RESTAURAR: u32 = 0x0078_32e0;
const ELEGIDO: u32 = 0x007a_1910;
const ENTRAR: u32 = 0x0078_0ff0;

#[derive(Default)]
pub struct Inventario {
    menu: u32,
    pagina: u32,
    vista: Vista,
    visibles: HashMap<u32, (usize, Fila)>,
    previa: Option<(usize, Fila)>,
    restaurar: bool,
}

impl Inventario {
    pub fn cerrar(&mut self) {
        if self.menu != 0 {
            inv::activar(false);
            self.restaurar |= self.vista.cambiada();
            self.menu = 0;
            self.vista = Vista::default();
            self.previa = None;
            self.visibles.clear();
        }
    }

    pub fn cuadro(&mut self, e: &mut Engine, teclado: impl FnOnce(&str, &str) -> Result<Option<String>, ()>) {
        let menu = e.mem.u32(MENU);
        if menu == 0 {
            self.cerrar();
            return;
        }
        if !e.call(0x0070_2450, &args![0x3eau32]).bool() {
            // Cambiar de sección del Pip-Boy cierra la búsqueda. Un diálogo de
            // cantidad o reparación sólo suspende la entrada.
            if self.menu != 0
                && (e.call(0x0070_2450, &args![0x3ebu32]).bool() || e.call(0x0070_2450, &args![0x3ffu32]).bool())
            {
                self.cerrar();
            } else if inv::abierto() {
                inv::activar(false);
            }
            return;
        }
        let pip = e.call(0x0070_5990, &[]).u32();
        if pip == 0
            || !e.call(0x0097_4d90, &args![pip]).bool()
            || (e.mem.u32(menu + 0xe8) != 0 && e.call(0x0070_1740, &args![menu + 0xe8]).bool())
        {
            if inv::abierto() {
                inv::activar(false)
            }
            return;
        }
        let abrir = self.menu != menu;
        if abrir {
            self.cerrar();
            self.menu = menu;
        }
        let nueva = inv::cambio();
        let pedido = inv::tomar();
        if !inv::abierto() {
            inv::activar(true)
        }
        if !nueva && !abrir {
            if let Some(&fila) = self.visibles.get(&e.mem.u32(ACTUAL)) {
                self.previa = Some(fila)
            }
            if pedido.is_none() {
                return;
            }
        }
        let es = idiomas::lengua() == Some(Lengua::Espanol);
        let mut error = false;
        let antes = self.vista.orden;
        let cambio = match pedido {
            Some(Pedido::Ordenar) => {
                self.vista.orden = antes.siguiente();
                true
            }
            Some(Pedido::Borrar) => self.vista.buscar(Some(String::new())),
            Some(Pedido::Buscar) => {
                inv::activar(false);
                let respuesta = teclado(
                    if es { "Buscar en el Pip-Boy" } else { "Search Pip-Boy" },
                    &self.vista.texto,
                );
                inv::activar(true);
                error = respuesta.is_err();
                self.vista.buscar(respuesta.ok().flatten())
            }
            None => false,
        };
        if nueva || abrir || cambio {
            let raiz = e.mem.u32(menu + 4);
            let llave = e.mem.u32(0x011d_9eb8);
            let pagina = if e.call(0x00a0_1230, &args![raiz, llave]).bool() {
                5
            } else {
                e.mem.u32(menu + 0x84)
            };
            if pagina > 5 {
                self.cerrar();
                return;
            }
            if pagina != self.pagina {
                self.visibles.clear();
                self.previa = None;
                self.pagina = pagina
            }
            let reordenar = self.restaurar
                || (antes != self.vista.orden && matches!(self.vista.orden, Orden::Normal | Orden::Reciente));
            let aplicar = cambio || self.restaurar || self.vista.cambiada();
            self.restaurar = false;
            self.actualizar(e, aplicar, reordenar);
        }
        if abrir || pedido.is_some() || (nueva && self.vista.cambiada()) {
            inv::avisar(Some(ayuda(es, &self.vista, self.visibles.is_empty(), error)));
        }
    }

    fn actualizar(&mut self, e: &mut Engine, aplicar: bool, original: bool) {
        let lista = self.menu + LISTA;
        let estado = self.menu + 0x88 + self.pagina * 8;
        if aplicar {
            e.call(0x0077_ffd0, &[]);
            e.call(LIMPIAR_FICHA, &args![self.menu]);
            if original {
                e.call(ORDENAR, &args![lista, COMPARAR]);
            }
        }
        let mut filas = leer(e, lista);
        if aplicar {
            let mut ocultos = HashSet::new();
            let texto = inv::normal(&self.vista.texto);
            let orden = self.vista.orden;
            let flag = if matches!(orden, Orden::Peso | Orden::Rendimiento) {
                let jugador = e.mem.u32(JUGADOR);
                e.call(0x004d_1360, &args![jugador]).u8()
            } else {
                0
            };
            for f in &mut filas {
                if f.forma == 0 {
                    if !texto.is_empty() {
                        ocultos.insert(f.dato);
                    }
                    continue;
                }
                if !texto.is_empty() {
                    let nombre = e.call(0x004b_e2d0, &args![f.dato]).u32();
                    if nombre == 0 || !inv::normal(&mando_mano::botin::leido(&e.mem.cstr(nombre))).contains(&texto) {
                        ocultos.insert(f.dato);
                    }
                }
                if matches!(orden, Orden::Peso | Orden::Rendimiento) {
                    // Igual que la ficha, una modificación puede aligerar el arma.
                    f.peso = if e.mem.u8(f.forma + 4) == 0x28 {
                        let mod_peso = e.call(0x004b_da70, &args![f.dato, 4u32]).u8();
                        e.call(0x004b_e380, &args![f.forma, mod_peso]).f32()
                    } else {
                        e.call(0x0048_ebc0, &args![f.forma, flag]).f32()
                    };
                }
                if matches!(orden, Orden::Valor | Orden::Rendimiento) {
                    f.valor = e.call(0x004b_d400, &args![f.dato]).f32();
                }
                if orden == Orden::Reciente {
                    f.reciente = inv::reciente(e.mem.u32(f.forma + 0xc));
                }
            }
            // Lo que no se consiguió en esta partida queda en el orden del juego.
            if !matches!(orden, Orden::Normal | Orden::Reciente) {
                filas.sort_by_key(|f| {
                    self.visibles
                        .get(&f.dato)
                        .filter(|(_, v)| v.forma == f.forma)
                        .map_or(usize::MAX, |(i, _)| *i)
                });
            }
            if orden != Orden::Normal {
                inv::ordenar(&mut filas, orden);
            }
            let filtro = if self.pagina == 5 {
                0x0078_2810u32
            } else {
                0x0078_2620u32
            };
            inv::aplicar(&filas, ocultos, || {
                e.call(FILTRAR, &args![lista, filtro]);
                if orden != Orden::Normal && filas.len() > 1 {
                    e.call(ORDENAR, &args![lista, COMPARAR]);
                }
            });
            // Mismo recorrido y callback de visibilidad que InventoryMenu::UpdateInventoryMenu.
            e.call(0x0073_14c0, &args![lista, 0x0078_0c00u32, -1i32, i32::MAX]);
        }
        filas.retain(|f| e.mem.u8(f.fila + 8) == 0);
        self.visibles.clear();
        self.visibles
            .extend(filas.iter().copied().enumerate().map(|(i, f)| (f.dato, (i, f))));
        let indice = e.mem.i32(estado).max(0) as usize;
        let elegido = self
            .previa
            .and_then(|(i, f)| inv::elegir(&filas, f, i))
            .unwrap_or_else(|| indice.min(filas.len().saturating_sub(1)));
        self.previa = filas.get(elegido).map(|f| (elegido, *f));
        if aplicar {
            let scroll = if elegido == indice && !filas.is_empty() {
                e.mem.i32(estado + 4) as f32
            } else {
                0.
            };
            let fila = if filas.is_empty() { -1. } else { elegido as f32 };
            e.call(RESTAURAR, &args![lista, fila, scroll]);
            // Quedar en la misma fila no avisa al menú: sin esto la ficha y los botones siguen vacíos.
            if let Some(f) = filas.get(elegido).filter(|f| f.dato != 0) {
                if e.mem.u32(ACTUAL) == 0 && e.call(ELEGIDO, &args![lista]).u32() == f.dato {
                    e.call(ENTRAR, &args![self.menu, 0x1di32, 0u32]);
                }
            }
        }
    }
}

fn leer(e: &Engine, lista: u32) -> Vec<Fila> {
    let mut filas = Vec::new();
    let mut nodo = lista + 4;
    while nodo != 0 {
        let fila = e.mem.u32(nodo);
        if fila == 0 {
            break;
        }
        let dato = e.mem.u32(fila + 4);
        let forma = if dato == 0 { 0 } else { e.mem.u32(dato + 8) };
        let extras = if dato == 0 { 0 } else { e.mem.u32(dato) };
        let extra = if extras == 0 { 0 } else { e.mem.u32(extras) };
        filas.push(Fila {
            fila,
            dato,
            forma,
            extra,
            ..Fila::default()
        });
        nodo = e.mem.u32(nodo + 4);
    }
    filas
}

fn ayuda(es: bool, v: &Vista, vacia: bool, error: bool) -> String {
    let nombres = if es {
        ["Normal", "Peso", "Valor", "Valor / peso", "Recientes"]
    } else {
        ["Default", "Weight", "Value", "Value / weight", "Recent"]
    };
    let mut t = format!("\x01{}", nombres[v.orden as usize]);
    if !v.texto.is_empty() {
        // La letra del panel sólo tiene ASCII.
        let texto = inv::normal(&v.texto);
        let visto = texto.chars().take(18).map(|c| if c.is_ascii_graphic() || c == ' ' { c } else { '?' });
        t += &format!("  \"{}\"", visto.collect::<String>());
    }
    if error {
        t += if es {
            "  -  Teclado no disponible"
        } else {
            "  -  Keyboard unavailable"
        };
    } else if vacia {
        t += if es { "  -  Sin resultados" } else { "  -  No results" };
    }
    t += if es {
        "\n L3 / arriba izq.: ordenar   R3 / arriba der.: buscar (mantener: borrar)"
    } else {
        "\n L3 / top left: sort   R3 / top right: search (hold: clear)"
    };
    t
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use engine_core::abi::RetVal;

    fn pulsar(buscar: bool) {
        let mut p = inv::Pulsacion::default();
        p.leer(true, !buscar, buscar, 16.);
        p.leer(true, false, false, 16.);
    }

    #[test]
    fn lista_simulada() {
        let mut e = Engine::new_untyped_for_test();
        e.map(MENU & !0xfff, 0x1000);
        e.map(JUGADOR & !0xfff, 0x1000);
        let menu = e.mem.alloc(0x200);
        e.mem.set_u32(MENU, menu);
        let lista = menu + LISTA;
        let segundo = e.mem.alloc(8);
        e.mem.set_u32(lista + 8, segundo);
        let a = e.mem.alloc(64);
        let b = e.mem.alloc(64);
        e.mem.set_u32(lista + 4, a);
        e.mem.set_u32(segundo, b);
        for (fila, nombre) in [(a, b"Ca\xf1\xf3n".as_slice()), (b, b"Rifle".as_slice())] {
            e.mem.set_u32(fila + 4, fila + 12);
            e.mem.set_u32(fila + 20, fila + 24);
            e.mem.set_cstr(fila + 40, nombre);
        }
        e.mem.set_u32(ACTUAL, a + 12);
        for dir in [0x0070_2450, 0x0070_5990, 0x0097_4d90, 0x004d_1360] {
            e.register_double(dir, |_, _| 1u32.into_ret());
        }
        for dir in [0x0070_1740, 0x00a0_1230, 0x0077_ffd0, LIMPIAR_FICHA, 0x0073_14c0] {
            e.register_double(dir, |_, _| 0u32.into_ret());
        }
        e.register_double(0x004b_e2d0, |_, args| (args[0] + 28).into_ret());
        e.register_double(0x0048_ebc0, move |_, args| {
            if args[0] == a + 24 { 1f32 } else { 3f32 }.into_ret()
        });
        let veces = e.mem.alloc(8);
        e.register_double(FILTRAR, move |e, args| {
            assert_eq!(args, [lista, 0x0078_2620]);
            e.mem.set_u32(veces, e.mem.u32(veces) + 1);
            for f in [a, b] {
                e.mem.set_u8(f + 8, inv::ocultar(f + 12) as u8);
            }
            0u32.into_ret()
        });
        e.register_double(ORDENAR, move |e, args| {
            assert_eq!(args, [lista, COMPARAR]);
            if inv::comparar(a, b) == Some(1) {
                e.mem.set_u32(lista + 4, b);
                e.mem.set_u32(segundo, a);
            }
            0u32.into_ret()
        });
        e.register_double(RESTAURAR, move |e, args| {
            e.mem.set_u32(veces + 4, args[1]);
            0u32.into_ret()
        });
        // Como el juego: limpiar borra el objeto y sólo entrar en la fila llena la ficha.
        e.register_double(LIMPIAR_FICHA, |e, _| {
            e.mem.set_u32(ACTUAL, 0);
            0u32.into_ret()
        });
        e.register_double(ELEGIDO, move |e, _| {
            let quiere = f32::from_bits(e.mem.u32(veces + 4));
            let orden = [e.mem.u32(lista + 4), e.mem.u32(segundo)];
            let mut vistas = orden.iter().filter(|f| e.mem.u8(**f + 8) == 0);
            let dato = if quiere < 0. { None } else { vistas.nth(quiere as usize) };
            dato.map_or(0, |f| f + 12).into_ret()
        });
        e.register_double(ENTRAR, move |e, args| {
            assert_eq!(args, [menu, 0x1d, 0]);
            let dato = e.call(ELEGIDO, &args![lista]).u32();
            e.mem.set_u32(ACTUAL, dato);
            0u32.into_ret()
        });
        let mut i = Inventario::default();
        i.cuadro(&mut e, |_, _| panic!());
        assert_eq!(e.mem.u32(veces), 0);
        pulsar(false);
        i.cuadro(&mut e, |_, _| panic!());
        assert_eq!(e.mem.u32(lista + 4), b);
        assert_eq!(e.mem.u32(veces + 4), 1f32.to_bits());
        assert_eq!(e.mem.u32(ACTUAL), a + 12);
        pulsar(true);
        i.cuadro(&mut e, |_, _| Ok(Some("canon".into())));
        assert_eq!(i.visibles.len(), 1);
        assert!(i.visibles.contains_key(&(a + 12)));
        pulsar(true);
        i.cuadro(&mut e, |_, s| {
            assert_eq!(s, "canon");
            Ok(None)
        });
        i.cuadro(&mut e, |_, _| panic!());
        assert_eq!(e.mem.u32(veces), 2);
        // La actualización del juego volvió a mostrar la segunda fila.
        e.mem.set_u8(b + 8, 0);
        inv::nueva_lista();
        i.cuadro(&mut e, |_, _| panic!());
        assert_eq!(e.mem.u32(veces), 3);
        assert_eq!(e.mem.u8(b + 8), 1);
        assert_eq!(i.previa.unwrap().1.dato, a + 12);
        pulsar(true);
        i.cuadro(&mut e, |_, _| Ok(Some("ausente".into())));
        assert!(i.visibles.is_empty());
        assert_eq!(e.mem.u32(veces + 4), (-1f32).to_bits());
        assert_eq!(e.mem.u32(ACTUAL), 0);
        let raro = Vista { texto: "Cañón日".into(), ..Vista::default() };
        for es in [true, false] {
            let t = ayuda(es, &raro, true, true);
            assert!(t.contains("\"canon?\"") && t[1..].split('\n').all(|l| l.is_ascii() && l.len() <= 80), "{t}");
        }
        assert!(ayuda(true, &i.vista, true, false).contains("Sin resultados"));
        assert!(ayuda(false, &i.vista, true, false).contains("No results"));
        let mut p = inv::Pulsacion::default();
        for _ in 0..12 {
            p.leer(true, false, true, 50.);
        }
        p.leer(true, false, false, 16.);
        i.cuadro(&mut e, |_, _| panic!());
        assert_eq!(i.visibles.len(), 2);
        pulsar(true);
        i.cuadro(&mut e, |_, _| Ok(Some("rifle".into())));
        e.mem.set_u32(MENU, 0);
        i.cuadro(&mut e, |_, _| panic!());
        assert!(!i.vista.cambiada());
        assert!(!inv::abierto());
        assert_eq!(e.mem.u32(a + 4), a + 12);
        assert_eq!(e.mem.u32(b + 4), b + 12);
    }
}
