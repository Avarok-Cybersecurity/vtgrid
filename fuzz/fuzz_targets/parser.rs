//! Fuzzes the parser alone: any bytes, decoded as a ByteStream would (UTF-8 or Latin-1 by the
//! first byte), fed in chunks cut where the second byte says. Nothing may panic, and every
//! text run must be a non-empty slice of the input.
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
});
