//! Feeding a stream: the parser runs with its state taken out of the stream object, so that
//! handlers (Python code) may read and set the stream's attributes; events go to a `ScreenBase`
//! natively ([`NativeSink`]) or to Python callables ([`PySink`]).

use std::sync::Arc;

use pyo3::exceptions::{PyRuntimeError, PyTypeError};
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyByteArray, PyBytes, PyDict, PyString, PyTuple};
use vtgrid_core::dispatch::{apply, call};
use vtgrid_core::{Event, Handler, Parser, Sink};

use crate::bind::Fail;
use crate::pyscreen::PyScreen;
use crate::stream::{Resolved, StreamCore};

/// `handler(*params)` (plus `private=True`) on a Python callable.
fn call_py(f: &Bound<'_, PyAny>, params: &[u16], private: bool) -> PyResult<()> {
    let py = f.py();
    let args = PyTuple::new(py, params)?;
    if private {
        let kw = PyDict::new(py);
        kw.set_item(intern!(py, "private"), PyBool::new(py, true))?;
        f.call(args, Some(&kw))?;
    } else {
        f.call1(args)?;
    }
    Ok(())
}

fn callable<'py>(py: Python<'py>, r: &Resolved, h: Handler) -> Option<Bound<'py, PyAny>> {
    let slot = match h {
        Handler::Known(m) => r.known[m as usize].as_ref(),
        Handler::Custom(i) => r.custom.get(i as usize),
    };
    slot.map(|f| f.bind(py).clone())
}

/// The stream's own `select_other_charset(code)`, then its `use_utf8` as that left it.
fn select(stream: &Bound<'_, StreamCore>, code: char) -> PyResult<bool> {
    let py = stream.py();
    let mut buf = [0u8; 4];
    stream.call_method1(
        intern!(py, "select_other_charset"),
        (&*code.encode_utf8(&mut buf),),
    )?;
    Ok(stream.try_borrow()?.use_utf8)
}

struct NativeSink<'a, 'py> {
    ps: &'a mut PyScreen<'py>,
    r: &'a Resolved,
    stream: &'a Bound<'py, StreamCore>,
}

impl Sink for NativeSink<'_, '_> {
    type Error = Fail;

    fn event(&mut self, event: Event<'_>) -> Result<(), Fail> {
        let Event::Call {
            handler,
            params,
            private,
        } = event
        else {
            return apply(self.ps, event);
        };
        match (handler, callable(self.ps.py, self.r, handler)) {
            (Handler::Known(m), None) => {
                self.ps.force = Some(m);
                let r = call(self.ps, m, params, private);
                self.ps.force = None;
                r
            }
            (_, Some(f)) => self.ps.call_out(|| call_py(&f, params, private)),
            (Handler::Custom(_), None) => Err(PyRuntimeError::new_err("unresolved handler").into()),
        }
    }

    fn select_other_charset(&mut self, code: char, use_utf8: &mut bool) -> Result<(), Fail> {
        let stream = self.stream.clone();
        *use_utf8 = self.ps.call_out(|| select(&stream, code))?;
        Ok(())
    }
}

struct PySink<'a, 'py> {
    listener: Bound<'py, PyAny>,
    r: &'a Resolved,
    stream: &'a Bound<'py, StreamCore>,
}

impl Sink for PySink<'_, '_> {
    type Error = PyErr;

    fn event(&mut self, event: Event<'_>) -> PyResult<()> {
        let py = self.listener.py();
        let l = &self.listener;
        match event {
            Event::Draw(text) => l.call_method1(intern!(py, "draw"), (text,)).map(drop),
            Event::SetTitle(t) => l.call_method1(intern!(py, "set_title"), (t,)).map(drop),
            Event::SetIconName(t) => l.call_method1(intern!(py, "set_icon_name"), (t,)).map(drop),
            Event::DefineCharset { code, mode } => {
                let kw = PyDict::new(py);
                kw.set_item(intern!(py, "mode"), mode.to_string())?;
                let f = l.getattr(intern!(py, "define_charset"))?;
                f.call((code.to_string(),), Some(&kw)).map(drop)
            }
            Event::Call {
                handler,
                params,
                private,
            } => match callable(py, self.r, handler) {
                Some(f) => call_py(&f, params, private),
                None => Err(PyRuntimeError::new_err("unresolved handler")),
            },
        }
    }

    fn select_other_charset(&mut self, code: char, use_utf8: &mut bool) -> PyResult<()> {
        *use_utf8 = select(self.stream, code)?;
        Ok(())
    }
}

/// Parses `text` into the attached listener.
fn run(slf: &Bound<'_, StreamCore>, text: &str) -> PyResult<()> {
    let py = slf.py();
    let (listener, resolved, mut parser): (_, Arc<Resolved>, Box<Parser>) = {
        let mut b = slf.try_borrow_mut()?;
        let l = b.listener.as_ref().map(|l| l.clone_ref(py));
        let (Some(l), Some(r)) = (l, b.resolved.clone()) else {
            return Err(PyRuntimeError::new_err("Listener is not set"));
        };
        let p = b
            .parser
            .take()
            .ok_or_else(|| PyRuntimeError::new_err("the stream is feeding"))?;
        (l, r, p)
    };
    parser.use_utf8 = slf.try_borrow()?.use_utf8;
    let r = match &resolved.screen {
        Some(screen) => PyScreen::enter(screen.bind(py)).and_then(|mut ps| {
            let mut sink = NativeSink {
                ps: &mut ps,
                r: &resolved,
                stream: slf,
            };
            let fed = parser.feed(text, &mut sink).map_err(|e| e.0);
            let left = ps.leave();
            fed.and(left)
        }),
        None => {
            let mut sink = PySink {
                listener: listener.into_bound(py),
                r: &resolved,
                stream: slf,
            };
            parser.feed(text, &mut sink)
        }
    };
    if let Ok(mut b) = slf.try_borrow_mut() {
        b.parser = Some(parser);
    }
    r
}

/// `Stream.feed(data)`.
pub fn feed_text(slf: &Bound<'_, StreamCore>, data: &Bound<'_, PyAny>) -> PyResult<()> {
    let Ok(s) = data.cast::<PyString>() else {
        if data.is_instance_of::<PyBytes>() || data.is_instance_of::<PyByteArray>() {
            return Err(PyTypeError::new_err(
                "cannot use a string pattern on a bytes-like object",
            ));
        }
        return Err(PyTypeError::new_err(format!(
            "expected string or bytes-like object, got '{}'",
            data.get_type().name()?
        )));
    };
    run(slf, &s.to_cow()?)
}

/// `ByteStream.feed(data)`: decoded with `use_utf8` as it is now, then parsed.
pub fn feed_bytes(slf: &Bound<'_, StreamCore>, data: &Bound<'_, PyAny>) -> PyResult<()> {
    if data.is_instance_of::<PyString>() {
        return Err(PyTypeError::new_err("can't concat str to bytes"));
    }
    let bytes: Vec<u8> = match data.cast::<PyBytes>() {
        Ok(b) => b.as_bytes().to_vec(),
        Err(_) => data.extract()?,
    };
    let mut text = String::with_capacity(bytes.len());
    {
        let mut b = slf.try_borrow_mut()?;
        let utf8 = b.use_utf8;
        b.decoder.decode(&bytes, utf8, &mut text);
    }
    run(slf, &text)
}
