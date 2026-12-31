//! Shadow metadata only. No renderer handles for templates, no renderer operations.
use std::{collections::HashMap, hash::Hash, sync::OnceLock};

const PASSES: [u32; 3] = [0x12e, 0x15d, 0x175];
pub(super) const SKIN_SHADER: u32 = 0x010b_b980;

pub(super) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("NVSW_CUENTA_SKINSHADER").is_ok_and(|v| v.trim() == "1"))
}

pub(super) fn index(shader: u32, pass: u32) -> Option<usize> {
    if shader != SKIN_SHADER {
        return None;
    }
    PASSES.iter().position(|&p| p == pass)
}

/// Switch (b286), `NVSW_PIEL_DIRECTA`: how many of the skin shader's passes the templates take. 0 (as before): none;
/// 1: the counted ones ([`PASSES`]); 2: 0x142 and 0x150 too. The count draws nothing with templates, so it turns
/// this off.
pub(super) fn direct_level() -> u32 {
    static LEVEL: OnceLock<u32> = OnceLock::new();
    *LEVEL.get_or_init(|| {
        if enabled() {
            0
        } else {
            level_of(std::env::var("NVSW_PIEL_DIRECTA").ok().as_deref())
        }
    })
}

fn level_of(value: Option<&str>) -> u32 {
    match value.map(str::trim) {
        Some("1") => 1,
        Some("2") => 2,
        _ => 0,
    }
}

/// Whether the templates may take the skin shader's `pass` at `level`.
pub(super) fn direct_pass(level: u32, pass: u32) -> bool {
    match pass {
        0x12e | 0x15d | 0x175 => level >= 1,
        0x142 | 0x150 => level >= 2,
        _ => false,
    }
}

pub(super) fn fits<T>(count: u32, parts: &[T], check: impl FnMut(&T) -> bool) -> bool {
    count != 0 && parts.len() == count as usize && parts.iter().all(check)
}

#[derive(Default)]
pub(super) struct Counts {
    pub total: u64,
    pub valid: u64,
    pub cold: u64,
    pub lights: u64,
    pub other: u64,
    pub blocked: u64,
    pub refused: u64,
    pub camera: u64,
}

pub(super) struct Monitor<K, V> {
    pub counts: [Counts; 3],
    entries: HashMap<K, (V, Vec<u32>)>,
    pauses: HashMap<K, (u64, u64)>,
}

impl<K, V> Default for Monitor<K, V> {
    fn default() -> Self {
        Self {
            counts: Default::default(),
            entries: HashMap::new(),
            pauses: HashMap::new(),
        }
    }
}

