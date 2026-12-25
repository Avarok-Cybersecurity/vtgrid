//! The four dispatch tables of a stream (spec 03): `basic` (C0 executes), `escape` (after
//! ESC), `sharp` (after `ESC #`) and `csi` (CSI final bytes). A `Stream` subclass may add,
//! remove or remap entries, naming methods the core knows or arbitrary ones.

use alloc::vec::Vec;

use crate::method::Method;

/// What a table entry names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handler {
    /// A method of pyte's `Screen`.
    Known(Method),
    /// Any other name; the index is the binding's (into its own list of names).
    Custom(u32),
}

/// One table: a map from a character to a handler.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table {
    ascii: [Option<Handler>; 128],
    other: Vec<(char, Handler)>,
}

impl Default for Table {
    fn default() -> Table {
        Table::new()
    }
}

impl Table {
    /// An empty table.
    pub fn new() -> Table {
        Table {
            ascii: [None; 128],
            other: Vec::new(),
        }
    }

    /// The handler for `ch`, if any.
    #[inline]
    pub fn get(&self, ch: char) -> Option<Handler> {
        match self.ascii.get(ch as usize) {
            Some(h) => *h,
            None => self.other.iter().find(|(c, _)| *c == ch).map(|(_, h)| *h),
        }
    }

    /// Adds or replaces the entry for `ch`.
    pub fn insert(&mut self, ch: char, handler: Handler) {
        if let Some(slot) = self.ascii.get_mut(ch as usize) {
            *slot = Some(handler);
        } else if let Some(entry) = self.other.iter_mut().find(|(c, _)| *c == ch) {
            entry.1 = handler;
        } else {
            self.other.push((ch, handler));
        }
    }

    /// Removes the entry for `ch`.
    pub fn remove(&mut self, ch: char) {
        if let Some(slot) = self.ascii.get_mut(ch as usize) {
            *slot = None;
        } else {
            self.other.retain(|(c, _)| *c != ch);
        }
    }

    /// Every entry, ASCII keys first in code point order, then the rest in insertion order.
    pub fn entries(&self) -> impl Iterator<Item = (char, Handler)> + '_ {
        let ascii = self
            .ascii
            .iter()
            .enumerate()
            .filter_map(|(i, h)| h.map(|h| (char::from(i as u8), h)));
        ascii.chain(self.other.iter().copied())
    }

    /// Keys outside ASCII (they need a slower scan in the text fast path).
    pub(crate) fn non_ascii_keys(&self) -> impl Iterator<Item = char> + '_ {
        self.other.iter().map(|(c, _)| *c)
    }

    fn from_pairs(pairs: &[(char, Method)]) -> Table {
        let mut t = Table::new();
        for &(c, m) in pairs {
            t.insert(c, Handler::Known(m));
        }
        t
    }
}

/// The four tables of a stream.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tables {
    pub basic: Table,
    pub escape: Table,
    pub sharp: Table,
    pub csi: Table,
}

impl Tables {
    /// pyte 0.8.2's `Stream` class tables.
    pub fn stock() -> Tables {
        use crate::tabledata::{BASIC, CSI, ESCAPE, SHARP};
        Tables {
            basic: Table::from_pairs(BASIC),
            escape: Table::from_pairs(ESCAPE),
            sharp: Table::from_pairs(SHARP),
            csi: Table::from_pairs(CSI),
        }
    }

    /// Every handler the four tables name, in table order (`basic`, `escape`, `sharp`,
    /// `csi`), with repeats: the order of pyte's non-strict attach check.
    pub fn handlers(&self) -> impl Iterator<Item = Handler> + '_ {
        [&self.basic, &self.escape, &self.sharp, &self.csi]
            .into_iter()
            .flat_map(|t| t.entries().map(|(_, h)| h))
    }

    /// The known methods of `Stream.events` for these tables: every table handler plus
    /// `define_charset`, `set_icon_name`, `set_title`, `draw` and `debug`, sorted, unique.
    pub fn event_methods(&self) -> Vec<Method> {
        let extra = [
            Method::DefineCharset,
            Method::SetIconName,
            Method::SetTitle,
            Method::Draw,
            Method::Debug,
        ];
        let mut out: Vec<Method> = self
            .handlers()
            .filter_map(|h| match h {
                Handler::Known(m) => Some(m),
                Handler::Custom(_) => None,
            })
            .chain(extra)
            .collect();
        out.sort_by_key(|m| m.name());
        out.dedup();
        out
    }
}
