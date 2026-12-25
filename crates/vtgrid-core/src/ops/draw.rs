//! `draw` (spec 05a): charset translation, autowrap, insert mode, wide and combining
//! characters, and the early stop at a zero-width non-combining character or a control.

use alloc::string::String;

use super::{Arg, Ops, R};
use crate::cell::Cell;
use crate::dispatch::wrapped;
use crate::host::Host;
use crate::method::Method;
use crate::modes::{DECAWM, IRM};
use crate::unicode::combining;
use crate::width::wcwidth;

pub fn draw<O: Ops + ?Sized>(o: &mut O, data: &str) -> R<O> {
    for raw in data.chars() {
        let s = o.state();
        let ch = if s.charset != 0 {
            s.g1_charset.translate(raw)
        } else {
            s.g0_charset.translate(raw)
        };
        let w = wcwidth(ch);
        if s.cursor.x == s.columns {
            if s.mode.contains(DECAWM) {
                let y = s.cursor.y;
                s.dirty.add(y);
                wrapped(o, Method::CarriageReturn, |o| o.carriage_return())?;
                wrapped(o, Method::Linefeed, |o| o.linefeed())?;
            } else if w > 0 {
                s.cursor.x -= i64::from(w);
            }
        }
        if w > 0 && o.state().mode.contains(IRM) {
            wrapped(o, Method::InsertCharacters, |o| {
                o.insert_characters(Arg::Int(i64::from(w)))
            })?;
        }
        let s = o.state();
        let (x, y) = (s.cursor.x, s.cursor.y);
        let row = s.row(y);
        match w {
            1 | 2 => {
                let attrs = s.cursor.attrs;
                s.put(row, x, attrs.with_char(ch));
                if w == 2 && x.saturating_add(1) < s.columns {
                    let placeholder = Cell::from_str("", attrs.style, &mut s.texts);
                    s.put(row, x + 1, placeholder);
                }
                s.cursor.x = x.saturating_add(i64::from(w)).min(s.columns);
            }
            0 if combining(ch) != 0 => combine(o, x, y, ch)?,
            _ => break,
        }
    }
    let s = o.state();
    let y = s.cursor.y;
    s.dirty.add(y);
    Ok(())
}

/// A combining mark: NFC-joined to the previous cell (or the last cell of the previous line
/// at column 0; discarded at the origin). The cursor does not move.
fn combine<O: Ops + ?Sized>(o: &mut O, x: i64, y: i64, mark: char) -> R<O> {
    let s = o.state();
    let (ty, tx) = if x > 0 {
        (y, x - 1)
    } else if y > 0 {
        (y - 1, s.columns.saturating_sub(1))
    } else {
        return Ok(());
    };
    let row = s.row(ty);
    let old = s.cell_or_default(row, tx);
    let mut joined = String::new();
    old.data(&s.texts).push_to(&mut joined);
    joined.push(mark);
    let normal = o.host().nfc(&joined)?;
    let s = o.state();
    let cell = Cell::from_str(&normal, old.style, &mut s.texts);
    s.put(row, tx, cell);
    Ok(())
}
