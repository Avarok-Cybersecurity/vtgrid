//! vtgrid-core: the escape-sequence parser and the in-memory screen of vtgrid, with the
//! observable behaviour of pyte 0.8.2 as written down in `docs/spec/`.
//!
//! Pure: no I/O, no global state, no implicit defaults (screen size, history size and ratio
//! are explicit). The layers:
//!
//! * [`parser`]: the resumable stream state machine driven by [`Tables`], emitting [`Event`]s
//!   into a [`Sink`]; [`decode`] is the incremental decoder of a byte stream.
//! * [`Screen`]: the state (sparse grid of rows in an arena, interned styles, cursor, modes,
//!   margins, tab stops, charsets, history).
//! * [`Ops`]: pyte's `Screen` methods as a trait whose default bodies are the behaviour and
//!   whose internal self-calls go through the trait; [`Native`] uses every default.
//! * [`dispatch`]: from parser events to `Ops` calls, with pyte's argument checking.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod cell;
pub mod charsets;
pub mod decode;
pub mod dirty;
pub mod dispatch;
mod display;
pub mod fault;
pub mod graphics;
pub mod grid;
pub mod history;
pub mod host;
mod intern;
mod keyed;
pub mod method;
pub mod modes;
mod native;
pub mod ops;
pub mod parser;
pub mod screen;
mod screen_access;
pub mod style;
mod tabledata;
pub mod tables;
pub mod unicode;
pub mod width;

pub use cell::{Cell, CellData};
pub use charsets::Charset;
pub use dirty::DirtyDrain;
pub use display::DisplayError;
pub use fault::{Fault, PyKind};
pub use grid::RowId;
pub use history::History;
pub use host::{Host, Savepoint, VecHost};
pub use method::{Method, PrivatePolicy, Shape};
pub use native::Native;
pub use ops::{Arg, Ops, SgrAttr};
pub use parser::{Event, Parser, Sink};
pub use screen::{Cursor, Margins, Screen};
pub use style::{Flags, Style, StyleId};
pub use tables::{Handler, Table, Tables};