impl<K: Eq + Hash + Copy, V> Monitor<K, V> {
    pub fn clear(&mut self) {
        self.entries.clear();
    }
    pub fn invalidate(&mut self, gone: &[u32]) {
        if gone.is_empty() || self.entries.is_empty() {
            return;
        }
        let gone: std::collections::HashSet<_> = gone.iter().copied().collect();
        self.entries
            .retain(|_, (_, ids)| !ids.iter().any(|id| gone.contains(id)));
    }
    pub fn store(&mut self, key: K, value: V, objects: Vec<u32>) {
        if self.entries.len() >= 8192 {
            self.clear();
        }
        self.entries.insert(key, (value, objects));
    }
    pub fn get(&mut self, key: &K) -> Option<&mut V> {
        self.entries.get_mut(key).map(|(v, _)| v)
    }
    pub fn blocked(&self, key: &K, frame: u64) -> bool {
        self.pauses
            .get(key)
            .is_some_and(|&(n, end)| n >= 3 && frame < end)
    }
    pub fn refuse(&mut self, key: K, frame: u64) {
        if self.pauses.len() > 8192 {
            self.pauses.clear();
        }
        self.pauses.insert(key, (3, frame + 300));
    }
    // Same three lighting misses in 60 frames and 300-frame pause as the extractor.
    pub fn miss(&mut self, i: usize, key: K, frame: u64, reason: usize) -> bool {
        match reason {
            0 => self.counts[i].cold += 1,
            3 => {
                self.counts[i].lights += 1;
                if self.pauses.len() > 8192 {
                    self.pauses.clear();
                }
                let entry = self.pauses.entry(key).or_insert((0, frame));
                if entry.0 >= 3 || frame.saturating_sub(entry.1) > 60 {
                    *entry = (0, frame);
                }
                entry.0 += 1;
                if entry.0 >= 3 {
                    entry.1 = frame + 300;
                    return true;
                }
            }
            _ => self.counts[i].other += 1,
        }
        false
    }
    pub fn report(&mut self, frame: u64) -> Option<String> {
        if frame == 0 || frame % 60 != 0 {
            return None;
        }
        let counts = std::mem::take(&mut self.counts);
        let valid: u64 = counts.iter().map(|c| c.valid).sum();
        let total: u64 = counts.iter().map(|c| c.total).sum();
        if total == 0 {
            return None;
        }
        use std::fmt::Write;
        let mut line = format!(
            "[skin-probe] cuadros={}-{} validas={valid}/{total}",
            frame - 59,
            frame
        );
        for (pass, c) in PASSES.into_iter().zip(counts) {
            let rejected = c.total - c.valid - c.cold - c.lights - c.other - c.blocked;
            let _ = write!(
                line,
                " {pass:x}={}/{} filtro={rejected} pausa={} fria={} luz={} otra={} fallidas={} sin_camara={}",
                c.valid, c.total, c.blocked, c.cold, c.lights, c.other, c.refused, c.camera
            );
        }
        Some(line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_partition_must_fit() {
        assert!(fits(2, &[1, 2], |n| *n <= 2));
        assert!(!fits(2, &[1, 3], |n| *n <= 2));
        assert!(!fits(3, &[1, 2], |_| true));
        assert!(!fits(0, &[] as &[u32], |_| true));
    }
    #[test]
    fn exact_scope() {
        assert_eq!(index(SKIN_SHADER, 0x12e), Some(0));
        assert_eq!(index(SKIN_SHADER, 0x15d), Some(1));
        assert_eq!(index(SKIN_SHADER, 0x175), Some(2));
        assert_eq!(index(SKIN_SHADER, 0x174), None);
        assert_eq!(index(0, 0x175), None);
    }
    #[test]
    fn direct_passes_by_level() {
        for (value, level) in [
            (None, 0),
            (Some("0"), 0),
            (Some(" 1 "), 1),
            (Some("2"), 2),
            (Some("si"), 0),
        ] {
            assert_eq!(level_of(value), level);
        }
        for pass in PASSES {
            assert!(!direct_pass(0, pass) && direct_pass(1, pass) && direct_pass(2, pass));
        }
        for pass in [0x142, 0x150] {
            assert!(!direct_pass(1, pass) && direct_pass(2, pass));
        }
        for pass in [0x5c, 0x136, 0x16f, 0x254] {
            assert!(!direct_pass(2, pass));
        }
    }
    #[test]
    fn lifetimes() {
        let mut m = Monitor::default();
        m.store(1, 2, vec![10, 20]);
        m.store(2, 3, vec![30]);
        m.invalidate(&[20]);
        assert!(m.get(&1).is_none());
        assert_eq!(m.get(&2), Some(&mut 3));
        m.clear();
        assert!(m.get(&2).is_none());
    }
    #[test]
    fn throttle() {
        let mut m = Monitor::<_, ()>::default();
        for f in [1, 2, 64, 65] {
            assert!(!m.miss(0, 1, f, 3));
        }
        assert!(m.miss(0, 1, 66, 3));
        assert!(m.blocked(&1, 365));
        assert!(!m.blocked(&1, 366));
        m.refuse(2, 100);
        assert!(m.blocked(&2, 399));
        assert!(!m.blocked(&2, 400));
    }
    #[test]
    fn pooled_windows_include_rejections_and_keep_metadata() {
        let mut m = Monitor::default();
        m.counts[0].total = 3;
        m.miss(0, 1, 1, 0);
        m.store(1, 42, vec![]);
        m.counts[0].valid = 2;
        m.counts[1].total = 1;
        assert!(m.report(59).is_none());
        let line = m.report(60).unwrap();
        assert!(line.contains("validas=2/4 12e=2/3 filtro=0 pausa=0 fria=1"));
        assert!(line.contains("15d=0/1 filtro=1"));
        assert!(m.report(120).is_none());
        assert!(m.get(&1).is_some());
    }
}
