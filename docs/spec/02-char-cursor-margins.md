# 02 Value types, Screen state, buffer model, `display`

## `Char`
A `typing.NamedTuple` (so a real `tuple` subclass) with fields, in order:
`data: str`, `fg: str = "default"`, `bg: str = "default"`, then booleans `bold`,
`italics`, `underscore`, `strikethrough`, `reverse`, `blink` (all `False`).
Equality, ordering, hashing, `_replace`, `_asdict`, `_fields` behave exactly as a
namedtuple: `Char("a") == ("a","default","default",False,False,False,False,False,False)`.
`repr` is `Char(data='a', fg='default', …, blink=False)` with all nine fields.

Colour values are strings: a name from `pyte.graphics` (`"red"`, `"brightblue"`,
`"default"`, the misspelt `"bfightmagenta"`) or a lowercase hex string from
SGR 38/48 (normally six digits; see 06 for the unclamped cases).

`data` is normally one grapheme: one code point, a base plus NFC-combined marks,
`""` for the right half of a wide character, or whatever `cursor.attrs.data` was
when an erase copied it (see 05b).

## `Cursor`
`Cursor(x, y, attrs=Char(" "))`. Uses `__slots__ = ("x", "y", "attrs", "hidden")`;
`hidden` starts `False`. Assigning any other attribute raises
`AttributeError: 'Cursor' object has no attribute 'foo'`. No `__eq__` (identity
comparison) and the default object `repr` (`<pyte.screens.Cursor object at 0x…>`).
The default `attrs` instance is shared between cursors created without one; this
is harmless because attrs is only ever *replaced*, never mutated.

## `Margins`, `Savepoint`, `History`
* `Margins(top, bottom)`: 0-based inclusive line numbers of the scrolling region.
* `Savepoint(cursor, g0_charset, g1_charset, charset, origin, wrap)`: `cursor` is
  a separate `Cursor` copy (same x, y, attrs, hidden); `g0_charset`/`g1_charset`
  are the 256-char map strings; `charset` 0/1; `origin` = DECOM was set;
  `wrap` = DECAWM was set.
* `History(top, bottom, ratio, size, position)`: see 07.

## `StaticDefaultDict(default)`
A `dict` subclass with a public attribute `default`. Reading a missing key
returns `default` **without inserting it**; `in`, `len`, `get`, `pop`, iteration
are plain-dict (so `get(k)` → `None`, `pop(k)` → `KeyError`, `pop(k, d)` → `d`).

## `Screen(columns, lines)` attributes after construction

| attribute | type | initial value |
|---|---|---|
| `columns`, `lines` | int | as given (no validation; `0` and negatives accepted) |
| `buffer` | `collections.defaultdict` of rows | empty |
| `dirty` | `set[int]` | `set(range(lines))` |
| `mode` | `set[int]` | `{224, 800}` (DECAWM, DECTCEM) |
| `margins` | `Margins | None` | `None` |
| `charset` | int | `0` (G0 active) |
| `g0_charset`, `g1_charset` | str | `LAT1_MAP`, `VT100_MAP` (same objects as in `pyte.charsets`) |
| `tabstops` | `set[int]` | `set(range(8, columns, 8))` (80 cols → 8…72) |
| `savepoints` | list | `[]` |
| `title`, `icon_name` | str | `""` |
| `saved_columns` | `int | None` | `None` |
| `cursor` | Cursor | `Cursor(0, 0)` with default attrs, `hidden=False` |

Construction calls `self.reset()` (which calls `cursor_position()`, which calls
`ensure_hbounds()` and `ensure_vbounds()`); subclass overrides of those run
during `__init__` (observable; see 04). A non-int size raises `TypeError` from
`range()` (`'float' object cannot be interpreted as an integer`).

## Buffer model (normative)

`buffer` maps line number → row. Rows are `StaticDefaultDict` mapping column →
`Char`. The map is **sparse**: a missing row or cell reads as the default char.

* `buffer` is a `defaultdict`: *reading* `buffer[y]` for a missing `y` **creates**
  an empty row and inserts it. Many operations read rows and so create them
  (exact rules per operation in 05).
* A row's `default` is not a stored value: it always equals the screen's current
  `default_char` (so toggling DECSCNM changes what every missing cell reads as,
  in every row, including rows created earlier). vtgrid may model this as a
  shared reference to screen state.
* Reading a missing *cell* never inserts it.
* Keys outside `0..columns-1` / `0..lines-1` can exist (e.g. after drawing with
  the cursor moved out of range, after `resize` shrinks, or via direct
  assignment). They are preserved and some operations touch them (05b).
* Cells and rows are moved between keys **by identity** in scrolling/insert/
  delete operations; `HistoryScreen` stores the very row objects.
* User code may assign `screen.buffer[y][x] = Char(...)` and replace `cursor`,
  `cursor.attrs`, `mode`, `dirty`, `tabstops`, `margins` directly; the
  conformance data does this (`setattr`, `put`, `add_tabstop` steps).

## `default_char` (property)
`Char(data=" ", fg="default", bg="default", reverse=(160 in mode))` — i.e.
reverse is `True` exactly while DECSCNM (`?5`) is set.

## `display` (property) → `list[str]`
For each `y` in `range(lines)` (reading, therefore creating, each row):

```
out = ""
prev_wide = False
for x in range(columns):
    if prev_wide:           # previous cell's first char had width 2
        prev_wide = False   # skip this cell whatever it holds
        continue
    c = row[x].data         # default char if missing
    first = c[0]            # IndexError "string index out of range" if c == ""
    assert all(wcwidth(ch) == 0 for ch in c[1:])   # bare AssertionError otherwise
    out += c
    prev_wide = (wcwidth(first) == 2)
```

Consequences (all **[quirk]**-level but contractual):
* A wide character's placeholder cell is never read, so `display` lines are
  shorter than `columns` code points per wide char: `"中 "` on 3 columns.
* A wide character in the last column displays as itself; nothing is skipped
  after it (`"  中"`).
* A row containing a cell with `data == ""` that is *not* directly after a wide
  char raises `IndexError` from `display` (e.g. after `delete_characters` slides
  a placeholder left, or after erasing with `cursor.attrs.data == ""`).
* A cell whose `data` has a second character of nonzero width (e.g. `"ab"`)
  raises `AssertionError` with an empty message.
* Combining sequences are emitted as stored (`" é "` has 4 code points if the
  cell holds `e` + U+0301 unnormalised; `draw` normally stores NFC).
* Cells with keys ≥ `columns` are ignored; lines ≥ `lines` are ignored.
* `columns <= 0` gives empty strings; `lines <= 0` gives `[]`.

Width here is `wcwidth.wcwidth(ch)`; values −1 (control chars) count as "not 2".

## `repr(screen)`
`"Screen(80, 24)"` — class name of the instance, then columns, lines.
