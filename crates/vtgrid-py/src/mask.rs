//! The override mask of a screen instance (spec 04): one bit per [`Method`] whose attribute,
//! as ordinary lookup finds it (instance dictionary first, then the type), is not the stock
//! `ScreenBase` method (`HistoryScreen`'s `_history_*`, `_*_page` and `_*_event` variants count
//! as stock). The type's part is cached per instance, keyed by the type object.

use std::collections::HashMap;

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyString, PyType};
use vtgrid_core::Method;

use crate::pyscreen::bit;
use crate::reg::stock;
use crate::side::Side;

/// The interned method names, by pointer (attribute names set from Python are interned).
struct Names {
    by_ptr: HashMap<usize, Method>,
    _keep: Vec<Py<PyString>>,
}

static NAMES: PyOnceLock<Names> = PyOnceLock::new();

fn names(py: Python<'_>) -> &Names {
    NAMES.get_or_init(py, || {
        let keep: Vec<Py<PyString>> = Method::ALL
            .iter()
            .map(|m| PyString::intern(py, m.name()).unbind())
            .collect();
        let by_ptr = keep
            .iter()
            .zip(Method::ALL)
            .map(|(s, &m)| (s.as_ptr() as usize, m))
            .collect();
        Names {
            by_ptr,
            _keep: keep,
        }
    })
}

fn type_mask(py: Python<'_>, ty: &Bound<'_, PyType>) -> PyResult<u64> {
    let stock = stock(py)?;
    let names = names(py);
    let mut mask = 0;
    for (i, &m) in Method::ALL.iter().enumerate() {
        let Some(found) = ty.getattr_opt(names._keep[i].bind(py))? else {
            continue;
        };
        let p = found.as_ptr();
        let is_stock = stock.plain[i].as_ptr() == p
            || stock.variant[i].as_ref().is_some_and(|v| v.as_ptr() == p);
        if !is_stock {
            mask |= bit(m);
        }
    }
    Ok(mask)
}

/// The method an instance-dictionary key names, if any. `setattr` interns attribute names, so
/// a pointer comparison finds every method name set as an attribute.
fn key_method(names: &Names, key: &Bound<'_, PyAny>) -> Option<Method> {
    names.by_ptr.get(&(key.as_ptr() as usize)).copied()
}

/// The mask of `obj` (whose instance dictionary is `dict`).
pub fn compute(obj: &Bound<'_, PyAny>, dict: &Bound<'_, PyDict>, side: &mut Side) -> PyResult<u64> {
    let py = obj.py();
    let ty = obj.get_type();
    let tp = ty.as_ptr() as usize;
    let mut mask = match side.type_mask {
        Some((p, m)) if p == tp => m,
        _ => {
            let m = type_mask(py, &ty)?;
            side.type_mask = Some((tp, m));
            m
        }
    };
    let names = names(py);
    for (key, _) in dict.iter() {
        if let Some(m) = key_method(names, &key) {
            mask |= bit(m);
        }
    }
    Ok(mask)
}
