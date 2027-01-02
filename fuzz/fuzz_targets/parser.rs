//! Fuzzes the parser alone: any bytes, decoded as a ByteStream would (UTF-8 or Latin-1 by the
//! first byte), fed in chunks cut where the second byte says. Nothing may panic, no text run is
//! empty, and text cut anywhere gives the same calls as in one piece.
#![no_main]

use libfuzzer_sys::fuzz_target;
use vtgrid_core::decode::{self, ByteDecoder};
use vtgrid_core::{Event, Parser, Sink, Tables};

struct Check<'a> {
    decoder: &'a mut ByteDecoder,
}

impl Sink for Check<'_> {
    type Error = ();
    fn event(&mut self, ev: Event<'_>) -> Result<(), ()> {
        if let Event::Draw(t) = ev {
            assert!(!t.is_empty());
        }
        Ok(())
    }
    fn select_other_charset(&mut self, code: char, use_utf8: &mut bool) -> Result<(), ()> {
        decode::select_other_charset(code, use_utf8, self.decoder);
        Ok(())
    }
}

/// The calls, with text runs that follow each other joined.
#[derive(Default)]
struct Calls(Vec<(bool, String)>);

impl Sink for Calls {
    type Error = ();
    fn event(&mut self, ev: Event<'_>) -> Result<(), ()> {
        match (ev, self.0.last_mut()) {
            (Event::Draw(t), Some((true, run))) => run.push_str(t),
            (Event::Draw(t), _) => self.0.push((true, t.to_owned())),
            (ev, _) => self.0.push((false, format!("{ev:?}"))),
        }
        Ok(())
    }
    fn select_other_charset(&mut self, code: char, use_utf8: &mut bool) -> Result<(), ()> {
        self.0.push((false, code.to_string()));
        *use_utf8 = code != '@';
        Ok(())
    }
}

fn calls<'a>(pieces: impl Iterator<Item = &'a str>, utf8: bool) -> Vec<(bool, String)> {
    let mut parser = Parser::new(Tables::stock(), utf8);
    let mut calls = Calls::default();
    for piece in pieces {
        let _ = parser.feed(piece, &mut calls);
    }
    calls.0
}

fuzz_target!(|data: &[u8]| {
    let Some((&flags, rest)) = data.split_first() else {
        return;
    };
    let Some((&chunk, rest)) = rest.split_first() else {
        return;
    };
    let mut parser = Parser::new(Tables::stock(), flags & 1 == 0);
    let mut decoder = ByteDecoder::new();
    for piece in rest.chunks(usize::from(chunk).max(1)) {
        let mut text = String::new();
        decoder.decode(piece, parser.use_utf8, &mut text);
        let _ = parser.feed(
            &text,
            &mut Check {
                decoder: &mut decoder,
            },
        );
    }
    let text = String::from_utf8_lossy(rest);
    let chars: Vec<char> = text.chars().collect();
    let cut: Vec<String> = chars
        .chunks(usize::from(chunk).max(1))
        .map(|c| c.iter().collect())
        .collect();
    let utf8 = flags & 1 == 0;
    assert_eq!(
        calls(cut.iter().map(String::as_str), utf8),
        calls(std::iter::once(&*text), utf8)
    );
});
