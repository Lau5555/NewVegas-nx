//! Las filas del panel para la página «Gráficos» del menú del juego (`menu-mods`): los mismos
//! valores, la misma forma de cambiarlos y los mismos archivos.
use super::*;

/// Una fila de la página, con los textos en el idioma del juego.
pub struct MenuRow {
    pub id: usize,
    /// El título de su grupo; `None` en las avanzadas, las de nv-rs.
    pub section: Option<&'static str>,
    pub title: &'static str,
    pub values: Vec<&'static str>,
    /// El último de `values` es uno del INI que el panel no ofrece: vale hasta que se elige otro.
    pub custom: bool,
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
    const WORDS: [(&str, &str); 10] = [
        ("rapido", "rápido"),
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

/// Se arman una sola vez por partida: no se liberan.
fn forever(text: &str, en: bool) -> &'static str {
    let text = if en { text.to_string() } else { accents(text) };
    Box::leak(text.into_boxed_str())
}

fn in_language<R>(en: bool, f: impl FnOnce() -> R) -> R {
    let before = MENU_ENGLISH.replace(Some(en));
    let r = f();
    MENU_ENGLISH.set(before);
    r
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
            let guard = state_guard();
            for (es, english, group) in &SECTIONS {
                let section = forever(if en { english } else { es }, en);
                for &row in group.iter().filter(|r| !NOT_HERE.contains(r)) {
                    let custom = guard.as_ref().and_then(|c| c.custom[row as usize].as_deref());
                    let all = values(row).iter().copied().chain(custom);
                    rows.push(MenuRow {
                        id: row as usize,
                        section: Some(section),
                        title: forever(title(row), en),
                        values: all.map(|v| forever(display_value(v), en)).collect(),
                        custom: custom.is_some(),
                    });
                }
            }
        }
        let guard = nvrs_guard();
        for (i, (key, es, english)) in ADVANCED.iter().enumerate() {
            let Some(entry) = guard.as_ref().and_then(|nv| nv.list.iter().find(|k| k.key == *key)) else {
                continue;
            };
            let options = nvrs_values(key).unwrap_or(&[]);
            let custom = !options.contains(&entry.value.trim());
            let mut shown: Vec<&'static str> = if key.starts_with('b') {
                ONOFF.to_vec()
            } else {
                options.iter().map(|&v| if v == "0" { "OFF" } else { v }).collect()
            };
            if custom {
                shown.push(forever(entry.value.trim(), true));
            }
            rows.push(MenuRow {
                id: FIRST_ADVANCED + i,
                section: None,
                title: if en { *english } else { *es },
                values: shown,
                custom,
            });
        }
        rows
    })
}

/// El valor de una fila y si espera un reinicio. Un valor propio del INI es el que sigue al último.
pub fn menu_state(id: usize) -> (usize, bool) {
    if let Some((key, ..)) = id.checked_sub(FIRST_ADVANCED).and_then(|i| ADVANCED.get(i)) {
        let guard = nvrs_guard();
        let Some(entry) = guard.as_ref().and_then(|nv| nv.list.iter().find(|k| k.key == *key)) else {
            return (0, false);
        };
        let options = nvrs_values(key).unwrap_or(&[]);
        let at = options.iter().position(|v| *v == entry.value.trim()).unwrap_or(options.len());
        return (at, entry.value.trim() != entry.base.trim());
    }
    let guard = state_guard();
    let (Some(chosen), Some(&row)) = (guard.as_ref(), ROWS.get(id)) else {
        return (0, false);
    };
    let at = if chosen.custom[id].is_some() { values(row).len() } else { chosen.values[id] };
    let moved = BASE.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|(values, custom)| {
        custom[id] != chosen.custom[id] || (custom[id].is_none() && values[id] != chosen.values[id])
    });
    // El pasto de las distancias también espera.
    (at, moved && (restarts(row) || row == Row::Distances))
}

/// Pone un valor, como las flechas del panel. El propio del INI no se puede volver a elegir.
pub fn menu_choose(id: usize, value: usize) {
    if let Some((key, ..)) = id.checked_sub(FIRST_ADVANCED).and_then(|i| ADVANCED.get(i)) {
        let mut guard = nvrs_guard();
        let entry = guard.as_mut().and_then(|nv| nv.list.iter_mut().find(|k| k.key == *key));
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

/// Escribe lo que falte. Lo que no se pudo queda pendiente para la próxima.
pub fn menu_save() -> Result<(), String> {
    let mut made = Ok(());
    if let Some(chosen) = state_guard().as_mut() {
        if chosen.dirty.contains(&true) {
            made = save(chosen);
            if made.is_ok() {
                chosen.dirty.fill(false);
            }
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
                assert!(at < r.values.len(), "{}", r.title);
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
        for r in rows.iter().filter(|r| !r.custom && r.id != Row::Profile as usize) {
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
        // Un valor que no existe no cambia nada.
        let id = rows[0].id;
        let was = menu_state(id);
        menu_choose(id, 99);
        menu_choose(9999, 0);
        assert_eq!(menu_state(id), was);
        forget();
        *NVRS.lock().unwrap() = None;
        *BASE.lock().unwrap() = None;
    }
}
