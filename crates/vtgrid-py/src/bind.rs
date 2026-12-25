//! Python's argument binding for the handler methods, with CPython 3.12's `TypeError` wording
//! (spec 01 and 04): pyte's handlers are Python functions, so a wrong call raises what CPython
//! raises, naming `Screen.<method>()` (or `HistoryScreen.<method>()` for its overrides).

use pyo3::exceptions::{
    PyAssertionError, PyAttributeError, PyOverflowError, PyRuntimeError, PyTypeError,
    PyUnboundLocalError,
};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString, PyTuple};
use vtgrid_core::{Fault, Method};

/// A Python signature (`self` excluded): named parameters, how many of them have defaults
/// (the trailing ones), and whether it has `*args` / `**kwargs`.
#[derive(Clone, Copy)]
pub struct Sig {
    pub names: &'static [&'static str],
    pub defaults: usize,
    pub varargs: bool,
    pub varkw: bool,
}

const fn sig(names: &'static [&'static str], defaults: usize, varargs: bool, varkw: bool) -> Sig {
    Sig {
        names,
        defaults,
        varargs,
        varkw,
    }
}

/// pyte 0.8.2's signature of each method (spec 01).
pub fn signature(m: Method) -> Sig {
    use Method::*;
    match m {
        Draw | WriteProcessInput => sig(&["data"], 0, false, false),
        SetTitle | SetIconName => sig(&["param"], 0, false, false),
        Bell => sig(&[], 0, true, false),
        InsertLines | DeleteLines | InsertCharacters | DeleteCharacters | EraseCharacters
        | CursorUp | CursorUp1 | CursorDown | CursorDown1 | CursorBack | CursorForward => {
            sig(&["count"], 1, false, false)
        }
        EraseInLine => sig(&["how", "private"], 2, false, false),
        EraseInDisplay => sig(&["how"], 1, true, true),
        ClearTabStop => sig(&["how"], 1, false, false),
        EnsureVbounds => sig(&["use_margins"], 1, false, false),
        CursorPosition => sig(&["line", "column"], 2, false, false),
        CursorToColumn => sig(&["column"], 1, false, false),
        CursorToLine => sig(&["line"], 1, false, false),
        SelectGraphicRendition => sig(&[], 0, true, false),
        SetMargins => sig(&["top", "bottom"], 2, false, false),
        SetMode | ResetMode => sig(&[], 0, true, true),
        DefineCharset => sig(&["code", "mode"], 0, false, false),
        Resize => sig(&["lines", "columns"], 2, false, false),
        ReportDeviceAttributes => sig(&["mode"], 1, false, true),
        ReportDeviceStatus => sig(&["mode"], 0, false, false),
        Debug => sig(&[], 0, true, true),
        BeforeEvent | AfterEvent => sig(&["event"], 0, false, false),
        _ => sig(&[], 0, false, false),
    }
}

/// `Screen.cursor_up` or, for `HistoryScreen`'s overrides, `HistoryScreen.index`.
pub fn qualname(m: Method, history: bool) -> String {
    let owner = if history && crate::reg::variant_name(m).is_some() {
        "HistoryScreen"
    } else {
        "Screen"
    };
    format!("{owner}.{}", m.name())
}

fn plural(n: usize) -> &'static str {
    if n == 1 {
        ""
    } else {
        "s"
    }
}

/// `"... takes 2 positional arguments but 3 were given"`; counts include `self`.
fn too_many(q: &str, s: &Sig, given: usize) -> String {
    let argc = s.names.len() + 1;
    let takes = if s.defaults > 0 {
        format!("from {} to {argc} positional arguments", argc - s.defaults)
    } else {
        format!("{argc} positional argument{}", plural(argc))
    };
    let was = if given + 1 == 1 { "was" } else { "were" };
    format!("{q}() takes {takes} but {} {was} given", given + 1)
}

fn missing(q: &str, names: &[&str]) -> String {
    let quoted: Vec<String> = names.iter().map(|n| format!("'{n}'")).collect();
    let list = match quoted.len() {
        1 => quoted[0].clone(),
        2 => format!("{} and {}", quoted[0], quoted[1]),
        n => format!("{}, and {}", quoted[..n - 1].join(", "), quoted[n - 1]),
    };
    let n = names.len();
    format!(
        "{q}() missing {n} required positional argument{}: {list}",
        plural(n)
    )
}

/// The arguments of one call bound to a signature.
pub struct Args<'py> {
    /// One slot per named parameter: `None` when left to its default.
    pub named: Vec<Option<Bound<'py, PyAny>>>,
    /// `*args` beyond the named parameters.
    pub rest: Vec<Bound<'py, PyAny>>,
    /// `**kwargs` not matching a name.
    pub extra: Vec<(String, Bound<'py, PyAny>)>,
}

