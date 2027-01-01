//! Sólo interruptores conocidos. El panel nunca cambia el entorno en partida.
use super::{root, tr, write};
use std::sync::{Mutex, OnceLock};

const OPTIONS: &[(&str, &str, &str)] = &[
    ("NVSW_TROZOS", "Arreglo de memoria", "Memory fix"),
    ("NVSW_CANALES_VISTA", "Canales en vista", "Channel views"),
    ("NVSW_OFFSETS_LOCAL", "Offsets locales", "Local offsets"),
    ("NVSW_LOTE_COMPARTIDO", "Lote compartido", "Shared batch"),
    ("NVSW_MIPS_COMPACTOS", "Mips compactos", "Compact mips"),
    ("NVSW_ETAPAS_RAM", "Shaders en RAM", "Shaders in RAM"),
    (
        "NVSW_PRECARGA_PAQUETE",
        "Precarga de shaders",
        "Preload shaders",
    ),
    ("NVSW_ALFA_MASCARA", "Mascara alfa", "Alpha mask"),
    (
        "NVSW_TEXKILL_VECTOR",
        "Descarte vectorial",
        "Vector discard",
    ),
    (
        "NVSW_RIESGOS_LOCAL",
        "Reusar tablas GPU",
        "Reuse GPU tables",
    ),
    (
        "NVSW_GRUPO_LECTURA",
        "Grupos de lectura",
        "Read-only groups",
    ),
    ("NVSW_BINDING_DIRECTO", "Enlace directo", "Direct binding"),
    ("NVSW_CONSTANTES", "Reusar constantes", "Reuse constants"),
    (
        "NVSW_COMBINADAS",
        "Texturas combinadas",
        "Combined textures",
    ),
    (
        "NVSW_RESERVA_ETAPA",
        "Reserva por etapa",
        "Per-stage budget",
    ),
    (
        "NVSW_DEVOLVER_BLOQUES",
        "Devolver en lotes",
        "Batch returns",
    ),
    ("NVSW_SUBIDAS_2M", "Subidas de 2 MiB", "2 MiB uploads"),
    (
        "NVSW_INVALIDACION_INICIAL",
        "Cache inicial",
        "Startup cache",
    ),
    ("NVSW_RETORNO", "Filtro al volver", "Resume input filter"),
    ("NVSW_ZR_ESTIRADO", "Gatillo anterior", "Old trigger"),
    ("NVSW_GUARDADO_RAPIDO", "Guardado anterior", "Old saving"),
    ("NVSW_RAYOS_PRFM", "Havok: anticipar rayos", "Havok: ray prefetch"),
    ("NVSW_EJES_FIJOS", "Havok: ejes fijos", "Havok: fixed axes"),
    ("NVSW_VELOCIDADES_PAR", "Havok: velocidades", "Havok: pair velocity"),
    ("NVSW_AABB_NEON", "Havok: cajas NEON", "Havok: NEON bounds"),
    ("NVSW_APOYO_DIRECTO", "Havok: apoyo directo", "Havok: direct support"),
    ("NVSW_INVERSA_CAMARA", "Guardar camara", "Keep camera"),
    ("NVSW_UNIR_PIEL", "Unir partes de piel", "Join skin parts"),
    ("NVSW_UNIR_CUENTA", "Medir pares de piel", "Log skin pairs"),
    ("NVSW_UNIR_COMPARA", "Comprobar pares", "Check pairs"),
    ("NVSW_FILAS_PIEL", "Matrices de huesos", "Bone matrices"),
    ("NVSW_FILAS_CUENTA", "Medir matrices", "Log matrices"),
    ("NVSW_FILAS_COMPARA", "Comprobar matrices", "Check matrices"),
    ("NVSW_POSE_QUIETA", "Cuerpos dormidos", "Sleeping bodies"),
    ("NVSW_POSE_CUENTA", "Medir cuerpos dormidos", "Log sleeping bodies"),
    ("NVSW_POSE_COMPARA", "Comprobar postura", "Check pose"),
    ("NVSW_FISICA_CUENTA", "Medir fisica", "Log physics"),
    ("NVSW_PERSONAJES", "Medir personajes", "Log characters"),
    ("NVSW_MALLAS", "Medir mallas", "Log meshes"),
    ("NVSW_SUBIDAS_CUENTA", "Medir subidas", "Log uploads"),
    ("NVSW_BARRERAS_CUENTA", "Medir barreras", "Log barriers"),
    (
        "NVSW_FALTANTES_ALFA",
        "Medir fallos alfa",
        "Log alpha misses",
    ),
];
pub(super) const N: usize = OPTIONS.len();
const FILE: &str = "experimentos.txt";
/// Las que vienen encendidas. En el archivo sólo figuran apagadas (`CLAVE=0`): sin archivo, con uno
/// anterior o con uno ilegible siguen encendidas.
const ON_BY_DEFAULT: &[&str] = &["NVSW_TROZOS", "NVSW_ETAPAS_RAM"];

