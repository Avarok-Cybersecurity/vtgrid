//! What the core cannot own because, in Python, it is an object with identity or follows the
//! running interpreter: the savepoint stack (`Savepoint` tuples holding `Cursor` objects), the
//! output channel `write_process_input`, and NFC normalisation.

use alloc::string::String;
use alloc::vec::Vec;

use crate::charsets::Charset;
use crate::fault::Fault;
use crate::screen::Cursor;

/// `pyte.screens.Savepoint`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Savepoint {
    /// A copy of the cursor (x, y, attrs, hidden).
    pub cursor: Cursor,
    pub g0_charset: Charset,
    pub g1_charset: Charset,
    pub charset: i64,
    /// DECOM was set.
    pub origin: bool,
    /// DECAWM was set.
    pub wrap: bool,
}

/// The host side of a screen.
pub trait Host {
    type Error;
    /// `savepoints.append(sp)`.
    fn push_savepoint(&mut self, sp: Savepoint) -> Result<(), Self::Error>;
    /// `savepoints.pop()` if non-empty.
    fn pop_savepoint(&mut self) -> Result<Option<Savepoint>, Self::Error>;
    /// The stock `Screen.write_process_input(data)` (pyte's is a no-op; a host may record).
    fn write_process_input(&mut self, data: &str) -> Result<(), Self::Error>;
    /// `unicodedata.normalize("NFC", s)` of the running interpreter.
    fn nfc(&mut self, s: &str) -> Result<String, Self::Error>;
    /// `reset()` has just replaced the cursor, `mode`, `tabstops` and the rest with new
    /// objects (before its `cursor_position()` self-call).
    fn on_reset(&mut self) -> Result<(), Self::Error> {
        Ok(())
    }
    /// `restore_cursor()` has just made the popped savepoint's cursor the screen's cursor.
    fn on_cursor_restored(&mut self) -> Result<(), Self::Error> {
        Ok(())
    }
}

/// A host for pure Rust use: savepoints and replies in vectors, NFC from the bundled
/// Unicode 15.0.0 data ([`crate::unicode::nfc`]).
#[derive(Clone, Debug, Default)]
pub struct VecHost {
    pub savepoints: Vec<Savepoint>,
    /// Every string passed to `write_process_input`, in order.
    pub replies: Vec<String>,
}

impl VecHost {
    pub fn new() -> VecHost {
        VecHost {
            savepoints: Vec::new(),
            replies: Vec::new(),
        }
    }
}

impl Host for VecHost {
    type Error = Fault;

    fn push_savepoint(&mut self, sp: Savepoint) -> Result<(), Fault> {
        self.savepoints.push(sp);
        Ok(())
    }

    fn pop_savepoint(&mut self) -> Result<Option<Savepoint>, Fault> {
        Ok(self.savepoints.pop())
    }

    fn write_process_input(&mut self, data: &str) -> Result<(), Fault> {
        self.replies.push(String::from(data));
        Ok(())
    }

    fn nfc(&mut self, s: &str) -> Result<String, Fault> {
        Ok(crate::unicode::nfc(s))
    }
}
