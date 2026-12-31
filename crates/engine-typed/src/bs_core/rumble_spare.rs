//! The rumble effect no longer in use, kept for the next one.
//!
//! `Controls`' rumble (`00a255b0`) allocates 0x24 bytes per effect and nothing ever frees them. The queue holds one
//! effect at a time, so two blocks are enough: the attached one and the one it replaced. The attached block is never
//! rewritten, and nothing is freed.

use std::sync::atomic::{AtomicU32, Ordering};

pub(super) struct Spare(AtomicU32);

impl Spare {
    pub(super) const fn new() -> Spare {
        Spare(AtomicU32::new(0))
    }

    /// The block to fill now, if there is one that isn't `attached` to the queue.
    pub(super) fn take(&self, attached: [u32; 2]) -> Option<u32> {
        let block = self.0.swap(0, Ordering::Relaxed);
        (block != 0 && !attached.contains(&block)).then_some(block)
    }

    /// After attaching `now` to both channels: what they held before is free to reuse if it was one same block.
    pub(super) fn keep(&self, before: [u32; 2], now: u32) {
        let [a, b] = before;
        if a != 0 && a == b && a != now {
            self.0.store(a, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Spare;

    /// Many effects in a row use two blocks, and never the attached one.
    #[test]
    fn two_blocks_are_enough() {
        let (spare, mut made, mut queue) = (Spare::new(), 1u32, [0x100u32; 2]);
        for _ in 0..1000 {
            let block = spare.take(queue).unwrap_or_else(|| {
                made += 1;
                made * 0x100
            });
            assert!(!queue.contains(&block));
            spare.keep(queue, block);
            queue = [block; 2];
        }
        assert_eq!(made, 2);
    }

    #[test]
    fn a_failed_or_split_queue_keeps_nothing() {
        let spare = Spare::new();
        spare.keep([0, 0], 0x100);
        spare.keep([0x100, 0x200], 0x300);
        spare.keep([0x100, 0x100], 0x100);
        assert_eq!(spare.take([0, 0]), None);
        spare.keep([0x100, 0x100], 0x200);
        assert_eq!(spare.take([0x100, 0x200]), None);
    }
}
