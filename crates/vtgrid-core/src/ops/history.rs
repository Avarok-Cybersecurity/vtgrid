//! `HistoryScreen` (spec 07): the overridden handlers, paging and the event hooks. On a plain
//! `Screen` (no history) the overridden handlers are `Screen`'s.

use alloc::vec::Vec;

use super::{Arg, Ops, R};
use crate::dispatch::wrapped;
use crate::fault::Fault;
use crate::history::Side;
use crate::method::Method;
use crate::modes::DECTCEM;

pub use super::edit::screen_erase_in_display;
pub use super::scroll::{screen_index, screen_reverse_index};
pub use super::state::screen_reset;

pub fn index<O: Ops + ?Sized>(o: &mut O) -> R<O> {
    let s = o.state();
    if s.history.is_some() {
        let (top, bottom) = s.region();
        if s.cursor.y == bottom {
            let row = s.row(top);
            if let Some(h) = s.history.as_mut() {
                h.push_back(Side::Top, row, &mut s.grid);
            }
        }
    }
    screen_index(o)
}

pub fn reverse_index<O: Ops + ?Sized>(o: &mut O) -> R<O> {
    let s = o.state();
    if s.history.is_some() {
        let (top, bottom) = s.region();
        if s.cursor.y == top {
            let row = s.row(bottom);
            if let Some(h) = s.history.as_mut() {
                h.push_back(Side::Bottom, row, &mut s.grid);
            }
        }
    }
    screen_reverse_index(o)
}

pub fn erase_in_display<O: Ops + ?Sized>(o: &mut O, how: Arg, private: bool) -> R<O> {
    screen_erase_in_display(o, how, private)?;
    let s = o.state();
    if how.int() == Some(3) {
        if let Some(h) = s.history.as_mut() {
            h.clear(&mut s.grid);
        }
    }
    Ok(())
}

pub fn reset<O: Ops + ?Sized>(o: &mut O) -> R<O> {
    screen_reset(o)?;
    let s = o.state();
    if let Some(h) = s.history.as_mut() {
        h.clear(&mut s.grid);
    }
    Ok(())
}

pub fn before_event<O: Ops + ?Sized>(o: &mut O, event: &str) -> R<O> {
    if event == "prev_page" || event == "next_page" {
        return Ok(());
    }
    loop {
        let Some(h) = o.state().history.as_ref() else {
            return Ok(());
        };
        if h.position >= h.size {
            return Ok(());
        }
        let before = (h.position, h.bottom.len());
        wrapped(o, Method::NextPage, |o| o.next_page())?;
        let after = o
            .state()
            .history
            .as_ref()
            .map(|h| (h.position, h.bottom.len()));
        if after == Some(before) {
            return Err(Fault::NoProgress.into());
        }
    }
}

/// `after_event`'s check for a page event: the first cell, in buffer order, whose key is
/// past `columns` is popped and the iteration fails (`RuntimeError`).
pub fn after_event_page_check<O: Ops + ?Sized>(o: &mut O) -> R<O> {
    let s = o.state();
    let columns = s.columns;
    let rows: Vec<_> = s.grid.lines().map(|(_, id)| id).collect();
    for row in rows {
        if let Some(x) = s.grid.cell_keys(row).into_iter().find(|&x| x > columns) {
            s.grid.take_cell(row, x);
            return Err(Fault::DictChangedSize.into());
        }
    }
    Ok(())
}

pub fn after_event<O: Ops + ?Sized>(o: &mut O, event: &str) -> R<O> {
    if event == "prev_page" || event == "next_page" {
        after_event_page_check(o)?;
    }
    let s = o.state();
    let live = s.history.as_ref().is_some_and(|h| h.position == h.size);
    s.cursor.hidden = !(live && s.mode.contains(DECTCEM));
    Ok(())
}

pub fn prev_page<O: Ops + ?Sized>(o: &mut O) -> R<O> {
    let s = o.state();
    let lines = s.lines;
    let Some(h) = s.history.as_mut() else {
        return Ok(());
    };
    if !(h.position > lines && !h.top.is_empty()) {
        return Ok(());
    }
    let mid = h.page(lines).min(h.top.len() as i64);
    let mut y = lines - 1;
    let mut taken = Vec::new();
    while y > lines - mid - 1 {
        taken.push(s.grid.row_or_insert(y, lines));
        y -= 1;
    }
    let h = s.history.as_mut().ok_or(Fault::NoProgress)?;
    for row in taken {
        h.push_front(Side::Bottom, row, &mut s.grid);
    }
    h.position -= mid;
    let mut y = lines - 1;
    while y > mid - 1 {
        s.move_row(y, y - mid);
        y -= 1;
    }
    let mut y = mid - 1;
    while y >= 0 {
        if let Some(row) = s.history.as_mut().and_then(|h| h.pop(Side::Top, true)) {
            s.grid.assign(y, row, lines);
            s.grid.release(row);
        }
        y -= 1;
    }
    s.dirty.replace_range(0, lines);
    Ok(())
}

pub fn next_page<O: Ops + ?Sized>(o: &mut O) -> R<O> {
    let s = o.state();
    let lines = s.lines;
    let Some(h) = s.history.as_mut() else {
        return Ok(());
    };
    if !(h.position < h.size && !h.bottom.is_empty()) {
        return Ok(());
    }
    let mid = h.page(lines).min(h.bottom.len() as i64);
    let taken: Vec<_> = (0..mid.max(0))
        .map(|y| s.grid.row_or_insert(y, lines))
        .collect();
    let h = s.history.as_mut().ok_or(Fault::NoProgress)?;
    for row in taken {
        h.push_back(Side::Top, row, &mut s.grid);
    }
    h.position += mid;
    for y in 0..(lines - mid).max(0) {
        s.move_row(y, y + mid);
    }
    for y in (lines - mid)..lines {
        if let Some(row) = s.history.as_mut().and_then(|h| h.pop(Side::Bottom, false)) {
            s.grid.assign(y, row, lines);
            s.grid.release(row);
        }
    }
    s.dirty.replace_range(0, lines);
    Ok(())
}
