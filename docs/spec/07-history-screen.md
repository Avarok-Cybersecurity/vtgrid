# 07 `HistoryScreen`

`HistoryScreen(columns, lines, history=100, ratio=0.5)` — a `Screen` that keeps
lines scrolled off the top (and, quirkily, the bottom) and can page through them.
Data: `conformance/history.jsonl`, plus HistoryScreen traces in `trace.jsonl`.

## State
`history = History(top=deque(maxlen=history), bottom=deque(maxlen=history),
ratio=ratio, size=history, position=history)`. `History` is a NamedTuple; paging
**replaces** `screen.history` with a new tuple (via `_replace`) but keeps the
same two deque objects. Elements of the deques are row objects
(`StaticDefaultDict`) taken from `buffer` by identity.

`position == size` means "at the live screen". `position < size` means paged up.

## Event wrapping (observable through subclasses and tracing)
For every name in `Stream.events` plus `prev_page` and `next_page`, attribute
access on the instance returns a wrapper (a plain function whose `__name__` is
`"inner"`, freshly created per access) that does:
```
self.before_event(name); result = original(*args, **kwargs); self.after_event(name); return result
```
This applies to calls from the stream **and** to the screen's internal
self-calls: e.g. `linefeed` → before(linefeed), [before(index), index,
after(index)], after(linefeed). `ensure_hbounds`, `ensure_vbounds`, `resize`,
`write_process_input`, `display` are not wrapped. If the original raises,
`after_event` does not run. Return values pass through.

Consequence for implementers: any fast path must preserve these hook calls when
`before_event`/`after_event` are overridden; with the stock hooks the visible
effects are: auto-return to the live screen before any event, and
`cursor.hidden` recomputed after every event.

## Hooks
`before_event(event)`: if `event` is not `"prev_page"`/`"next_page"`: call
`self.next_page()` repeatedly while `history.position < history.size`. (If
`bottom` is empty while `position < size` — only reachable by tampering with
the deques — this never terminates. **[quirk]**)

`after_event(event)`:
1. If `event` is a page event: for each row in `buffer.values()` (insertion
   order), iterate its keys; at the first key `> columns` (strictly), pop that
   cell — which makes the iteration raise
   `RuntimeError("dictionary changed size during iteration")` out of the page
   call (so step 2 is skipped). With no such key nothing happens. Rows are not
   padded or otherwise normalised. **[quirk]**
2. Always: `cursor.hidden = not (history.position == history.size and DECTCEM in mode)`.
   So the cursor is hidden while paged, and also whenever `?25l` is set.

## Overridden handlers
* `index()`: if `cursor.y == bottom` (margin or last line): `history.top.append(buffer[top])`
  (the row object at the top margin), then the normal `Screen.index`.
* `reverse_index()`: if `cursor.y == top`: `history.bottom.append(buffer[bottom])`
  (appended on the **right**, although `next_page` consumes from the left —
  so rows pushed this way come back in reverse order **[quirk]**), then the
  normal `Screen.reverse_index`. Position is not changed.
* `erase_in_display(how=0, *args, **kwargs)`: normal behaviour; if `how == 3`
  also clear both deques and set `position = size`.
* `reset()`: normal reset, then clear both deques and set `position = size`.

Because `before_event` runs first, these always operate on the live screen.

## Paging

`prev_page()`: if `position > lines` and `top` is non-empty:
```
mid = min(len(top), ceil(lines * ratio))
bottom.extendleft(buffer[y] for y in range(lines - 1, lines - mid - 1, -1))
                   # the last `mid` screen rows, ending up in display order at the left
position -= mid
for y in range(lines - 1, mid - 1, -1): buffer[y] = buffer[y - mid]
for y in range(mid - 1, -1, -1):        buffer[y] = top.pop()
dirty = set(range(lines))
```
`next_page()`: if `position < size` and `bottom` is non-empty:
```
mid = min(len(bottom), ceil(lines * ratio))
top.extend(buffer[y] for y in range(mid))
position += mid
for y in range(lines - mid): buffer[y] = buffer[y + mid]
for y in range(lines - mid, lines): buffer[y] = bottom.popleft()
dirty = set(range(lines))
```
A page call whose condition is false changes nothing (not even `dirty`).
With `ratio = 0`, `mid = 0`: the call still counts as acting, so nothing moves
but `dirty` becomes every line (observed).
`ceil` is the mathematical ceiling (`ratio=1/3`, 3 lines → 1).

Worked example (3×3, history=6, lines a…h fed with CR LF): live display
`f g h`, `top = [a b c d e]`, position 6. `prev_page` → display `d e f`,
`top = [a b c]`, `bottom = [g h]`, position 4, cursor hidden. Again → `b c d`,
`top = [a]`, `bottom = [e f g h]`, position 2. Again → no-op (2 ≤ lines).
`next_page` twice → back to live, cursor visible. Any other event while paged
(e.g. `draw("Z")`) first pages forward to live, then applies.

## Limits
* `deque(maxlen=history)`: older rows fall off the left of `top` silently.
  `history` may be smaller than `lines` (then `prev_page` never acts since
  `position = history ≤ lines`).
* Rows saved to history keep whatever width they had (no trimming on resize).
* `history=0` works (`maxlen=0`, nothing kept).
