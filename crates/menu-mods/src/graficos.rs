//! La página «Gráficos» de «Settings»: las opciones del menú rápido (`panel`), con las filas, las
//! flechas y los sonidos de las opciones del juego. Las de nv-rs van al final, en «Avanzadas».
//!
//! Lo que espera un reinicio se ve en rojo, y al volver se avisa. El botón «Defaults» deja cada fila
//! como estaba al abrir. Las filas no entran en el arreglo del juego: así sólo las toca esta página.
//!
//! «Tweaks» ([`jugabilidad`](super::jugabilidad)) es otra página igual, con su [`Panel`].

use super::*;
use idioma::{
    ESPERA, LISTA_SETTINGS, MODO_SETTINGS, OPCION_CON_VALOR_NUEVA, SEPARACION, TILE_DEL_MENU,
};
use idiomas::Lengua;
use mando_mano::comodidad::{puesta, Opcion};

/// Las funciones de la opción y de todos sus renglones. No son del juego: quedan fuera de su imagen.
pub const ABRIR_GRAFICOS: u32 = 0x7ff0_0e10;
pub const CAMBIAR_GRAFICOS: u32 = 0x7ff0_0e20;
pub const ABRIR_JUGABILIDAD: u32 = 0x7ff0_0e30;
pub const CAMBIAR_JUGABILIDAD: u32 = 0x7ff0_0e40;
pub const ABRIR_COMODIDAD: u32 = 0x7ff0_0e50;
pub const CAMBIAR_COMODIDAD: u32 = 0x7ff0_0e60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaginaPropia {
    Graficos,
    Jugabilidad,
    Comodidad,
}

impl PaginaPropia {
    fn abrir(self) -> u32 {
        [ABRIR_GRAFICOS, ABRIR_JUGABILIDAD, ABRIR_COMODIDAD][self as usize]
    }

    fn cambiar(self) -> u32 {
        [CAMBIAR_GRAFICOS, CAMBIAR_JUGABILIDAD, CAMBIAR_COMODIDAD][self as usize]
    }
}

/// Escribe en una fila el valor de su opción y sus flechas.
const MOSTRAR_OPCION: u32 = 0x007d_4ce0;
/// La fila con flechas del juego, `lb_toggle_template`.
pub(super) const PLANTILLA_FLECHAS: u32 = 0x0107_7034;
const CANTIDAD: u32 = 0x20;
/// Los punteros a los textos de los valores.
const VALORES: u32 = 0x28;
/// Lo que separa las flechas, en la fila.
const USER_4: u32 = 0x1008;
/// El rojo de `systemcolor`.
const ROJO: i32 = 2;
/// Cada cuánto se mira si el menú rápido cambió algo.
const REPASO: Duration = Duration::from_millis(250);

/// Una fila de la página.
pub struct Fila {
    pub id: usize,
    /// El título de su grupo; `None` en las avanzadas.
    pub grupo: Option<&'static str>,
    pub texto: &'static str,
    pub valores: Vec<&'static str>,
    /// Qué hace, para mostrar al pie mientras está elegida; vacío, nada.
    pub explica: &'static str,
}

/// Lo que pone el host: leer, cambiar y guardar las opciones.
pub struct Panel {
    pub pagina: PaginaPropia,
    pub disponible: fn() -> bool,
    /// Las filas en orden, en español o en inglés.
    pub filas: fn(bool) -> Vec<Fila>,
    /// El valor de una fila y si espera un reinicio. El que sigue al último es uno propio del INI
    /// ([`Panel::propio`]): vale hasta que se elige otro.
    pub estado: fn(usize) -> (usize, bool),
    /// El texto del valor propio, en español o en inglés.
    pub propio: fn(usize, bool) -> &'static str,
    pub elegir: fn(usize, usize),
    pub guardar: fn() -> Result<(), String>,
    /// Lo que hay al abrir la página, y volver a eso aunque ya se haya guardado.
    pub recordar: fn(),
    pub deshacer: fn() -> Result<(), String>,
    /// En cada cuadro en que se ve la página, en español o en inglés: para lo que se dibuja encima.
    pub a_la_vista: fn(bool),
}

#[derive(Clone, Copy)]
struct Frases {
    opcion: &'static str,
    avanzadas: &'static str,
    deshacer: &'static str,
    reiniciar: &'static str,
    fallo: &'static str,
}

