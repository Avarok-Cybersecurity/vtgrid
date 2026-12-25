# 05b Screen: erasing, insert/delete, margins, save/restore, reset, resize, reports

`count = count or 1` throughout (negative counts are used as given; the
procedures below define what they do). `row = buffer[cursor.y]` (created if
missing). "Fill p" means `row[p] = cursor.attrs` — the cursor's attribute
`Char` **exactly as it is, including its `data` field** (normally `" "`; a
user-assigned `cursor.attrs` with other `data` is copied verbatim **[quirk]**).

## Character editing (all mark `dirty.add(cursor.y)`)

`insert_characters(count)` (ICH, also used by IRM):
```
for p in range(columns, cursor.x - 1, -1):
    if p + count <= columns:
        row[p + count] = row[p]       # a missing source reads as default_char and is stored
    row.pop(p, None)
```
Consequences: the cell at key `columns` (if any) is removed; a cell can be moved
*to* key `columns` (it then sits one past the edge, invisible but kept); the gap
at `cursor.x .. cursor.x+count-1` is left absent (reads as default — **not**
cursor attrs). From pending wrap (`x == columns`) only key `columns` is popped.

`delete_characters(count)` (DCH):
```
for p in range(cursor.x, columns):
    if p + count <= columns:
        row[p] = row.pop(p + count, row.default)
    else:
        row.pop(p, None)
```
Vacated right-edge cells become absent. A wide char's placeholder can slide to
a position not preceded by its wide char, after which `display` raises (02).

`erase_characters(count)` (ECH): fill `p` for `p in range(cursor.x, min(cursor.x + count, columns))`.

