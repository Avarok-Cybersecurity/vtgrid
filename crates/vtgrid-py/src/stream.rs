//! `StreamCore`, the class `vtgrid.Stream` subclasses: the parser, the UTF-8 decoder and what
//! `attach` resolved (spec 03). For a `ScreenBase` listener whose handler is the stock method,
//! dispatch runs natively; anything else is a Python callable bound at attach.

use std::sync::Arc;

use pyo3::exceptions::{PyRuntimeError, PyTypeError};
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyCFunction, PyDict, PyString, PyTuple};
use vtgrid_core::decode::ByteDecoder;
use vtgrid_core::{Handler, Method, Parser, Table, Tables};

use crate::reg::variant_name;
use crate::screen::ScreenBase;

/// What `attach` resolved.
pub struct Resolved {
    /// The listener, when it is a `ScreenBase`.
    pub screen: Option<Py<ScreenBase>>,
    /// By [`Method`]: the callable to call, or `None` for the stock method (screens only).
    pub known: Vec<Option<Py<PyAny>>>,
    /// The callables of handler names the core does not know, by `Handler::Custom` index.
    pub custom: Vec<Py<PyAny>>,
}

#[pyclass(subclass, dict, module = "vtgrid._vtgrid")]
pub struct StreamCore {
    pub listener: Option<Py<PyAny>>,
    #[pyo3(get, set)]
    pub strict: bool,
    pub use_utf8: bool,
    /// Out while a feed runs (a nested feed of the same stream is refused).
    pub parser: Option<Box<Parser>>,
    pub decoder: ByteDecoder,
    pub resolved: Option<Arc<Resolved>>,
}

/// Methods a stream never runs natively from a table entry (their stream path is not a call
/// with CSI parameters, so a table naming them calls the Python attribute).
fn never_native(m: Method) -> bool {
    matches!(
        m,
        Method::Draw
            | Method::SetTitle
            | Method::SetIconName
            | Method::DefineCharset
            | Method::WriteProcessInput
            | Method::BeforeEvent
            | Method::AfterEvent
    )
}

/// Whether `value` (the listener's attribute for `m`) is the stock method bound to `listener`,
/// possibly inside `HistoryScreen`'s per-access wrapper.
fn is_stock(listener: &Bound<'_, PyAny>, m: Method, value: &Bound<'_, PyAny>) -> PyResult<bool> {
    let py = listener.py();
    let mut v = value.clone();
    if v.hasattr(intern!(py, "__vtgrid_event__"))? {
        v = v.getattr(intern!(py, "__wrapped__"))?;
    }
    if !v.is_instance_of::<PyCFunction>() {
        return Ok(false);
    }
    let owner = v.getattr_opt(intern!(py, "__self__"))?;
    if owner.is_none_or(|o| o.as_ptr() != listener.as_ptr()) {
        return Ok(false);
    }
    let name: String = v.getattr(intern!(py, "__name__"))?.extract()?;
    Ok(name == m.name() || variant_name(m) == Some(name.as_str()))
}

/// One class table (`dict` of single characters to handler names) as a core table, naming
/// unknown handlers by index into `custom`.
fn table(obj: &Bound<'_, PyAny>, custom: &mut Vec<String>) -> PyResult<Table> {
    let mut t = Table::new();
    let d = obj.cast::<PyDict>()?;
    for (k, v) in d.iter() {
        let key: String = k.extract()?;
        let mut chars = key.chars();
        let (Some(ch), None) = (chars.next(), chars.next()) else {
            continue;
        };
        let name: String = v.extract()?;
        let h = match Method::from_name(&name) {
            Some(m) => Handler::Known(m),
            None => {
                let i = custom.iter().position(|n| *n == name).unwrap_or_else(|| {
                    custom.push(name.clone());
                    custom.len() - 1
                });
                Handler::Custom(i as u32)
            }
        };
        t.insert(ch, h);
    }
    Ok(t)
}

fn handler_name(h: Handler, custom: &[String]) -> &str {
    match h {
        Handler::Known(m) => m.name(),
        Handler::Custom(i) => &custom[i as usize],
    }
}

fn strict_check(cls: &Bound<'_, PyAny>, listener: &Bound<'_, PyAny>) -> PyResult<()> {
    let py = listener.py();
    for name in cls.getattr(intern!(py, "events"))?.try_iter()? {
        let name = name?.cast_into::<PyString>()?;
        if !listener.hasattr(&name)? {
            return Err(PyTypeError::new_err(format!(
                "{} is missing {}",
                listener.repr()?,
                name.to_cow()?
            )));
        }
    }
    Ok(())
}

