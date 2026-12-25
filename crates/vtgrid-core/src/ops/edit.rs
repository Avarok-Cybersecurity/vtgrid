//! Character and display editing (spec 05b): ICH, DCH, ECH, EL, ED (the `Screen` part) and
//! DECALN. "Fill" writes `cursor.attrs` verbatim, data included.

use super::{Arg, Ops, R};
use crate::dispatch::wrapped;
use crate::fault::Fault;
use crate::method::Method;
use crate::screen::Screen;

pub fn insert_characters<O: Ops + ?Sized>(o: &mut O, count: Arg) -> R<O> {
    let count = count.or1();
    let s = o.state();
    let (y, cx, columns) = (s.cursor.y, s.cursor.x, s.columns);
    let row = s.row(y);
    // for p in range(columns, cx - 1, -1): if p + count <= columns: row[p + count] = row[p];
    // row.pop(p, None). Only present keys and their targets matter: a missing source in the
    // copying range reads as default_char and is stored.
    let mut p = columns;
    while p >= cx {
        if p.saturating_add(count) <= columns {
            let cell = s.cell_or_default(row, p);
            s.put(row, p + count, cell);
        }
        s.grid.take_cell(row, p);
        p -= 1;
    }
    s.dirty.add(y);
    Ok(())
}

pub fn delete_characters<O: Ops + ?Sized>(o: &mut O, count: Arg) -> R<O> {
    let count = count.or1();
    let s = o.state();
    let (y, cx, columns) = (s.cursor.y, s.cursor.x, s.columns);
    let row = s.row(y);
    let mut p = cx;
    while p < columns {
        let src = p.saturating_add(count);
        if src <= columns {
            let cell = s
                .grid
                .take_cell(row, src)
                .unwrap_or_else(|| s.default_char());
            s.put(row, p, cell);
        } else {
            s.grid.take_cell(row, p);
        }
        p += 1;
    }
    s.dirty.add(y);
    Ok(())
}

fn fill(s: &mut Screen, y: i64, lo: i64, hi: i64) {
    let row = s.row(y);
    let attrs = s.cursor.attrs;
    let mut p = lo;
    while p < hi {
        s.put(row, p, attrs);
        p += 1;
    }
}

pub fn erase_characters<O: Ops + ?Sized>(o: &mut O, count: Arg) -> R<O> {
    let count = count.or1();
    let s = o.state();
    let (y, x) = (s.cursor.y, s.cursor.x);
    let hi = x.saturating_add(count).min(s.columns);
    fill(s, y, x, hi);
    s.dirty.add(y);
    Ok(())
}

pub fn erase_in_line<O: Ops + ?Sized>(o: &mut O, how: Arg, _private: bool) -> R<O> {
    let s = o.state();
    let (y, x, columns) = (s.cursor.y, s.cursor.x, s.columns);
    let range = match how.value(0) {
        Some(0) => Some((x, columns)),
        Some(1) => Some((0, x.saturating_add(1))),
        Some(2) => Some((0, columns)),
        _ => None,
    };
    s.dirty.add(y);
    let Some((lo, hi)) = range else {
        // The row is read (so created) before the unbound interval is used.
        s.row(y);
        return Err(Fault::UnboundInterval.into());
    };
    fill(s, y, lo, hi);
    Ok(())
}

/// Whole-row erase: every key already present in row `r` becomes `cursor.attrs`.
fn erase_row(s: &mut Screen, r: i64) {
    let row = s.row(r);
    let attrs = s.cursor.attrs;
    for x in s.grid.cell_keys(row) {
        s.put(row, x, attrs);
    }
}

/// `Screen.erase_in_display` (the `HistoryScreen` override adds history clearing on 3).
pub fn screen_erase_in_display<O: Ops + ?Sized>(o: &mut O, how: Arg, _private: bool) -> R<O> {
    let how = how.value(0);
    let (rows, dirty) = {
        let s = o.state();
        let (y, lines) = (s.cursor.y, s.lines);
        match how {
            Some(0) => ((y.saturating_add(1), lines), (y, lines)),
            Some(1) => ((0, y), (0, y.saturating_add(1))),
            Some(2) | Some(3) => ((0, lines), (0, lines)),
            _ => return Err(Fault::UnboundInterval.into()),
        }
    };
    match how {
        Some(0) => wrapped(o, Method::EraseInLine, |o| {
            o.erase_in_line(Arg::Int(0), false)
        })?,
        Some(1) => wrapped(o, Method::EraseInLine, |o| {
            o.erase_in_line(Arg::Int(1), false)
        })?,
        _ => {}
    }
    let s = o.state();
    let mut r = rows.0;
    while r < rows.1 {
        erase_row(s, r);
        r += 1;
    }
    s.dirty.add_range(dirty.0, dirty.1);
    Ok(())
}

pub fn alignment_display<O: Ops + ?Sized>(o: &mut O) -> R<O> {
    let s = o.state();
    let (lines, columns) = (s.lines, s.columns);
    s.dirty.add_range(0, lines);
    for y in 0..lines.max(0) {
        let row = s.row(y);
        for x in 0..columns.max(0) {
            let cell = s.cell_or_default(row, x).with_char('E');
            s.put(row, x, cell);
        }
    }
    Ok(())
}
