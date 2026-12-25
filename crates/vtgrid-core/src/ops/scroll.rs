//! `index`, `reverse_index`, `linefeed`, `insert_lines`, `delete_lines` (spec 05a/05b). Rows
//! move by identity; vacated rows are absent.

use super::{Arg, Ops, R};
use crate::dispatch::wrapped;
use crate::method::Method;
use crate::modes::LNM;

/// `Screen.index` (the `HistoryScreen` override calls this after saving the top row).
pub fn screen_index<O: Ops + ?Sized>(o: &mut O) -> R<O> {
    let s = o.state();
    let (top, bottom) = s.region();
    if s.cursor.y == bottom {
        let mut r = top;
        while r < bottom {
            s.move_row(r, r + 1);
            r += 1;
        }
        s.grid.remove(bottom);
        let lines = s.lines;
        s.dirty.add_range(0, lines);
        Ok(())
    } else {
        wrapped(o, Method::CursorDown, |o| o.cursor_down(Arg::Omitted))
    }
}

/// `Screen.reverse_index`.
pub fn screen_reverse_index<O: Ops + ?Sized>(o: &mut O) -> R<O> {
    let s = o.state();
    let (top, bottom) = s.region();
    if s.cursor.y == top {
        let mut r = bottom;
        while r > top {
            s.move_row(r, r - 1);
            r -= 1;
        }
        s.grid.remove(top);
        let lines = s.lines;
        s.dirty.add_range(0, lines);
        Ok(())
    } else {
        wrapped(o, Method::CursorUp, |o| o.cursor_up(Arg::Omitted))
    }
}

pub fn linefeed<O: Ops + ?Sized>(o: &mut O) -> R<O> {
    wrapped(o, Method::Index, |o| o.index())?;
    if o.state().mode.contains(LNM) {
        wrapped(o, Method::CarriageReturn, |o| o.carriage_return())?;
    }
    Ok(())
}

pub fn insert_lines<O: Ops + ?Sized>(o: &mut O, count: Arg) -> R<O> {
    let count = count.or1();
    let s = o.state();
    let (top, bottom) = s.region();
    let y = s.cursor.y;
    if !(top <= y && y <= bottom) {
        return Ok(());
    }
    let lines = s.lines;
    s.dirty.add_range(y, lines);
    let mut line = bottom;
    while line >= y {
        if line.saturating_add(count) <= bottom {
            s.shift_row(line + count, line);
        }
        s.grid.remove(line);
        line -= 1;
    }
    wrapped(o, Method::CarriageReturn, |o| o.carriage_return())
}

pub fn delete_lines<O: Ops + ?Sized>(o: &mut O, count: Arg) -> R<O> {
    let count = count.or1();
    let s = o.state();
    let (top, bottom) = s.region();
    let y = s.cursor.y;
    if !(top <= y && y <= bottom) {
        return Ok(());
    }
    let lines = s.lines;
    s.dirty.add_range(y, lines);
    let mut line = y;
    while line <= bottom {
        let src = line.saturating_add(count);
        if src <= bottom {
            s.shift_row(line, src);
            s.grid.remove(src);
        } else {
            s.grid.remove(line);
        }
        line += 1;
    }
    wrapped(o, Method::CarriageReturn, |o| o.carriage_return())
}