impl<'py> Args<'py> {
    pub fn get(&self, i: usize) -> Option<&Bound<'py, PyAny>> {
        self.named.get(i).and_then(Option::as_ref)
    }

    /// `kwargs.get(name)` of the `**kwargs` part.
    pub fn kw(&self, name: &str) -> Option<&Bound<'py, PyAny>> {
        self.extra.iter().find(|(k, _)| k == name).map(|(_, v)| v)
    }
}

/// Binds `args`/`kwargs` as CPython does: keywords first (unexpected, multiple values), then
/// too many positionals, then missing required ones.
pub fn bind<'py>(
    m: Method,
    history: bool,
    args: &Bound<'py, PyTuple>,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Args<'py>> {
    let s = signature(m);
    let q = || qualname(m, history);
    let n = s.names.len();
    let given = args.len();
    let mut named: Vec<Option<Bound<'py, PyAny>>> = vec![None; n];
    let mut rest = Vec::new();
    for (i, a) in args.iter().enumerate() {
        if i < n {
            named[i] = Some(a);
        } else {
            rest.push(a);
        }
    }
    let mut extra = Vec::new();
    if let Some(kw) = kwargs {
        for (k, v) in kw.iter() {
            let key = k.cast::<PyString>()?.to_cow()?.into_owned();
            match s.names.iter().position(|&p| p == key) {
                Some(i) if named[i].is_some() => {
                    return Err(PyTypeError::new_err(format!(
                        "{}() got multiple values for argument '{key}'",
                        q()
                    )))
                }
                Some(i) => named[i] = Some(v),
                None if s.varkw => extra.push((key, v)),
                None => {
                    return Err(PyTypeError::new_err(format!(
                        "{}() got an unexpected keyword argument '{key}'",
                        q()
                    )))
                }
            }
        }
    }
    if given > n && !s.varargs {
        return Err(PyTypeError::new_err(too_many(&q(), &s, given)));
    }
    let required = n - s.defaults;
    let absent: Vec<&str> = (0..required)
        .filter(|&i| named[i].is_none())
        .map(|i| s.names[i])
        .collect();
    if !absent.is_empty() {
        return Err(PyTypeError::new_err(missing(&q(), &absent)));
    }
    Ok(Args { named, rest, extra })
}

/// The Python exception for a core [`Fault`], worded as pyte's own code raises it.
pub fn fault_err(f: Fault) -> PyErr {
    match f {
        Fault::TooManyPositional { method, given } => PyTypeError::new_err(too_many(
            &qualname(method, false),
            &signature(method),
            given,
        )),
        Fault::MissingPositional { method, given } => {
            let s = signature(method);
            let names = &s.names[given.min(s.names.len())..s.names.len() - s.defaults];
            PyTypeError::new_err(missing(&qualname(method, false), names))
        }
        Fault::UnexpectedPrivate { method } => PyTypeError::new_err(format!(
            "{}() got an unexpected keyword argument 'private'",
            qualname(method, false)
        )),
        Fault::MultiplePrivate { method } => PyTypeError::new_err(format!(
            "{}() got multiple values for argument 'private'",
            qualname(method, false)
        )),
        Fault::ListIndexType { type_name } => PyTypeError::new_err(format!(
            "list indices must be integers or slices, not {type_name}"
        )),
        Fault::HexFormatType { type_name } => PyTypeError::new_err(format!(
            "%x format: an integer is required, not {type_name}"
        )),
        Fault::Assertion => PyAssertionError::new_err(()),
        Fault::UnboundInterval => PyUnboundLocalError::new_err(
            "cannot access local variable 'interval' where it is not associated with a value",
        ),
        Fault::DictChangedSize => {
            PyRuntimeError::new_err("dictionary changed size during iteration")
        }
        Fault::ModeOverflow => PyOverflowError::new_err("mode number too large"),
        Fault::NoSuchHandler => PyAttributeError::new_err("no such handler"),
        Fault::BadArgument { method } => {
            PyTypeError::new_err(format!("bad argument to {}()", qualname(method, false)))
        }
        Fault::NoProgress => PyRuntimeError::new_err(
            "HistoryScreen.before_event cannot page forward: history.bottom is empty",
        ),
    }
}

/// The error type of the binding's `Ops`/`Host`/`Sink` implementations.
pub struct Fail(pub PyErr);

impl From<PyErr> for Fail {
    fn from(e: PyErr) -> Fail {
        Fail(e)
    }
}

impl From<Fault> for Fail {
    fn from(f: Fault) -> Fail {
        Fail(fault_err(f))
    }
}

impl From<Fail> for PyErr {
    fn from(f: Fail) -> PyErr {
        f.0
    }
}
