//! Fuzzes parser plus screen: the first bytes choose the size (including 0 and negative),
//! history and page calls; the rest is fed as text in chunks. Nothing may panic or hang, and
//! `display` must either succeed or report pyte's error, and be the same for the text in one piece.
#![no_main]

use libfuzzer_sys::fuzz_target;
use vtgrid_core::dispatch::wrapped;
use vtgrid_core::width::wcwidth;
use vtgrid_core::{Method, Native, Ops, Parser, Tables, VecHost};

fuzz_target!(|data: &[u8]| {
    if data.len() < 4 {
        return;
    }
    let columns = i64::from(data[0] % 40) - 2;
    let lines = i64::from(data[1] % 20) - 2;
    let flags = data[2];
    let chunk = usize::from(data[3]).max(1);
    let text = String::from_utf8_lossy(&data[4..]);
    let make = || {
        if flags & 1 != 0 {
            Native::new_history(
                columns,
                lines,
                i64::from(flags >> 4),
                f64::from(flags >> 1 & 7) / 4.0,
                VecHost::new(),
            )
        } else {
            Some(Native::new(columns, lines, VecHost::new()))
        }
    };
    let Some(Ok(mut n)) = make() else { return };
    let mut parser = Parser::new(Tables::stock(), true);
    let chars: Vec<char> = text.chars().collect();
    let mut fine = true;
    for (i, piece) in chars.chunks(chunk).enumerate() {
        let s: String = piece.iter().collect();
        fine &= n.feed(&mut parser, &s).is_ok();
        if flags & 2 != 0 {
            let m = if i % 3 == 0 {
                Method::PrevPage
            } else {
                Method::NextPage
            };
            let _ = wrapped(&mut n, m, |o| {
                if m == Method::PrevPage {
                    o.prev_page()
                } else {
                    o.next_page()
                }
            });
        }
    }
    let display = n.screen.display();
    // An error ends the chunk it is in, a character that takes no cell may end the run it is in (as in
    // pyte), and paging depends on the chunks.
    let plain = |c: char| wcwidth(c) > 0 || matches!(c, '\x07'..='\x0f' | '\x1b' | '\u{9b}');
    if fine && flags & 2 == 0 && text.chars().all(plain) {
        let Some(Ok(mut whole)) = make() else { return };
        if whole
            .feed(&mut Parser::new(Tables::stock(), true), &text)
            .is_ok()
        {
            assert_eq!(whole.screen.display(), display);
        }
    }
    let _ = n.screen.drain_dirty();
});
