//! `HistoryScreen`'s state (spec 07): two bounded deques of rows (shared with the buffer by
//! identity), the page ratio, the size and the position.

use alloc::collections::VecDeque;

use crate::grid::{Grid, RowId};

/// `pyte.screens.History`.
#[derive(Clone, Debug, PartialEq)]
pub struct History {
    /// Rows scrolled off the top, oldest first.
    pub top: VecDeque<RowId>,
    /// Rows paged off the bottom.
    pub bottom: VecDeque<RowId>,
    /// `maxlen` of both deques.
    pub maxlen: usize,
    pub ratio: f64,
    pub size: i64,
    pub position: i64,
}

impl History {
    /// `History(deque(maxlen=size), deque(maxlen=size), ratio, size, size)`; `None` for a
    /// negative size (Python's `deque` raises `ValueError`).
    pub fn new(size: i64, ratio: f64) -> Option<History> {
        let maxlen = usize::try_from(size).ok()?;
        Some(History {
            top: VecDeque::new(),
            bottom: VecDeque::new(),
            maxlen,
            ratio,
            size,
            position: size,
        })
    }

    /// `math.ceil(lines * ratio)` (non-finite products give 0; the binding rejects them).
    pub fn page(&self, lines: i64) -> i64 {
        let v = lines as f64 * self.ratio;
        let t = v as i64;
        if (t as f64) < v {
            t.saturating_add(1)
        } else {
            t
        }
    }
}

/// Which deque.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    Top,
    Bottom,
}

impl History {
    fn deque(&mut self, side: Side) -> &mut VecDeque<RowId> {
        match side {
            Side::Top => &mut self.top,
            Side::Bottom => &mut self.bottom,
        }
    }

    /// `deque.append(row)`: a full deque drops its leftmost row.
    pub(crate) fn push_back(&mut self, side: Side, row: RowId, grid: &mut Grid) {
        grid.retain(row);
        let maxlen = self.maxlen;
        let d = self.deque(side);
        d.push_back(row);
        if d.len() > maxlen {
            if let Some(old) = d.pop_front() {
                grid.release(old);
            }
        }
    }

    /// `deque.appendleft(row)`: a full deque drops its rightmost row.
    pub(crate) fn push_front(&mut self, side: Side, row: RowId, grid: &mut Grid) {
        grid.retain(row);
        let maxlen = self.maxlen;
        let d = self.deque(side);
        d.push_front(row);
        if d.len() > maxlen {
            if let Some(old) = d.pop_back() {
                grid.release(old);
            }
        }
    }

    /// `deque.pop()` / `popleft()`: the caller takes over the reference.
    pub(crate) fn pop(&mut self, side: Side, back: bool) -> Option<RowId> {
        let d = self.deque(side);
        if back {
            d.pop_back()
        } else {
            d.pop_front()
        }
    }

    /// Clears both deques and returns to the live screen.
    pub(crate) fn clear(&mut self, grid: &mut Grid) {
        for row in self.top.drain(..).chain(self.bottom.drain(..)) {
            grid.release(row);
        }
        self.position = self.size;
    }
}
