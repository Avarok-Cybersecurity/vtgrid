//! Character sets (spec 06): the four maps of `pyte.charsets` (bundled from
//! `conformance/constants.json` into `data/charsets.table`) and any other translation table
//! user code assigns to `g0_charset`/`g1_charset`.

use alloc::vec::Vec;

use crate::unicode::hex_field;

/// A `g0_charset`/`g1_charset` value: a translation table indexed by code point.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Charset {
    /// `LAT1_MAP` (identity), `MAPS["B"]`.
    Lat1,
    /// `VT100_MAP` (DEC Special Graphics), `MAPS["0"]`.
    Vt100,
    /// `IBMPC_MAP`, `MAPS["U"]`.
    Ibmpc,
    /// `VAX42_MAP`, `MAPS["V"]`.
    Vax42,
    /// Any other string used as a table: code points below its length map through it.
    Custom(Vec<char>),
}

impl Charset {
    /// `pyte.charsets.MAPS[code]`.
    pub fn from_code(code: &str) -> Option<Charset> {
        Some(match code {
            "B" => Charset::Lat1,
            "0" => Charset::Vt100,
            "U" => Charset::Ibmpc,
            "V" => Charset::Vax42,
            _ => return None,
        })
    }

    /// The module-level name of a known map (`"LAT1_MAP"`, ...), `None` for a custom table.
    pub fn name(&self) -> Option<&'static str> {
        Some(match self {
            Charset::Lat1 => "LAT1_MAP",
            Charset::Vt100 => "VT100_MAP",
            Charset::Ibmpc => "IBMPC_MAP",
            Charset::Vax42 => "VAX42_MAP",
            Charset::Custom(_) => return None,
        })
    }

    /// A table given as a string: one of the known maps if equal to it, else custom.
    pub fn from_table(table: &[char]) -> Charset {
        for known in [
            Charset::Lat1,
            Charset::Vt100,
            Charset::Ibmpc,
            Charset::Vax42,
        ] {
            if table.len() == 256
                && table
                    .iter()
                    .enumerate()
                    .all(|(i, &c)| known.translate(char::from(i as u8)) == c)
            {
                return known;
            }
        }
        Charset::Custom(table.to_vec())
    }

    /// The table as characters (256 for the known maps).
    pub fn table(&self) -> Vec<char> {
        match self {
            Charset::Custom(t) => t.clone(),
            known => (0u8..=255)
                .map(|b| known.translate(char::from(b)))
                .collect(),
        }
    }

    fn index(&self) -> usize {
        match self {
            Charset::Lat1 | Charset::Custom(_) => 0,
            Charset::Vt100 => 1,
            Charset::Ibmpc => 2,
            Charset::Vax42 => 3,
        }
    }

    /// Whether translating through this table never changes a character.
    #[inline]
    pub fn is_identity(&self) -> bool {
        matches!(self, Charset::Lat1)
    }

    /// `ch.translate(table)` for one character.
    #[inline]
    pub fn translate(&self, ch: char) -> char {
        let cp = ch as usize;
        match self {
            Charset::Lat1 => ch,
            Charset::Custom(t) => t.get(cp).copied().unwrap_or(ch),
            known if cp < 256 => {
                let off = (known.index() * 256 + cp) * 5;
                let rec = &MAPS_BYTES[off..off + 5];
                char::from_u32(hex_field(rec, 0, 4) as u32).unwrap_or(ch)
            }
            _ => ch,
        }
    }
}

const MAPS_BYTES: &[u8] = crate::unicode::checked(include_bytes!("../data/charsets.table"), 5);

#[cfg(test)]
mod tests {
    use super::Charset;

    #[test]
    fn maps() {
        assert_eq!(Charset::Vt100.translate('q'), '\u{2500}');
        assert_eq!(Charset::Vt100.translate('_'), '\u{a0}');
        assert_eq!(Charset::Vt100.translate('A'), 'A');
        assert_eq!(Charset::Lat1.translate('\u{e9}'), '\u{e9}');
        assert_eq!(Charset::from_table(&Charset::Ibmpc.table()), Charset::Ibmpc);
    }
}