fn on_by_default(i: usize) -> bool {
    ON_BY_DEFAULT.contains(&OPTIONS[i].0)
}

/// Lo que se le pone a la variable cuando la opción está cambiada.
fn changed_value(i: usize) -> &'static str {
    if on_by_default(i) { "0" } else { "1" }
}

struct Panel {
    row: usize,
    /// Las cambiadas respecto de cómo vienen, no las encendidas.
    saved: [bool; N],
    locked: [bool; N],
    unreadable: bool,
    failed: bool,
    route: bool,
}

// A mano: la biblioteca sólo deriva el valor inicial de arreglos de hasta 32.
impl Default for Panel {
    fn default() -> Self {
        Self {
            row: 0,
            saved: [false; N],
            locked: [false; N],
            unreadable: false,
            failed: false,
            route: false,
        }
    }
}

fn parse(text: &str) -> Option<[bool; N]> {
    let mut flags = [false; N];
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let (key, off) = line.strip_suffix("=0").map_or((line, false), |k| (k, true));
        // La vibracion (b275) y apuntar con la mano (b285) se eligen en «Controls»; la linea de un
        // archivo viejo no molesta.
        if matches!(key, "NVSW_VIBRACION" | "NVSW_MANO_APUNTA") {
            continue;
        }
        // Hasta la b285 se encendia a mano o con «Recomendada»: un archivo de entonces la nombra sin `=0`.
        if line == "NVSW_ETAPAS_RAM" {
            continue;
        }
        let i = OPTIONS.iter().position(|o| o.0 == key)?;
        if off != on_by_default(i) {
            return None;
        }
        flags[i] = true;
    }
    Some(flags)
}

fn encode(flags: &[bool; N]) -> String {
    let mut text = String::new();
    for (i, opt) in OPTIONS.iter().enumerate() {
        if flags[i] {
            text.push_str(opt.0);
            if on_by_default(i) {
                text.push_str("=0");
            }
            text.push('\n');
        }
    }
    text
}

fn state() -> std::sync::MutexGuard<'static, Panel> {
    static STATE: OnceLock<Mutex<Panel>> = OnceLock::new();
    STATE
        .get_or_init(|| {
            let flags = match std::fs::read_to_string(root().join(FILE)) {
                Ok(s) => parse(&s),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some([false; N]),
                Err(_) => None,
            };
            Mutex::new(Panel {
                saved: flags.unwrap_or([false; N]),
                unreadable: flags.is_none(),
                locked: std::array::from_fn(|i| std::env::var_os(OPTIONS[i].0).is_some()),
                route: std::env::var("NVSW_RUTA").is_ok_and(|v| v.trim() == "1"),
                ..Panel::default()
            })
        })
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

impl Panel {
    fn changed(&self) -> Vec<(&'static str, &'static str)> {
        (0..N)
            .filter(|&i| self.saved[i] && !self.locked[i] && !self.route && !self.unreadable)
            .map(|i| (OPTIONS[i].0, changed_value(i)))
            .collect()
    }

    fn pad(&mut self, pressed: &[bool; 11], save: impl FnOnce(&str) -> bool) {
        if pressed[0] {
            self.row = (self.row + N - 1) % N;
        }
        if pressed[1] {
            self.row = (self.row + 1) % N;
        }
        if pressed[4] && !self.locked[self.row] && !self.unreadable && !self.route {
            let mut next = self.saved;
            next[self.row] ^= true;
            self.failed = !save(&encode(&next));
            if !self.failed {
                self.saved = next;
            }
        }
    }

