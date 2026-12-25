//! `Screen.display` (spec 02): one string per line, reading (and so creating) every row.

use alloc::string::String;
use alloc::vec::Vec;

use crate::screen::Screen;
use crate::width::wcwidth;

/// Why `display` raised.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisplayError {
    /// A cell with `data == ""` not directly after a wide character (`IndexError`,
    /// "string index out of range").
    EmptyCell { y: i64, x: i64 },
    /// A cell whose data has a second character of nonzero width (bare `AssertionError`).
    WideTail { y: i64, x: i64 },
}

impl Screen {
    /// The `display` property. Rows are created for every line in `range(lines)` that is
    /// read, as pyte's `defaultdict` does (up to the line that raised, if one does).
    pub fn display(&mut self) -> Result<Vec<String>, DisplayError> {
        let mut out = Vec::new();
        for y in 0..self.lines.max(0) {
            let row = self.row(y);
            let mut line = String::new();
            let mut prev_wide = false;
            for x in 0..self.columns.max(0) {
                if prev_wide {
                    prev_wide = false;
                    continue;
                }
                let cell = self.cell_or_default(row, x);
                let data = cell.data(&self.texts);
                let first = data.first().ok_or(DisplayError::EmptyCell { y, x })?;
                if let crate::cell::CellData::Str(s) = data {
                    if s.chars().skip(1).any(|c| wcwidth(c) != 0) {
                        return Err(DisplayError::WideTail { y, x });
                    }
                }
                data.push_to(&mut line);
                prev_wide = wcwidth(first) == 2;
            }
            out.push(line);
        }
        Ok(out)
    }
}