fn frases(pagina: PaginaPropia, lengua: Option<Lengua>) -> Frases {
    let f = *frases_de_graficos(lengua);
    if pagina == PaginaPropia::Graficos {
        return f;
    }
    let fallo = match lengua {
        Some(Lengua::Espanol) => {
            "No se pudieron guardar las opciones. Revisa el espacio libre de la tarjeta SD."
        }
        Some(Lengua::Frances) => {
            "Impossible d'enregistrer les options. Vérifiez l'espace libre de la carte SD."
        }
        Some(Lengua::Italiano) => "Impossibile salvare le opzioni. Controlla lo spazio libero sulla scheda SD.",
        Some(Lengua::Aleman) => {
            "Die Optionen konnten nicht gespeichert werden. Prüfe den freien Platz der SD-Karte."
        }
        _ => "The options could not be saved. Check the free space on the SD card.",
    };
    let opcion = match (pagina, lengua) {
        (PaginaPropia::Comodidad, Some(Lengua::Espanol)) => "Comodidad",
        (PaginaPropia::Comodidad, Some(Lengua::Frances)) => "Confort",
        (PaginaPropia::Comodidad, Some(Lengua::Italiano)) => "Comodità",
        (PaginaPropia::Comodidad, Some(Lengua::Aleman)) => "Komfort",
        (PaginaPropia::Comodidad, _) => "Comfort",
        _ => "Tweaks",
    };
    Frases { opcion, fallo, ..f }
}

fn frases_de_graficos(lengua: Option<Lengua>) -> &'static Frases {
    match lengua {
        Some(Lengua::Espanol) => &Frases {
            opcion: "Gráficos",
            avanzadas: "AVANZADAS",
            deshacer: "Deshacer",
            reiniciar: "Hace falta reiniciar el juego para aplicar los cambios marcados en rojo.",
            fallo: "No se pudieron guardar los gráficos. Revisa el espacio libre de la tarjeta SD.",
        },
        Some(Lengua::Frances) => &Frases {
            opcion: "Graphismes",
            avanzadas: "AVANCÉS",
            deshacer: "Annuler",
            reiniciar: "Redémarrez le jeu pour appliquer les changements affichés en rouge.",
            fallo: "Impossible d'enregistrer les graphismes. Vérifiez l'espace libre de la carte SD.",
        },
        Some(Lengua::Italiano) => &Frases {
            opcion: "Grafica",
            avanzadas: "AVANZATE",
            deshacer: "Annulla",
            reiniciar: "Riavvia il gioco per applicare le modifiche mostrate in rosso.",
            fallo: "Impossibile salvare la grafica. Controlla lo spazio libero sulla scheda SD.",
        },
        Some(Lengua::Aleman) => &Frases {
            opcion: "Grafik",
            avanzadas: "ERWEITERT",
            deshacer: "Rückgängig",
            reiniciar: "Starte das Spiel neu, um die rot markierten Änderungen zu übernehmen.",
            fallo: "Die Grafik konnte nicht gespeichert werden. Prüfe den freien Platz der SD-Karte.",
        },
        _ => &Frases {
            opcion: "Graphics",
            avanzadas: "ADVANCED",
            deshacer: "Undo",
            reiniciar: "Restart the game to apply the changes shown in red.",
            fallo: "The graphics could not be saved. Check the free space on the SD card.",
        },
    }
}

/// Rasgos de un texto: dónde está, su alto y dónde corta el renglón.
const Y: u32 = 0xfa2;
const ALTO: u32 = 0xfb0;
const ANCHO_DEL_TEXTO: u32 = 0xfba;
/// Lo que entra a la izquierda de la lista, lo que `main_version` deja hasta el borde de abajo y el
/// tope de lo que sube.
const ANCHO_DEL_PIE: i32 = 430;
const RENGLON_DEL_PIE: i32 = 31;
const ALTO_DEL_PIE: i32 = 200;

