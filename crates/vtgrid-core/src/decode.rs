//! `ByteStream` decoding (spec 03 "ByteStream"): incremental UTF-8 with `errors="replace"`
//! (each maximal invalid subpart becomes one U+FFFD; an incomplete trailing sequence waits for
//! the next chunk) or Latin-1, chosen by `use_utf8` as it was when the chunk was fed.

use alloc::string::String;
use alloc::vec::Vec;

/// The pending bytes of an incomplete UTF-8 sequence.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ByteDecoder {
    pending: Vec<u8>,
}

impl ByteDecoder {
    /// A decoder with nothing pending.
    pub fn new() -> ByteDecoder {
        ByteDecoder {
            pending: Vec::new(),
        }
    }

    /// The bytes of an incomplete sequence held for the next chunk.
    pub fn pending(&self) -> &[u8] {
        &self.pending
    }

    /// Drops a held incomplete sequence (`ESC % @`).
    pub fn discard_pending(&mut self) {
        self.pending.clear();
    }

    /// Decodes one chunk, appending to `out`.
    pub fn decode(&mut self, input: &[u8], utf8: bool, out: &mut String) {
        if !utf8 {
            out.extend(input.iter().map(|&b| char::from(b)));
            return;
        }
        if self.pending.is_empty() {
            self.decode_utf8(input, out);
        } else {
            let mut joined = core::mem::take(&mut self.pending);
            joined.extend_from_slice(input);
            self.decode_utf8(&joined, out);
        }
    }

    fn decode_utf8(&mut self, mut rest: &[u8], out: &mut String) {
        loop {
            match core::str::from_utf8(rest) {
                Ok(s) => {
                    out.push_str(s);
                    return;
                }
                Err(e) => {
                    let (valid, tail) = rest.split_at(e.valid_up_to());
                    out.push_str(core::str::from_utf8(valid).unwrap_or_default());
                    match e.error_len() {
                        Some(n) => {
                            out.push('\u{fffd}');
                            rest = &tail[n..];
                        }
                        None => {
                            self.pending = tail.to_vec();
                            return;
                        }
                    }
                }
            }
        }
    }
}

/// `ByteStream.select_other_charset(code)`: `@` selects Latin-1 (and discards a pending
/// incomplete UTF-8 sequence), `G` and `8` select UTF-8, anything else is ignored.
pub fn select_other_charset(code: char, use_utf8: &mut bool, decoder: &mut ByteDecoder) {
    match code {
        '@' => {
            *use_utf8 = false;
            decoder.discard_pending();
        }
        'G' | '8' => *use_utf8 = true,
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(chunks: &[&[u8]]) -> alloc::vec::Vec<String> {
        let mut d = ByteDecoder::new();
        chunks
            .iter()
            .map(|c| {
                let mut s = String::new();
                d.decode(c, true, &mut s);
                s
            })
            .collect()
    }

    #[test]
    fn split_sequence_waits() {
        assert_eq!(run(&[b"\xe4\xb8", b"\xad"]), ["", "\u{4e2d}"]);
    }

    #[test]
    fn invalid_bytes_are_replaced_by_maximal_subpart() {
        assert_eq!(run(&[b"\xff"]), ["\u{fffd}"]);
        assert_eq!(run(&[b"\xc3", b"A"]), ["", "\u{fffd}A"]);
        assert_eq!(run(&[b"\xf0\x80\x80"]), ["\u{fffd}\u{fffd}\u{fffd}"]);
        assert_eq!(run(&[b"\xe4\xb8A"]), ["\u{fffd}A"]);
    }

    #[test]
    fn latin1_maps_each_byte() {
        let mut d = ByteDecoder::new();
        let mut s = String::new();
        d.decode(b"\x9b\xe9", false, &mut s);
        assert_eq!(s, "\u{9b}\u{e9}");
    }
}
