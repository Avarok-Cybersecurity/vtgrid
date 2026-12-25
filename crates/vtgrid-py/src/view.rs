//! The `buffer` view: a `ViewBuffer` (a `defaultdict`) of `ViewRow`s (`StaticDefaultDict`s),
//! one Python object per core row, cached by row id so that rows keep their identity as they
//! move. A row object is refilled in place only when its core row's version changed; the view
//! is brought up to date when `buffer` is read, and at every exit for whatever user code still
//! holds (the buffer itself, or a row, by reference count).

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};
use vtgrid_core::modes::DECSCNM;
use vtgrid_core::{RowId, Screen};

use crate::reg::Reg;
use crate::side::{RowEntry, Side, ViewLog};

#[allow(deprecated)]
pub fn refcnt(obj: &Bound<'_, PyAny>) -> isize {
    obj.get_refcnt()
}

/// Creates the shared log (and the default char in it) on first use.
pub fn ensure_log(py: Python<'_>, reg: &Reg, core: &Screen, side: &mut Side) -> PyResult<()> {
    if side.view.log.is_some() {
        return Ok(());
    }
    let default = side.chars.get(py, reg, core, core.default_char())?;
    let touched = PyList::empty(py);
    let moved = PyList::empty(py);
    let holder = PyList::new(
        py,
        [
            default,
            touched.clone().into_any(),
            moved.clone().into_any(),
        ],
    )?;
    side.view.reverse = core.mode.contains(DECSCNM);
    side.view.log = Some(ViewLog {
        holder: holder.unbind(),
        touched: touched.unbind(),
        moved: moved.unbind(),
    });
    Ok(())
}

/// The buffer object, created on first use.
pub fn ensure_buffer<'py>(
    py: Python<'py>,
    reg: &Reg,
    core: &Screen,
    side: &mut Side,
) -> PyResult<Bound<'py, PyAny>> {
    ensure_log(py, reg, core, side)?;
    if let Some(b) = &side.view.buffer {
        return Ok(b.bind(py).clone());
    }
    let holder = side.view.log.as_ref().map(|l| l.holder.clone_ref(py));
    let b = reg.view_buffer.bind(py).call1((holder,))?;
    side.view.buffer = Some(b.clone().unbind());
    side.view.layout_seen = u64::MAX;
    Ok(b)
}

/// Refills a row object's cells from the core row.
pub fn fill(py: Python<'_>, reg: &Reg, core: &Screen, side: &mut Side, id: RowId) -> PyResult<()> {
    let Some(entry) = side.view.rows.get(&id) else {
        return Ok(());
    };
    let obj = entry.obj.clone_ref(py).into_bound(py);
    if let Ok(d) = obj.cast::<PyDict>() {
        d.clear();
        for (x, cell) in core.cells_iter(id) {
            d.set_item(x, side.chars.get(py, reg, core, cell)?)?;
        }
    }
    if let Some(e) = side.view.rows.get_mut(&id) {
        e.version = core.row_version(id);
    }
    Ok(())
}

/// The row object of a core row, created (and filled) if there is none yet.
pub fn row_obj<'py>(
    py: Python<'py>,
    reg: &Reg,
    core: &Screen,
    side: &mut Side,
    id: RowId,
) -> PyResult<Bound<'py, PyAny>> {
    if let Some(e) = side.view.rows.get(&id) {
        return Ok(e.obj.bind(py).clone());
    }
    let holder = side.view.log.as_ref().map(|l| l.holder.clone_ref(py));
    let obj = reg.view_row.bind(py).call1((holder,))?;
    side.view.by_ptr.insert(obj.as_ptr() as usize, id);
    side.view.rows.insert(
        id,
        RowEntry {
            obj: obj.clone().unbind(),
            version: 0,
            placed: 0,
            foreign: false,
        },
    );
    fill(py, reg, core, side, id)?;
    Ok(obj)
}

/// Refills a row if its core row changed since.
pub fn refresh_row(
    py: Python<'_>,
    reg: &Reg,
    core: &Screen,
    side: &mut Side,
    id: RowId,
) -> PyResult<()> {
    match side.view.rows.get(&id) {
        Some(e) if e.version != core.row_version(id) && core.row_is_live(id) => {
            fill(py, reg, core, side, id)
        }
        _ => Ok(()),
    }
}

/// Recounts how many places of the Python view hold each row object.
pub fn recount(side: &mut Side) {
    let v = &mut side.view;
    for e in v.rows.values_mut() {
        e.placed = 0;
    }
    let hist = v.hist.as_ref();
    let ids = v.buffer_ids.iter().map(|&(_, id)| id).chain(
        hist.into_iter()
            .flat_map(|h| h.top_ids.iter().chain(h.bottom_ids.iter()).copied()),
    );
    for id in ids {
        if let Some(e) = v.rows.get_mut(&id) {
            e.placed += 1;
        }
    }
}

/// Drops cached objects of rows the core freed.
fn prune(core: &Screen, side: &mut Side) {
    let v = &mut side.view;
    v.rows.retain(|id, _| core.row_is_live(*id));
    let rows = &v.rows;
    v.by_ptr.retain(|_, id| rows.contains_key(id));
}

/// Brings the whole buffer view up to date: its layout, then every changed row.
pub fn refresh_buffer(py: Python<'_>, reg: &Reg, core: &Screen, side: &mut Side) -> PyResult<()> {
    let buf = ensure_buffer(py, reg, core, side)?;
    if side.view.layout_seen != core.layout_version() {
        let lines = core.rows();
        if let Ok(d) = buf.cast::<PyDict>() {
            d.clear();
            for &(y, id) in &lines {
                d.set_item(y, row_obj(py, reg, core, side, id)?)?;
            }
        }
        side.view.buffer_ids = lines;
        side.view.layout_seen = core.layout_version();
        prune(core, side);
        recount(side);
    }
    let ids: Vec<RowId> = side.view.buffer_ids.iter().map(|&(_, id)| id).collect();
    for id in ids {
        refresh_row(py, reg, core, side, id)?;
    }
    Ok(())
}

/// At exit: the default char, then whatever user code holds is brought up to date.
pub fn on_exit(py: Python<'_>, reg: &Reg, core: &mut Screen, side: &mut Side) -> PyResult<()> {
    let Some(log) = &side.view.log else {
        return Ok(());
    };
    let reverse = core.mode.contains(DECSCNM);
    if reverse != side.view.reverse {
        let holder = log.holder.clone_ref(py).into_bound(py);
        holder.set_item(0, side.chars.get(py, reg, core, core.default_char())?)?;
        side.view.reverse = reverse;
    }
    let buffer_held = side
        .view
        .buffer
        .as_ref()
        .is_some_and(|b| refcnt(b.bind(py)) > 1);
    if buffer_held {
        refresh_buffer(py, reg, core, side)?;
    }
    if crate::view_history::held(py, side) {
        crate::view_history::refresh(py, reg, core, side)?;
    }
    let stale: Vec<RowId> = side
        .view
        .rows
        .iter()
        .filter(|(id, e)| {
            e.version != core.row_version(**id) && refcnt(e.obj.bind(py)) > 1 + e.placed as isize
        })
        .map(|(id, _)| *id)
        .collect();
    for id in stale {
        refresh_row(py, reg, core, side, id)?;
    }
    Ok(())
}
