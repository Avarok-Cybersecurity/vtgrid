//! A sparse map from `i64` keys to small `Copy` values, shaped like pyte's dicts: keys inside
//! the screen (`0 <= key < limit`, the limit being `columns` for cells and `lines` for rows)
//! live in a dense vector, every other key in a vector kept in insertion order (pyte's dict
//! order is observable for those, spec 07 `after_event`).

use alloc::vec::Vec;

/// A value with a reserved "vacant" representation for the dense part.
pub(crate) trait Slot: Copy + PartialEq {
    const VACANT: Self;
}

/// Keys at or above this always go to the ordered part, whatever the limit.
const DENSE_MAX: i64 = 1 << 16;

#[derive(Clone, Debug)]
pub(crate) struct Keyed<T> {
    dense: Vec<T>,
    present: usize,
    extra: Vec<(i64, T)>,
}

impl<T: Slot> Keyed<T> {
    pub(crate) fn new() -> Keyed<T> {
        Keyed {
            dense: Vec::new(),
            present: 0,
            extra: Vec::new(),
        }
    }

    #[inline]
    fn dense_index(&self, key: i64) -> Option<usize> {
        if key >= 0 && (key as u64) < self.dense.len() as u64 {
            Some(key as usize)
        } else {
            None
        }
    }

    #[inline]
    pub(crate) fn get(&self, key: i64) -> Option<T> {
        if let Some(i) = self.dense_index(key) {
            let v = self.dense[i];
            if v != T::VACANT {
                return Some(v);
            }
        }
        if self.extra.is_empty() {
            return None;
        }
        self.extra.iter().find(|e| e.0 == key).map(|e| e.1)
    }

    pub(crate) fn contains(&self, key: i64) -> bool {
        self.get(key).is_some()
    }

    /// Inserts or replaces; an existing key keeps its place. Returns the old value.
    #[inline]
    pub(crate) fn set(&mut self, key: i64, value: T, limit: i64) -> Option<T> {
        if let Some(i) = self.dense_index(key) {
            let old = self.dense[i];
            if old != T::VACANT {
                self.dense[i] = value;
                return Some(old);
            }
        }
        if !self.extra.is_empty() {
            if let Some(e) = self.extra.iter_mut().find(|e| e.0 == key) {
                return Some(core::mem::replace(&mut e.1, value));
            }
        }
        if key >= 0 && key < limit && key < DENSE_MAX {
            let i = key as usize;
            if i >= self.dense.len() {
                self.dense.resize(i + 1, T::VACANT);
            }
            self.dense[i] = value;
            self.present += 1;
        } else {
            self.extra.push((key, value));
        }
        None
    }

    /// Removes a key, returning its value.
    pub(crate) fn take(&mut self, key: i64) -> Option<T> {
        if let Some(i) = self.dense_index(key) {
            let old = self.dense[i];
            if old != T::VACANT {
                self.dense[i] = T::VACANT;
                self.present -= 1;
                return Some(old);
            }
        }
        let pos = self.extra.iter().position(|e| e.0 == key)?;
        Some(self.extra.remove(pos).1)
    }

    pub(crate) fn clear(&mut self) {
        self.dense.clear();
        self.present = 0;
        self.extra.clear();
    }

    pub(crate) fn len(&self) -> usize {
        self.present + self.extra.len()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Every entry: dense keys ascending, then the others in insertion order.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (i64, T)> + '_ {
        let dense = self
            .dense
            .iter()
            .enumerate()
            .filter(|(_, v)| **v != T::VACANT)
            .map(|(i, v)| (i as i64, *v));
        dense.chain(self.extra.iter().copied())
    }

    /// Every key, in [`Keyed::iter`] order.
    pub(crate) fn keys(&self) -> impl Iterator<Item = i64> + '_ {
        self.iter().map(|(k, _)| k)
    }

    /// Keys within `lo..hi` present, ascending (for range operations on a few keys).
    pub(crate) fn keys_in(&self, lo: i64, hi: i64) -> Vec<i64> {
        let mut out: Vec<i64> = self.keys().filter(|k| *k >= lo && *k < hi).collect();
        out.sort_unstable();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    impl Slot for u32 {
        const VACANT: u32 = u32::MAX;
    }

    #[test]
    fn dense_and_ordered_parts() {
        let mut k: Keyed<u32> = Keyed::new();
        k.set(5, 1, 3);
        k.set(4, 2, 3);
        k.set(1, 3, 3);
        k.set(-1, 4, 3);
        assert_eq!(
            k.iter().collect::<Vec<_>>(),
            [(1, 3), (5, 1), (4, 2), (-1, 4)]
        );
        assert_eq!(k.set(5, 9, 10), Some(1));
        assert_eq!(k.get(5), Some(9));
        assert_eq!(k.take(4), Some(2));
        assert_eq!(k.take(4), None);
        assert_eq!(k.len(), 3);
        assert_eq!(k.keys_in(0, 10), [1, 5]);
    }
}
