//! Diagnostic only. Matching addresses cannot prove that resources or lights are unchanged.
//! Never use these keys to issue or skip a draw.
use std::cell::RefCell;
use std::collections::HashSet;
use std::sync::OnceLock;
use std::time::Duration;

pub(super) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("NVSW_CUENTA_B1").is_ok_and(|v| v.trim() == "1"))
}

#[derive(Clone, Copy, Default, Hash, PartialEq, Eq)]
pub(super) struct Key {
    pub geometry: u32,
    pub data: u32,
    pub buffer: u32,
    pub shader: u32,
    pub material: u32,
    pub pass: u32,
    pub order: u32,
    pub world: [u32; 13],
}

const LIMIT: usize = 2048;

#[derive(Default)]
struct Counter {
    previous: HashSet<Key>,
    current: HashSet<Key>,
    started: bool,
    frames: u32,
    calls: [u64; 3],
    ns: [u64; 3],
    overflow: u64,
}

impl Counter {
    fn begin(&mut self) -> Option<String> {
        if !self.started {
            self.started = true;
            return None;
        }
        std::mem::swap(&mut self.previous, &mut self.current);
        self.current.clear();
        self.frames += 1;
        if self.frames < 120 {
            return None;
        }
        // Keep the previous frame across reports. Columns: standard, eligible, repeated.
        let line = format!(
            "B1 frames={} calls={:?} ns={:?} overflow={}",
            self.frames, self.calls, self.ns, self.overflow
        );
        self.frames = 0;
        self.calls = [0; 3];
        self.ns = [0; 3];
        self.overflow = 0;
        Some(line)
    }

    fn note(&mut self, key: Option<Key>, elapsed: Duration) {
        if !self.started {
            return;
        }
        let repeated = key.is_some_and(|k| {
            if self.current.len() < LIMIT {
                self.current.insert(k);
            } else if !self.current.contains(&k) {
                self.overflow += 1;
            }
            self.previous.contains(&k)
        });
        for (i, hit) in [true, key.is_some(), repeated].into_iter().enumerate() {
            if hit {
                self.calls[i] += 1;
                self.ns[i] += elapsed.as_nanos() as u64;
            }
        }
    }
}

thread_local! {
    static COUNTER: RefCell<Counter> = RefCell::new(Counter::default());
}

pub(super) fn begin() -> Option<String> {
    COUNTER.with(|c| c.borrow_mut().begin())
}

pub(super) fn note(key: Option<Key>, elapsed: Duration) {
    COUNTER.with(|c| c.borrow_mut().note(key, elapsed));
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: Duration = Duration::from_nanos(7);

    #[test]
    fn only_adjacent_frames_and_only_eligible_calls() {
        let k = Some(Key::default());
        note(k, DT);
        begin();
        note(None, DT);
        note(k, DT);
        note(k, DT);
        begin();
        note(k, DT);
        begin();
        begin();
        note(k, DT);
        COUNTER.with(|c| {
            assert_eq!(c.borrow().calls, [5, 4, 1]);
            assert_eq!(c.borrow().ns, [35, 28, 7]);
        });
    }

    #[test]
    fn changed_inputs_do_not_match() {
        let mut c = Counter::default();
        let k = Key::default();
        c.begin();
        c.note(Some(k), DT);
        c.begin();
        for i in 0..13 {
            let mut moved = k;
            moved.world[i] = 1;
            c.note(Some(moved), DT);
        }
        for changed in [
            Key { shader: 1, ..k },
            Key { material: 1, ..k },
            Key { buffer: 1, ..k },
            Key { data: 1, ..k },
            Key { pass: 1, ..k },
            Key { order: 1, ..k },
            Key { geometry: 1, ..k },
        ] {
            c.note(Some(changed), DT);
        }
        assert_eq!(c.calls, [21, 21, 0]);
    }

    #[test]
    fn report_keeps_last_frame_and_resets_totals() {
        let mut c = Counter::default();
        c.begin();
        for _ in 0..119 {
            assert_eq!(c.begin(), None);
        }
        c.note(Some(Key::default()), DT);
        assert_eq!(
            c.begin().unwrap(),
            "B1 frames=120 calls=[1, 1, 0] ns=[7, 7, 0] overflow=0"
        );
        c.note(Some(Key::default()), DT);
        assert_eq!(c.calls, [1; 3]);
        assert_eq!(c.ns, [7; 3]);
    }

    #[test]
    fn bounded_storage_reports_lost_keys() {
        let mut c = Counter::default();
        c.begin();
        for geometry in 0..=LIMIT as u32 {
            c.note(
                Some(Key {
                    geometry,
                    ..Key::default()
                }),
                DT,
            );
        }
        assert_eq!(c.current.len(), LIMIT);
        assert_eq!(c.overflow, 1);
    }
}
