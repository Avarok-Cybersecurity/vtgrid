//! Modes and their side effects, charsets, title and icon name (spec 05a/06).

use alloc::string::String;
use alloc::vec::Vec;

use super::{Arg, Ops, SgrAttr, R};
use crate::charsets::Charset;
use crate::dispatch::wrapped;
use crate::fault::Fault;
use crate::method::Method;
use crate::modes::{DECCOLM, DECOM, DECSCNM, DECTCEM};
use crate::style::Flags;

fn shifted(modes: &[i64], private: bool) -> Result<Vec<i64>, Fault> {
    if !private {
        return Ok(modes.to_vec());
    }
    modes
        .iter()
        .map(|&m| m.checked_mul(32).ok_or(Fault::ModeOverflow))
        .collect()
}

/// Sets (`reverse`) or clears the reverse flag of every existing cell of every row.
fn reverse_all<O: Ops + ?Sized>(o: &mut O, reverse: bool) {
    let s = o.state();
    let rows: Vec<_> = s.grid.lines().map(|(_, id)| id).collect();
    for row in rows {
        let cells: Vec<_> = s.grid.cells(row).collect();
        for (x, cell) in cells {
            let mut st = s.styles.get(cell.style);
            st.flags = st.flags.with(Flags::REVERSE, reverse);
            let id = s.styles.intern(st);
            s.put(row, x, cell.with_style(id));
        }
    }
}

pub fn set_mode<O: Ops + ?Sized>(o: &mut O, modes: &[i64], private: bool) -> R<O> {
    let modes = shifted(modes, private)?;
    let s = o.state();
    for &m in &modes {
        s.mode.insert(m);
    }
    if modes.contains(&DECCOLM) {
        s.saved_columns = Some(s.columns);
        wrapped(o, Method::Resize, |o| o.resize(Arg::Omitted, Arg::Int(132)))?;
        wrapped(o, Method::EraseInDisplay, |o| {
            o.erase_in_display(Arg::Int(2), false)
        })?;
        wrapped(o, Method::CursorPosition, |o| {
            o.cursor_position(Arg::Omitted, Arg::Omitted)
        })?;
    }
    if modes.contains(&DECOM) {
        wrapped(o, Method::CursorPosition, |o| {
            o.cursor_position(Arg::Omitted, Arg::Omitted)
        })?;
    }
    if modes.contains(&DECSCNM) {
        reverse_all(o, true);
        if private {
            let s = o.state();
            let lines = s.lines;
            s.dirty.add_range(0, lines);
        }
        wrapped(o, Method::SelectGraphicRendition, |o| {
            o.select_graphic_rendition(&[SgrAttr::Int(7)])
        })?;
    }
    if modes.contains(&DECTCEM) {
        o.state().cursor.hidden = false;
    }
    Ok(())
}

pub fn reset_mode<O: Ops + ?Sized>(o: &mut O, modes: &[i64], private: bool) -> R<O> {
    let modes = shifted(modes, private)?;
    let s = o.state();
    for &m in &modes {
        s.mode.remove(m);
    }
    if modes.contains(&DECCOLM) {
        if let Some(cols) = o.state().saved_columns {
            wrapped(o, Method::Resize, |o| {
                o.resize(Arg::Omitted, Arg::Int(cols))
            })?;
            o.state().saved_columns = None;
        }
        wrapped(o, Method::EraseInDisplay, |o| {
            o.erase_in_display(Arg::Int(2), false)
        })?;
        wrapped(o, Method::CursorPosition, |o| {
            o.cursor_position(Arg::Omitted, Arg::Omitted)
        })?;
    }
    if modes.contains(&DECOM) {
        wrapped(o, Method::CursorPosition, |o| {
            o.cursor_position(Arg::Omitted, Arg::Omitted)
        })?;
    }
    if modes.contains(&DECSCNM) {
        reverse_all(o, false);
        if private {
            let s = o.state();
            let lines = s.lines;
            s.dirty.add_range(0, lines);
        }
        wrapped(o, Method::SelectGraphicRendition, |o| {
            o.select_graphic_rendition(&[SgrAttr::Int(27)])
        })?;
    }
    if modes.contains(&DECTCEM) {
        o.state().cursor.hidden = true;
    }
    Ok(())
}

pub fn define_charset<O: Ops + ?Sized>(o: &mut O, code: &str, mode: &str) -> R<O> {
    let s = o.state();
    if let Some(map) = Charset::from_code(code) {
        match mode {
            "(" => s.g0_charset = map,
            ")" => s.g1_charset = map,
            _ => {}
        }
    }
    Ok(())
}

pub fn shift<O: Ops + ?Sized>(o: &mut O, charset: i64) -> R<O> {
    o.state().charset = charset;
    Ok(())
}

pub fn set_title<O: Ops + ?Sized>(o: &mut O, param: &str) -> R<O> {
    o.state().title = String::from(param);
    Ok(())
}

pub fn set_icon_name<O: Ops + ?Sized>(o: &mut O, param: &str) -> R<O> {
    o.state().icon_name = String::from(param);
    Ok(())
}