/// Un renglón ya creado: memoria del juego que se vuelve a usar en cada visita.
struct Renglon {
    id: usize,
    opcion: u32,
    texto: &'static str,
    explica: &'static str,
    /// El separador que va antes: su opción y su texto.
    separador: Option<(u32, &'static str)>,
    /// Cuántos valores se eligen con las flechas. El arreglo tiene uno más, para el propio del INI.
    elegibles: usize,
    tile: u32,
    /// Lo que se ve: el valor y si está en rojo.
    dibujado: Option<(usize, bool)>,
    /// Los dos textos de la fila y el color que traían.
    textos: [(u32, i32); 2],
}

/// La explicación que se ve al pie, en `main_version`.
#[derive(Clone, Copy)]
struct Pie {
    texto: &'static str,
    /// Dónde estaba y hasta dónde llegaba el renglón, para dejarlo igual.
    y: i32,
    ancho: i32,
    /// Dónde quedó.
    puesto: i32,
}

pub(super) struct Graficos {
    renglones: Vec<Renglon>,
    /// El menú donde está abierta la página.
    menu: Option<u32>,
    /// Cuándo se movió algo que todavía no se guardó.
    cambio: Option<Instant>,
    /// Lo último no se pudo guardar: se prueba otra vez al salir y al crear otro menú.
    pendiente: bool,
    /// Se movió algo en esta visita.
    toque: bool,
    es: bool,
    repaso: Option<Instant>,
    /// Lo que hay que decir al salir.
    aviso: Option<&'static str>,
    pie: Option<Pie>,
}

impl Graficos {
    pub(super) const fn nuevo() -> Graficos {
        Graficos {
            renglones: Vec::new(),
            menu: None,
            cambio: None,
            pendiente: false,
            toque: false,
            es: false,
            repaso: None,
            aviso: None,
            pie: None,
        }
    }

    /// La página se cerró: lo dibujado es del juego y puede no existir más.
    fn soltar(&mut self) {
        self.menu = None;
        self.pie = None;
        for r in &mut self.renglones {
            r.tile = 0;
            r.dibujado = None;
            r.textos = [(0, 0); 2];
        }
    }
}

/// Antes de crear el menú (`StartMenu::Create`): lo que quedó sin guardar se guarda, y lo dibujado
/// en el otro ya no está.
pub fn antes_de_graficos(p: &Panel) {
    con_estado(|s| {
        s.guardar_graficos(p);
        s.graficos[p.pagina as usize].soltar();
        s.graficos[p.pagina as usize].aviso =
            s.graficos[p.pagina as usize].pendiente.then(|| frases(p.pagina, idiomas::lengua()).fallo);
    });
}

/// Después de `CreateMenuElements`: la página en «Settings», también en la pausa.
pub fn agregar_graficos(e: &mut Engine, p: &Panel) {
    if (p.disponible)() {
        con_estado(|s| {
            s.opcion_nueva(e, frases(p.pagina, idiomas::lengua()).opcion, p.pagina.abrir(), MODO_SETTINGS)
        });
    }
}

/// La opción de la página ([`ABRIR_GRAFICOS`], [`ABRIR_JUGABILIDAD`]).
pub fn abrir_graficos(e: &mut Engine, p: &Panel) {
    con_estado(|s| s.abrir_graficos(e, p, idiomas::lengua()));
}

/// La función de cambio de todos los renglones ([`CAMBIAR_GRAFICOS`], [`CAMBIAR_JUGABILIDAD`]).
pub fn cambiar_graficos(e: &mut Engine, opcion: u32, p: &Panel) {
    con_estado(|s| s.cambiar_graficos(e, opcion, p, Instant::now()));
}

/// Antes de `DoClick`: `true` si el clic era de la página y ya se atendió.
pub fn clic_graficos(e: &mut Engine, menu: u32, codigo: i32, p: &Panel) -> bool {
    con_estado(|s| s.clic_graficos(e, menu, codigo, p, Instant::now()))
}

/// En cada cuadro del menú.
pub fn cuadro_graficos(e: &mut Engine, p: &Panel) {
    con_estado(|s| s.cuadro_graficos(e, p, frases(p.pagina, idiomas::lengua()), Instant::now()));
}

impl Estado {
    fn abrir_graficos(&mut self, e: &mut Engine, p: &Panel, lengua: Option<Lengua>) {
        let menu = e.global::<u32>(START_MENU);
        if menu == 0 {
            return;
        }
        let f = frases(p.pagina, lengua);
        if self.graficos[p.pagina as usize].renglones.is_empty() {
            self.graficos[p.pagina as usize].es = lengua == Some(Lengua::Espanol);
            self.graficos[p.pagina as usize].renglones =
                self.crear_renglones(e, p, f, self.graficos[p.pagina as usize].es);
        }
        (p.recordar)();
        e.call(LISTA_HABILITAR, &args![menu + LISTA_SETTINGS, 0u32]);
        // Modo 0: ninguna opción del juego. Vacía la lista, la habilita y repone «Defaults».
        e.call(LLENAR_OPCIONES, &args![menu, 0u32]);
        let deshacer = e.mem.u32(menu + BOTON_SUBIR);
        if deshacer != 0 {
            let texto = self.texto(e, f.deshacer);
            set_string(e, deshacer, texto);
        }
        let mut renglones = std::mem::take(&mut self.graficos[p.pagina as usize].renglones);
        for r in &mut renglones {
            self.poner_renglon(e, menu, r);
        }
        let tile = e.mem.u32(menu + TILE_DEL_MENU);
        if tile != 0 {
            let centro = e.call(TILE_GET_FLOAT, &args![tile, USER_1]).f32();
            let rasgo = self.rasgo(e, "_center_x");
            set_int(e, tile, rasgo, centro as i32);
        }
        let primera = renglones.iter().map(|r| r.tile).find(|&t| t != 0);
        if let Some(primera) = primera {
            if e.call(MANDO_ACTIVO, &args![]).bool() {
                resaltar(e, menu, primera);
            }
        }
        self.graficos[p.pagina as usize].renglones = renglones;
        self.graficos[p.pagina as usize].menu = Some(menu);
        self.graficos[p.pagina as usize].toque = false;
        self.graficos[p.pagina as usize].aviso = None;
        self.graficos[p.pagina as usize].repaso = None;
        self.mostrar_graficos(e, p, menu);
    }

