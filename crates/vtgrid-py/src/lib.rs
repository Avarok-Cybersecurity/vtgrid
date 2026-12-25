//! The PyO3 extension module `vtgrid._vtgrid`: `ScreenBase` and `StreamCore` over
//! `vtgrid-core`, the value types the package registers, and `char_width`. The design is
//! docs/design/02-architecture.md.
#![forbid(unsafe_code)]

mod bind;
mod convert;
mod direct;
mod host_impl;
mod mask;
mod ops_impl;
mod pycall;
mod pyscreen;
mod reg;
mod screen;
mod screen_methods;
mod side;
mod stream;
mod stream_feed;
mod sync_in;
mod sync_out;
mod view;
mod view_history;
mod view_import;

use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;

/// `wcwidth.wcwidth(ch)` of wcwidth 0.9.6 (Unicode 15.0): -1, 0, 1 or 2.
#[pyfunction]
fn char_width(ch: &str) -> PyResult<i8> {
    let mut chars = ch.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => Ok(vtgrid_core::width::wcwidth(c)),
        _ => Err(PyTypeError::new_err(format!(
            "ord() expected a character, but string of length {} found",
            ch.chars().count()
        ))),
    }
}

#[pymodule]
fn _vtgrid(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(reg::register_types, m)?)?;
    m.add_function(wrap_pyfunction!(char_width, m)?)?;
    m.add_class::<screen::ScreenBase>()?;
    m.add_class::<stream::StreamCore>()?;
    Ok(())
}
