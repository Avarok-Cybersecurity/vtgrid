//! Save/restore, reset, resize, margins and reports (spec 05b).

use alloc::format;

use super::{Arg, Ops, R};
use crate::charsets::Charset;
use crate::dispatch::wrapped;
use crate::fault::Fault;
use crate::host::{Host, Savepoint};
use crate::method::Method;
use crate::modes::{ModeSet, DECAWM, DECOM};
use crate::screen::{Cursor, Margins};

pub fn save_cursor<O: Ops + ?Sized>(o: &mut O) -> R<O> {
    let s = o.state();
    let sp = Savepoint {
        cursor: s.cursor,
        g0_charset: s.g0_charset.clone(),
        g1_charset: s.g1_charset.clone(),
        charset: s.charset,
        origin: s.mode.contains(DECOM),
        wrap: s.mode.contains(DECAWM),
    };
    o.host().push_savepoint(sp)
}

pub fn restore_cursor<O: Ops + ?Sized>(o: &mut O) -> R<O> {
    match o.host().pop_savepoint()? {
        Some(sp) => {
            let s = o.state();
            s.g0_charset = sp.g0_charset;
            s.g1_charset = sp.g1_charset;
            s.charset = sp.charset;
            if sp.origin {
                wrapped(o, Method::SetMode, |o| o.set_mode(&[DECOM], false))?;
            }
            if sp.wrap {
                wrapped(o, Method::SetMode, |o| o.set_mode(&[DECAWM], false))?;
            }
            o.state().cursor = sp.cursor;
            o.host().on_cursor_restored()?;
            o.ensure_hbounds()?;
            o.ensure_vbounds(Some(true))
        }
        None => {
            wrapped(o, Method::ResetMode, |o| o.reset_mode(&[DECOM], false))?;
            wrapped(o, Method::CursorPosition, |o| {
                o.cursor_position(Arg::Omitted, Arg::Omitted)
            })
        }
    }
}

/// `Screen.reset` (the `HistoryScreen` override clears the history afterwards).
pub fn screen_reset<O: Ops + ?Sized>(o: &mut O) -> R<O> {
    let s = o.state();
    let (lines, columns) = (s.lines, s.columns);
    // pyte's `reset` updates the existing set (observed: marks beyond `lines` survive).
    s.dirty.add_range(0, lines);
    s.grid.clear();
    s.margins = None;
    s.mode = ModeSet::after_reset();
    s.title.clear();
    s.icon_name.clear();
    s.charset = 0;
    s.g0_charset = Charset::Lat1;
    s.g1_charset = Charset::Vt100;
    s.tabstops = (8..columns.max(0)).step_by(8).collect();
    s.cursor = Cursor::new(0, 0);
    o.host().on_reset()?;
    wrapped(o, Method::CursorPosition, |o| {
        o.cursor_position(Arg::Omitted, Arg::Omitted)
    })?;
    o.state().saved_columns = None;
    Ok(())
}

pub fn resize<O: Ops + ?Sized>(o: &mut O, lines: Arg, columns: Arg) -> R<O> {
    let s = o.state();
    let lines = lines.int().filter(|&v| v != 0).unwrap_or(s.lines);
    let columns = columns.int().filter(|&v| v != 0).unwrap_or(s.columns);
    if (lines, columns) == (s.lines, s.columns) {
        return Ok(());
    }
    s.dirty.add_range(0, lines);
    if lines < s.lines {
        let diff = s.lines - lines;
        wrapped(o, Method::SaveCursor, |o| o.save_cursor())?;
        wrapped(o, Method::CursorPosition, |o| {
            o.cursor_position(Arg::Int(0), Arg::Int(0))
        })?;
        wrapped(o, Method::DeleteLines, |o| o.delete_lines(Arg::Int(diff)))?;
        wrapped(o, Method::RestoreCursor, |o| o.restore_cursor())?;
    }
    let s = o.state();
    if columns < s.columns {
        let rows: alloc::vec::Vec<_> = s.grid.lines().map(|(_, id)| id).collect();
        for row in rows {
            for x in s.grid.cell_keys_in(row, columns, s.columns) {
                s.grid.take_cell(row, x);
            }
        }
    }
    s.lines = lines;
    s.columns = columns;
    wrapped(o, Method::SetMargins, |o| {
        o.set_margins(Arg::Omitted, Arg::Omitted)
    })
}

pub fn set_margins<O: Ops + ?Sized>(o: &mut O, top: Arg, bottom: Arg) -> R<O> {
    let s = o.state();
    if matches!(top.int(), None | Some(0)) && bottom.int().is_none() {
        s.margins = None;
        return Ok(());
    }
    let last = s.lines.saturating_sub(1);
    let cur = s.margins.unwrap_or(Margins {
        top: 0,
        bottom: last,
    });
    let clamp = |v: i64| v.saturating_sub(1).min(last).max(0);
    let t = top.int().map_or(cur.top, clamp);
    let b = bottom.int().map_or(cur.bottom, clamp);
    if b.saturating_sub(t) >= 1 {
        s.margins = Some(Margins { top: t, bottom: b });
        wrapped(o, Method::CursorPosition, |o| {
            o.cursor_position(Arg::Omitted, Arg::Omitted)
        })?;
    }
    Ok(())
}

pub fn report_device_attributes<O: Ops + ?Sized>(o: &mut O, mode: Arg, private: bool) -> R<O> {
    if mode.value(0) == Some(0) && !private {
        wrapped(o, Method::WriteProcessInput, |o| {
            o.write_process_input("\x1b[?6c")
        })?;
    }
    Ok(())
}

pub fn report_device_status<O: Ops + ?Sized>(o: &mut O, mode: Arg) -> R<O> {
    match mode.int() {
        Some(5) => wrapped(o, Method::WriteProcessInput, |o| {
            o.write_process_input("\x1b[0n")
        }),
        Some(6) => {
            let s = o.state();
            let (x, mut y) = (s.cursor.x, s.cursor.y);
            if s.mode.contains(DECOM) {
                y -= s.margins.ok_or(Fault::Assertion)?.top;
            }
            let reply = format!("\x1b[{};{}R", y.saturating_add(1), x.saturating_add(1));
            wrapped(o, Method::WriteProcessInput, |o| {
                o.write_process_input(&reply)
            })
        }
        _ => Ok(()),
    }
}
