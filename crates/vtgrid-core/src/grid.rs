//! The sparse `buffer`: rows live in an arena and are referred to by [`RowId`]; the buffer
//! maps line keys to rows, and `HistoryScreen`'s deques hold rows too. A row is shared, not
//! copied, when pyte would share the object, and freed when nothing refers to it. Each row has
//! a version that changes on every mutation (from one counter, so it never repeats).

use alloc::vec::Vec;

use crate::cell::Cell;
use crate::keyed::{Keyed, Slot};

/// A row in the arena. The generation makes an id of a freed row stale rather than an alias.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RowId {
    idx: u32,
    gen: u32,
}

impl Slot for RowId {
    const VACANT: RowId = RowId {
        idx: u32::MAX,
        gen: 0,
    };
}

#[derive(Clone, Debug)]
struct RowSlot {
    cells: Keyed<Cell>,
    version: u64,
    refs: u32,
    gen: u32,
}

/// The arena and the line map.
#[derive(Clone, Debug)]
pub struct Grid {
    rows: Vec<RowSlot>,
    free: Vec<u32>,
    lines: Keyed<RowId>,
    tick: u64,
    layout: u64,
}

impl Default for Grid {
    fn default() -> Grid {
        Grid::new()
    }
}

impl Grid {
    pub fn new() -> Grid {
        Grid {
            rows: Vec::new(),
            free: Vec::new(),
            lines: Keyed::new(),
            tick: 1,
            layout: 0,
        }
    }

    fn slot(&self, id: RowId) -> Option<&RowSlot> {
        self.rows
            .get(id.idx as usize)
            .filter(|s| s.gen == id.gen && s.refs > 0)
    }

    fn slot_mut(&mut self, id: RowId) -> &mut RowSlot {
        &mut self.rows[id.idx as usize]
    }

    fn bump(&mut self, id: RowId) {
        self.tick += 1;
        let tick = self.tick;
        self.slot_mut(id).version = tick;
    }

    /// Allocates an empty row with no references yet (the caller places it).
    pub fn alloc_row(&mut self) -> RowId {
        self.tick += 1;
        let version = self.tick;
        if let Some(idx) = self.free.pop() {
            let s = &mut self.rows[idx as usize];
            s.version = version;
            return RowId { idx, gen: s.gen };
        }
        let idx = u32::try_from(self.rows.len()).unwrap_or(u32::MAX);
        self.rows.push(RowSlot {
            cells: Keyed::new(),
            version,
            refs: 0,
            gen: 0,
        });
        RowId { idx, gen: 0 }
    }

    /// One more holder of `id` (a buffer key or a history deque entry).
    pub fn retain(&mut self, id: RowId) {
        self.slot_mut(id).refs += 1;
    }

    /// One holder fewer; the row is freed at zero.
    pub fn release(&mut self, id: RowId) {
        let s = self.slot_mut(id);
        s.refs = s.refs.saturating_sub(1);
        if s.refs == 0 {
            s.cells.clear();
            s.gen = s.gen.wrapping_add(1);
            self.free.push(id.idx);
        }
    }

    /// Whether `id` still names a live row.
    pub fn is_live(&self, id: RowId) -> bool {
        self.slot(id).is_some()
    }

    /// The row's version (0 for a stale id).
    pub fn version(&self, id: RowId) -> u64 {
        self.slot(id).map_or(0, |s| s.version)
    }

    /// A counter that changes whenever a line key is assigned or removed.
    pub fn layout_version(&self) -> u64 {
        self.layout
    }

    // ---- the line map (pyte's `buffer` dict) ----

    /// `y in buffer`: the row at `y`, without creating one.
    #[inline]
    pub fn row_at(&self, y: i64) -> Option<RowId> {
        self.lines.get(y)
    }

    /// `buffer[y]`: the row at `y`, creating (and inserting) an empty one if missing.
    #[inline]
    pub fn row_or_insert(&mut self, y: i64, lines: i64) -> RowId {
        if let Some(id) = self.lines.get(y) {
            return id;
        }
        let id = self.alloc_row();
        self.assign(y, id, lines);
        id
    }

    /// `buffer[y] = row`.
    pub fn assign(&mut self, y: i64, id: RowId, lines: i64) {
        self.retain(id);
        self.layout += 1;
        if let Some(old) = self.lines.set(y, id, lines) {
            self.release(old);
        }
    }

    /// `buffer.pop(y, None)`.
    pub fn remove(&mut self, y: i64) {
        if let Some(old) = self.lines.take(y) {
            self.layout += 1;
            self.release(old);
        }
    }

    /// `buffer.clear()`.
    pub fn clear(&mut self) {
        let ids: Vec<RowId> = self.lines.iter().map(|(_, id)| id).collect();
        self.lines.clear();
        self.layout += 1;
        for id in ids {
            self.release(id);
        }
    }

    /// Every `(y, row)` of the buffer: lines inside the screen ascending, then the others in
    /// insertion order.
    pub fn lines(&self) -> impl Iterator<Item = (i64, RowId)> + '_ {
        self.lines.iter()
    }

    /// Number of rows in the buffer.
    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    // ---- cells of a row (pyte's `StaticDefaultDict`) ----

    /// `x in row`: the cell at `x`, if present (reading a missing cell never inserts).
    #[inline]
    pub fn cell(&self, id: RowId, x: i64) -> Option<Cell> {
        self.slot(id).and_then(|s| s.cells.get(x))
    }

    /// `row[x] = cell`.
    #[inline]
    pub fn set_cell(&mut self, id: RowId, x: i64, cell: Cell, columns: i64) {
        self.slot_mut(id).cells.set(x, cell, columns);
        self.bump(id);
    }

    /// `row.pop(x, None)`, returning the removed cell.
    pub fn take_cell(&mut self, id: RowId, x: i64) -> Option<Cell> {
        let old = self.slot_mut(id).cells.take(x);
        if old.is_some() {
            self.bump(id);
        }
        old
    }

    /// Removes every cell of a row.
    pub fn clear_row(&mut self, id: RowId) {
        self.slot_mut(id).cells.clear();
        self.bump(id);
    }

    /// Every `(x, cell)` of a row: in-screen keys ascending, then the others in insertion order.
    pub fn cells(&self, id: RowId) -> impl Iterator<Item = (i64, Cell)> + '_ {
        self.slot(id).into_iter().flat_map(|s| s.cells.iter())
    }

    /// The keys of a row in [`Grid::cells`] order.
    pub fn cell_keys(&self, id: RowId) -> Vec<i64> {
        self.cells(id).map(|(k, _)| k).collect()
    }

    /// Present keys of a row within `lo..hi`, ascending.
    pub fn cell_keys_in(&self, id: RowId, lo: i64, hi: i64) -> Vec<i64> {
        self.slot(id)
            .map_or_else(Vec::new, |s| s.cells.keys_in(lo, hi))
    }

    /// Number of cells in a row.
    pub fn cell_count(&self, id: RowId) -> usize {
        self.slot(id).map_or(0, |s| s.cells.len())
    }

    /// Whether `x` is a key of the row.
    pub fn has_cell(&self, id: RowId, x: i64) -> bool {
        self.slot(id).is_some_and(|s| s.cells.contains(x))
    }

    /// Whether the row has no cells.
    pub fn row_is_empty(&self, id: RowId) -> bool {
        self.slot(id).is_none_or(|s| s.cells.is_empty())
    }
}
