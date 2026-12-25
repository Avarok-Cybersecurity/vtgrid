# 04 Dispatch contract and subclass overrides

This file is normative for anyone who passes a custom listener to `Stream`, or
subclasses `Screen`/`HistoryScreen`. `conformance/dispatch.jsonl` (listener call
lists) and `conformance/trace.jsonl` (nested self-call traces) are the data.

## What the listener receives

Every call is a plain Python method call on the listener object:

| input | call |
|---|---|
| text run | `draw(run)` — one positional `str` |
| C0 in `basic` | `handler()` — no args |
| `ESC` + escape-table char | `handler()` — no args |
| `ESC # 8` | `alignment_display()` |
| `ESC (`/`)` + code (latin-1 mode only) | `define_charset(code, mode="(" or ")")` |
| CSI in table | `handler(*params)` or `handler(*params, private=True)` |
| CSI not in table | `debug(*params)` / `debug(*params, private=True)` |
| unknown `ESC x`, unknown `ESC # x` | `debug()` |
| OSC 0 / 1 / 2 | `set_icon_name(p)` then `set_title(p)` / `set_icon_name(p)` / `set_title(p)` |

* `params` are Python `int`s, at least one (default `0`), each 0..9999.
* `private=True` is passed **only** when `?` appeared; never `private=False`.
  `>` is dropped silently, so `ESC[>c` → `report_device_attributes(0)`.
* Return values of listener methods are ignored.
* The order of calls is the order of the input; calls triggered *inside* a CSI
  (C0 executes) happen before the CSI's own dispatch.

### Splitting of `draw`
One `draw` per maximal text run *within one `feed` call*. A run ends at any
non-text char (03 §ground), including NUL/DEL, which are dropped:
`"ab\0c\x7fd"` → `draw("ab")`, `draw("c")`, `draw("d")`. Runs never merge across
feeds. In `ByteStream`, the run is formed after decoding, so a multi-byte
character split across feeds arrives inside the run of the feed that completes it.

### Python-level argument errors are part of the contract
The listener is called blindly; argument mismatch raises out of `feed`
(after which see 03 §exceptions). With `Screen` as listener:

* `ESC[1;2;3H` → `TypeError` (cursor_position takes 2) — same for any handler
  given more params than it accepts: `ESC[1;2A`, `ESC[2;5;7r`, `ESC[1;2K`…
  (`erase_in_display` accepts extra params and kwargs; `set_mode`,
  `reset_mode`, `select_graphic_rendition`, `debug`, `bell` take varargs).
* `?` with a handler that has no `private` parameter and no `**kwargs` →
  `TypeError` "… got an unexpected keyword argument 'private'". Handlers that
  accept `private`: `erase_in_line` (ignores it), `erase_in_display` (**kwargs,
  ignores it), `set_mode`, `reset_mode`, `report_device_attributes`, `debug`.
  So `ESC[?1m`, `ESC[?6n`, `ESC[?2A`, `ESC[?1r` raise.
