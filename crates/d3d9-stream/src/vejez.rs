//! Lets a cache's oldest entries go a few at a time, so that it never has to be emptied at once.
//!
//! The draw templates (`engine-typed`'s `draw::extract`) were all dropped when they passed their
//! maximum: the render thread freed thousands in one go and the game captured the whole view again.

use std::collections::{HashMap, VecDeque};
use std::hash::{BuildHasher, Hash};

/// When entries go, and how many a call.
#[derive(Clone, Copy, Debug)]
pub struct Limites {
    /// Above this many entries, up to `pocas` go.
    pub blando: usize,
    /// Above this many, up to `muchas`.
    pub duro: usize,
    pub pocas: usize,
    pub muchas: usize,
    /// The most entries looked at in a call.
    pub vistas: usize,
}

/// The keys of a cache in the order they came, those seen in use put back at the end.
pub struct Cola<K>(VecDeque<K>);

impl<K> Default for Cola<K> {
    fn default() -> Self {
        Self(VecDeque::new())
    }
}

impl<K: Copy + Eq + Hash> Cola<K> {
    /// `k`, not in the cache until now, was added.
    pub fn nueva(&mut self, k: K) {
        self.0.push_back(k);
    }

    /// The cache was emptied.
    pub fn vaciar(&mut self) {
        self.0.clear();
    }

    /// Takes from `cache` the oldest entries not `en_uso`, at most what `l` says, and gives them.
    /// Keys whose entry went by another way are dropped as they are met.
    pub fn retirar<V, S: BuildHasher>(
        &mut self,
        cache: &mut HashMap<K, V, S>,
        l: Limites,
        en_uso: impl Fn(&V) -> bool,
    ) -> Vec<V> {
        let mut fuera = Vec::new();
        // Keys that went and came back are here more than once.
        if self.0.len() > 2 * l.duro.max(cache.len()) {
            self.0.clear();
            self.0.extend(cache.keys().copied());
        }
        let tope = if cache.len() > l.duro {
            l.muchas
        } else if cache.len() > l.blando {
            l.pocas
        } else {
            return fuera;
        };
        for _ in 0..l.vistas.min(self.0.len()) {
            if fuera.len() >= tope || cache.len() <= l.blando {
                break;
            }
            let Some(k) = self.0.pop_front() else { break };
            match cache.get(&k) {
                None => {}
                Some(v) if en_uso(v) => self.0.push_back(k),
                Some(_) => fuera.extend(cache.remove(&k)),
            }
        }
        fuera
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const L: Limites = Limites {
        blando: 100,
        duro: 150,
        pocas: 4,
        muchas: 20,
        vistas: 64,
    };

    fn con(n: u32) -> (Cola<u32>, HashMap<u32, u32>) {
        let mut c = Cola::default();
        (0..n).for_each(|k| c.nueva(k));
        (c, (0..n).map(|k| (k, k)).collect())
    }

    #[test]
    fn nothing_goes_below_the_limit() {
        let (mut c, mut m) = con(100);
        assert!(c.retirar(&mut m, L, |_| false).is_empty());
        assert_eq!(m.len(), 100);
    }

    #[test]
    fn the_oldest_go_a_few_at_a_time() {
        let (mut c, mut m) = con(110);
        assert_eq!(c.retirar(&mut m, L, |_| false), [0, 1, 2, 3]);
        while !c.retirar(&mut m, L, |_| false).is_empty() {}
        assert_eq!(m.len(), 100);
        let (mut c, mut m) = con(200);
        assert_eq!(c.retirar(&mut m, L, |_| false).len(), 20);
    }

    #[test]
    fn those_in_use_stay_and_the_looks_are_bounded() {
        let (mut c, mut m) = con(110);
        assert_eq!(c.retirar(&mut m, L, |&v| v < 10), [10, 11, 12, 13]);
        let (mut c, mut m) = con(200);
        let vistas = std::cell::Cell::new(0);
        let en_uso = |_: &u32| {
            vistas.set(vistas.get() + 1);
            true
        };
        assert!(c.retirar(&mut m, L, en_uso).is_empty());
        assert_eq!((m.len(), vistas.get()), (200, 64));
    }

    #[test]
    fn keys_gone_by_another_way_are_dropped_and_repeats_do_not_grow() {
        let (mut c, mut m) = con(120);
        m.retain(|&k, _| k >= 10);
        assert_eq!(c.retirar(&mut m, L, |_| false), [10, 11, 12, 13]);
        for _ in 0..10_000 {
            m.remove(&119);
            m.insert(119, 119);
            c.nueva(119);
            c.retirar(&mut m, L, |_| false);
        }
        assert!(c.0.len() <= 2 * L.duro + 1, "{}", c.0.len());
        assert_eq!(m.len(), 100);
    }

    /// Walking on: new draws every frame, the last ones in use. It never reaches the old maximum.
    #[test]
    fn a_long_walk_stays_under_the_maximum() {
        let l = Limites {
            blando: 6_144,
            duro: 7_168,
            pocas: 8,
            muchas: 32,
            vistas: 256,
        };
        let (mut c, mut m) = (Cola::default(), HashMap::new());
        let mut k = 0u32;
        for cuadro in 0..20_000u32 {
            // 4 a frame, and a new area of 900 now and then.
            for _ in 0..if cuadro % 2_000 == 0 { 900 } else { 4 } {
                m.insert(k, cuadro);
                c.nueva(k);
                k += 1;
            }
            c.retirar(&mut m, l, |&v| cuadro - v < 120);
            assert!(m.len() <= 8_192, "{cuadro}: {}", m.len());
        }
        assert!(m.values().filter(|&&v| 19_999 - v < 120).count() >= 4 * 119);
    }
}
