//! The exceptions pyte raises from inside its own code, as values. The binding turns each into
//! the Python exception of [`Fault::kind`]; messages written by CPython itself (argument
//! counts) are the binding's to format, from the fields given here.

use crate::method::Method;

/// The Python exception class a [`Fault`] stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PyKind {
    TypeError,
    AssertionError,
    UnboundLocalError,
    RuntimeError,
    IndexError,
    OverflowError,
    AttributeError,
}

impl PyKind {
    /// The class name, e.g. `"TypeError"`.
    pub fn name(self) -> &'static str {
        match self {
            PyKind::TypeError => "TypeError",
            PyKind::AssertionError => "AssertionError",
            PyKind::UnboundLocalError => "UnboundLocalError",
            PyKind::RuntimeError => "RuntimeError",
            PyKind::IndexError => "IndexError",
            PyKind::OverflowError => "OverflowError",
            PyKind::AttributeError => "AttributeError",
        }
    }
}

/// Why an operation failed, at the point pyte would raise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// More positional arguments than the method accepts (`given` excludes `self`).
    TooManyPositional { method: Method, given: usize },
    /// Fewer positional arguments than the method requires.
    MissingPositional { method: Method, given: usize },
    /// `private=` passed to a method without a `private` parameter or `**kwargs`.
    UnexpectedPrivate { method: Method },
    /// `private` given both positionally and as a keyword (`erase_in_line(1, 2, private=True)`).
    MultiplePrivate { method: Method },
    /// A list index that is not an int (`select_graphic_rendition(38, 5, "x")`); the field
    /// is the Python type name of the index.
    ListIndexType { type_name: &'static str },
    /// `"%02x"` of a value that is not an int (`select_graphic_rendition(38, 2, 1.0, 0, 0)`).
    HexFormatType { type_name: &'static str },
    /// A bare `assert` failed (DECOM without margins in `cursor_to_line` or DSR 6).
    Assertion,
    /// `erase_in_line`/`erase_in_display` with an unknown `how`.
    UnboundInterval,
    /// `HistoryScreen.after_event` popped a cell while iterating a row.
    DictChangedSize,
    /// A mode number too large for the core's integers after the private shift.
    ModeOverflow,
    /// A handler named in a table that the native screen does not have.
    NoSuchHandler,
    /// An argument of the wrong type reached a handler through a customised table
    /// (`draw(5)`): what pyte raises depends on the handler, the binding owns that case.
    BadArgument { method: Method },
    /// `HistoryScreen.before_event` would page forward forever (only reachable by
    /// tampering with the history deques; pyte hangs there).
    NoProgress,
}

impl Fault {
    /// The Python exception class.
    pub fn kind(&self) -> PyKind {
        match self {
            Fault::TooManyPositional { .. }
            | Fault::MissingPositional { .. }
            | Fault::UnexpectedPrivate { .. }
            | Fault::MultiplePrivate { .. }
            | Fault::ListIndexType { .. }
            | Fault::HexFormatType { .. }
            | Fault::BadArgument { .. } => PyKind::TypeError,
            Fault::Assertion => PyKind::AssertionError,
            Fault::UnboundInterval => PyKind::UnboundLocalError,
            Fault::DictChangedSize | Fault::NoProgress => PyKind::RuntimeError,
            Fault::ModeOverflow => PyKind::OverflowError,
            Fault::NoSuchHandler => PyKind::AttributeError,
        }
    }
}