* Message wording is CPython's (3.12: `Screen.cursor_position() takes from 1
  to 3 positional arguments but 4 were given`). Match on type, not text.

## Missing methods
* `strict=True` (default): attach fails up front if any name in `events` is
  absent (`TypeError "<repr> is missing <name>"`).
* `strict=False`: attach fails with `AttributeError` for a missing `draw`,
  `debug`, or table handler. `set_title`, `set_icon_name`, `define_charset` are
  looked up when needed; their absence raises `AttributeError` from `feed`.
* A listener implemented with `__getattr__` satisfies both checks (the
  conformance recorder works that way).

## Subclass overrides are honoured — everywhere

All screen behaviour is reachable through ordinary attribute lookup on the
instance. Overriding any public method in a subclass (or, for the per-dispatch
names, on the instance) changes:

1. what the stream calls (handlers are resolved on the listener at attach), and
2. what the screen's **own** methods call internally (they call `self.x(...)`).

vtgrid must therefore implement the internal self-calls below as real Python-
visible method calls on `self` (dynamic dispatch), in this order, with these
arguments, whenever a subclass could observe them. A fast path that skips them
is only allowed when the instance's type does not override any method in the
chain (and, for `HistoryScreen`, see 07: its wrapper observes every call).

### Internal self-call table (observed; arguments exactly as shown)

| method | calls, in order |
|---|---|
| `__init__` | `reset()` |
| `reset()` | `cursor_position()` (after clearing state) |
| `cursor_position(l, c)` | `ensure_hbounds()`, `ensure_vbounds()` (not called if DECOM rejects the target) |
| `cursor_to_column(c)` | `ensure_hbounds()` |
| `cursor_to_line(l)` | `ensure_vbounds()` |
| `cursor_forward(n)`, `cursor_back(n)` | `ensure_hbounds()` |
| `cursor_up(n)`, `cursor_down(n)` | — (clamp inline) |
| `cursor_up1(n)` / `cursor_down1(n)` | `cursor_up(n)` / `cursor_down(n)` (count passed through, may be `None`/0), then `carriage_return()` |
| `backspace()` | `cursor_back()` (no args) |
| `linefeed()` | `index()`, then `carriage_return()` if LNM (20) is set |
| `index()` | `cursor_down()` (no args) unless the cursor is on the bottom margin (then it scrolls, no call) |
| `reverse_index()` | `cursor_up()` (no args) unless on the top margin |
| `draw(s)` per char needing wrap | `carriage_return()`, `linefeed()` (→ `index()` → maybe `cursor_down()`) |
| `draw(s)` per char with IRM (4) set and width > 0 | `insert_characters(width)` before writing |
| `erase_in_display(0)` / `(1)` | `erase_in_line(0)` / `erase_in_line(1)` (one positional arg) |
| `insert_lines(n)`, `delete_lines(n)` | `carriage_return()` at the end, only when they acted (cursor inside margins) |
| `set_margins(t, b)` (accepted) | `cursor_position()` |
| `set_mode(…)` | per mode, in a fixed order after updating `mode` (below) |
| `reset_mode(…)` | per mode, fixed order (below) |
| `restore_cursor()` with savepoint | `set_mode(192)` if saved origin; `set_mode(224)` if saved wrap; `ensure_hbounds()`; `ensure_vbounds(use_margins=True)` |
| `restore_cursor()` without savepoint | `reset_mode(192)`, `cursor_position()` |
| `report_device_attributes(0)` | `write_process_input("\x1b[?6c")` |
| `report_device_status(5)` / `(6)` | `write_process_input(reply)` |
| `resize(l, c)` with fewer lines | `save_cursor()`, `cursor_position(0, 0)`, `delete_lines(diff)`, `restore_cursor()`, then `set_margins()` |
| `resize(l, c)` otherwise (if size changes) | `set_margins()`; unchanged size → no calls |
| `alignment_display`, `erase_*` (2), `insert/delete/erase_characters`, `tab`, `carriage_return`, `set_tab_stop`, `clear_tab_stop`, `save_cursor`, `select_graphic_rendition`, `define_charset`, `shift_in/out`, `set_title`, `set_icon_name`, `bell`, `debug` | none |

`set_mode(*modes, private=…)` side effects run after the whole set is updated,
in this order, each only if its (shifted) mode is among the arguments:
1. DECCOLM (96): `resize(columns=132)`, `erase_in_display(2)`, `cursor_position()`
2. DECOM (192): `cursor_position()`
3. DECSCNM (160): `select_graphic_rendition(7)` (plus cell reversal, 06)

`reset_mode` mirrors it: DECCOLM → `resize(columns=saved_columns)` only if
`saved_columns` is not `None`, then always `erase_in_display(2)`,
`cursor_position()`; DECOM → `cursor_position()`; DECSCNM →
`select_graphic_rendition(27)`. DECTCEM (800) toggles `cursor.hidden` with no
calls. Argument order of `set_mode` does not change the order of side effects
(`set_mode(4, 20, 3, 5, 6, private=True)` → resize…, ED2, CUP, CUP, SGR 7).

### Things that are *not* self-calls
`draw` writes cells and moves `cursor.x` directly (no `cursor_forward`).
`tab`, `carriage_return`, `index` scrolling, `insert_characters`, erasing and
`select_graphic_rendition` touch state directly. `restore_cursor` with a
savepoint replaces `self.cursor` with the saved `Cursor` object itself and sets
the charsets directly; it does **not** call `reset_mode` for options that were
off when saved (DECOM/DECAWM stay as they currently are in that case).

## Examples (from trace.jsonl)
* `draw("f")` at pending-wrap on a 5-column screen:
  `draw` › `carriage_return`, `linefeed` › `index` › `cursor_down`.
* `resize(2, 7)` on 3 lines: `save_cursor`, `cursor_position(0, 0)` ›
  (`ensure_hbounds`, `ensure_vbounds`), `delete_lines(1)` › `carriage_return`,
  `restore_cursor` › (`set_mode(224)`, `ensure_hbounds`,
  `ensure_vbounds(use_margins=True)`), `set_margins`.
* `restore_cursor()` with no savepoint, DECOM on: `reset_mode(192)` ›
  `cursor_position` › bounds; then `cursor_position` › bounds.