    fn crear_renglones(&mut self, e: &mut Engine, p: &Panel, f: Frases, es: bool) -> Vec<Renglon> {
        let mut hechos = Vec::new();
        let mut ultimo = None;
        for fila in (p.filas)(es) {
            let grupo = fila.grupo.unwrap_or(f.avanzadas);
            let mut separador = None;
            if ultimo != Some(grupo) {
                ultimo = Some(grupo);
                let bloque = e.call(OPERATOR_NEW, &args![0x10u32]).u32();
                if bloque != 0 {
                    // Una opción de verdad, porque el juego le pregunta el tipo; sin función.
                    let texto = self.texto(e, grupo);
                    e.call(OPCION_NUEVA, &args![bloque, texto, 0u32, 0u32]);
                    separador = Some((bloque, grupo));
                }
            }
            let opcion = e.call(OPERATOR_NEW, &args![0x30u32]).u32();
            if opcion == 0 {
                break;
            }
            let texto = self.texto(e, fila.texto);
            let mut valores: Vec<u32> = fila.valores.iter().map(|v| self.texto(e, v)).collect();
            let elegibles = valores.len();
            // Un valor propio del INI puede volver después («Perfil», «Deshacer»): siempre tiene lugar.
            valores.push(self.texto(e, "-"));
            let cuantos = valores.len() as u32;
            let mut todo = args![opcion, texto, p.pagina.cambiar(), 0u32, 0u32, cuantos, SEPARACION];
            todo.extend_from_slice(&valores);
            e.call(OPCION_CON_VALOR_NUEVA, &todo);
            hechos.push(Renglon {
                id: fila.id,
                opcion,
                texto: fila.texto,
                explica: fila.explica,
                separador,
                elegibles,
                tile: 0,
                dibujado: None,
                textos: [(0, 0); 2],
            });
        }
        hechos
    }

    fn poner_renglon(&mut self, e: &mut Engine, menu: u32, r: &mut Renglon) {
        let lista = menu + LISTA_OPCIONES;
        if let Some((opcion, texto)) = r.separador {
            let texto = self.texto(e, texto);
            let tile = e.call(LISTA_AGREGAR, &args![lista, opcion, texto, 0u32, PLANTILLA_FILA]).u32();
            if tile != 0 {
                // Las flechas del mando saltan las filas deshabilitadas.
                let rasgo = self.rasgo(e, "_enabled");
                set_int(e, tile, rasgo, 0);
            }
        }
        let texto = self.texto(e, r.texto);
        r.tile = e.call(LISTA_AGREGAR, &args![lista, r.opcion, texto, 0u32, PLANTILLA_FLECHAS]).u32();
        r.dibujado = None;
        r.textos = [(0, 0); 2];
        if r.tile == 0 {
            return;
        }
        set_int(e, r.tile, USER_4, SEPARACION as i32);
        let color = self.rasgo(e, "systemcolor");
        let del_valor = self.texto(e, "lb_toggle_value");
        for (texto, nombre) in r.textos.iter_mut().zip([TEXTO_FILA, del_valor]) {
            let hijo = e.call(TILE_HIJO, &args![r.tile, nombre]).u32();
            if hijo != 0 {
                *texto = (hijo, e.call(TILE_GET_FLOAT, &args![hijo, color]).f32() as i32);
            }
        }
    }

