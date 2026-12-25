//! `HistoryScreen.history` (spec 07): a `History` tuple over two deques kept for life, holding
//! the very row objects of the `buffer` view. A new tuple is made when position, size or ratio
//! changed (pyte's paging replaces the tuple); the deques are refilled when the core's history
//! rows differ from what they hold, and user code's changes to them are imported at entry.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::PyList;
use vtgrid_core::{RowId, Screen};

use crate::reg::Reg;
use crate::side::{HistView, Side};
use crate::view::{recount, refcnt, refresh_row, row_obj};

/// Makes the deques when history is enabled (`_enable_history`).
pub fn create(py: Python<'_>, reg: &Reg, side: &mut Side, size: &Bound<'_, PyAny>) -> PyResult<()> {
    let deque = reg.deque.bind(py);
    let kw = pyo3::types::PyDict::new(py);
    kw.set_item("maxlen", size)?;
    let top = deque.call((), Some(&kw))?;
    let bottom = deque.call((), Some(&kw))?;
    side.view.hist = Some(HistView {
        top: top.unbind(),
        bottom: bottom.unbind(),
        tuple: None,
        top_ids: Vec::new(),
        bottom_ids: Vec::new(),
        seen: (0, 0, 0.0),
    });
    Ok(())
}

/// Whether user code holds the tuple or a deque (so they must be kept up to date at exit).
pub fn held(py: Python<'_>, side: &Side) -> bool {
    let Some(h) = &side.view.hist else {
        return false;
    };
    let Some(t) = &h.tuple else {
        return false;
    };
    refcnt(t.bind(py)) > 1 || refcnt(h.top.bind(py)) > 2 || refcnt(h.bottom.bind(py)) > 2
}

fn place(
    py: Python<'_>,
    reg: &Reg,
    core: &Screen,
    side: &mut Side,
    deque: &Bound<'_, PyAny>,
    ids: &[RowId],
) -> PyResult<()> {
    let mut objs = Vec::with_capacity(ids.len());
    for &id in ids {
        objs.push(row_obj(py, reg, core, side, id)?);
    }
    deque.call_method0(intern!(py, "clear"))?;
    deque.call_method1(intern!(py, "extend"), (PyList::new(py, objs)?,))?;
    Ok(())
}

/// Brings the deques, their rows and the tuple up to date; returns the tuple.
pub fn refresh<'py>(
    py: Python<'py>,
    reg: &Reg,
    core: &Screen,
    side: &mut Side,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let Some(h) = core.history.as_ref() else {
        return Ok(None);
    };
    crate::view::ensure_log(py, reg, core, side)?;
    let top: Vec<RowId> = h.top.iter().copied().collect();
    let bottom: Vec<RowId> = h.bottom.iter().copied().collect();
    let Some(hv) = &side.view.hist else {
        return Ok(None);
    };
    let (dtop, dbottom) = (
        hv.top.clone_ref(py).into_bound(py),
        hv.bottom.clone_ref(py).into_bound(py),
    );
    let mut moved = false;
    if hv.top_ids != top {
        place(py, reg, core, side, &dtop, &top)?;
        moved = true;
    }
    if side
        .view
        .hist
        .as_ref()
        .is_some_and(|hv| hv.bottom_ids != bottom)
    {
        place(py, reg, core, side, &dbottom, &bottom)?;
        moved = true;
    }
    for &id in top.iter().chain(&bottom) {
        refresh_row(py, reg, core, side, id)?;
    }
    let seen = (h.position, h.size, h.ratio);
    let Some(hv) = side.view.hist.as_mut() else {
        return Ok(None);
    };
    hv.top_ids = top;
    hv.bottom_ids = bottom;
    if hv.tuple.is_none() || hv.seen != seen {
        let t = reg
            .history
            .bind(py)
            .call1((&dtop, &dbottom, h.ratio, h.size, h.position))?;
        hv.tuple = Some(t.unbind());
        hv.seen = seen;
    }
    let tuple = hv.tuple.as_ref().map(|t| t.bind(py).clone());
    if moved {
        recount(side);
    }
    Ok(tuple)
}

fn deque_ids(
    py: Python<'_>,
    reg: &Reg,
    core: &mut Screen,
    side: &mut Side,
    deque: &Bound<'_, PyAny>,
    fresh: &mut Vec<RowId>,
) -> PyResult<Vec<RowId>> {
    let mut ids = Vec::new();
    for obj in deque.try_iter()? {
        ids.push(crate::view_import::row_for(
            py, reg, core, side, &obj?, fresh,
        )?);
    }
    Ok(ids)
}

/// Whether a deque still holds exactly the row objects of `ids`.
fn unchanged(side: &Side, deque: &Bound<'_, PyAny>, ids: &[RowId]) -> PyResult<bool> {
    if deque.len()? != ids.len() {
        return Ok(false);
    }
    for (obj, id) in deque.try_iter()?.zip(ids) {
        let obj = obj?;
        if side
            .view
            .rows
            .get(id)
            .is_none_or(|e| e.obj.as_ptr() != obj.as_ptr())
        {
            return Ok(false);
        }
    }
    Ok(true)
}

/// At entry: user code's changes to the deques (once they were handed out).
pub fn import(py: Python<'_>, reg: &Reg, core: &mut Screen, side: &mut Side) -> PyResult<()> {
    let Some(hv) = &side.view.hist else {
        return Ok(());
    };
    if hv.tuple.is_none() {
        return Ok(());
    }
    let (dtop, dbottom) = (
        hv.top.clone_ref(py).into_bound(py),
        hv.bottom.clone_ref(py).into_bound(py),
    );
    let (tids, bids) = (hv.top_ids.clone(), hv.bottom_ids.clone());
    if unchanged(side, &dtop, &tids)? && unchanged(side, &dbottom, &bids)? {
        return Ok(());
    }
    adopt(py, reg, core, side, &dtop, &dbottom)
}

/// Makes the core's history rows those of the two deques.
pub fn adopt(
    py: Python<'_>,
    reg: &Reg,
    core: &mut Screen,
    side: &mut Side,
    dtop: &Bound<'_, PyAny>,
    dbottom: &Bound<'_, PyAny>,
) -> PyResult<()> {
    let mut fresh = Vec::new();
    let top = deque_ids(py, reg, core, side, dtop, &mut fresh)?;
    let bottom = deque_ids(py, reg, core, side, dbottom, &mut fresh)?;
    core.set_history_rows(&top, &bottom);
    for id in fresh {
        core.release_row(id);
    }
    if let Some(hv) = side.view.hist.as_mut() {
        hv.top_ids = top;
        hv.bottom_ids = bottom;
    }
    recount(side);
    Ok(())
}