## `erase_in_line(how=0, private=False)` (EL)
`private` is accepted and ignored. Fill:
* `0`: `range(cursor.x, columns)`;
* `1`: `range(0, cursor.x + 1)` — at pending wrap this includes key `columns`;
* `2`: `range(columns)`.
Then `dirty.add(y)`. Any other `how`: the cursor's row is read (so `buffer[y]`
is created if it was missing) and `dirty.add(y)` happens, then
`UnboundLocalError` ("cannot access local variable 'interval' where it is not
associated with a value" on 3.12) is raised **[quirk]**; no cell changes.

## `erase_in_display(how=0, *args, **kwargs)` (ED)
Extra positional and keyword arguments (including `private`) are ignored.
* `0`: `self.erase_in_line(0)`; then *whole-row erase* of lines
  `cursor.y + 1 .. lines - 1`; `dirty.update(range(cursor.y, lines))`.
* `1`: `self.erase_in_line(1)`; whole-row erase of lines `0 .. cursor.y - 1`;
  `dirty.update(range(0, cursor.y + 1))`.
* `2` and `3` (identical in `Screen`): whole-row erase of lines `0 .. lines - 1`;
  `dirty.update(range(lines))`. (`HistoryScreen` additionally clears history on 3.)
* other: raises the same `UnboundLocalError` before changing anything.

*Whole-row erase* of line `r`: `buffer[r]` is read (created if missing), and
**every key already present in that row** (including keys ≥ `columns`) is set
to `cursor.attrs`. Missing cells stay missing **[quirk]**: an ED 2 under a
coloured background colours only cells that had been written. Rows ≥ `lines`
are never touched. Row order of the erase is ascending.

## Line editing (IL / DL)
Both act only if `top <= cursor.y <= bottom` (margins or full screen); otherwise
they do nothing at all (no dirty, no carriage return).

`insert_lines(count)`:
```
dirty.update(range(cursor.y, lines))
for line in range(bottom, cursor.y - 1, -1):
    if line + count <= bottom:
        buffer[line + count] = buffer[line]   # reading creates missing rows
    buffer.pop(line, None)
self.carriage_return()
```
`delete_lines(count)`:
```
dirty.update(range(cursor.y, lines))
for line in range(cursor.y, bottom + 1):
    if line + count <= bottom:
        buffer[line] = buffer[line + count]
        buffer.pop(line + count, None)
    else:
        buffer.pop(line, None)
self.carriage_return()
```
Rows are moved by identity; vacated rows are absent. (Observed key order after
IL at row 2 of 6: `0, 1, 5, 4, 3`.)

## `set_margins(top=None, bottom=None)` (DECSTBM)
```
if (top is None or top == 0) and bottom is None:     # covers CSI r and CSI 0 r
    margins = None; return                          # no cursor homing
cur = margins or Margins(0, lines - 1)
t = cur.top    if top    is None else max(0, min(top - 1, lines - 1))
b = cur.bottom if bottom is None else max(0, min(bottom - 1, lines - 1))
if b - t >= 1:
    margins = Margins(t, b); self.cursor_position()
# else: ignored
```
This model was checked against the reference for 576 (top, bottom, initial
margins) combinations including `None`, `0`, negatives and values past the
screen: zero mismatches. Via CSI the parser always passes integers, so `CSI r`
arrives as `(0,)` → margins `None`, no homing; `CSI 0;0 r` as `(0, 0)` →
rejected (margins unchanged); `CSI 2;0 r`, `CSI 1;1 r` → rejected. Negative
values clamp to line 0. Homing uses `cursor_position()`, so under DECOM the
cursor goes to the new top margin.

## `save_cursor()` (DECSC, `ESC 7`)
Append `Savepoint(copy of cursor (x, y, attrs, hidden), g0_charset, g1_charset,
charset, DECOM in mode, DECAWM in mode)` to `savepoints`. The stack is
unbounded.

## `restore_cursor()` (DECRC, `ESC 8`)
With a savepoint: pop the last one; set `g0_charset`, `g1_charset`, `charset`;
if saved `origin`: `self.set_mode(192)`; if saved `wrap`: `self.set_mode(224)`;
`cursor = savepoint.cursor` (the stored object itself, so x, y, attrs and
`hidden` return); `self.ensure_hbounds()`; `self.ensure_vbounds(use_margins=True)`.
Options saved as off are **not** switched off. A position saved at pending wrap
comes back as `columns - 1`. The restored position is clamped into the
current margins.
Without a savepoint: `self.reset_mode(192)` then `self.cursor_position()`
(home, DECOM cleared, nothing else changes).

## `reset()` (RIS, `ESC c`)
`dirty.update(range(lines))` — the same set object, so marks already in it,
including ones outside `0..lines-1`, survive; `buffer.clear()` (same object); `margins = None`;
`mode = {224, 800}` (new set); `title = icon_name = ""`; `charset = 0`;
`g0_charset = LAT1_MAP`; `g1_charset = VT100_MAP`;
`tabstops = set(range(8, columns, 8))` from the *current* width;
`cursor = Cursor(0, 0)` (new object, default attrs, not hidden);
`self.cursor_position()`; `saved_columns = None`.
**Not** reset: `savepoints` (kept), `columns`/`lines` (an earlier DECCOLM width
stays). **[quirk]**

## `resize(lines=None, columns=None)`
```
lines = lines or self.lines; columns = columns or self.columns
if (lines, columns) == (self.lines, self.columns): return
self.dirty.update(range(lines))
if lines < self.lines:
    self.save_cursor(); self.cursor_position(0, 0)
    self.delete_lines(self.lines - lines)   # deletes from the top...
    self.restore_cursor()
if columns < self.columns:
    for row in buffer.values():             # every existing row, even ≥ lines
        for x in range(columns, self.columns): row.pop(x, None)
self.lines, self.columns = lines, columns
self.set_margins()
```
* "…from the top" only when line 0 is inside the margins: with margins whose
  top is > 0 (and DECOM off), the cursor homes outside the region and
  `delete_lines` does nothing, so no line is discarded. **[quirk]**
* Cells beyond the *old* width (e.g. a stray key 9 on 6 columns) survive.
* The cursor is not clamped to the new size; tab stops are untouched;
  `margins` ends `None`. Negative sizes are accepted (`display` becomes `[]`).

## Reports (replies go to `self.write_process_input(str)`)
* `report_device_attributes(mode=0, **kwargs)` (DA): if `mode == 0` and not
  `kwargs.get("private")`: reply `"\x1b[?6c"`. Any other mode, or any private
  DA (`CSI ? c`, `CSI ? 0 c`): no reply. (`CSI > c` arrives non-private, so it
  replies.)
* `report_device_status(mode)` (DSR): `5` → `"\x1b[0n"`; `6` → cursor report
  `f"\x1b[{y + 1};{x + 1}R"` where `y` is reduced by `margins.top` when DECOM is
  set (AssertionError if DECOM is set and margins is `None`). `x` is reported
  raw, so pending wrap gives `columns + 1`. Other modes: no reply.

## `alignment_display()` (DECALN, `ESC # 8`)
`dirty.update(range(lines))`; for every `y` in `range(lines)` and `x` in
`range(columns)`: `buffer[y][x] = default_char._replace(data="E")` (not cursor
attrs; reverse follows DECSCNM). Margins and the cursor are ignored and left
unchanged; keys outside the screen are untouched.

## Errata (found by differential testing, confirmed black-box)
1. `reset()` does not replace `dirty`: it adds every line number to the
   existing set and keeps whatever was already there (earlier text said it
   assigned a fresh set).
2. `erase_in_line` with an unsupported `how` creates the cursor's row in
   `buffer` before the `UnboundLocalError` (earlier text did not mention it).
   `erase_in_display` with an unsupported `how` still changes nothing.