    /// Pone al día las filas que cambiaron. Una puede cambiar otras, como «Perfil».
    fn mostrar_graficos(&mut self, e: &mut Engine, p: &Panel, menu: u32) {
        let color = self.rasgo(e, "systemcolor");
        let mut renglones = std::mem::take(&mut self.graficos[p.pagina as usize].renglones);
        for r in renglones.iter_mut().filter(|r| r.tile != 0) {
            let (valor, rojo) = (p.estado)(r.id);
            let valor = valor.min(r.elegibles);
            // El valor propio del INI no se puede volver a elegir: sale de las flechas.
            e.mem.set_u32(r.opcion + CANTIDAD, r.elegibles.max(valor + 1) as u32);
            // El «Defaults» del juego no tiene nada que reponer: «Deshacer» es de la página.
            e.mem.set_u32(r.opcion + VALOR_DE_FABRICA, valor as u32);
            if r.dibujado.map(|d| d.0) != Some(valor) || e.mem.u32(r.opcion + VALOR) != valor as u32 {
                if valor == r.elegibles {
                    let texto = self.texto(e, (p.propio)(r.id, self.graficos[p.pagina as usize].es));
                    let textos = e.mem.u32(r.opcion + VALORES);
                    e.mem.set_u32(textos + 4 * valor as u32, texto);
                }
                e.mem.set_u32(r.opcion + VALOR, valor as u32);
                e.call(MOSTRAR_OPCION, &args![menu, r.opcion, r.tile]);
            }
            // El rojo se repone en cada repaso: al resaltar la fila, el juego puede pisarlo.
            if rojo || r.dibujado.is_some_and(|d| d.1) {
                for (hijo, suyo) in r.textos.into_iter().filter(|t| t.0 != 0) {
                    set_int(e, hijo, color, if rojo { ROJO } else { suyo });
                }
            }
            r.dibujado = Some((valor, rojo));
        }
        self.graficos[p.pagina as usize].renglones = renglones;
    }

    fn clic_graficos(&mut self, e: &mut Engine, menu: u32, codigo: i32, p: &Panel, ahora: Instant) -> bool {
        if self.graficos[p.pagina as usize].menu != Some(menu) {
            return false;
        }
        if codigo == CLIC_CERRAR {
            // Puede cerrar todo el menú sin otro cuadro.
            self.guardar_graficos(p);
        }
        // «Device» destruye las opciones de la lista, que son las de la página.
        if !matches!(codigo, CLIC_SUBIR | CLIC_BAJAR)
            || !e.call(LISTA_HABILITADA, &args![menu + LISTA_OPCIONES]).bool()
        {
            return false;
        }
        if codigo == CLIC_SUBIR && !e.call(MENU_FLAGS_TEST, &args![menu, OCUPADO]).bool() {
            let mal = (p.deshacer)().is_err();
            self.graficos[p.pagina as usize].cambio = mal.then_some(ahora);
            self.graficos[p.pagina as usize].pendiente = mal;
            self.graficos[p.pagina as usize].toque = mal;
            self.mostrar_graficos(e, p, menu);
        }
        true
    }

    fn cambiar_graficos(&mut self, e: &mut Engine, opcion: u32, p: &Panel, ahora: Instant) {
        let Some(menu) = self.graficos[p.pagina as usize].menu.filter(|&m| m == e.global::<u32>(START_MENU))
        else {
            return;
        };
        let Some(r) = self.graficos[p.pagina as usize].renglones.iter_mut().find(|r| r.opcion == opcion) else {
            return;
        };
        let valor = e.mem.u32(opcion + VALOR) as usize;
        // El juego ya escribió en la fila el valor nuevo.
        r.dibujado = r.dibujado.map(|d| (usize::MAX, d.1));
        if valor < r.elegibles && valor != (p.estado)(r.id).0 {
            (p.elegir)(r.id, valor);
            self.graficos[p.pagina as usize].cambio = Some(ahora);
            self.graficos[p.pagina as usize].toque = true;
        }
        self.mostrar_graficos(e, p, menu);
    }

    fn guardar_graficos(&mut self, p: &Panel) {
        if self.graficos[p.pagina as usize].cambio.take().is_some()
            || self.graficos[p.pagina as usize].pendiente
        {
            self.graficos[p.pagina as usize].pendiente = (p.guardar)().is_err();
        }
    }

