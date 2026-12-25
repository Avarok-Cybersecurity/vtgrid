//! Interned cell styles: a `Char`'s `(fg, bg, bold, italics, underscore, strikethrough,
//! reverse, blink)`. Colours are interned strings because pyte's are strings (names, hex,
//! and whatever user code assigns).

use alloc::string::String;

use crate::graphics::{COLOR_NAMES, DEFAULT_COLOR};
use crate::intern::Interner;

/// The six boolean fields of a `Char`, as bits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Flags(pub u8);

impl Flags {
    pub const BOLD: u8 = 1;
    pub const ITALICS: u8 = 2;
    pub const UNDERSCORE: u8 = 4;
    pub const STRIKETHROUGH: u8 = 8;
    pub const REVERSE: u8 = 16;
    pub const BLINK: u8 = 32;
    /// The `Char` field names in field order with their bits.
    pub const FIELDS: [(&'static str, u8); 6] = [
        ("bold", Flags::BOLD),
        ("italics", Flags::ITALICS),
        ("underscore", Flags::UNDERSCORE),
        ("strikethrough", Flags::STRIKETHROUGH),
        ("reverse", Flags::REVERSE),
        ("blink", Flags::BLINK),
    ];

    /// Whether `bit` is set.
    pub fn has(self, bit: u8) -> bool {
        self.0 & bit != 0
    }

    /// With `bit` set to `on`.
    pub fn with(self, bit: u8, on: bool) -> Flags {
        Flags(if on { self.0 | bit } else { self.0 & !bit })
    }
}

/// A style: colour ids (see [`Styles::color_name`]) and flags.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Style {
    pub fg: u32,
    pub bg: u32,
    pub flags: Flags,
}

/// An interned [`Style`]. Id 0 is `Char(" ")`'s style (default colours, no flags).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StyleId(pub u32);

/// The style and colour tables of one screen.
#[derive(Clone, Debug)]
pub struct Styles {
    colors: Interner<String>,
    styles: Interner<Style>,
}

impl Default for Styles {
    fn default() -> Styles {
        Styles::new()
    }
}

impl Styles {
    /// Tables holding the fixed colour names and the default style.
    pub fn new() -> Styles {
        let mut colors = Interner::new();
        for name in COLOR_NAMES {
            colors.intern(name);
        }
        let mut styles = Interner::new();
        styles.intern(&Style {
            fg: DEFAULT_COLOR,
            bg: DEFAULT_COLOR,
            flags: Flags(0),
        });
        Styles { colors, styles }
    }

    /// The id of a colour string, interning it.
    pub fn color_id(&mut self, name: &str) -> u32 {
        self.colors.intern(name)
    }

    /// The colour string of an id.
    pub fn color_name(&self, id: u32) -> &str {
        self.colors.get(id)
    }

    /// The id of a style, interning it.
    pub fn intern(&mut self, style: Style) -> StyleId {
        StyleId(self.styles.intern(&style))
    }

    /// The style of an id.
    pub fn get(&self, id: StyleId) -> Style {
        *self.styles.get(id.0)
    }

    /// The id of a colour string if it is already interned.
    pub fn find_color(&self, name: &str) -> Option<u32> {
        self.colors.lookup(name)
    }
}
