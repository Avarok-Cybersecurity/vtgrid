//! Entry sync: the Python-owned attributes of spec 02 (instance dictionary, interned keys) into
//! the core, remembering what was read so exit writes back only what changed; then the changes
//! user code made to the `buffer`/`history` view.

use std::collections::BTreeSet;

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PySet};
use vtgrid_core::modes::ModeSet;
use vtgrid_core::{Cursor, Screen};

use crate::convert::{cell_of, charset_of, margins_of};
use crate::reg::Reg;
use crate::side::{Side, Snap};

/// The ints of a set-like value (other members are not the core's; they stay in Python).
fn ints(obj: &Bound<'_, PyAny>, mut f: impl FnMut(i64)) -> PyResult<()> {
    if let Ok(set) = obj.cast::<PySet>() {
        for v in set.iter() {
            if let Ok(n) = v.extract::<i64>() {
                f(n);
            }
        }
        return Ok(());
    }
    for v in obj.try_iter()? {
        if let Ok(n) = v?.extract::<i64>() {
            f(n);
        }
    }
    Ok(())
}

fn cursor_in(
    reg: &Reg,
    c: &Bound<'_, PyAny>,
    core: &mut Screen,
    side: &mut Side,
) -> PyResult<Cursor> {
    let py = c.py();
    let _ = reg;
    let x: i64 = c.getattr(intern!(py, "x"))?.extract()?;
    let y: i64 = c.getattr(intern!(py, "y"))?.extract()?;
    let hidden = c.getattr(intern!(py, "hidden"))?.is_truthy()?;
    let a = c.getattr(intern!(py, "attrs"))?;
    let attrs = match &side.attrs {
        Some((o, cell)) if o.as_ptr() == a.as_ptr() => *cell,
        _ => {
            let cell = cell_of(core, &a)?;
            side.attrs = Some((a.unbind(), cell));
            cell
        }
    };
    Ok(Cursor {
        x,
        y,
        attrs,
        hidden,
    })
}

fn charsets_in(
    reg: &Reg,
    d: &Bound<'_, PyDict>,
    core: &mut Screen,
    side: &mut Side,
    snap: &mut Snap,
) -> PyResult<()> {
    let py = d.py();
    for (i, key) in [intern!(py, "g0_charset"), intern!(py, "g1_charset")]
        .into_iter()
        .enumerate()
    {
        let Some(obj) = d.get_item(key)? else {
            snap.g[i] = None;
            continue;
        };
        let cs = match &side.g[i] {
            Some((o, cs)) if o.as_ptr() == obj.as_ptr() => cs.clone(),
            _ => {
                let cs = charset_of(reg, &obj)?;
                side.g[i] = Some((obj.unbind(), cs.clone()));
                cs
            }
        };
        snap.g[i] = Some(cs.clone());
        if i == 0 {
            core.g0_charset = cs;
        } else {
            core.g1_charset = cs;
        }
    }
    Ok(())
}

/// Reads every attribute present; an absent one leaves the core's value (first entry, before
/// `reset()` made them) and is recorded as absent.
pub fn sync_in(
    py: Python<'_>,
    reg: &Reg,
    d: &Bound<'_, PyDict>,
    core: &mut Screen,
    side: &mut Side,
    snap: &mut Snap,
) -> PyResult<()> {
    snap.columns = match d.get_item(intern!(py, "columns"))? {
        Some(v) => Some(v.extract()?),
        None => None,
    };
    snap.lines = match d.get_item(intern!(py, "lines"))? {
        Some(v) => Some(v.extract()?),
        None => None,
    };
    if let Some(n) = snap.columns {
        core.columns = n;
    }
    if let Some(n) = snap.lines {
        core.lines = n;
    }
    snap.cursor = match d.get_item(intern!(py, "cursor"))? {
        Some(c) => {
            if side
                .cursor
                .as_ref()
                .is_none_or(|o| o.as_ptr() != c.as_ptr())
            {
                side.cursor = Some(c.clone().unbind());
            }
            core.cursor = cursor_in(reg, &c, core, side)?;
            Some(core.cursor)
        }
        None => {
            side.cursor = None;
            None
        }
    };
    snap.mode = match d.get_item(intern!(py, "mode"))? {
        Some(m) => {
            let mut set = ModeSet::new();
            ints(&m, |n| set.insert(n))?;
            core.mode = set.clone();
            Some(set)
        }
        None => None,
    };
    snap.margins = match d.get_item(intern!(py, "margins"))? {
        Some(m) => {
            core.margins = margins_of(&m)?;
            Some(core.margins)
        }
        None => None,
    };
    snap.charset = match d.get_item(intern!(py, "charset"))? {
        Some(v) => {
            core.charset = v.extract()?;
            Some(core.charset)
        }
        None => None,
    };
    charsets_in(reg, d, core, side, snap)?;
    snap.tabstops = match d.get_item(intern!(py, "tabstops"))? {
        Some(t) => {
            let mut set = BTreeSet::new();
            ints(&t, |n| {
                set.insert(n);
            })?;
            core.tabstops = set.clone();
            Some(set)
        }
        None => None,
    };
    snap.saved_columns = match d.get_item(intern!(py, "saved_columns"))? {
        Some(v) if v.is_none() => Some(None),
        Some(v) => Some(Some(v.extract()?)),
        None => None,
    };
    if let Some(v) = snap.saved_columns {
        core.saved_columns = v;
    }
    crate::view_import::import(py, reg, core, side)
}