fn resolve(
    slf: &Bound<'_, StreamCore>,
    listener: &Bound<'_, PyAny>,
) -> PyResult<(Tables, Resolved)> {
    let py = slf.py();
    let cls = slf.get_type().into_any();
    if slf.borrow().strict {
        strict_check(&cls, listener)?;
    }
    let mut names = Vec::new();
    let tables = Tables {
        basic: table(&cls.getattr(intern!(py, "basic"))?, &mut names)?,
        escape: table(&cls.getattr(intern!(py, "escape"))?, &mut names)?,
        sharp: table(&cls.getattr(intern!(py, "sharp"))?, &mut names)?,
        csi: table(&cls.getattr(intern!(py, "csi"))?, &mut names)?,
    };
    let screen = listener
        .cast::<ScreenBase>()
        .ok()
        .map(|s| s.clone().unbind());
    let mut known: Vec<Option<Py<PyAny>>> = (0..Method::ALL.len()).map(|_| None).collect();
    let mut custom: Vec<Option<Py<PyAny>>> = (0..names.len()).map(|_| None).collect();
    listener.getattr(intern!(py, "draw"))?;
    let order = std::iter::once(Handler::Known(Method::Debug)).chain(tables.handlers());
    for h in order {
        let value = listener.getattr(handler_name(h, &names))?;
        match h {
            Handler::Known(m) => {
                let stock = screen.is_some() && !never_native(m) && is_stock(listener, m, &value)?;
                known[m as usize] = if stock { None } else { Some(value.unbind()) };
            }
            Handler::Custom(i) => custom[i as usize] = Some(value.unbind()),
        }
    }
    let custom = custom
        .into_iter()
        .map(|c| c.unwrap_or_else(|| py.None()))
        .collect();
    Ok((
        tables,
        Resolved {
            screen,
            known,
            custom,
        },
    ))
}

#[pymethods]
impl StreamCore {
    #[new]
    #[pyo3(signature = (*_args, **_kwargs))]
    fn new(_args: &Bound<'_, PyTuple>, _kwargs: Option<&Bound<'_, PyDict>>) -> StreamCore {
        StreamCore {
            listener: None,
            strict: true,
            use_utf8: true,
            parser: Some(Box::new(Parser::new(Tables::stock(), true))),
            decoder: ByteDecoder::new(),
            resolved: None,
        }
    }

    #[getter]
    fn listener(&self, py: Python<'_>) -> Py<PyAny> {
        self.listener
            .as_ref()
            .map_or_else(|| py.None(), |l| l.clone_ref(py))
    }

    #[getter]
    fn get_use_utf8(&self) -> bool {
        self.use_utf8
    }

    /// Selecting Latin-1 drops a half-received UTF-8 sequence (spec 03 "ByteStream").
    #[setter]
    fn set_use_utf8(&mut self, value: bool) {
        if !value {
            self.decoder.discard_pending();
        }
        self.use_utf8 = value;
    }

    fn attach(slf: &Bound<'_, Self>, screen: Bound<'_, PyAny>) -> PyResult<()> {
        let (tables, resolved) = resolve(slf, &screen)?;
        let mut b = slf.try_borrow_mut()?;
        let parser = b
            .parser
            .as_mut()
            .ok_or_else(|| PyRuntimeError::new_err("the stream is feeding"))?;
        parser.set_tables(tables);
        b.listener = Some(screen.unbind());
        b.resolved = Some(Arc::new(resolved));
        Ok(())
    }

    fn detach(&mut self, screen: Bound<'_, PyAny>) {
        if self
            .listener
            .as_ref()
            .is_some_and(|l| l.as_ptr() == screen.as_ptr())
        {
            self.listener = None;
            self.resolved = None;
        }
    }

    fn _feed_text(slf: &Bound<'_, Self>, data: Bound<'_, PyAny>) -> PyResult<()> {
        crate::stream_feed::feed_text(slf, &data)
    }

    fn _feed_bytes(slf: &Bound<'_, Self>, data: Bound<'_, PyAny>) -> PyResult<()> {
        crate::stream_feed::feed_bytes(slf, &data)
    }
}
