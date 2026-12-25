//! Dirty-line tracking. The screen never reads `dirty`; it only adds to it or replaces it
//! (`reset()` and paging assign a new set). The core records what changed since the last
//! drain, and the binding applies that to the Python set.

use alloc::collections::BTreeSet;
use alloc::vec::Vec;

const BITS: i64 = 4096;

/// Lines marked since the last drain, and whether the set was replaced meanwhile.
#[derive(Clone, Debug)]
pub struct DirtyLog {
    replaced: bool,
    bits: Vec<u64>,
    any_bits: bool,
    other: BTreeSet<i64>,
}

/// What [`DirtyLog::drain`] returns.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DirtyDrain {
    /// The set was replaced: the new set is exactly `lines`.
    pub replaced: bool,
    /// Lines to add, ascending.
    pub lines: Vec<i64>,
}

impl Default for DirtyLog {
    fn default() -> DirtyLog {
        DirtyLog::new()
    }
}

impl DirtyLog {
    pub fn new() -> DirtyLog {
        DirtyLog {
            replaced: false,
            bits: alloc::vec![0; (BITS / 64) as usize],
            any_bits: false,
            other: BTreeSet::new(),
        }
    }

    /// `dirty.add(y)`.
    #[inline]
    pub fn add(&mut self, y: i64) {
        if (0..BITS).contains(&y) {
            self.bits[(y / 64) as usize] |= 1 << (y % 64);
            self.any_bits = true;
        } else {
            self.other.insert(y);
        }
    }

    /// `dirty.update(range(lo, hi))`.
    pub fn add_range(&mut self, lo: i64, hi: i64) {
        let mut y = lo;
        while y < hi {
            if (0..BITS).contains(&y) && y % 64 == 0 && hi - y >= 64 {
                self.bits[(y / 64) as usize] = u64::MAX;
                self.any_bits = true;
                y += 64;
            } else {
                self.add(y);
                y += 1;
            }
        }
    }

    /// `dirty = set(range(lo, hi))`.
    pub fn replace_range(&mut self, lo: i64, hi: i64) {
        self.clear_marks();
        self.replaced = true;
        self.add_range(lo, hi);
    }

    fn clear_marks(&mut self) {
        if self.any_bits {
            self.bits.iter_mut().for_each(|w| *w = 0);
            self.any_bits = false;
        }
        self.other.clear();
    }

    /// What changed since the last drain; starts afresh.
    pub fn drain(&mut self) -> DirtyDrain {
        let mut lines: Vec<i64> = self.other.iter().copied().filter(|&y| y < 0).collect();
        if self.any_bits {
            for (w, word) in self.bits.iter().enumerate() {
                let mut bits = *word;
                while bits != 0 {
                    let b = bits.trailing_zeros();
                    lines.push(w as i64 * 64 + i64::from(b));
                    bits &= bits - 1;
                }
            }
        }
        lines.extend(self.other.iter().copied().filter(|&y| y >= 0));
        let replaced = self.replaced;
        self.replaced = false;
        self.clear_marks();
        DirtyDrain { replaced, lines }
    }
}

#[cfg(test)]
mod tests {
    use super::DirtyLog;

    #[test]
    fn add_replace_drain() {
        let mut d = DirtyLog::new();
        d.add(3);
        d.add(-2);
        d.add(5000);
        d.add_range(60, 130);
        let out = d.drain();
        assert!(!out.replaced);
        assert_eq!(out.lines.len(), 3 + 70);
        assert_eq!(out.lines[0], -2);
        assert_eq!(*out.lines.last().unwrap_or(&0), 5000);
        d.add(1);
        d.replace_range(0, 2);
        let out = d.drain();
        assert!(out.replaced);
        assert_eq!(out.lines, [0, 1]);
        assert_eq!(d.drain().lines, alloc::vec::Vec::<i64>::new());
    }
}
