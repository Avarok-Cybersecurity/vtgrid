//! The native screen: every [`Ops`] method at its default, monomorphised, nothing dynamic.

use crate::dispatch::{wrapped, ScreenSink};
use crate::fault::Fault;
use crate::host::Host;
use crate::method::Method;
use crate::ops::Ops;
use crate::parser::Parser;
use crate::screen::Screen;

/// A screen with a host, using pyte's stock behaviour throughout.
#[derive(Clone, Debug)]
pub struct Native<H> {
    pub screen: Screen,
    pub host: H,
}

impl<H: Host> Native<H>
where
    H::Error: From<Fault>,
{
    /// `Screen(columns, lines)`: the state, then `reset()` as `__init__` calls it.
    pub fn new(columns: i64, lines: i64, host: H) -> Result<Native<H>, H::Error> {
        Native::init(Screen::new(columns, lines), host)
    }

    /// `HistoryScreen(columns, lines, history=size, ratio=ratio)`; a negative size is
    /// `None` (Python's `deque` raises `ValueError`).
    pub fn new_history(
        columns: i64,
        lines: i64,
        size: i64,
        ratio: f64,
        host: H,
    ) -> Option<Result<Native<H>, H::Error>> {
        Some(Native::init(
            Screen::new_history(columns, lines, size, ratio)?,
            host,
        ))
    }

    fn init(screen: Screen, host: H) -> Result<Native<H>, H::Error> {
        let mut n = Native { screen, host };
        wrapped(&mut n, Method::Reset, |o| o.reset())?;
        Ok(n)
    }

    /// Feeds text through `parser` into this screen.
    pub fn feed(&mut self, parser: &mut Parser, text: &str) -> Result<(), H::Error> {
        parser.feed(text, &mut ScreenSink(self))
    }
}

impl<H: Host> Ops for Native<H>
where
    H::Error: From<Fault>,
{
    type Error = H::Error;
    type Host = H;

    #[inline]
    fn state(&mut self) -> &mut Screen {
        &mut self.screen
    }

    #[inline]
    fn host(&mut self) -> &mut H {
        &mut self.host
    }
}
