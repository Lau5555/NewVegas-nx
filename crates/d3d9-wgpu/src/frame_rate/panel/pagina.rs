//! Las filas del panel para la página «Gráficos» del menú del juego (`menu-mods`): los mismos
//! valores, la misma forma de cambiarlos y los mismos archivos.
use super::*;
use std::collections::BTreeSet;

/// Una fila de la página, con los textos en el idioma del juego.
pub struct MenuRow {
    pub id: usize,
    /// El título de su grupo; `None` en las avanzadas, las de nv-rs.
    pub section: Option<&'static str>,
    pub title: &'static str,
    /// Los que se eligen. Uno del INI que el panel no ofrece se pide con [`menu_custom`].
    pub values: Vec<&'static str>,
}

/// Desde acá, los `id` son de [`ADVANCED`].
const FIRST_ADVANCED: usize = 1000;

/// Las que no van. `Preset`: con «vanilla» no hay página para volver atrás. Idioma y vibración
/// tienen su lugar en el menú, y las animaciones en tareas no son una opción gráfica.
const NOT_HERE: [Row; 4] = [Row::Preset, Row::Language, Row::Vibration, Row::AnimationTasks];

/// Las gráficas de nv-rs que se cambian con flechas. Falta `bWorldDrawThread`: el juego la ignora.
const ADVANCED: [(&str, &str, &str); 11] = [
    ("bUncap", "Quitar espera original", "Remove original wait"),
    ("bMenuCap", "Limitar FPS de menús", "Cap menu FPS"),
    ("iMenuFrameLimit", "Límite de FPS en menús", "Menu FPS limit"),
    ("bSunLightFromSky", "Luz según sol y luna", "Light from sun and moon"),
    ("bPhysicsBlend", "Objetos más fluidos", "Smoother objects"),
    ("bPauseBackdropCovers", "Fondo de pausa completo", "Full pause backdrop"),
    ("bFaderCover", "Fundidos completos", "Full-screen fades"),
    ("bStripLodWater", "Sin agua bajo el Strip", "No water under Strip"),
    ("bLODFixesInstalled", "Lejanos de xLODGen", "xLODGen objects"),
    ("bTextureReadFirst", "Leer texturas antes", "Read textures first"),
    ("bGridSteps", "Zonas nuevas por pasos", "Load areas in steps"),
];

type Values = ([usize; ROW_COUNT], [Option<String>; ROW_COUNT]);

/// Lo que había en los INI al leerlos por primera vez: con eso arrancó el juego.
static BASE: Mutex<Option<Values>> = Mutex::new(None);

pub(super) fn remember(chosen: &Chosen) {
    let mut base = BASE.lock().unwrap_or_else(|e| e.into_inner());
    if base.is_none() {
        *base = Some((chosen.values, chosen.custom.clone()));
    }
}

/// La letra del panel no tiene acentos y la del juego sí.
fn accents(text: &str) -> String {
    const WORDS: [(&str, &str); 11] = [
        ("rapido", "rápido"),
        ("Calidad grafica", "Calidad gráfica"),
        ("Resolucion", "Resolución"),
        ("Limite", "Límite"),
        ("limite", "límite"),
        ("anisotropico", "anisotrópico"),
        ("Oclusion", "Oclusión"),
        ("vision", "visión"),
        ("Calcomanias", "Calcomanías"),
        ("Refraccion", "Refracción"),
        ("Arboles", "Árboles"),
    ];
    WORDS.iter().fold(text.to_string(), |t, (from, to)| t.replace(from, to))
}

/// Quedan para toda la partida: cada texto se guarda una sola vez.
fn forever(text: &str, en: bool) -> &'static str {
    static TEXTS: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
    let text = if en { text.to_string() } else { accents(text) };
    let mut texts = TEXTS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(known) = texts.get(text.as_str()) {
        return known;
    }
    let text: &'static str = Box::leak(text.into_boxed_str());
    texts.insert(text);
    text
}

fn in_language<R>(en: bool, f: impl FnOnce() -> R) -> R {
    /// Repone el idioma aunque `f` no termine bien.
    struct Before(Option<bool>);
    impl Drop for Before {
        fn drop(&mut self) {
            MENU_ENGLISH.set(self.0);
        }
    }
    let _before = Before(MENU_ENGLISH.replace(Some(en)));
    f()
}