    /// Muestra al pie qué hace la opción elegida; al salir de la página (`sigue`) deja todo como estaba.
    fn explicar(&mut self, e: &mut Engine, p: &Panel, menu: u32, sigue: bool) {
        let (antes, suyo) = {
            let g = &self.graficos[p.pagina as usize];
            (g.pie, g.menu == Some(menu))
        };
        // `main_version` es de otro menú, o no está.
        let version = if suyo { e.mem.u32(menu + VERSION) } else { 0 };
        if version == 0 {
            self.graficos[p.pagina as usize].pie = None;
            return;
        }
        let elegida = if sigue && puesta(Opcion::Explicar) {
            e.call(LISTA_RESALTADA, &args![menu + LISTA_OPCIONES]).u32()
        } else {
            0
        };
        let renglones = &self.graficos[p.pagina as usize].renglones;
        let texto = renglones.iter().find(|r| elegida != 0 && r.opcion == elegida).map_or("", |r| r.explica);
        if texto.is_empty() {
            if let Some(pie) = antes {
                sacar_version(e, menu);
                set_int(e, version, Y, pie.y);
                set_int(e, version, ANCHO_DEL_TEXTO, pie.ancho);
                self.graficos[p.pagina as usize].pie = None;
            }
            return;
        }
        let mut pie = antes.unwrap_or_else(|| {
            let [y, ancho] = [Y, ANCHO_DEL_TEXTO].map(|r| e.call(TILE_GET_FLOAT, &args![version, r]).f32() as i32);
            set_int(e, version, ANCHO_DEL_TEXTO, ANCHO_DEL_PIE);
            Pie { texto: "", y, ancho, puesto: y }
        });
        if pie.texto != texto {
            pie.texto = texto;
            let texto = self.texto(e, texto);
            poner_version(e, menu, texto);
        }
        // Con más renglones crece hacia arriba. El alto puede llegar un cuadro después que el texto.
        let alto = e.call(TILE_GET_FLOAT, &args![version, ALTO]).f32() as i32;
        let y = pie.y - (alto.min(ALTO_DEL_PIE) - RENGLON_DEL_PIE).max(0);
        if y != pie.puesto {
            pie.puesto = y;
            set_int(e, version, Y, y);
        }
        self.graficos[p.pagina as usize].pie = Some(pie);
    }

    fn cuadro_graficos(&mut self, e: &mut Engine, p: &Panel, f: Frases, ahora: Instant) {
        let menu = e.global::<u32>(START_MENU);
        if menu == 0 {
            if self.graficos[p.pagina as usize].menu.is_some() {
                self.guardar_graficos(p);
                self.graficos[p.pagina as usize].soltar();
            }
            return;
        }
        if let Some(suyo) = self.graficos[p.pagina as usize].menu {
            let sigue = menu == suyo && e.call(LISTA_HABILITADA, &args![menu + LISTA_OPCIONES]).bool();
            if !sigue || self.graficos[p.pagina as usize].cambio.is_some_and(|c| ahora >= c + ESPERA) {
                self.guardar_graficos(p);
            }
            self.explicar(e, p, menu, sigue);
            if !sigue {
                self.graficos[p.pagina as usize].soltar();
                let espera = || self.graficos[p.pagina as usize].renglones.iter().any(|r| (p.estado)(r.id).1);
                self.graficos[p.pagina as usize].aviso = if self.graficos[p.pagina as usize].pendiente {
                    Some(f.fallo)
                } else if self.graficos[p.pagina as usize].toque && espera() {
                    Some(f.reiniciar)
                } else {
                    None
                };
            } else {
                (p.a_la_vista)(self.graficos[p.pagina as usize].es);
            }
            if sigue && self.graficos[p.pagina as usize].repaso.is_none_or(|r| ahora >= r + REPASO) {
                self.graficos[p.pagina as usize].repaso = Some(ahora);
                self.mostrar_graficos(e, p, menu);
            }
        }
        if let Some(aviso) = self.graficos[p.pagina as usize].aviso {
            if !e.call(MENU_FLAGS_TEST, &args![menu, OCUPADO]).bool() {
                self.graficos[p.pagina as usize].aviso = None;
                self.mensaje(e, aviso);
            }
        }
    }
}

#[cfg(test)]
#[path = "pruebas_graficos.rs"]
mod pruebas;
