//! A written cell (pyte's `Char`): its `data` string and an interned style, in 8 bytes.
//! `data` is one scalar (the common case), the empty string (a wide character's placeholder),
//! or an index into the screen's table of longer strings (combining sequences, or whatever
//! user code stored).

use alloc::string::String;

use crate::intern::Interner;
use crate::keyed::Slot;
use crate::style::StyleId;

const EMPTY: u32 = 0x11_0000;
const STRING_BASE: u32 = 0x11_0001;
const VACANT: u32 = u32::MAX;

/// A cell: `data` (encoded) and style.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Cell {
    data: u32,
    pub style: StyleId,
}

impl Slot for Cell {
    const VACANT: Cell = Cell {
        data: VACANT,
        style: StyleId(0),
    };
}

/// A cell's `data`, decoded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellData<'a> {
    /// Exactly one scalar.
    Char(char),
    /// Any other string (including `""`).
    Str(&'a str),
}

impl CellData<'_> {
    /// The first scalar, `None` for `""`.
    pub fn first(&self) -> Option<char> {
        match self {
            CellData::Char(c) => Some(*c),
            CellData::Str(s) => s.chars().next(),
        }
    }

    /// Appends the string to `out`.
    pub fn push_to(&self, out: &mut String) {
        match self {
            CellData::Char(c) => out.push(*c),
            CellData::Str(s) => out.push_str(s),
        }
    }
}

/// The table of multi-scalar cell strings of one screen.
#[derive(Clone, Debug, Default)]
pub struct Texts(Interner<String>);

impl Texts {
    pub fn new() -> Texts {
        Texts(Interner::new())
    }
}

impl Cell {
    /// A cell holding one scalar.
    #[inline]
    pub const fn from_char(ch: char, style: StyleId) -> Cell {
        Cell {
            data: ch as u32,
            style,
        }
    }

    /// A cell holding any string, interning it in `texts` if it is not one scalar.
    pub fn from_str(data: &str, style: StyleId, texts: &mut Texts) -> Cell {
        let mut chars = data.chars();
        let code = match (chars.next(), chars.next()) {
            (None, _) => EMPTY,
            (Some(c), None) => c as u32,
            _ => STRING_BASE.saturating_add(texts.0.intern(data)),
        };
        Cell { data: code, style }
    }

    /// The same data with another style (`_replace` of the style fields).
    #[inline]
    pub const fn with_style(self, style: StyleId) -> Cell {
        Cell {
            data: self.data,
            style,
        }
    }

    /// The same style with other data.
    #[inline]
    pub const fn with_char(self, ch: char) -> Cell {
        Cell {
            data: ch as u32,
            style: self.style,
        }
    }

    /// The decoded `data`.
    pub fn data<'t>(&self, texts: &'t Texts) -> CellData<'t> {
        match self.data {
            EMPTY => CellData::Str(""),
            c if c < EMPTY => CellData::Char(char::from_u32(c).unwrap_or('\u{fffd}')),
            i => CellData::Str(texts.0.get(i - STRING_BASE)),
        }
    }

    /// Whether `data` is exactly this scalar.
    #[inline]
    pub fn is_char(&self, ch: char) -> bool {
        self.data == ch as u32
    }
}