/// Si el motor lee lo mismo en los dos: los números (`i…`) también con ceros delante; de las `b`
/// sólo entiende «0» y «1».
fn same_value(key: &str, a: &str, b: &str) -> bool {
    let (a, b) = (a.trim(), b.trim());
    let number = |v: &str| v.parse::<u32>().ok().filter(|_| key.starts_with('i'));
    a == b || number(a).is_some_and(|n| number(b) == Some(n))
}

/// Dónde está el valor de una avanzada entre los suyos. `None`: es propio del INI, o la fija
/// `entorno.txt` y lo que se elija acá no cuenta.
fn advanced_at(entry: &NvKey) -> Option<usize> {
    if entry.overridden {
        return None;
    }
    nvrs_values(&entry.key)?.iter().position(|v| same_value(&entry.key, v, &entry.value))
}

fn nvrs_guard() -> std::sync::MutexGuard<'static, Option<NvRs>> {
    let mut guard = NVRS.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        *guard = Some(load_nvrs());
    }
    guard
}

/// Todas las filas, en orden: las del panel por grupo y las avanzadas al final.
pub fn menu_rows(en: bool) -> Vec<MenuRow> {
    in_language(en, || {
        let mut rows = Vec::new();
        {
            for (es, english, group) in &SECTIONS {
                let section = forever(if en { english } else { es }, en);
                for &row in group.iter().filter(|r| !NOT_HERE.contains(r)) {
                    rows.push(MenuRow {
                        id: row as usize,
                        section: Some(section),
                        title: forever(title(row), en),
                        values: values(row).iter().map(|v| forever(display_value(v), en)).collect(),
                    });
                }
            }
        }
        let guard = nvrs_guard();
        for (i, (key, es, english)) in ADVANCED.iter().enumerate() {
            if !guard.as_ref().is_some_and(|nv| nv.list.iter().any(|k| k.key == *key)) {
                continue;
            }
            let options = nvrs_values(key).unwrap_or(&[]);
            rows.push(MenuRow {
                id: FIRST_ADVANCED + i,
                section: None,
                title: if en { *english } else { *es },
                values: if key.starts_with('b') {
                    ONOFF.to_vec()
                } else {
                    options.iter().map(|&v| if v == "0" { "OFF" } else { v }).collect()
                },
            });
        }
        rows
    })
}

/// El valor propio del INI de una fila, el que el panel no ofrece.
pub fn menu_custom(id: usize, en: bool) -> &'static str {
    if let Some((key, ..)) = id.checked_sub(FIRST_ADVANCED).and_then(|i| ADVANCED.get(i)) {
        let guard = nvrs_guard();
        let entry = guard.as_ref().and_then(|nv| nv.list.iter().find(|k| k.key == *key));
        return match entry.filter(|k| advanced_at(k).is_none()) {
            Some(k) if k.overridden => "entorno.txt",
            Some(k) => forever(k.value.trim(), true),
            None => "-",
        };
    }
    let guard = state_guard();
    let custom = guard.as_ref().and_then(|c| c.custom.get(id)?.as_deref());
    custom.map_or("-", |v| in_language(en, || forever(display_value(v), en)))
}

/// El valor de una fila y si espera un reinicio. Un valor propio del INI es el que sigue al último.
pub fn menu_state(id: usize) -> (usize, bool) {
    if let Some((key, ..)) = id.checked_sub(FIRST_ADVANCED).and_then(|i| ADVANCED.get(i)) {
        let guard = nvrs_guard();
        let Some(entry) = guard.as_ref().and_then(|nv| nv.list.iter().find(|k| k.key == *key)) else {
            return (0, false);
        };
        let at = advanced_at(entry).unwrap_or(nvrs_values(key).unwrap_or(&[]).len());
        // Lo que fija `entorno.txt` no cambia por reiniciar.
        return (at, !entry.overridden && !same_value(key, &entry.value, &entry.base));
    }
    let guard = state_guard();
    let (Some(chosen), Some(&row)) = (guard.as_ref(), ROWS.get(id)) else {
        return (0, false);
    };
    let at = if chosen.custom[id].is_some() { values(row).len() } else { chosen.values[id] };
    let base = BASE.lock().unwrap_or_else(|e| e.into_inner());
    // El pasto de las distancias también espera.
    let waits = |row: Row| {
        let i = row as usize;
        (restarts(row) || row == Row::Distances)
            && base.as_ref().is_some_and(|(values, custom)| {
                custom[i] != chosen.custom[i] || (custom[i].is_none() && values[i] != chosen.values[i])
            })
    };
    // El perfil espera cuando espera alguna de las suyas.
    let red = if row == Row::Profile { PROFILE_ROWS.iter().any(|r| waits(r.0)) || waits(Row::Resolution) } else { waits(row) };
    (at, red)
}

