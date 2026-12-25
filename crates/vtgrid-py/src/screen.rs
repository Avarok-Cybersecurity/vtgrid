//! `ScreenBase`, the class `vtgrid.Screen` subclasses: it holds the core state and the binding's
//! side state, and defines the view properties, `_display` and `_enable_history`. The handler
//! methods are in `screen_methods`; see docs/design/02-architecture.md for the contract.

use pyo3::exceptions::{PyAssertionError, PyAttributeError, PyIndexError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple};
use vtgrid_core::{DisplayError, Screen};

use crate::pyscreen::PyScreen;
use crate::reg::{reg, Reg};
use crate::side::Side;

#[pyclass(subclass, dict, weakref, module = "vtgrid._vtgrid")]
pub struct ScreenBase {
    pub core: Option<Box<Screen>>,
    pub side: Option<Box<Side>>,
}

/// Runs `f` on the core and side state taken out of the instance, without syncing attributes
/// (for the view properties, which only need the grid).
fn with_parts<'py, R>(
    slf: &Bound<'py, ScreenBase>,
    f: impl FnOnce(Python<'py>, &'static Reg, &mut Screen, &mut Side) -> PyResult<R>,
) -> PyResult<R> {
    let py = slf.py();
    let reg = reg(py)?;
    let (mut core, mut side) = {
        let mut b = slf.try_borrow_mut()?;
        match (b.core.take(), b.side.take()) {
            (Some(c), Some(s)) => (c, s),
            (c, s) => {
                b.core = c;
                b.side = s;
                return Err(pyo3::exceptions::PyRuntimeError::new_err(
                    "the screen is in use",
                ));
            }
        }
    };
    let r = crate::view_import::import(py, reg, &mut core, &mut side)
        .and_then(|()| f(py, reg, &mut core, &mut side));
    let mut b = slf.try_borrow_mut()?;
    b.core = Some(core);
    b.side = Some(side);
    r
}

fn no_history(slf: &Bound<'_, ScreenBase>) -> PyErr {
    let name = slf
        .get_type()
        .name()
        .map(|n| n.to_string())
        .unwrap_or_else(|_| "Screen".into());
    PyAttributeError::new_err(format!("'{name}' object has no attribute 'history'"))
}

#[pymethods]
impl ScreenBase {
    #[new]
    #[pyo3(signature = (*_args, **_kwargs))]
    fn new(_args: &Bound<'_, PyTuple>, _kwargs: Option<&Bound<'_, PyDict>>) -> ScreenBase {
        ScreenBase {
            core: Some(Box::new(Screen::new(0, 0))),
            side: Some(Box::default()),
        }
    }

    /// `buffer`: line number -> row (see docs/spec/02, "Buffer model").
    #[getter]
    fn get_buffer(slf: &Bound<'_, Self>) -> PyResult<Py<PyAny>> {
        with_parts(slf, |py, reg, core, side| {
            crate::view::refresh_buffer(py, reg, core, side)?;
            crate::view::ensure_buffer(py, reg, core, side).map(Bound::unbind)
        })
    }

    #[setter]
    fn set_buffer(slf: &Bound<'_, Self>, value: Bound<'_, PyAny>) -> PyResult<()> {
        with_parts(slf, |py, reg, core, side| {
            crate::view::ensure_log(py, reg, core, side)?;
            let own = value.is_instance(reg.view_buffer.bind(py))?
                && side
                    .view
                    .buffer
                    .as_ref()
                    .is_some_and(|b| b.as_ptr() == value.as_ptr());
            side.view.buffer = Some(value.unbind());
            side.view.foreign = !own;
            if let Some(log) = &side.view.log {
                log.moved.bind(py).append(py.None())?;
            }
            crate::view_import::import(py, reg, core, side)
        })
    }

    /// `HistoryScreen.history` (an `AttributeError` on a plain `Screen`, as in pyte).
    #[getter]
    fn get_history(slf: &Bound<'_, Self>) -> PyResult<Py<PyAny>> {
        let r = with_parts(slf, |py, reg, core, side| {
            Ok(crate::view_history::refresh(py, reg, core, side)?.map(Bound::unbind))
        })?;
        r.ok_or_else(|| no_history(slf))
    }

    #[setter]
    fn set_history(slf: &Bound<'_, Self>, value: Bound<'_, PyAny>) -> PyResult<()> {
        let is_history = with_parts(slf, |_, _, core, _| Ok(core.history.is_some()))?;
        if !is_history {
            return Err(no_history(slf));
        }
        with_parts(slf, |py, reg, core, side| {
            crate::view::ensure_log(py, reg, core, side)?;
            let (top, bottom) = (value.get_item(0)?, value.get_item(1)?);
            let ratio: f64 = value.get_item(2)?.extract()?;
            let size: i64 = value.get_item(3)?.extract()?;
            let position: i64 = value.get_item(4)?.extract()?;
            let maxlen = top.getattr("maxlen")?;
            if let Some(hv) = side.view.hist.as_mut() {
                hv.top = top.clone().unbind();
                hv.bottom = bottom.clone().unbind();
                hv.tuple = Some(value.clone().unbind());
                hv.seen = (position, size, ratio);
            }
            crate::view_history::adopt(py, reg, core, side, &top, &bottom)?;
            if let Some(h) = core.history.as_mut() {
                h.ratio = ratio;
                h.size = size;
                h.position = position;
                h.maxlen = if maxlen.is_none() {
                    usize::MAX
                } else {
                    maxlen.extract()?
                };
            }
            Ok(())
        })
    }

    /// `display` (the property is Python's, in `vtgrid._screen`).
    fn _display(slf: &Bound<'_, Self>) -> PyResult<Vec<String>> {
        let mut ps = PyScreen::enter(slf)?;
        let r = ps.core().display();
        ps.leave()?;
        r.map_err(|e| match e {
            DisplayError::EmptyCell { .. } => PyIndexError::new_err("string index out of range"),
            DisplayError::WideTail { .. } => PyAssertionError::new_err(()),
        })
    }

    /// Makes this a `HistoryScreen`: the deques (`deque(maxlen=size)`, so Python checks `size`)
    /// and the core's history. Called before `Screen.__init__`.
    fn _enable_history(
        slf: &Bound<'_, Self>,
        size: Bound<'_, PyAny>,
        ratio: Bound<'_, PyAny>,
    ) -> PyResult<()> {
        let ratio: f64 = ratio.extract()?;
        with_parts(slf, |py, reg, core, side| {
            crate::view_history::create(py, reg, side, &size)?;
            let n: i64 = size.extract()?;
            core.history = vtgrid_core::History::new(n, ratio);
            Ok(())
        })
    }
}
