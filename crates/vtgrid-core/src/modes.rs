//! The mode set (`Screen.mode`): any integers (DEC private modes are stored shifted left by
//! 5), with fast flags for the six the screen consults.

use alloc::collections::BTreeSet;

pub const LNM: i64 = 20;
pub const IRM: i64 = 4;
pub const DECTCEM: i64 = 800;
pub const DECSCNM: i64 = 160;
pub const DECOM: i64 = 192;
pub const DECAWM: i64 = 224;
pub const DECCOLM: i64 = 96;

const FLAGGED: [i64; 6] = [LNM, IRM, DECTCEM, DECSCNM, DECOM, DECAWM];

/// A set of mode numbers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModeSet {
    set: BTreeSet<i64>,
    flags: u8,
}

fn bit(mode: i64) -> u8 {
    FLAGGED
        .iter()
        .position(|&m| m == mode)
        .map_or(0, |i| 1 << i)
}

impl ModeSet {
    /// The empty set.
    pub fn new() -> ModeSet {
        ModeSet {
            set: BTreeSet::new(),
            flags: 0,
        }
    }

    /// `{DECAWM, DECTCEM}`, the set after `reset()`.
    pub fn after_reset() -> ModeSet {
        ModeSet::from_iter([DECAWM, DECTCEM])
    }

    /// Whether `mode` is in the set.
    #[inline]
    pub fn contains(&self, mode: i64) -> bool {
        match bit(mode) {
            0 => self.set.contains(&mode),
            b => self.flags & b != 0,
        }
    }

    pub fn insert(&mut self, mode: i64) {
        self.flags |= bit(mode);
        self.set.insert(mode);
    }

    pub fn remove(&mut self, mode: i64) {
        self.flags &= !bit(mode);
        self.set.remove(&mode);
    }

    /// The modes, ascending.
    pub fn iter(&self) -> impl Iterator<Item = i64> + '_ {
        self.set.iter().copied()
    }

    pub fn len(&self) -> usize {
        self.set.len()
    }

    pub fn is_empty(&self) -> bool {
        self.set.is_empty()
    }
}

impl FromIterator<i64> for ModeSet {
    fn from_iter<I: IntoIterator<Item = i64>>(iter: I) -> ModeSet {
        let mut m = ModeSet::new();
        for mode in iter {
            m.insert(mode);
        }
        m
    }
}
