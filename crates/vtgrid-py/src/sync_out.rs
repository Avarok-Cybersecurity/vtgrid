//! Exit sync: what the core changed since the entry snapshot, written back to the Python-owned
//! attributes (in place where pyte mutates in place, as new objects where pyte assigns new
//! ones), the newly dirtied lines added to `dirty`, and the view refreshed where it is held.

use std::collections::BTreeSet;

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PySet};
use vtgrid_core::{Cell, Screen, StyleId};

use crate::convert::{charset_obj, margins_obj};
use crate::reg::Reg;
use crate::side::{Side, Snap};

/// Adds/discards the differences between `old` and `new` on the set-like `obj` in place.
fn diff_set<'a>(
    obj: &Bound<'_, PyAny>,
    old: impl Iterator<Item = &'a i64> + Clone,
    new: impl Iterator<Item = &'a i64> + Clone,
    has_old: impl Fn(i64) -> bool,
    has_new: impl Fn(i64) -> bool,
) -> PyResult<()> {
    let py = obj.py();
    let set = obj.cast::<PySet>().ok();
    for &n in new.filter(|&&n| !has_old(n)) {
        match &set {
            Some(s) => s.add(n)?,
            None => drop(obj.call_method1(intern!(py, "add"), (n,))?),
        }
    }
    for &n in old.filter(|&&n| !has_new(n)) {
        match &set {
            Some(s) => drop(s.discard(n)?),
            None => drop(obj.call_method1(intern!(py, "discard"), (n,))?),
        }
    }
    Ok(())
}

fn dirty_out(py: Python<'_>, d: &Bound<'_, PyDict>, core: &mut Screen) -> PyResult<()> {
    let drain = core.drain_dirty();
    let key = intern!(py, "dirty");
    let current = d.get_item(key)?;
    let Some(obj) = current.filter(|_| !drain.replaced) else {
        return d.set_item(key, PySet::new(py, &drain.lines)?);
    };
    if drain.lines.is_empty() {
        return Ok(());
    }
    match obj.cast::<PySet>() {
        Ok(set) => drain.lines.iter().try_for_each(|y| set.add(y)),
        Err(_) => obj
            .call_method1(intern!(py, "update"), (drain.lines,))
            .map(drop),
    }
}

fn cursor_out(
    py: Python<'_>,
    reg: &Reg,
    d: &Bound<'_, PyDict>,
    core: &Screen,
    side: &mut Side,
    snap: &Snap,
) -> PyResult<()> {
    let c = core.cursor;
    let key = intern!(py, "cursor");
    let (obj, was) = match (&side.cursor, snap.cursor) {
        (Some(o), Some(was)) => (o.bind(py).clone(), was),
        _ => {
            let blank = Cell::from_char(' ', StyleId(0));
            let obj = if c.attrs == blank {
                reg.cursor.bind(py).call1((c.x, c.y))?
            } else {
                let a = side.chars.get(py, reg, core, c.attrs)?;
                reg.cursor.bind(py).call1((c.x, c.y, a))?
            };
            if c.hidden {
                obj.setattr(intern!(py, "hidden"), true)?;
            }
            side.attrs = Some((obj.getattr(intern!(py, "attrs"))?.unbind(), c.attrs));
            side.cursor = Some(obj.clone().unbind());
            return d.set_item(key, obj);
        }
    };
    if c.x != was.x {
        obj.setattr(intern!(py, "x"), c.x)?;
    }
    if c.y != was.y {
        obj.setattr(intern!(py, "y"), c.y)?;
    }
    if c.hidden != was.hidden {
        obj.setattr(intern!(py, "hidden"), c.hidden)?;
    }
    if c.attrs != was.attrs {
        let a = side.chars.get(py, reg, core, c.attrs)?;
        obj.setattr(intern!(py, "attrs"), &a)?;
        side.attrs = Some((a.unbind(), c.attrs));
    }
    if d.get_item(key)?
        .is_none_or(|cur| cur.as_ptr() != obj.as_ptr())
    {
        d.set_item(key, obj)?;
    }
    Ok(())
}

fn charsets_out(
    py: Python<'_>,
    reg: &Reg,
    d: &Bound<'_, PyDict>,
    core: &Screen,
    side: &mut Side,
    snap: &Snap,
) -> PyResult<()> {
    let keys = [intern!(py, "g0_charset"), intern!(py, "g1_charset")];
    for (i, cs) in [&core.g0_charset, &core.g1_charset].into_iter().enumerate() {
        if snap.g[i].as_ref() == Some(cs) {
            continue;
        }
        let obj = match &side.g[i] {
            Some((o, seen)) if seen == cs && cs.name().is_none() => o.bind(py).clone(),
            _ => charset_obj(py, reg, cs),
        };
        d.set_item(keys[i], &obj)?;
        side.g[i] = Some((obj.unbind(), cs.clone()));
    }
    Ok(())
}

fn set_of(py: Python<'_>, items: impl IntoIterator<Item = i64>) -> PyResult<Bound<'_, PySet>> {
    let v: Vec<i64> = items.into_iter().collect();
    PySet::new(py, &v)
}

/// Writes back everything that differs from `snap`.
pub fn sync_out(
    py: Python<'_>,
    reg: &Reg,
    d: &Bound<'_, PyDict>,
    core: &mut Screen,
    side: &mut Side,
    snap: &mut Snap,
) -> PyResult<()> {
    if snap.columns != Some(core.columns) {
        d.set_item(intern!(py, "columns"), core.columns)?;
    }
    if snap.lines != Some(core.lines) {
        d.set_item(intern!(py, "lines"), core.lines)?;
    }
    cursor_out(py, reg, d, core, side, snap)?;
    dirty_out(py, d, core)?;
    match &snap.mode {
        Some(old) if *old == core.mode => {}
        Some(old) => {
            let obj = d.get_item(intern!(py, "mode"))?.ok_or_else(|| {
                pyo3::exceptions::PyAttributeError::new_err(
                    "'Screen' object has no attribute 'mode'",
                )
            })?;
            let (o, n): (Vec<i64>, Vec<i64>) = (old.iter().collect(), core.mode.iter().collect());
            diff_set(
                &obj,
                o.iter(),
                n.iter(),
                |m| old.contains(m),
                |m| core.mode.contains(m),
            )?;
        }
        None => d.set_item(intern!(py, "mode"), set_of(py, core.mode.iter())?)?,
    }
    if snap.margins != Some(core.margins) {
        d.set_item(intern!(py, "margins"), margins_obj(py, reg, core.margins)?)?;
    }
    if snap.charset != Some(core.charset) {
        d.set_item(intern!(py, "charset"), core.charset)?;
    }
    charsets_out(py, reg, d, core, side, snap)?;
    match &snap.tabstops {
        Some(old) if *old == core.tabstops => {}
        Some(old) => {
            let obj = d.get_item(intern!(py, "tabstops"))?.ok_or_else(|| {
                pyo3::exceptions::PyAttributeError::new_err(
                    "'Screen' object has no attribute 'tabstops'",
                )
            })?;
            let new: &BTreeSet<i64> = &core.tabstops;
            diff_set(
                &obj,
                old.iter(),
                new.iter(),
                |t| old.contains(&t),
                |t| new.contains(&t),
            )?;
        }
        None => d.set_item(
            intern!(py, "tabstops"),
            set_of(py, core.tabstops.iter().copied())?,
        )?,
    }
    if snap.saved_columns != Some(core.saved_columns) {
        d.set_item(intern!(py, "saved_columns"), core.saved_columns)?;
    }
    crate::view::on_exit(py, reg, core, side)
}