/// Pone un valor, como las flechas del panel. El propio del INI no se puede volver a elegir.
pub fn menu_choose(id: usize, value: usize) {
    if let Some((key, ..)) = id.checked_sub(FIRST_ADVANCED).and_then(|i| ADVANCED.get(i)) {
        let mut guard = nvrs_guard();
        let entry = guard.as_mut().and_then(|nv| nv.list.iter_mut().find(|k| k.key == *key && !k.overridden));
        if let (Some(entry), Some(new)) = (entry, nvrs_values(key).and_then(|v| v.get(value))) {
            entry.value = new.to_string();
            entry.changed = true;
        }
        return;
    }
    let mut guard = state_guard();
    if let (Some(chosen), Some(&row)) = (guard.as_mut(), ROWS.get(id)) {
        if value < values(row).len() && !NOT_HERE.contains(&row) {
            choose_value(chosen, row, value);
        }
    }
}

/// Lo que había al abrir la página: lo elegido, lo escrito y las pruebas que enciende el perfil.
struct Opened {
    values: Values,
    limit: u32,
    dirty: [bool; ROW_COUNT],
    /// (sección, clave, valor, sin guardar), menos «Modo prueba», que tiene su archivo.
    nvrs: Vec<(String, String, String, bool)>,
    files: [String; 3],
    marks: [bool; experimentos::N],
}

static OPENED: Mutex<Option<Opened>> = Mutex::new(None);

/// Al abrir la página. Si un archivo no se puede leer, esta visita no tiene «Deshacer».
pub fn menu_remember() {
    let mut opened = OPENED.lock().unwrap_or_else(|e| e.into_inner());
    *opened = None;
    let (chosen, nv) = (state_guard(), nvrs_guard());
    let (Some(chosen), Some(nv)) = (chosen.as_ref(), nv.as_ref()) else {
        return;
    };
    let mut owed = files_guard();
    // Lo que se debe es lo que tendría que estar escrito.
    let _ = settle(&mut owed);
    let files = match owed.as_ref() {
        Some(texts) => texts.clone(),
        None => {
            let [a, b, c] = file_paths().map(|p| editable(&p));
            let (Ok(a), Ok(b), Ok(c)) = (a, b, c) else {
                return;
            };
            [a, b, c]
        }
    };
    *opened = Some(Opened {
        values: (chosen.values, chosen.custom.clone()),
        limit: chosen.limit,
        dirty: chosen.dirty,
        nvrs: nv
            .list
            .iter()
            .filter(|k| k.section != TEST_MODE)
            .map(|k| (k.section.clone(), k.key.clone(), k.value.clone(), k.changed))
            .collect(),
        files,
        marks: experimentos::marks(),
    });
}

/// Vuelve todo a como estaba al abrir la página, aunque ya se haya guardado. Lo que no se pudo
/// escribir se debe: lo termina el próximo guardado, de acá o del menú rápido.
pub fn menu_undo() -> Result<(), String> {
    let opened = OPENED.lock().unwrap_or_else(|e| e.into_inner());
    let Some(old) = opened.as_ref() else {
        return Ok(());
    };
    let (mut chosen, mut nv) = (state_guard(), nvrs_guard());
    let (Some(chosen), Some(nv)) = (chosen.as_mut(), nv.as_mut()) else {
        return Ok(());
    };
    let (values, custom) = &old.values;
    let moved: [bool; ROW_COUNT] =
        std::array::from_fn(|i| chosen.values[i] != values[i] || chosen.custom[i] != custom[i]);
    chosen.values = *values;
    chosen.custom = custom.clone();
    chosen.limit = old.limit;
    // Lo que el juego toma sin reiniciar. De un valor propio no hay número que darle.
    chosen.dirty = std::array::from_fn(|i| moved[i] && custom[i].is_none());
    LIVE.lock().unwrap_or_else(|e| e.into_inner()).extend(live_changes(chosen));
    for row in ROWS.into_iter().filter(|&r| moved[r as usize] && r != Row::Profile) {
        apply(chosen, row);
    }
    chosen.dirty = old.dirty;
    for (section, key, value, changed) in &old.nvrs {
        if let Some(k) = nv.list.iter_mut().find(|k| k.section == *section && k.key == *key) {
            k.value.clone_from(value);
            k.changed = *changed;
        }
    }
    let mut owed = files_guard();
    *owed = Some(old.files.clone());
    settle(&mut owed).and(experimentos::put_back(old.marks))
}

