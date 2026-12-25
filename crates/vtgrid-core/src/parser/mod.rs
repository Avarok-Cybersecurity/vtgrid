//! The stream state machine of spec 03: resumable across feeds (every state survives a chunk
//! boundary), driven by [`Tables`], emitting [`Event`]s into a [`Sink`]. Text runs are
//! borrowed slices of the input; CSI parameters are `u16` capped at 9999.

mod states;

use alloc::string::String;
use alloc::vec::Vec;

use crate::tables::{Handler, Tables};

/// One listener call, as the stream would make it (spec 04 "What the listener receives").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event<'a> {
    /// `draw(run)`: a maximal text run within one feed.
    Draw(&'a str),
    /// A table handler (or `debug` for an unknown sequence): `handler(*params)`, with
    /// `private=True` when `private`. `params` is empty for C0, `ESC x` and `ESC # x`, and
    /// has at least one value for CSI.
    Call {
        handler: Handler,
        params: &'a [u16],
        private: bool,
    },
    /// `define_charset(code, mode=mode)` (`ESC (`/`ESC )` while `use_utf8` is false).
    DefineCharset { code: char, mode: char },
    /// `set_title(param)`.
    SetTitle(&'a str),
    /// `set_icon_name(param)`.
    SetIconName(&'a str),
}

/// Where the parser sends what it recognises.
pub trait Sink {
    type Error;
    /// One listener call. An error aborts the rest of the chunk and resets the parser.
    fn event(&mut self, event: Event<'_>) -> Result<(), Self::Error>;
    /// `ESC % code`: the stream's own `select_other_charset(code)`; it may change
    /// `use_utf8`, which takes effect for parsing immediately. See
    /// [`crate::decode::select_other_charset`] for `ByteStream`'s; a text `Stream`'s does
    /// nothing.
    fn select_other_charset(&mut self, code: char, use_utf8: &mut bool) -> Result<(), Self::Error>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum State {
    Ground,
    Escape,
    Sharp,
    Percent,
    Charset(char),
    Csi,
    CsiDollar,
    OscCode,
    Osc,
    OscEsc,
}

/// The parser: its tables, its state and the stream's `use_utf8` flag.
#[derive(Clone, Debug)]
pub struct Parser {
    tables: Tables,
    /// `Stream.use_utf8`: SO/SI and `ESC (`/`ESC )` are ignored while it is true.
    pub use_utf8: bool,
    pub(crate) state: State,
    pub(crate) params: Vec<u16>,
    pub(crate) current: u32,
    pub(crate) private: bool,
    pub(crate) osc_code: char,
    pub(crate) osc: String,
    special_ascii: u128,
    special_other: Vec<char>,
    special_beyond_c2: bool,
}

const ESC: char = '\x1b';
const CSI_C1: char = '\u{9b}';
const OSC_C1: char = '\u{9d}';

impl Parser {
    /// A parser in ground state with these tables (the snapshot `attach` takes).
    pub fn new(tables: Tables, use_utf8: bool) -> Parser {
        let mut p = Parser {
            tables,
            use_utf8,
            state: State::Ground,
            params: Vec::new(),
            current: 0,
            private: false,
            osc_code: '\0',
            osc: String::new(),
            special_ascii: 0,
            special_other: Vec::new(),
            special_beyond_c2: false,
        };
        p.index_tables();
        p
    }

    /// The tables in use.
    pub fn tables(&self) -> &Tables {
        &self.tables
    }

    /// Replaces the tables (a re-`attach`) and resets to ground state.
    pub fn set_tables(&mut self, tables: Tables) {
        self.tables = tables;
        self.index_tables();
        self.reset();
    }

    /// Back to ground state, discarding any half-parsed sequence.
    pub fn reset(&mut self) {
        self.state = State::Ground;
        self.params.clear();
        self.current = 0;
        self.private = false;
        self.osc.clear();
    }

    /// Whether the parser is in ground state (no sequence in progress).
    pub fn is_ground(&self) -> bool {
        self.state == State::Ground
    }

    fn index_tables(&mut self) {
        let mut ascii: u128 = (1 << 0) | (1 << 0x7f) | (1 << 0x1b);
        let mut other = alloc::vec![CSI_C1, OSC_C1];
        for (c, _) in self.tables.basic.entries() {
            if (c as u32) < 128 {
                ascii |= 1 << (c as u32);
            }
        }
        other.extend(self.tables.basic.non_ascii_keys());
        self.special_beyond_c2 = other.iter().any(|&c| !('\u{80}'..='\u{bf}').contains(&c));
        self.special_ascii = ascii;
        self.special_other = other;
    }

    /// Parses one chunk. On a sink error the rest of the chunk is discarded, the parser is
    /// reset to ground state and the error is returned.
    pub fn feed<S: Sink>(&mut self, text: &str, sink: &mut S) -> Result<(), S::Error> {
        let result = self.run(text, sink);
        if result.is_err() {
            self.reset();
        }
        result
    }

    fn run<S: Sink>(&mut self, text: &str, sink: &mut S) -> Result<(), S::Error> {
        let mut i = 0;
        while i < text.len() {
            if self.state == State::Ground {
                let end = self.text_end(text, i);
                if end > i {
                    sink.event(Event::Draw(&text[i..end]))?;
                    i = end;
                    continue;
                }
            }
            let ch = text[i..].chars().next().unwrap_or('\0');
            i += ch.len_utf8();
            self.step(ch, sink)?;
        }
        Ok(())
    }

    /// The end of the text run starting at `i` (spec 03 ground rule 4).
    fn text_end(&self, text: &str, mut i: usize) -> usize {
        let bytes = text.as_bytes();
        while i < bytes.len() {
            let b = bytes[i];
            if b < 0x80 {
                if self.special_ascii >> b & 1 != 0 {
                    return i;
                }
                i += 1;
                continue;
            }
            let len = utf8_len(b);
            if b == 0xC2 || self.special_beyond_c2 {
                let ch = text[i..].chars().next().unwrap_or('\0');
                if self.special_other.contains(&ch) {
                    return i;
                }
            }
            i += len;
        }
        i
    }
}

fn utf8_len(lead: u8) -> usize {
    match lead {
        0xF0..=0xFF => 4,
        0xE0..=0xEF => 3,
        _ => 2,
    }
}