    /// Enciende `keys` sin tocar las demás ni las fijadas en entorno.txt.
    fn enable(&mut self, keys: &[&str], save: impl FnOnce(&str) -> bool) -> bool {
        let mut next = self.saved;
        for (i, opt) in OPTIONS.iter().enumerate() {
            if keys.contains(&opt.0) && !self.locked[i] {
                next[i] = !on_by_default(i);
            }
        }
        if self.unreadable {
            return false;
        }
        if next != self.saved {
            self.failed = !save(&encode(&next));
            if self.failed {
                return false;
            }
            self.saved = next;
        }
        true
    }
}

/// Lo que enciende un perfil al guardarse; vale al reiniciar.
pub(super) fn enable(keys: &[&str]) -> Result<(), String> {
    if state().enable(keys, |s| write(&root().join(FILE), s).is_ok()) {
        Ok(())
    } else {
        Err(FILE.to_string())
    }
}

/// Las marcas de ahora, para volver a ellas con [`put_back`].
pub(super) fn marks() -> [bool; N] {
    state().saved
}

pub(super) fn put_back(marks: [bool; N]) -> Result<(), String> {
    let mut p = state();
    if p.unreadable || p.saved == marks {
        return Ok(());
    }
    p.failed = write(&root().join(FILE), &encode(&marks)).is_err();
    if p.failed {
        return Err(FILE.to_string());
    }
    p.saved = marks;
    Ok(())
}

pub(super) fn startup() -> Vec<(&'static str, &'static str)> {
    state().changed()
}

pub(super) fn pad(pressed: &[bool; 11]) -> bool {
    state().pad(pressed, |s| write(&root().join(FILE), s).is_ok());
    false
}

pub(super) fn text() -> String {
    page(&state())
}

fn page(p: &Panel) -> String {
    use std::fmt::Write;
    let mut out = super::header(4);
    out.push_str(tr(
        "\u{3}A cambiar y guardar (vale al reiniciar)   B cerrar\n",
        "\u{3}A toggle and save (on restart)   B close\n",
    ));
    out.push_str(tr(
        "\u{3}Probar una por vez   ! fijado en entorno.txt\n",
        "\u{3}Test one at a time   ! set by entorno.txt\n",
    ));
    let start = p.row.saturating_sub(5).min(N - 11);
    for i in start..start + 11 {
        let (_, es, en) = OPTIONS[i];
        let marker = if i == p.row { '>' } else { ' ' };
        let value = if p.locked[i] {
            "!"
        } else if p.saved[i] != on_by_default(i) {
            "ON"
        } else {
            "OFF"
        };
        let _ = writeln!(out, "{marker} {:2}/{N}  {:<44}{value:>4}", i + 1, tr(es, en));
    }
    let key = OPTIONS[p.row].0;
    let (about, known) = super::ayuda::test(key);
    let _ = write!(out, "\n{}", super::ayuda::two_lines(about));
    let _ = writeln!(out, "\u{3}{known}\n\u{3}{key}");
    if p.unreadable || p.failed {
        out.push_str(tr(
            " Error de archivo: experimentos.txt",
            " File error: experimentos.txt",
        ));
    } else if p.route {
        out.push_str(tr(
            " Opciones omitidas al medir rutas",
            " Settings ignored during route tests",
        ));
    }
    out
}

