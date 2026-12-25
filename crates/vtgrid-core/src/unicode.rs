//! Unicode data the screen needs, bundled from CPython 3.12's `unicodedata` (Unicode 15.0.0)
//! by `scripts/gen-unicode.py`: canonical combining classes and NFC. The tables are sorted
//! fixed-width text records, binary-searched in place.

use alloc::string::String;
use alloc::vec::Vec;

/// A table of fixed-width records (`width` bytes including the newline).
#[derive(Clone, Copy)]
pub(crate) struct Records {
    data: &'static [u8],
    width: usize,
}

/// `data` itself, after checking at compile time that it is whole records of `width` bytes,
/// each ending in `\n`, with no `\r` anywhere (a CRLF checkout would shift every record).
pub(crate) const fn checked(data: &'static [u8], width: usize) -> &'static [u8] {
    assert!(
        data.len() % width == 0,
        "data table is not whole records (CRLF checkout?)"
    );
    let mut i = 0;
    while i < data.len() {
        assert!(
            data[i] != b'\r',
            "data table has a CR (check .gitattributes: eol=lf)"
        );
        if i % width == width - 1 {
            assert!(
                data[i] == b'\n',
                "data table record does not end in a newline"
            );
        }
        i += 1;
    }
    data
}

impl Records {
    pub(crate) const fn new(data: &'static [u8], width: usize) -> Records {
        Records {
            data: checked(data, width),
            width,
        }
    }

    fn len(&self) -> usize {
        self.data.len() / self.width
    }

    fn record(&self, i: usize) -> &'static [u8] {
        &self.data[i * self.width..(i + 1) * self.width]
    }

    /// The last record whose key is `<= target` (for run-length tables).
    pub(crate) fn last_at_or_below(
        &self,
        target: u64,
        key: impl Fn(&[u8]) -> u64,
    ) -> Option<&'static [u8]> {
        let (mut lo, mut hi) = (0, self.len());
        while lo < hi {
            let mid = (lo + hi) / 2;
            if key(self.record(mid)) <= target {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        lo.checked_sub(1).map(|i| self.record(i))
    }

    /// The record whose key equals `target`.
    pub(crate) fn find(&self, target: u64, key: impl Fn(&[u8]) -> u64) -> Option<&'static [u8]> {
        self.last_at_or_below(target, &key)
            .filter(|r| key(r) == target)
    }
}

/// The hexadecimal field at `start..start + len` of a record (`-` digits read as 0).
pub(crate) fn hex_field(rec: &[u8], start: usize, len: usize) -> u64 {
    rec[start..start + len].iter().fold(0, |acc, &b| {
        let d = match b {
            b'0'..=b'9' => b - b'0',
            b'a'..=b'f' => b - b'a' + 10,
            _ => 0,
        };
        acc * 16 + u64::from(d)
    })
}

fn dec_field(rec: &[u8], start: usize, len: usize) -> u64 {
    rec[start..start + len]
        .iter()
        .fold(0, |acc, &b| acc * 10 + u64::from(b.wrapping_sub(b'0')))
}

const CCC: Records = Records::new(include_bytes!("../data/ccc.ranges"), 11);
const DECOMP: Records = Records::new(include_bytes!("../data/decomp.table"), 21);
const COMPOSE: Records = Records::new(include_bytes!("../data/compose.table"), 21);

/// `unicodedata.combining(ch)`: the canonical combining class.
pub fn combining(ch: char) -> u8 {
    if (ch as u32) < 0x300 {
        return 0;
    }
    CCC.last_at_or_below(u64::from(ch as u32), |r| hex_field(r, 0, 6))
        .map_or(0, |r| dec_field(r, 7, 3) as u8)
}

const S_BASE: u32 = 0xAC00;
const L_BASE: u32 = 0x1100;
const V_BASE: u32 = 0x1161;
const T_BASE: u32 = 0x11A7;
const L_COUNT: u32 = 19;
const V_COUNT: u32 = 21;
const T_COUNT: u32 = 28;
const N_COUNT: u32 = V_COUNT * T_COUNT;
const S_COUNT: u32 = L_COUNT * N_COUNT;

fn decompose(ch: char, out: &mut Vec<char>) {
    let cp = ch as u32;
    if (S_BASE..S_BASE + S_COUNT).contains(&cp) {
        let s = cp - S_BASE;
        let jamo = [
            L_BASE + s / N_COUNT,
            V_BASE + s % N_COUNT / T_COUNT,
            T_BASE + s % T_COUNT,
        ];
        let n = if jamo[2] == T_BASE { 2 } else { 3 };
        out.extend(jamo[..n].iter().filter_map(|&c| char::from_u32(c)));
        return;
    }
    match DECOMP.find(u64::from(cp), |r| hex_field(r, 0, 6)) {
        Some(r) => {
            for (start, absent) in [(7, false), (14, r[14] == b'-')] {
                if !absent {
                    if let Some(c) = char::from_u32(hex_field(r, start, 6) as u32) {
                        decompose(c, out);
                    }
                }
            }
        }
        None => out.push(ch),
    }
}

fn compose_pair(a: char, b: char) -> Option<char> {
    let (a, b) = (a as u32, b as u32);
    if (L_BASE..L_BASE + L_COUNT).contains(&a) && (V_BASE..V_BASE + V_COUNT).contains(&b) {
        return char::from_u32(S_BASE + ((a - L_BASE) * V_COUNT + (b - V_BASE)) * T_COUNT);
    }
    if (S_BASE..S_BASE + S_COUNT).contains(&a)
        && (a - S_BASE) % T_COUNT == 0
        && (T_BASE + 1..T_BASE + T_COUNT).contains(&b)
    {
        return char::from_u32(a + (b - T_BASE));
    }
    let key = (u64::from(a) << 24) | u64::from(b);
    COMPOSE
        .find(key, |r| (hex_field(r, 0, 6) << 24) | hex_field(r, 7, 6))
        .and_then(|r| char::from_u32(hex_field(r, 14, 6) as u32))
}

/// `unicodedata.normalize("NFC", s)` (Unicode 15.0.0).
pub fn nfc(s: &str) -> String {
    let mut chars: Vec<char> = Vec::with_capacity(s.len());
    for ch in s.chars() {
        decompose(ch, &mut chars);
    }
    // Canonical ordering: a stable sort of each run of non-starters by class.
    let mut i = 1;
    while i < chars.len() {
        let (a, b) = (combining(chars[i - 1]), combining(chars[i]));
        if b != 0 && a > b {
            chars.swap(i - 1, i);
            i = i.saturating_sub(1).max(1);
        } else {
            i += 1;
        }
    }
    let mut out: Vec<char> = Vec::with_capacity(chars.len());
    let mut starter: Option<usize> = None;
    let mut last_class: u16 = 0;
    for ch in chars {
        let class = u16::from(combining(ch));
        if let Some(sp) = starter {
            let adjacent = sp + 1 == out.len();
            if adjacent || (last_class != 0 && last_class < class) {
                if let Some(c) = compose_pair(out[sp], ch) {
                    out[sp] = c;
                    continue;
                }
            }
        }
        if class == 0 {
            starter = Some(out.len());
        }
        last_class = class;
        out.push(ch);
    }
    out.into_iter().collect()
}
