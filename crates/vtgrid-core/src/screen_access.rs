//! What the binding needs beyond the public fields of [`Screen`]: enumerating and importing
//! rows and cells, resolving styles, draining dirty lines, and replacing history rows.

use alloc::vec::Vec;

use crate::cell::{Cell, CellData};
use crate::dirty::DirtyDrain;
use crate::display::DisplayError;
use crate::fault::PyKind;
use crate::grid::RowId;
use crate::screen::Screen;
use crate::style::{Flags, Style, StyleId};

impl DisplayError {
    /// The Python exception class (`IndexError` or `AssertionError`).
    pub fn kind(&self) -> PyKind {
        match self {
            DisplayError::EmptyCell { .. } => PyKind::IndexError,
            DisplayError::WideTail { .. } => PyKind::AssertionError,
        }
    }
}

impl Screen {
    /// Every `(y, row)` of `buffer` (in-screen lines ascending, then the rest in insertion
    /// order).
    pub fn rows(&self) -> Vec<(i64, RowId)> {
        self.grid.lines().collect()
    }

    /// [`Screen::rows`] without collecting.
    pub fn rows_iter(&self) -> impl Iterator<Item = (i64, RowId)> + '_ {
        self.grid.lines()
    }

    /// [`Screen::cells`] without collecting.
    pub fn cells_iter(&self, row: RowId) -> impl Iterator<Item = (i64, Cell)> + '_ {
        self.grid.cells(row)
    }

    /// The row at `y` without creating one.
    pub fn row_at(&self, y: i64) -> Option<RowId> {
        self.grid.row_at(y)
    }

    /// `buffer[y]`: the row at `y`, created if missing (a Python read of a missing line).
    pub fn row_or_insert(&mut self, y: i64) -> RowId {
        self.row(y)
    }

    /// Every `(x, cell)` of a row.
    pub fn cells(&self, row: RowId) -> Vec<(i64, Cell)> {
        self.grid.cells(row).collect()
    }

    /// The cell at `x` of a row, if present.
    pub fn cell(&self, row: RowId, x: i64) -> Option<Cell> {
        self.grid.cell(row, x)
    }

    /// A row's version: it changes whenever the row's cells change.
    pub fn row_version(&self, row: RowId) -> u64 {
        self.grid.version(row)
    }

    /// Whether a row id still names a live row.
    pub fn row_is_live(&self, row: RowId) -> bool {
        self.grid.is_live(row)
    }

    /// A counter that changes whenever a line of `buffer` is assigned or removed.
    pub fn layout_version(&self) -> u64 {
        self.grid.layout_version()
    }

    /// A cell's `data`.
    pub fn cell_data(&self, cell: Cell) -> CellData<'_> {
        cell.data(&self.texts)
    }

    /// A style's fields: `(fg, bg, flags)`.
    pub fn style_parts(&self, id: StyleId) -> (&str, &str, Flags) {
        let st = self.styles.get(id);
        (
            self.styles.color_name(st.fg),
            self.styles.color_name(st.bg),
            st.flags,
        )
    }

    /// The cell for `Char(data, fg, bg, ...flags)`.
    pub fn make_cell(&mut self, data: &str, fg: &str, bg: &str, flags: Flags) -> Cell {
        let style = Style {
            fg: self.styles.color_id(fg),
            bg: self.styles.color_id(bg),
            flags,
        };
        let style = self.styles.intern(style);
        Cell::from_str(data, style, &mut self.texts)
    }

    /// `row[x] = cell` (`buffer[y][x] = Char(...)` once the row is known).
    pub fn put_cell(&mut self, row: RowId, x: i64, cell: Cell) {
        self.put(row, x, cell);
    }

    /// Replaces the cells of the row at `y` (created if missing, identity kept otherwise)
    /// with `cells`, in order: the import of a row user code changed.
    pub fn import_row(&mut self, y: i64, cells: &[(i64, Cell)]) -> RowId {
        let row = self.row(y);
        self.fill_row(row, cells);
        row
    }

    /// A new row holding `cells`, not yet placed (place it with [`Screen::assign_row`]).
    pub fn new_row(&mut self, cells: &[(i64, Cell)]) -> RowId {
        let row = self.grid.alloc_row();
        self.grid.retain(row);
        self.fill_row(row, cells);
        row
    }

    /// Replaces the cells of a live row with `cells`, in order (a row user code changed).
    pub fn set_row_cells(&mut self, row: RowId, cells: &[(i64, Cell)]) {
        if self.grid.is_live(row) {
            self.fill_row(row, cells);
        }
    }

    /// Replaces the whole of `buffer` with `lines`, in order (user code rearranged it). Rows
    /// from [`Screen::new_row`] keep their creation reference; release it afterwards.
    pub fn replace_lines(&mut self, lines: &[(i64, RowId)]) {
        for &(_, row) in lines {
            self.grid.retain(row);
        }
        self.grid.clear();
        for &(y, row) in lines {
            self.grid.assign(y, row, self.lines);
            self.grid.release(row);
        }
    }

    fn fill_row(&mut self, row: RowId, cells: &[(i64, Cell)]) {
        self.grid.clear_row(row);
        for &(x, cell) in cells {
            self.put(row, x, cell);
        }
    }

    /// `buffer[y] = row`. A row from [`Screen::new_row`] gives up its creation reference.
    pub fn assign_row(&mut self, y: i64, row: RowId) {
        self.grid.assign(y, row, self.lines);
    }

    /// Drops the creation reference of a row from [`Screen::new_row`].
    pub fn release_row(&mut self, row: RowId) {
        self.grid.release(row);
    }

    /// `del buffer[y]` / `buffer.pop(y, None)`.
    pub fn remove_row(&mut self, y: i64) {
        self.grid.remove(y);
    }

    /// `buffer.clear()`.
    pub fn clear_buffer(&mut self) {
        self.grid.clear();
    }

    /// The lines dirtied (or the replacement of `dirty`) since the last drain.
    pub fn drain_dirty(&mut self) -> DirtyDrain {
        self.dirty.drain()
    }

    /// Replaces the rows of the history deques (the binding's view of them changed).
    pub fn set_history_rows(&mut self, top: &[RowId], bottom: &[RowId]) {
        let Some(h) = self.history.as_mut() else {
            return;
        };
        for &r in top.iter().chain(bottom) {
            self.grid.retain(r);
        }
        let old: Vec<RowId> = h.top.drain(..).chain(h.bottom.drain(..)).collect();
        h.top.extend(top.iter().copied());
        h.bottom.extend(bottom.iter().copied());
        for r in old {
            self.grid.release(r);
        }
    }
}
