//! The Python form of a self-call the core makes to an overridden method: exactly the arguments
//! of spec 04's self-call table (positionals as given, `columns=`/`use_margins=`/`mode=`/
//! `private=True` as keywords), so an override sees what pyte's own methods pass.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyFloat, PyString};
use vtgrid_core::{Arg, SgrAttr};

pub type Form<'py> = (Vec<Bound<'py, PyAny>>, Option<Bound<'py, PyDict>>);

fn arg<'py>(py: Python<'py>, a: Arg) -> Option<Bound<'py, PyAny>> {
    match a {
        Arg::Omitted => None,
        Arg::Null => Some(py.None().into_bound(py)),
        Arg::Int(n) => Some(n.into_pyobject(py).ok()?.into_any()),
    }
}

/// The given positionals (an omitted argument is left out).
pub fn pos<'py>(py: Python<'py>, args: &[Arg]) -> Form<'py> {
    (args.iter().filter_map(|&a| arg(py, a)).collect(), None)
}

pub fn none<'py>() -> Form<'py> {
    (Vec::new(), None)
}

pub fn text<'py>(py: Python<'py>, s: &str) -> Form<'py> {
    (vec![PyString::new(py, s).into_any()], None)
}

fn kwargs<'py>(
    py: Python<'py>,
    pairs: Vec<(&str, Bound<'py, PyAny>)>,
) -> Option<Bound<'py, PyDict>> {
    if pairs.is_empty() {
        return None;
    }
    let d = PyDict::new(py);
    for (k, v) in pairs {
        d.set_item(k, v).ok()?;
    }
    Some(d)
}

fn private_kw<'py>(py: Python<'py>, private: bool) -> Option<Bound<'py, PyDict>> {
    let t = pyo3::types::PyBool::new(py, true).to_owned().into_any();
    kwargs(
        py,
        if private {
            vec![("private", t)]
        } else {
            vec![]
        },
    )
}

/// `name(*args, private=True)` (the keyword only when `private`).
pub fn with_private<'py>(py: Python<'py>, args: &[Arg], private: bool) -> Form<'py> {
    (pos(py, args).0, private_kw(py, private))
}

pub fn ints<'py>(py: Python<'py>, values: &[i64], private: bool) -> Form<'py> {
    let args = values
        .iter()
        .filter_map(|n| n.into_pyobject(py).ok())
        .map(|n| n.into_any())
        .collect();
    (args, private_kw(py, private))
}

pub fn sgr<'py>(py: Python<'py>, attrs: &[SgrAttr]) -> Form<'py> {
    let args = attrs
        .iter()
        .map(|a| match *a {
            SgrAttr::Int(n) => n
                .into_pyobject(py)
                .map(|v| v.into_any())
                .unwrap_or_else(|_| py.None().into_bound(py)),
            SgrAttr::Float(f) => PyFloat::new(py, f).into_any(),
            SgrAttr::Null | SgrAttr::Other(_) => py.None().into_bound(py),
        })
        .collect();
    (args, None)
}

/// `ensure_vbounds(use_margins=...)`.
pub fn vbounds<'py>(py: Python<'py>, use_margins: Option<bool>) -> Form<'py> {
    let pairs = match use_margins {
        Some(u) => vec![(
            "use_margins",
            pyo3::types::PyBool::new(py, u).to_owned().into_any(),
        )],
        None => vec![],
    };
    (Vec::new(), kwargs(py, pairs))
}

/// `define_charset(code, mode=mode)`.
pub fn charset<'py>(py: Python<'py>, code: &str, mode: &str) -> Form<'py> {
    let pairs = vec![("mode", PyString::new(py, mode).into_any())];
    (vec![PyString::new(py, code).into_any()], kwargs(py, pairs))
}

/// `resize(lines=..., columns=...)`: self-calls pass both by keyword.
pub fn resize<'py>(py: Python<'py>, lines: Arg, columns: Arg) -> Form<'py> {
    let mut pairs = Vec::new();
    if let Some(v) = arg(py, lines) {
        pairs.push(("lines", v));
    }
    if let Some(v) = arg(py, columns) {
        pairs.push(("columns", v));
    }
    (Vec::new(), kwargs(py, pairs))
}
