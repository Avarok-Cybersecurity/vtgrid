//! `PyScreen`: a `ScreenBase` instance opened for one entry from Python. It takes the core state
//! out of the instance, syncs the Python-owned attributes in, implements the core's `Ops` (native
//! unless the instance overrides the method), and on leaving syncs them back and returns the
//! state. Around every call out to Python the state is synced and returned, so Python code
//! (including a nested entry into the same screen) sees and changes the real thing.

use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString};
use vtgrid_core::{Method, Screen};

use crate::bind::Fail;
use crate::mask;
use crate::reg::{reg, Reg};
use crate::screen::ScreenBase;
use crate::side::{Side, Snap, Stash};

pub struct PyScreen<'py> {
    pub py: Python<'py>,
    pub reg: &'static Reg,
    pub obj: Bound<'py, ScreenBase>,
    pub dict: Bound<'py, PyDict>,
    core: Option<Box<Screen>>,
    side: Option<Box<Side>>,
    pub snap: Snap,
    /// One bit per [`Method`]: the instance's attribute is not the stock one.
    pub mask: u64,
    /// This method is being called as the stock implementation itself (a direct call, or the
    /// stream's handler bound at attach): its next entry runs natively whatever the mask says.
    pub force: Option<Method>,
    pub stash: Option<Stash>,
}

#[inline]
pub fn bit(m: Method) -> u64 {
    1u64 << (m as u32)
}

/// Takes the core and side state out of the instance (an error if they are out already: a
/// re-entry the binding does not allow).
fn take(obj: &Bound<'_, ScreenBase>) -> PyResult<(Box<Screen>, Box<Side>)> {
    let mut b = obj.try_borrow_mut()?;
    match (b.core.take(), b.side.take()) {
        (Some(c), Some(s)) => Ok((c, s)),
        (c, s) => {
            b.core = c;
            b.side = s;
            Err(PyRuntimeError::new_err("the screen is in use"))
        }
    }
}

impl<'py> PyScreen<'py> {
    /// Opens `obj`: takes its state and syncs the Python attributes in.
    pub fn enter(obj: &Bound<'py, ScreenBase>) -> PyResult<PyScreen<'py>> {
        let py = obj.py();
        let reg = reg(py)?;
        let dict = obj
            .getattr(pyo3::intern!(py, "__dict__"))?
            .cast_into::<PyDict>()?;
        let (core, side) = take(obj)?;
        let mut ps = PyScreen {
            py,
            reg,
            obj: obj.clone(),
            dict,
            core: Some(core),
            side: Some(side),
            snap: Snap::default(),
            mask: 0,
            force: None,
            stash: None,
        };
        if let Err(e) = ps.refresh_in() {
            ps.put_back();
            return Err(e);
        }
        Ok(ps)
    }

    /// Syncs the attributes back and returns the state to the instance.
    pub fn leave(mut self) -> PyResult<()> {
        let r = self.sync_out();
        self.put_back();
        r
    }

    fn put_back(&mut self) {
        if let Ok(mut b) = self.obj.try_borrow_mut() {
            b.core = self.core.take();
            b.side = self.side.take();
        }
    }

    fn refresh_in(&mut self) -> PyResult<()> {
        let (core, side) = (
            self.core.as_deref_mut().expect("core"),
            self.side.as_deref_mut().expect("side"),
        );
        self.mask = mask::compute(self.obj.as_any(), &self.dict, side)?;
        crate::sync_in::sync_in(self.py, self.reg, &self.dict, core, side, &mut self.snap)
    }

    /// The core state.
    #[inline]
    pub fn core(&mut self) -> &mut Screen {
        self.core.as_deref_mut().expect("core")
    }

    /// The core and side state together.
    #[inline]
    pub fn parts(&mut self) -> (&mut Screen, &mut Side) {
        (
            self.core.as_deref_mut().expect("core"),
            self.side.as_deref_mut().expect("side"),
        )
    }

    /// Whether the instance overrides `m` (a pending [`PyScreen::force`] for `m` is consumed
    /// and answers no).
    #[inline]
    pub fn overridden(&mut self, m: Method) -> bool {
        if self.force == Some(m) {
            self.force = None;
            return false;
        }
        self.mask & bit(m) != 0
    }

    /// Runs Python code with the state synced out and returned to the instance, then takes it
    /// back and syncs in again (the mask too: the code may have patched a method).
    pub fn call_out<R>(&mut self, f: impl FnOnce() -> PyResult<R>) -> Result<R, Fail> {
        self.sync_out()?;
        self.put_back();
        let r = f();
        let (core, side) = take(&self.obj)?;
        self.core = Some(core);
        self.side = Some(side);
        self.refresh_in()?;
        Ok(r?)
    }

    /// `getattr(self, name)(*args, **kwargs)` for an overridden method, through
    /// [`PyScreen::call_out`].
    pub fn py_call(
        &mut self,
        m: Method,
        args: Vec<Bound<'py, PyAny>>,
        kwargs: Option<Bound<'py, PyDict>>,
    ) -> Result<(), Fail> {
        let obj = self.obj.clone();
        let name = PyString::intern(self.py, m.name());
        self.call_out(|| {
            let f = obj.getattr(name)?;
            f.call(pyo3::types::PyTuple::new(obj.py(), args)?, kwargs.as_ref())?;
            Ok(())
        })
    }

    fn sync_out(&mut self) -> PyResult<()> {
        let (py, reg) = (self.py, self.reg);
        let dict = self.dict.clone();
        let mut snap = std::mem::take(&mut self.snap);
        let (core, side) = self.parts();
        let r = crate::sync_out::sync_out(py, reg, &dict, core, side, &mut snap);
        self.snap = snap;
        r
    }
}
