//! pyte's SGR tables (`pyte.graphics`, spec 01/06; the values are compared against
//! `conformance/constants.json` by a test).

use alloc::string::String;

/// Colour names in id order: the core interns these first, so their ids are fixed.
pub const COLOR_NAMES: [&str; 18] = [
    "default",
    "black",
    "red",
    "green",
    "brown",
    "blue",
    "magenta",
    "cyan",
    "white",
    "brightblack",
    "brightred",
    "brightgreen",
    "brightbrown",
    "brightblue",
    "brightmagenta",
    "brightcyan",
    "brightwhite",
    "bfightmagenta",
];

/// Colour id of `"default"`.
pub const DEFAULT_COLOR: u32 = 0;

/// `FG_ANSI` (30-37, 39) as a colour id.
pub fn fg_ansi(a: i64) -> Option<u32> {
    match a {
        30..=37 => Some(1 + (a - 30) as u32),
        39 => Some(DEFAULT_COLOR),
        _ => None,
    }
}

/// `BG_ANSI` (40-47, 49) as a colour id.
pub fn bg_ansi(a: i64) -> Option<u32> {
    match a {
        40..=47 => Some(1 + (a - 40) as u32),
        49 => Some(DEFAULT_COLOR),
        _ => None,
    }
}

/// `FG_AIXTERM` (90-97) as a colour id.
pub fn fg_aixterm(a: i64) -> Option<u32> {
    match a {
        90..=97 => Some(9 + (a - 90) as u32),
        _ => None,
    }
}

/// `BG_AIXTERM` (100-107; 105 is the misspelt `bfightmagenta`) as a colour id.
pub fn bg_aixterm(a: i64) -> Option<u32> {
    match a {
        105 => Some(17),
        100..=107 => Some(9 + (a - 100) as u32),
        _ => None,
    }
}

/// `TEXT`: the flag bit an attribute sets (`true`) or clears (`false`).
pub fn text(a: i64) -> Option<(u8, bool)> {
    use crate::style::Flags as F;
    Some(match a {
        1 => (F::BOLD, true),
        3 => (F::ITALICS, true),
        4 => (F::UNDERSCORE, true),
        5 => (F::BLINK, true),
        7 => (F::REVERSE, true),
        9 => (F::STRIKETHROUGH, true),
        22 => (F::BOLD, false),
        23 => (F::ITALICS, false),
        24 => (F::UNDERSCORE, false),
        25 => (F::BLINK, false),
        27 => (F::REVERSE, false),
        29 => (F::STRIKETHROUGH, false),
        _ => return None,
    })
}

const SYSTEM: [u32; 16] = [
    0x000000, 0xcd0000, 0x00cd00, 0xcdcd00, 0x0000ee, 0xcd00cd, 0x00cdcd, 0xe5e5e5, 0x7f7f7f,
    0xff0000, 0x00ff00, 0xffff00, 0x5c5cff, 0xff00ff, 0x00ffff, 0xffffff,
];
const VALUERANGE: [u32; 6] = [0, 95, 135, 175, 215, 255];

/// `FG_BG_256[i]` as `0xRRGGBB`, for `0 <= i < 256`.
pub fn palette(i: usize) -> u32 {
    match i {
        0..=15 => SYSTEM[i],
        16..=231 => {
            let n = i - 16;
            (VALUERANGE[n / 36] << 16) | (VALUERANGE[n / 6 % 6] << 8) | VALUERANGE[n % 6]
        }
        _ => {
            let v = 8 + 10 * (i as u32 - 232);
            (v << 16) | (v << 8) | v
        }
    }
}

/// Appends `"%02x" % v` as Python formats it (a sign, no clamping: `-1` is `"-1"`, 256 is
/// `"100"`).
pub fn push_hex2(out: &mut String, v: i64) {
    use core::fmt::Write;
    let digits = v.unsigned_abs();
    let r = if v < 0 {
        write!(out, "-{digits:x}")
    } else {
        write!(out, "{digits:02x}")
    };
    debug_assert!(r.is_ok());
}

/// The 6-hex-digit palette string `FG_BG_256[i]`.
pub fn palette_hex(i: usize) -> String {
    let rgb = palette(i);
    let mut s = String::with_capacity(6);
    for shift in [16, 8, 0] {
        push_hex2(&mut s, i64::from((rgb >> shift) & 0xff));
    }
    s
}
