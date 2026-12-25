# 05a Screen: `draw`, cursor motion, line feeds, tabs

Notation: `x, y = cursor.x, cursor.y`; `top, bottom = margins` if margins is
set, else `0, lines - 1`. "Row y" means `buffer[y]` (reading creates it).

## `draw(data: str)`

1. Translate: `data = data.translate(g1_charset if charset else g0_charset)` —
   only code points 0–255 are mapped, using the 256-char table (03/06).
2. For each character `ch`, in order, let `w = wcwidth(ch)`:
   1. **Wrap check** — if `x == columns` (exactly; pending wrap):
      * if DECAWM (224) is set: `dirty.add(y)`, then `self.carriage_return()`,
        then `self.linefeed()` (so LNM, scrolling, HistoryScreen etc. apply);
      * else, if `w > 0`: `x -= w` (overwrite at the right edge: a narrow char
        replaces the last cell; a wide char lands in the last two cells).
      This happens for *every* character at pending wrap, including zero-width
      and combining ones (they wrap the cursor too, see 2.5).
   2. **Insert mode** — if IRM (4) is set and `w > 0`: `self.insert_characters(w)`.
   3. `w == 1`: `row[y][x] = cursor.attrs._replace(data=ch)`.
   4. `w == 2`: `row[y][x] = cursor.attrs._replace(data=ch)`; and if
      `x + 1 < columns`, `row[y][x+1] = cursor.attrs._replace(data="")`
      (the placeholder). A wide char at `x == columns - 1` gets no placeholder
      and is **not** wrapped to the next line.
   5. `w == 0` and `unicodedata.combining(ch) != 0` (a combining mark):
      * if `x > 0`: target is cell `(y, x - 1)`;
      * elif `y > 0`: target is cell `(y - 1, columns - 1)` — the last column of
        the previous line (this is how a mark that arrives after a wrap reaches
        the character it belongs to);
      * else (`x == 0 and y == 0`): the mark is discarded.
      The target cell (default char if missing — *not* cursor attrs) is replaced
      with `old._replace(data=unicodedata.normalize("NFC", old.data + ch))`,
      keeping the old cell's attributes. Cursor does not move.
   6. Any other case (`w == 0` and not combining, e.g. U+200B ZWSP, U+200D ZWJ,
      U+FE0F VS16, U+00AD soft hyphen if width 0; or `w < 0`, i.e. C0/C1 controls
      and other unprintables such as CAN or U+0001 that reached `draw` as text):
      **stop processing the remainder of `data`** (the rest of this call is
      silently dropped). **[quirk]**
   7. If `w > 0`: `x = min(x + w, columns)`.
3. After the loop (also after an early stop): `dirty.add(cursor.y)` (the final row).

Notes:
* Writing uses the current `x` even if it is negative or `> columns` (possible
  only after direct attribute assignment): the cell key may be out of range,
  then `x` is capped at `columns`. With `x > columns` no wrap happens.
* Only the final row and rows left by wrapping are marked dirty; a combining
  mark that modified the previous line's last cell does **not** mark that line.
* `draw("")` only marks the cursor row dirty.

## Cursor motion

`count` arguments: `count = count or 1` (so `None` and `0` mean 1). Negative
counts are used as-is.

| method | effect |
|---|---|
| `carriage_return()` | `x = 0` |
| `cursor_up(n)` | `y = max(y - n, top)` (see note) |
| `cursor_down(n)` | `y = min(y + n, bottom)` |
| `cursor_up1(n)` / `cursor_down1(n)` | `cursor_up(n)` / `cursor_down(n)`, then `carriage_return()` |
| `cursor_back(n)` | if `x == columns`: `x -= 1` first; then `x -= n`; `ensure_hbounds()` |
| `cursor_forward(n)` | `x += n`; `ensure_hbounds()` |
| `cursor_to_column(c)` | `x = (c or 1) - 1`; `ensure_hbounds()` |
| `cursor_to_line(l)` | `y = (l or 1) - 1`; if DECOM: `y += margins.top` (**AssertionError** if `margins is None`, raised *after* `y` was set); then `ensure_vbounds()` |
| `cursor_position(l, c)` | below |
| `backspace()` | `cursor_back()` |
| `ensure_hbounds()` | `x = min(max(0, x), columns - 1)` |
| `ensure_vbounds(use_margins=None)` | if `use_margins` or DECOM: clamp `y` to `[top, bottom]` (margins or full screen); else to `[0, lines - 1]` |

Note on `cursor_up`/`cursor_down`: each clamps on one side only, against the
margin (or the screen edge when margins are unset). Examples with margins (1, 3)
on 6 lines: from `y = 5`, `cursor_up(1)` → 4 (still outside the region);
from `y = 0`, `cursor_down(1)` → 1 (`min(1, 3)`); from `y = 0`, `cursor_up()` → 1
(moves *down* to `top`); from `y = 5`, `cursor_down()` → 3 (moves *up* to `bottom`).

### `cursor_position(line=None, column=None)`
```
column = (column or 1) - 1
line   = (line   or 1) - 1
if DECOM set and margins is not None:
    line += margins.top
    if not (margins.top <= line <= margins.bottom):
        return                      # ignored entirely, no bounds calls
x, y = column, line
ensure_hbounds(); ensure_vbounds()
```
Under DECOM without margins, the position is absolute (no assertion here).

## `index()` and `reverse_index()` (and scrolling)

`index()`: if `y == bottom`: scroll the region `[top, bottom]` up by one:
for each `r` in `top .. bottom-1`, `buffer[r] = buffer[r+1]` (same row objects
move; missing source rows are created by the read), then the row at `bottom`
is **removed** (absent key); `dirty.update(range(lines))`. Otherwise
`self.cursor_down()` (so a cursor *below* the region jumps up to `bottom`
instead of scrolling).

`reverse_index()`: if `y == top`: scroll down: for `r` from `bottom` down to
`top+1`, `buffer[r] = buffer[r-1]`; remove row `top`; mark all lines dirty.
Otherwise `self.cursor_up()` (a cursor *above* the region jumps down to `top`).

`linefeed()`: `self.index()`; then if LNM (20) is set, `self.carriage_return()`.
LF, VT, FF and `ESC E` (NEL) all call `linefeed` (so NEL moves to column 0 only
when LNM is set). **[quirk]**

Scrolling never touches rows outside `[top, bottom]` and does not clear the
cursor's attributes into the new line: the new line is just absent (reads as
`default_char`).

## Tabs

* `tabstops` initial: `set(range(8, columns, 8))`.
* `tab()`: `x = min(t for t in tabstops if t > x)`; if none, `x = columns - 1`
  (from pending wrap `x == columns` that moves *left* to `columns - 1`). No
  dirty marking, no cell writes.
* `set_tab_stop()` (`ESC H`): `tabstops.add(x)` (even `x == columns`).
* `clear_tab_stop(how=0)`: `0` → `tabstops.discard(x)`; `3` → `tabstops.clear()`;
  any other value → no effect.
* `reset()` rebuilds tab stops from the current `columns`; `resize()` does not
  touch them (so widening leaves no stops beyond the old width).

## Other single-step handlers
* `bell(*args)`, `debug(*args, **kwargs)`: accept anything, do nothing.
* `set_title(param)`, `set_icon_name(param)`: store `param` as given (no type
  check, no truncation).
* `write_process_input(data)`: no-op hook; subclasses capture replies here.
