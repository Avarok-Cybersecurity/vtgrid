//! Cursor motion, bounds and tab stops (spec 05a).

use super::{Arg, Ops, R};
use crate::dispatch::wrapped;
use crate::fault::Fault;
use crate::method::Method;
use crate::modes::DECOM;

pub fn carriage_return<O: Ops + ?Sized>(o: &mut O) -> R<O> {
    o.state().cursor.x = 0;
    Ok(())
}

pub fn cursor_up<O: Ops + ?Sized>(o: &mut O, count: Arg) -> R<O> {
    let s = o.state();
    let (top, _) = s.region();
    s.cursor.y = s.cursor.y.saturating_sub(count.or1()).max(top);
    Ok(())
}

pub fn cursor_down<O: Ops + ?Sized>(o: &mut O, count: Arg) -> R<O> {
    let s = o.state();
    let (_, bottom) = s.region();
    s.cursor.y = s.cursor.y.saturating_add(count.or1()).min(bottom);
    Ok(())
}

pub fn cursor_up1<O: Ops + ?Sized>(o: &mut O, count: Arg) -> R<O> {
    wrapped(o, Method::CursorUp, |o| o.cursor_up(count))?;
    wrapped(o, Method::CarriageReturn, |o| o.carriage_return())
}

pub fn cursor_down1<O: Ops + ?Sized>(o: &mut O, count: Arg) -> R<O> {
    wrapped(o, Method::CursorDown, |o| o.cursor_down(count))?;
    wrapped(o, Method::CarriageReturn, |o| o.carriage_return())
}

pub fn cursor_back<O: Ops + ?Sized>(o: &mut O, count: Arg) -> R<O> {
    let s = o.state();
    if s.cursor.x == s.columns {
        s.cursor.x -= 1;
    }
    s.cursor.x = s.cursor.x.saturating_sub(count.or1());
    o.ensure_hbounds()
}

pub fn cursor_forward<O: Ops + ?Sized>(o: &mut O, count: Arg) -> R<O> {
    let s = o.state();
    s.cursor.x = s.cursor.x.saturating_add(count.or1());
    o.ensure_hbounds()
}

pub fn backspace<O: Ops + ?Sized>(o: &mut O) -> R<O> {
    wrapped(o, Method::CursorBack, |o| o.cursor_back(Arg::Omitted))
}

pub fn cursor_position<O: Ops + ?Sized>(o: &mut O, line: Arg, column: Arg) -> R<O> {
    let s = o.state();
    let column = column.or1() - 1;
    let mut line = line.or1() - 1;
    if s.mode.contains(DECOM) {
        if let Some(m) = s.margins {
            line = line.saturating_add(m.top);
            if !(m.top <= line && line <= m.bottom) {
                return Ok(());
            }
        }
    }
    s.cursor.x = column;
    s.cursor.y = line;
    o.ensure_hbounds()?;
    o.ensure_vbounds(None)
}

pub fn cursor_to_column<O: Ops + ?Sized>(o: &mut O, column: Arg) -> R<O> {
    o.state().cursor.x = column.or1() - 1;
    o.ensure_hbounds()
}

pub fn cursor_to_line<O: Ops + ?Sized>(o: &mut O, line: Arg) -> R<O> {
    let s = o.state();
    s.cursor.y = line.or1() - 1;
    if s.mode.contains(DECOM) {
        let m = s.margins.ok_or(Fault::Assertion)?;
        s.cursor.y = s.cursor.y.saturating_add(m.top);
    }
    o.ensure_vbounds(None)
}

pub fn ensure_hbounds<O: Ops + ?Sized>(o: &mut O) -> R<O> {
    let s = o.state();
    s.cursor.x = s.cursor.x.max(0).min(s.columns.saturating_sub(1));
    Ok(())
}

pub fn ensure_vbounds<O: Ops + ?Sized>(o: &mut O, use_margins: Option<bool>) -> R<O> {
    let s = o.state();
    let (lo, hi) = if use_margins == Some(true) || s.mode.contains(DECOM) {
        s.region()
    } else {
        (0, s.lines.saturating_sub(1))
    };
    s.cursor.y = s.cursor.y.max(lo).min(hi);
    Ok(())
}

pub fn tab<O: Ops + ?Sized>(o: &mut O) -> R<O> {
    let s = o.state();
    let x = s.cursor.x;
    s.cursor.x = match s.tabstops.range(x.saturating_add(1)..).next() {
        Some(&t) => t,
        None => s.columns.saturating_sub(1),
    };
    Ok(())
}

pub fn set_tab_stop<O: Ops + ?Sized>(o: &mut O) -> R<O> {
    let s = o.state();
    let x = s.cursor.x;
    s.tabstops.insert(x);
    Ok(())
}

pub fn clear_tab_stop<O: Ops + ?Sized>(o: &mut O, how: Arg) -> R<O> {
    let s = o.state();
    match how.value(0) {
        Some(0) => {
            let x = s.cursor.x;
            s.tabstops.remove(&x);
        }
        Some(3) => s.tabstops.clear(),
        _ => {}
    }
    Ok(())
}
