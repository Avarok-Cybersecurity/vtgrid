//! At entry: the changes user code made to the view since the last exit, imported into the core
//! (spec 02: `buffer[y][x] = Char(...)`, `del`, a row assigned or created by reading a missing
//! line). The view's classes recorded them; rows and buffers that are user code's own objects
//! are imported whole every time.

use std::collections::HashSet;

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};
use vtgrid_core::{Cell, RowId, Screen};

use crate::convert::cell_of;
use crate::reg::Reg;
use crate::side::{RowEntry, Side};

/// The `(x, cell)` pairs of a row object (any mapping of ints to `Char`s).
pub fn read_cells(core: &mut Screen, obj: &Bound<'_, PyAny>) -> PyResult<Vec<(i64, Cell)>> {
    let mut out = Vec::new();
    if let Ok(d) = obj.cast::<PyDict>() {
        for (k, v) in d.iter() {
            out.push((k.extract()?, cell_of(core, &v)?));
        }
        return Ok(out);
    }
    for item in obj.call_method0("items")?.try_iter()? {
        let item = item?;
        out.push((
            item.get_item(0)?.extract()?,
            cell_of(core, &item.get_item(1)?)?,
        ));
    }
    Ok(out)
}

/// Whether `obj` is one of this screen's own recording rows.
fn is_own_row(py: Python<'_>, reg: &Reg, side: &Side, obj: &Bound<'_, PyAny>) -> PyResult<bool> {
    let Some(log) = &side.view.log else {
        return Ok(false);
    };
    if !obj.is_instance(reg.view_row.bind(py))? {
        return Ok(false);
    }
    Ok(obj
        .getattr_opt("_vt")?
        .is_some_and(|vt| vt.as_ptr() == log.holder.as_ptr()))
}

/// The core row for a row object: the one it already stands for, or a new row holding its
/// cells (returned in `fresh`, which still holds its creation reference).
pub fn row_for(
    py: Python<'_>,
    reg: &Reg,
    core: &mut Screen,
    side: &mut Side,
    obj: &Bound<'_, PyAny>,
    fresh: &mut Vec<RowId>,
) -> PyResult<RowId> {
    if let Some(&id) = side.view.by_ptr.get(&(obj.as_ptr() as usize)) {
        if core.row_is_live(id) {
            return Ok(id);
        }
    }
    let cells = read_cells(core, obj)?;
    let id = core.new_row(&cells);
    fresh.push(id);
    let foreign = !is_own_row(py, reg, side, obj)?;
    side.view.by_ptr.insert(obj.as_ptr() as usize, id);
    side.view.rows.insert(
        id,
        RowEntry {
            obj: obj.clone().unbind(),
            version: core.row_version(id),
            placed: 0,
            foreign,
        },
    );
    Ok(id)
}

fn import_layout(py: Python<'_>, reg: &Reg, core: &mut Screen, side: &mut Side) -> PyResult<()> {
    let Some(buf) = side
        .view
        .buffer
        .as_ref()
        .map(|b| b.clone_ref(py).into_bound(py))
    else {
        return Ok(());
    };
    let mut lines = Vec::new();
    let mut fresh = Vec::new();
    let items: Vec<(Bound<'_, PyAny>, Bound<'_, PyAny>)> = match buf.cast::<PyDict>() {
        Ok(d) => d.iter().collect(),
        Err(_) => {
            let mut v = Vec::new();
            for item in buf.call_method0("items")?.try_iter()? {
                let item = item?;
                v.push((item.get_item(0)?, item.get_item(1)?));
            }
            v
        }
    };
    for (k, v) in items {
        let y: i64 = k.extract()?;
        lines.push((y, row_for(py, reg, core, side, &v, &mut fresh)?));
    }
    core.replace_lines(&lines);
    for id in fresh {
        core.release_row(id);
    }
    side.view.buffer_ids = lines;
    side.view.layout_seen = core.layout_version();
    crate::view::recount(side);
    Ok(())
}

fn import_rows(core: &mut Screen, side: &mut Side, objs: Vec<Bound<'_, PyAny>>) -> PyResult<()> {
    let mut seen = HashSet::new();
    for obj in objs {
        let p = obj.as_ptr() as usize;
        if !seen.insert(p) {
            continue;
        }
        let Some(&id) = side.view.by_ptr.get(&p) else {
            continue;
        };
        if !core.row_is_live(id) {
            continue;
        }
        let cells = read_cells(core, &obj)?;
        core.set_row_cells(id, &cells);
        if let Some(e) = side.view.rows.get_mut(&id) {
            e.version = core.row_version(id);
        }
    }
    Ok(())
}

/// Imports what user code changed in the view (nothing to do while it was never materialised).
pub fn import(py: Python<'_>, reg: &Reg, core: &mut Screen, side: &mut Side) -> PyResult<()> {
    let Some(log) = &side.view.log else {
        return Ok(());
    };
    let touched: Bound<'_, PyList> = log.touched.clone_ref(py).into_bound(py);
    let moved: Bound<'_, PyList> = log.moved.clone_ref(py).into_bound(py);
    // A row can enter the buffer without `__setitem__` (newer CPythons' `defaultdict` inserts
    // missing rows directly; `dict.__setitem__` does too): a length change shows it.
    let resized = side.view.buffer.as_ref().is_some_and(|b| {
        b.bind(py)
            .len()
            .is_ok_and(|n| n != side.view.buffer_ids.len())
    });
    if !moved.is_empty() || side.view.foreign || resized {
        import_layout(py, reg, core, side)?;
        moved.call_method0("clear")?;
    }
    let mut objs: Vec<Bound<'_, PyAny>> = touched.iter().collect();
    if !objs.is_empty() {
        touched.call_method0("clear")?;
    }
    objs.extend(
        side.view
            .rows
            .values()
            .filter(|e| e.foreign)
            .map(|e| e.obj.bind(py).clone()),
    );
    if !objs.is_empty() {
        import_rows(core, side, objs)?;
    }
    crate::view_history::import(py, reg, core, side)
}