/// La pestaña con cada fila elegida, con el aviso más largo.
#[cfg(test)]
pub(super) fn every_page() -> Vec<String> {
    (0..N)
        .map(|row| {
            assert!(!super::ayuda::test(OPTIONS[row].0).0.is_empty(), "{}", OPTIONS[row].0);
            page(&Panel { row, failed: true, ..Panel::default() })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_roundtrip_and_whitelist() {
        assert!(Panel::default().changed().is_empty());
        assert!(parse("NVSW_GPU=460").is_none());
        for i in 0..N {
            let mut p = Panel::default();
            p.saved[i] = true;
            assert_eq!(parse(&encode(&p.saved)), Some(p.saved));
            assert_eq!(p.changed(), vec![(OPTIONS[i].0, changed_value(i))]);
            p.locked[i] = true;
            assert!(p.changed().is_empty());
        }
    }

    #[test]
    fn memory_fix_stays_on_unless_turned_off() {
        let i = OPTIONS.iter().position(|o| o.0 == "NVSW_TROZOS").unwrap();
        // Un archivo de la b271, que no la nombra, no la apaga.
        assert!(!parse("NVSW_RETORNO\n").unwrap()[i]);
        assert!(parse("NVSW_TROZOS\n").is_none());
        assert!(parse("NVSW_RETORNO=0\n").is_none());
        // La opcion que se saco en la b275: se ignora y el resto del archivo vale.
        let viejo = parse("NVSW_VIBRACION\nNVSW_MANO_APUNTA\nNVSW_RETORNO\n").unwrap();
        assert_eq!(Some(viejo), parse("NVSW_RETORNO\n"));
        assert_eq!(encode(&viejo), "NVSW_RETORNO\n");
        let mut p = Panel { row: i, ..Panel::default() };
        let mut keys = [false; 11];
        keys[4] = true;
        p.pad(&keys, |s| s == "NVSW_TROZOS=0\n");
        assert_eq!(p.changed(), vec![("NVSW_TROZOS", "0")]);
        p.pad(&keys, |s| s.is_empty());
        assert!(!p.failed && p.changed().is_empty());
    }

    #[test]
    fn shaders_in_ram_come_on_and_an_older_file_still_counts() {
        let i = OPTIONS.iter().position(|o| o.0 == "NVSW_ETAPAS_RAM").unwrap();
        let viejo = parse("NVSW_CANALES_VISTA\nNVSW_ETAPAS_RAM\n").unwrap();
        assert_eq!(Some(viejo), parse("NVSW_CANALES_VISTA\n"));
        let mut p = Panel { row: i, saved: viejo, ..Panel::default() };
        assert_eq!(p.changed(), vec![("NVSW_CANALES_VISTA", "1")]);
        let mut keys = [false; 11];
        keys[4] = true;
        p.pad(&keys, |s| s == "NVSW_CANALES_VISTA\nNVSW_ETAPAS_RAM=0\n");
        assert!(!p.failed);
        assert_eq!(p.changed(), vec![("NVSW_CANALES_VISTA", "1"), ("NVSW_ETAPAS_RAM", "0")]);
        assert_eq!(parse(&encode(&p.saved)), Some(p.saved));
        // «Recomendada» la vuelve a encender.
        assert!(p.enable(&super::super::SWITCH_OPTIONS, |s| s == "NVSW_CANALES_VISTA\n"));
        assert_eq!(p.saved, viejo);
    }

    #[test]
    fn a_profile_turns_options_on_without_touching_the_rest() {
        let keys = super::super::SWITCH_OPTIONS;
        let at = |k: &str| OPTIONS.iter().position(|o| o.0 == k).unwrap();
        let mut p = Panel::default();
        p.saved[at("NVSW_RETORNO")] = true;
        assert!(!p.enable(&keys, |_| false) && p.failed && !p.saved[at(keys[0])]);
        assert!(p.enable(&keys, |s| parse(s).is_some()) && !p.failed);
        assert!(keys.iter().all(|k| p.saved[at(k)] != on_by_default(at(k))) && p.saved[at("NVSW_RETORNO")]);
        assert_eq!(p.changed().len(), 2);
        // Ya encendidas: no se vuelve a escribir la tarjeta.
        assert!(p.enable(&keys, |_| panic!()));
        let mut p = Panel::default();
        p.locked[at(keys[0])] = true;
        p.saved[at("NVSW_ETAPAS_RAM")] = true;
        assert!(p.enable(&keys, |s| s.is_empty()) && !p.saved[at("NVSW_ETAPAS_RAM")]);
        let mut p = Panel { unreadable: true, ..Panel::default() };
        assert!(!p.enable(&keys, |_| panic!()));
    }

    #[test]
    fn wraps_locks_routes_and_write_errors() {
        let mut p = Panel::default();
        let mut keys = [false; 11];
        keys[0] = true;
        p.pad(&keys, |_| panic!());
        assert_eq!(p.row, N - 1);
        keys[0] = false;
        keys[4] = true;
        p.pad(&keys, |_| false);
        assert!(p.failed && p.changed().is_empty());
        p.pad(&keys, |s| parse(s).unwrap()[N - 1]);
        assert!(!p.failed && p.saved[N - 1]);
        p.route = true;
        assert!(p.changed().is_empty());
        p.pad(&keys, |_| panic!());
        p.route = false;
        p.locked[N - 1] = true;
        p.pad(&keys, |_| panic!());
        p.locked[N - 1] = false;
        p.unreadable = true;
        p.pad(&keys, |_| panic!());
        assert!(p.changed().is_empty());
    }
}
