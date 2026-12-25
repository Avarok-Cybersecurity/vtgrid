//! The Python objects the extension builds and compares against: the value types the package
//! registers once at import (`register_types`), the four charset maps, the view classes, and the
//! stock method descriptors of `ScreenBase` that tell a stock handler from an override.

use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyString, PyType};
use vtgrid_core::Method;

use crate::screen::ScreenBase;

/// What `register_types` received, plus helpers looked up once.
pub struct Reg {
    pub char: Py<PyType>,
    pub cursor: Py<PyType>,
    pub margins: Py<PyType>,
    pub savepoint: Py<PyType>,
    pub history: Py<PyType>,
    pub view_row: Py<PyType>,
    pub view_buffer: Py<PyType>,
    /// `LAT1_MAP`, `VT100_MAP`, `IBMPC_MAP`, `VAX42_MAP` (the objects of `charsets.MAPS`).
    pub maps: [Py<PyString>; 4],
    /// `tuple.__new__`: builds a `NamedTuple` instance without running Python code.
    pub tuple_new: Py<PyAny>,
    pub deque: Py<PyAny>,
    /// `unicodedata.normalize`.
    pub normalize: Py<PyAny>,
}

static REG: PyOnceLock<Reg> = PyOnceLock::new();

/// The registered types; an error before `register_types` ran.
pub fn reg(py: Python<'_>) -> PyResult<&'static Reg> {
    REG.get(py)
        .ok_or_else(|| PyRuntimeError::new_err("vtgrid._vtgrid.register_types was not called"))
}

fn map(maps: &Bound<'_, PyDict>, code: &str) -> PyResult<Py<PyString>> {
    let value = maps
        .get_item(code)?
        .ok_or_else(|| PyRuntimeError::new_err(format!("maps has no {code:?}")))?;
    Ok(value.cast_into::<PyString>()?.unbind())
}

/// `register_types(...)`: called once by `vtgrid._screen` at import.
#[allow(clippy::too_many_arguments)]
#[pyfunction]
#[pyo3(signature = (*, char, cursor, margins, savepoint, history, static_default_dict, maps, view_row, view_buffer))]
pub fn register_types(
    py: Python<'_>,
    char: Bound<'_, PyType>,
    cursor: Bound<'_, PyType>,
    margins: Bound<'_, PyType>,
    savepoint: Bound<'_, PyType>,
    history: Bound<'_, PyType>,
    static_default_dict: Bound<'_, PyType>,
    maps: Bound<'_, PyDict>,
    view_row: Bound<'_, PyType>,
    view_buffer: Bound<'_, PyType>,
) -> PyResult<()> {
    if !view_row.is_subclass(&static_default_dict)? {
        return Err(PyRuntimeError::new_err(
            "view_row must subclass StaticDefaultDict",
        ));
    }
    let builtins = py.import("builtins")?;
    let reg = Reg {
        char: char.unbind(),
        cursor: cursor.unbind(),
        margins: margins.unbind(),
        savepoint: savepoint.unbind(),
        history: history.unbind(),
        view_row: view_row.unbind(),
        view_buffer: view_buffer.unbind(),
        maps: [
            map(&maps, "B")?,
            map(&maps, "0")?,
            map(&maps, "U")?,
            map(&maps, "V")?,
        ],
        tuple_new: builtins.getattr("tuple")?.getattr("__new__")?.unbind(),
        deque: py.import("collections")?.getattr("deque")?.unbind(),
        normalize: py.import("unicodedata")?.getattr("normalize")?.unbind(),
    };
    if REG.set(py, reg).is_err() {
        return Err(PyRuntimeError::new_err("register_types was already called"));
    }
    Ok(())
}

/// The descriptors `ScreenBase` defines for each method, by [`Method`] order: the stock
/// method, and for the methods `HistoryScreen` replaces, its `_history_*`/`_*_page`/`_*_event`
/// variant (which counts as stock too).
pub struct Stock {
    pub plain: Vec<Py<PyAny>>,
    pub variant: Vec<Option<Py<PyAny>>>,
}

static STOCK: PyOnceLock<Stock> = PyOnceLock::new();

/// The name of `HistoryScreen`'s variant of a method on `ScreenBase`.
pub fn variant_name(m: Method) -> Option<&'static str> {
    Some(match m {
        Method::Index => "_history_index",
        Method::ReverseIndex => "_history_reverse_index",
        Method::EraseInDisplay => "_history_erase_in_display",
        Method::Reset => "_history_reset",
        Method::PrevPage => "_prev_page",
        Method::NextPage => "_next_page",
        Method::BeforeEvent => "_before_event",
        Method::AfterEvent => "_after_event",
        _ => return None,
    })
}

pub fn stock(py: Python<'_>) -> PyResult<&'static Stock> {
    STOCK.get_or_try_init(py, || {
        let ty = py.get_type::<ScreenBase>();
        let mut plain = Vec::new();
        let mut variant = Vec::new();
        for &m in Method::ALL {
            plain.push(match ty.getattr(m.name()) {
                Ok(d) => d.unbind(),
                Err(_) => py.None(),
            });
            variant.push(match variant_name(m) {
                Some(n) => Some(ty.getattr(n)?.unbind()),
                None => None,
            });
        }
        Ok(Stock { plain, variant })
    })
}
