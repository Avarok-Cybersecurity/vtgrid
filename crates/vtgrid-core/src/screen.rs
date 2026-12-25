//! The state of one screen (spec 02): size, the sparse grid, cursor, modes, margins, tab
//! stops, charsets, title, and `HistoryScreen`'s history when enabled. The behaviour lives
//! in [`crate::ops`]; the binding's accessors are in `screen_access`.

use alloc::collections::BTreeSet;
use alloc::string::String;

use crate::cell::{Cell, Texts};
use crate::charsets::Charset;
use crate::dirty::DirtyLog;
use crate::grid::{Grid, RowId};
use crate::history::History;
use crate::modes::{ModeSet, DECSCNM};
use crate::style::{Flags, Style, StyleId, Styles};

/// `pyte.screens.Cursor`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cursor {
    pub x: i64,
    pub y: i64,
    /// `cursor.attrs`: a `Char` (data and style).
    pub attrs: Cell,
    pub hidden: bool,
}

impl Cursor {
    /// `Cursor(x, y)` with the default attrs `Char(" ")`.
    pub const fn new(x: i64, y: i64) -> Cursor {
        Cursor {
            x,
            y,
            attrs: Cell::from_char(' ', StyleId(0)),
            hidden: false,
        }
    }
}

/// `pyte.screens.Margins`: 0-based inclusive lines of the scrolling region.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Margins {
    pub top: i64,
    pub bottom: i64,
}

/// A screen's state.
#[derive(Clone, Debug)]
pub struct Screen {
    pub columns: i64,
    pub lines: i64,
    pub cursor: Cursor,
    pub mode: ModeSet,
    pub margins: Option<Margins>,
    /// 0 selects `g0_charset`, anything else `g1_charset`.
    pub charset: i64,
    pub g0_charset: Charset,
    pub g1_charset: Charset,
    pub tabstops: BTreeSet<i64>,
    pub title: String,
    pub icon_name: String,
    pub saved_columns: Option<i64>,
    pub history: Option<History>,
    pub(crate) grid: Grid,
    pub(crate) styles: Styles,
    pub(crate) texts: Texts,
    pub(crate) dirty: DirtyLog,
    reverse_style: StyleId,
}

impl Screen {
    /// The attributes `Screen.__init__` sets before it calls `reset()`. The caller must then
    /// call [`crate::Ops::reset`] (through [`crate::dispatch::wrapped`]), as pyte does.
    pub fn new(columns: i64, lines: i64) -> Screen {
        let mut styles = Styles::new();
        let reverse_style = styles.intern(Style {
            flags: Flags(Flags::REVERSE),
            ..Style::default()
        });
        Screen {
            columns,
            lines,
            cursor: Cursor::new(0, 0),
            mode: ModeSet::after_reset(),
            margins: None,
            charset: 0,
            g0_charset: Charset::Lat1,
            g1_charset: Charset::Vt100,
            tabstops: BTreeSet::new(),
            title: String::new(),
            icon_name: String::new(),
            saved_columns: None,
            history: None,
            grid: Grid::new(),
            styles,
            texts: Texts::new(),
            dirty: DirtyLog::new(),
            reverse_style,
        }
    }

    /// The same, as a `HistoryScreen` (`None` for a negative history size).
    pub fn new_history(columns: i64, lines: i64, size: i64, ratio: f64) -> Option<Screen> {
        let mut s = Screen::new(columns, lines);
        s.history = Some(History::new(size, ratio)?);
        Some(s)
    }

    /// `default_char`: `Char(" ")`, reverse while DECSCNM is set.
    #[inline]
    pub fn default_char(&self) -> Cell {
        let style = if self.mode.contains(DECSCNM) {
            self.reverse_style
        } else {
            StyleId(0)
        };
        Cell::from_char(' ', style)
    }

    /// The scrolling region: margins, or the whole screen.
    #[inline]
    pub fn region(&self) -> (i64, i64) {
        match self.margins {
            Some(m) => (m.top, m.bottom),
            None => (0, self.lines - 1),
        }
    }

    /// `buffer[y]` (creating the row if missing).
    #[inline]
    pub(crate) fn row(&mut self, y: i64) -> RowId {
        self.grid.row_or_insert(y, self.lines)
    }

    /// `buffer[y][x]` for reading: the cell, or the default char (inserts neither the cell
    /// nor, unlike pyte's `buffer[y]`, the row; callers create the row where pyte does).
    pub(crate) fn cell_or_default(&self, id: RowId, x: i64) -> Cell {
        self.grid.cell(id, x).unwrap_or_else(|| self.default_char())
    }

    #[inline]
    pub(crate) fn put(&mut self, id: RowId, x: i64, cell: Cell) {
        self.grid.set_cell(id, x, cell, self.columns);
    }

    /// `buffer[r] = buffer[src]`, reading (so creating) the source.
    pub(crate) fn move_row(&mut self, dst: i64, src: i64) {
        let id = self.row(src);
        self.grid.assign(dst, id, self.lines);
    }

    /// `buffer[dst] = buffer[src]` only if `src` is present (insert/delete lines create no
    /// rows, and a missing source leaves `dst` as it was).
    pub(crate) fn shift_row(&mut self, dst: i64, src: i64) {
        if let Some(id) = self.grid.row_at(src) {
            self.grid.assign(dst, id, self.lines);
        }
    }

    /// Whether this is a `HistoryScreen`.
    pub fn is_history(&self) -> bool {
        self.history.is_some()
    }
}
