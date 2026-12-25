//! `impl Host for PyScreen`: the savepoint stack is the instance's `savepoints` list of
//! `Savepoint` tuples holding `Cursor` copies; `restore_cursor()` makes the popped tuple's
//! cursor object the screen's cursor; `reset()` makes new objects; NFC is the interpreter's.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyTuple};
use vtgrid_core::{Cursor, Host, Savepoint};

use crate::bind::Fail;
use crate::convert::{cell_of, charset_obj, charset_of};
use crate::pyscreen::PyScreen;
use crate::side::Stash;

impl<'py> PyScreen<'py> {
    fn savepoints(&self) -> PyResult<Bound<'py, PyAny>> {
        let py = self.py;
        self.dict
            .get_item(intern!(py, "savepoints"))?
            .ok_or_else(|| {
                pyo3::exceptions::PyAttributeError::new_err(
                    "'Screen' object has no attribute 'savepoints'",
                )
            })
    }

    fn savepoint_obj(&mut self, sp: &Savepoint) -> PyResult<Bound<'py, PyAny>> {
        let (py, reg) = (self.py, self.reg);
        let (core, side) = self.parts();
        let c = &sp.cursor;
        let attrs = match &side.attrs {
            Some((o, cell)) if *cell == c.attrs => o.bind(py).clone(),
            _ => side.chars.get(py, reg, core, c.attrs)?,
        };
        let cursor = reg.cursor.bind(py).call1((c.x, c.y, attrs))?;
        if c.hidden {
            cursor.setattr(intern!(py, "hidden"), true)?;
        }
        let mut g = Vec::with_capacity(2);
        for (i, cs) in [&sp.g0_charset, &sp.g1_charset].into_iter().enumerate() {
            g.push(match &side.g[i] {
                Some((o, seen)) if seen == cs => o.bind(py).clone(),
                _ => charset_obj(py, reg, cs),
            });
        }
        let [g0, g1]: [Bound<'py, PyAny>; 2] = g
            .try_into()
            .map_err(|_| pyo3::exceptions::PyRuntimeError::new_err("charsets"))?;
        let fields: Vec<Bound<'py, PyAny>> = vec![
            cursor,
            g0,
            g1,
            sp.charset.into_pyobject(py)?.into_any(),
            PyBool::new(py, sp.origin).to_owned().into_any(),
            PyBool::new(py, sp.wrap).to_owned().into_any(),
        ];
        let t = PyTuple::new(py, fields)?;
        reg.tuple_new.bind(py).call1((reg.savepoint.bind(py), t))
    }

    fn read_savepoint(&mut self, sp: &Bound<'py, PyAny>) -> PyResult<Savepoint> {
        let (py, reg) = (self.py, self.reg);
        let c = sp.get_item(0)?;
        let attrs = c.getattr(intern!(py, "attrs"))?;
        let cell = cell_of(self.core(), &attrs)?;
        let cursor = Cursor {
            x: c.getattr(intern!(py, "x"))?.extract()?,
            y: c.getattr(intern!(py, "y"))?.extract()?,
            attrs: cell,
            hidden: c.getattr(intern!(py, "hidden"))?.is_truthy()?,
        };
        let out = Savepoint {
            cursor,
            g0_charset: charset_of(reg, &sp.get_item(1)?)?,
            g1_charset: charset_of(reg, &sp.get_item(2)?)?,
            charset: sp.get_item(3)?.extract()?,
            origin: sp.get_item(4)?.is_truthy()?,
            wrap: sp.get_item(5)?.is_truthy()?,
        };
        self.stash = Some(Stash {
            cursor: c.unbind(),
            attrs: attrs.unbind(),
            cell,
        });
        Ok(out)
    }
}

impl Host for PyScreen<'_> {
    type Error = Fail;

    fn push_savepoint(&mut self, sp: Savepoint) -> Result<(), Fail> {
        let obj = self.savepoint_obj(&sp)?;
        let list = self.savepoints()?;
        list.call_method1(intern!(self.py, "append"), (obj,))?;
        Ok(())
    }

    fn pop_savepoint(&mut self) -> Result<Option<Savepoint>, Fail> {
        let list = self.savepoints()?;
        if !list.is_truthy()? {
            return Ok(None);
        }
        let sp = list.call_method0(intern!(self.py, "pop"))?;
        Ok(Some(self.read_savepoint(&sp)?))
    }

    fn write_process_input(&mut self, _data: &str) -> Result<(), Fail> {
        Ok(())
    }

    fn nfc(&mut self, s: &str) -> Result<String, Fail> {
        let py = self.py;
        let out = self.reg.normalize.bind(py).call1(("NFC", s))?;
        Ok(out.extract()?)
    }

    fn on_reset(&mut self) -> Result<(), Fail> {
        self.snap.mode = None;
        self.snap.tabstops = None;
        self.snap.g = [None, None];
        self.snap.cursor = None;
        let empty = pyo3::types::PyString::new(self.py, "");
        self.dict.set_item(intern!(self.py, "title"), &empty)?;
        self.dict.set_item(intern!(self.py, "icon_name"), &empty)?;
        self.parts().1.cursor = None;
        Ok(())
    }

    fn on_cursor_restored(&mut self) -> Result<(), Fail> {
        if let Some(st) = self.stash.take() {
            let cursor = self.core().cursor;
            let side = self.parts().1;
            side.cursor = Some(st.cursor);
            side.attrs = Some((st.attrs, st.cell));
            self.snap.cursor = Some(cursor);
        }
        Ok(())
    }
}
