//! The binding's per-screen state beside the core: the Python objects last synced (so an
//! unchanged object is not converted again), the `Char` cache, the cached override mask of the
//! instance's type, and the `buffer`/`history` view.

use std::collections::{BTreeSet, HashMap};

use pyo3::prelude::*;
use pyo3::types::PyList;
use vtgrid_core::modes::ModeSet;
use vtgrid_core::{Cell, Charset, Cursor, Margins, RowId};

use crate::convert::Chars;

/// One Python row object of the view, for a core row.
pub struct RowEntry {
    pub obj: Py<PyAny>,
    /// The core row version the object's cells were last filled from (or imported at).
    pub version: u64,
    /// How many places of the Python view (buffer keys, deque entries) hold it.
    pub placed: u32,
    /// Not one of this screen's `ViewRow`s: user code's own object, whose changes are not
    /// recorded, so it is imported again at every entry.
    pub foreign: bool,
}

/// The lists shared with every `ViewRow`/`ViewBuffer` of the screen (see `vtgrid._view`).
pub struct ViewLog {
    /// `[default_char, touched rows, moved line keys]`.
    pub holder: Py<PyList>,
    pub touched: Py<PyList>,
    pub moved: Py<PyList>,
}

/// `HistoryScreen`'s deques (kept for life) and the `History` tuple last handed out.
pub struct HistView {
    pub top: Py<PyAny>,
    pub bottom: Py<PyAny>,
    pub tuple: Option<Py<PyAny>>,
    /// The rows the Python deques hold, as far as the view placed them.
    pub top_ids: Vec<RowId>,
    pub bottom_ids: Vec<RowId>,
    /// `(position, size, ratio)` of `tuple`.
    pub seen: (i64, i64, f64),
}

/// The lazily materialised `buffer` (and `history`) view.
#[derive(Default)]
pub struct View {
    pub log: Option<ViewLog>,
    pub buffer: Option<Py<PyAny>>,
    /// `buffer` was assigned by user code (not this screen's `ViewBuffer`).
    pub foreign: bool,
    pub rows: HashMap<RowId, RowEntry>,
    pub by_ptr: HashMap<usize, RowId>,
    /// The rows the Python `buffer` holds, in its order.
    pub buffer_ids: Vec<(i64, RowId)>,
    pub layout_seen: u64,
    /// Whether `log.holder[0]` is the reverse-video default char.
    pub reverse: bool,
    pub hist: Option<HistView>,
}

/// Everything beside the core.
#[derive(Default)]
pub struct Side {
    pub chars: Chars,
    /// The `cursor` object the core's cursor mirrors (`None`: make a new one at exit).
    pub cursor: Option<Py<PyAny>>,
    /// The `cursor.attrs` object last seen, with its cell.
    pub attrs: Option<(Py<PyAny>, Cell)>,
    /// The `g0_charset`/`g1_charset` objects last seen, with their charsets.
    pub g: [Option<(Py<PyAny>, Charset)>; 2],
    /// The override mask of the instance's type, keyed by the type object.
    pub type_mask: Option<(usize, u64)>,
    pub view: View,
}

/// The Python-visible state as read at the last entry; exit writes back what differs.
/// `None` means the attribute was absent (or replaced by `reset()`): write a new object.
#[derive(Default)]
pub struct Snap {
    pub columns: Option<i64>,
    pub lines: Option<i64>,
    pub cursor: Option<Cursor>,
    pub mode: Option<ModeSet>,
    pub margins: Option<Option<Margins>>,
    pub charset: Option<i64>,
    pub g: [Option<Charset>; 2],
    pub tabstops: Option<BTreeSet<i64>>,
    pub saved_columns: Option<Option<i64>>,
}

/// The cursor object popped by `restore_cursor()` until the core makes it the cursor.
pub struct Stash {
    pub cursor: Py<PyAny>,
    pub attrs: Py<PyAny>,
    pub cell: Cell,
}