/// Escribe lo que falte. Lo que no se pudo queda pendiente para la próxima.
pub fn menu_save() -> Result<(), String> {
    let mut made = settle(&mut files_guard());
    if let Some(chosen) = state_guard().as_mut() {
        if chosen.dirty.contains(&true) {
            let saved = save(chosen);
            if saved.is_ok() {
                chosen.dirty.fill(false);
            }
            made = made.and(saved);
        }
    }
    if let Some(nv) = nvrs_guard().as_mut() {
        if nv.list.iter().any(|k| k.changed) {
            save_nvrs(nv);
            if nv.list.iter().any(|k| k.changed) && made.is_ok() {
                made = Err(SAID.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default());
            }
        }
    }
    made
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// Las filas entran en la página: títulos cortos, valores que coinciden con su número y sin las que no van.
    #[test]
    fn the_rows_match_their_values() {
        let _one = live_tests::LANGUAGE_TEST.lock().unwrap_or_else(|e| e.into_inner());
        for en in [false, true] {
            let rows = menu_rows(en);
            assert_eq!(rows.len(), ROW_COUNT - NOT_HERE.len() + ADVANCED.len());
            for r in &rows {
                assert!(r.title.chars().count() <= 26, "{}", r.title);
                assert!(r.title.chars().chain(r.values.iter().flat_map(|v| v.chars())).all(|c| (c as u32) < 0x100));
                let (at, _) = menu_state(r.id);
                assert!(at <= r.values.len(), "{}", r.title);
                assert_eq!(at == r.values.len(), menu_custom(r.id, en) != "-", "{}", r.title);
                assert!(!NOT_HERE.iter().any(|&n| n as usize == r.id));
            }
            let first = rows.iter().position(|r| r.section.is_none()).unwrap();
            assert!(rows[first..].iter().all(|r| r.section.is_none()), "las avanzadas, al final");
        }
        assert!(menu_rows(false).iter().any(|r| r.title == "Resolución"));
    }

    /// El recorrido entero, con los INI de quien llama en `NV_SETTINGS_DIR` (y con `LANGUAGE_TEST`):
    /// elegir, quedar en rojo, guardar, volver a leer y deshacer.
    pub(in super::super) fn chosen_marked_and_kept() {
        // La base de las avanzadas está en su lista, que en el juego se lee una sola vez.
        let forget = || *CHOSEN.lock().unwrap() = None;
        let kept = |id: usize| {
            let key = id.checked_sub(FIRST_ADVANCED).map(|i| ADVANCED[i].0);
            let same = |nv: &NvRs| nv.list.iter().find(|k| Some(k.key.as_str()) == key).map(|k| k.value.clone());
            key.is_none() || same(&load_nvrs()) == same(nvrs_guard().as_ref().unwrap())
        };
        forget();
        *NVRS.lock().unwrap() = None;
        *BASE.lock().unwrap() = None;
        let rows = menu_rows(false);
        let written = |p: std::path::PathBuf| std::fs::read(p).ok();
        let files = || [written(prefs_path()), written(fallout_path()), written(settings_path())];
        let before = files();
        assert!(rows.iter().all(|r| !menu_state(r.id).1), "recien leido, nada espera");
        menu_save().unwrap();
        assert_eq!(files(), before, "sin cambios no se escribe");

        let mut waiting = 0;
        // El perfil mueve a otras filas: tiene sus propias pruebas.
        for r in rows.iter().filter(|r| menu_custom(r.id, false) == "-" && r.id != Row::Profile as usize) {
            let (base, _) = menu_state(r.id);
            let other = (base + 1) % r.values.len();
            menu_choose(r.id, other);
            let (at, red) = menu_state(r.id);
            assert_eq!(at, other, "{}", r.title);
            assert!(red || r.section.is_some(), "las avanzadas siempre esperan: {}", r.title);
            waiting += red as usize;
            // Guardado y vuelto a leer, sigue en rojo: el juego arrancó con lo otro.
            menu_save().unwrap();
            forget();
            assert_eq!(menu_state(r.id), (other, red), "{}", r.title);
            assert!(kept(r.id), "no quedo escrito: {}", r.title);
            menu_choose(r.id, base);
            assert_eq!(menu_state(r.id), (base, false), "{}", r.title);
            menu_save().unwrap();
            forget();
            assert_eq!(menu_state(r.id), (base, false), "{}", r.title);
            assert!(kept(r.id), "no volvio: {}", r.title);
        }
        assert!(waiting > ADVANCED.len(), "alguna del panel tambien espera");
        // Lo que fija `entorno.txt` se dice, no se elige y no espera un reinicio.
        let id = FIRST_ADVANCED;
        let key = ADVANCED[0].0;
        let with = |f: &dyn Fn(&mut NvKey)| {
            f(nvrs_guard().as_mut().unwrap().list.iter_mut().find(|k| k.key == key).unwrap())
        };
        let (was, unforced) = (menu_state(id), files());
        with(&|k| k.overridden = true);
        let n = rows.iter().find(|r| r.id == id).unwrap().values.len();
        menu_choose(id, usize::from(was.0 == 0));
        assert_eq!((menu_state(id), menu_custom(id, false)), ((n, false), "entorno.txt"));
        menu_save().unwrap();
        assert_eq!(files(), unforced);
        with(&|k| k.overridden = false);
        assert_eq!((menu_state(id), menu_custom(id, false)), (was, "-"));
        // Iguales para el motor, iguales en la página.
        assert!(same_value("iMenuFrameLimit", "060", "60 ") && same_value("bMenuCap", " 1", "1"));
        assert!(!same_value("iMenuFrameLimit", "60.0", "60") && !same_value("bMenuCap", "01", "1"));

        // Un valor que no existe no cambia nada.
        let id = rows[0].id;
        let was = menu_state(id);
        menu_choose(id, 99);
        menu_choose(9999, 0);
        assert_eq!(menu_state(id), was);

        // «Deshacer»: vuelve todo, con un valor propio y con lo que mueve el perfil, ya guardado o no.
        let tree = Row::TreeDistance as usize;
        let own = set(&read(&prefs_path()), "TerrainManager", "fTreeLoadDistance", "33000.0000");
        std::fs::write(prefs_path(), own).unwrap();
        forget();
        let all = || rows.iter().map(|r| menu_state(r.id)).collect::<Vec<_>>();
        let (before, states) = (files(), all());
        assert_eq!(menu_state(tree).0, values(Row::TreeDistance).len());
        let shown = menu_custom(tree, false);
        assert!(shown.contains("33000"), "{shown}");
        assert!(std::ptr::eq(shown, menu_custom(tree, false)), "no gasta memoria en cada repaso");
        menu_remember();
        for saved in [true, false] {
            menu_choose(Row::Profile as usize, usize::from(menu_state(0).0 == 0));
            menu_choose(tree, 0);
            for i in 0..ADVANCED.len() {
                let id = FIRST_ADVANCED + i;
                menu_choose(id, usize::from(menu_state(id).0 == 0));
            }
            if saved {
                menu_save().unwrap();
                assert_ne!(files(), before);
            }
            assert_ne!(all(), states);
            menu_undo().unwrap();
            assert_eq!((all(), files()), (states.clone(), before.clone()));
            menu_save().unwrap();
            assert_eq!(files(), before, "no queda nada por guardar");
        }

        // Si no se puede escribir, se debe: lo paga el próximo guardado, aunque se elija otra cosa.
        menu_choose(tree, 0);
        menu_save().unwrap();
        let blocked = prefs_path().with_extension("ini.nuevo");
        std::fs::create_dir(&blocked).unwrap();
        assert!(menu_undo().is_err());
        assert_eq!(all(), states);
        assert!(menu_save().is_err());
        std::fs::remove_dir(&blocked).unwrap();
        let border = FIRST_ADVANCED + 5;
        menu_choose(border, usize::from(menu_state(border).0 == 0));
        menu_save().unwrap();
        assert_eq!(files()[0], before[0], "se pago");
        assert_ne!(files()[1], before[1]);
        forget();
        assert_eq!(menu_custom(tree, false), shown);

        *OPENED.lock().unwrap() = None;
        *NVRS.lock().unwrap() = None;
        *BASE.lock().unwrap() = None;
    }
}
