# 02 Architecture

```
python/vtgrid/            the public Python package: pyte 0.8.2's modules and names
  └─ vtgrid._vtgrid       PyO3 extension (crates/vtgrid-py), abi3, CPython >= 3.9
       └─ vtgrid-core     pure Rust, no_std + alloc: parser, screen model, operations
```

The specification being matched is [`docs/spec/`](../spec/). Three facts in it decide the shape:
pyte's screen is a set of plain Python objects users read and write directly (`buffer`,
`cursor`, `mode`, `dirty`, ...); every handler is reached by ordinary method lookup, so a
subclass that overrides one sees every call, including the screen's calls to itself
([04](../spec/04-dispatch-and-overrides.md)); and the stream resolves its handlers when it is
attached ([03](../spec/03-stream-parser.md)).

## vtgrid-core

- `parser`: the resumable stream state machine of spec 03. It is driven by a `Tables` value
  (the four dispatch tables, default or customised by a `Stream` subclass) and emits `Event`s
  into a `Sink` (`fn event(&mut self, Event<'_>) -> Result<(), E>`). Text runs are borrowed
  slices of the input; parameters are `u16` (capped at 9999). An error from the sink resets the
  parser to ground and ends the chunk, as spec 03 "Exceptions during feed" requires.
- `grid`: the sparse buffer. Rows live in an arena and are referred to by `RowId`; a row has a
  `version` bumped on every change, so the binding can tell which Python row objects are stale.
  In-range lines are a `Vec<Option<RowId>>`, out-of-range keys (negative, `>= lines`) an ordered
  map, and likewise for cells inside a row. A cell is 8 bytes: the character (one scalar, or an
  index into an interned table of multi-scalar strings, or "absent") and an interned style id.
  Moving rows when scrolling moves `RowId`s, never cells.
- `style`: interned `(fg, bg, flags)` triples; colours are interned strings because pyte's are
  strings (names, hex, and the misspelt `bfightmagenta`).
- `width` and `unicode`: tables generated from `wcwidth` 0.9.6 and the Unicode data the spec
  names, by `scripts/gen-unicode.py`, checked in CI against the installed packages.
- `ops`: the trait `Ops`, whose methods are pyte's `Screen` methods with the same names and
  arguments. Each default method body is the behaviour of spec 05-07, and every call a pyte
  method makes to itself (spec 04 "Internal self-call table") is a call through the trait, in the
  same order with the same arguments. State is reached through `fn state(&mut self)`, and no
  borrow of it is held across a self-call. `HistoryScreen`'s `before_event`/`after_event`
  wrapping (spec 07) is a trait method around each wrapped call.
- `Host`: what the core cannot own because it is a Python object with identity: the savepoint
  stack (`Savepoint` tuples holding `Cursor` objects), `write_process_input`, and the rare
  Unicode operations that must follow the running interpreter (NFC normalisation). Pure Rust
  tests use a `Vec`-backed host.

The native screen (`struct Native`) implements `Ops` with every method left at its default:
monomorphised, no dynamic dispatch, nothing crosses into Python.

## vtgrid-py

- `ScreenBase` (`#[pyclass(subclass, dict)]`) owns the core state. Its methods are the handler
  methods; Python's `Screen` (in `python/vtgrid/screens.py`) subclasses it and adds `__init__`
  (which calls `self.reset()`, observable per spec 02), `__repr__` and the properties.
- **Python owns what users touch.** `cursor`, `mode`, `dirty`, `tabstops`, `savepoints`,
  `margins`, `charset`, `g0_charset`, `g1_charset`, `title`, `icon_name`, `saved_columns`,
  `columns` and `lines` are ordinary instance attributes, as in pyte. The core keeps a mirror.
  At each **boundary** (entering Rust from Python, and before any call out to Python code)
  the binding syncs: on entry it reads the attributes into the mirror (a few dictionary
  lookups; sets are tiny); on exit it writes back what the core changed (cursor fields, mode,
  tab stops, margins, charsets, title) and adds the newly dirtied lines to `dirty`. Exit sync
  runs in a `finally`, so state stays consistent when a handler raises.
- **`buffer` is a lazy view.** `buffer` is a property returning one `defaultdict` whose rows are
  `StaticDefaultDict` objects, cached by `RowId` and refilled in place only when the row's
  version changed, so row identity behaves as in pyte (scrolling moves the same row objects).
  The view is materialised on first access; afterwards, at each exit sync, rows that someone
  else still references (reference count above the cache's own) are refreshed eagerly and the
  rest on the next `buffer` access, so a held row is never stale. The view's dict subclasses
  record any mutation by user code (`buffer[y][x] = Char(...)`, `del`, `update`, a row created
  by reading a missing line); the next entry sync imports exactly those rows into the grid.
  `history` is materialised the same way, with the same two deque objects kept for life.
- **Dispatch.** At each entry the binding computes an override mask: for every method the
  core may call (handlers and self-calls), whether the instance's attribute (instance
  dictionary first, then the type) is still the stock one. The core's `Ops` implementation for
  Python (`struct PyScreen`) answers each trait call natively when its bit is clear, and
  otherwise does an exit sync, calls the Python attribute with exactly the spec's arguments,
  and an entry sync. With no bit set this is the native path end to end; `write_process_input`
  overridden (the common way to capture replies) costs one Python call per reply, not a slow path.
  The type's part of the mask is computed once per instance and type (a class patched after an
  instance was first used is not seen by that instance; instance patches always are). A method
  called as the stock implementation itself (a direct call such as `super().draw(data)`, or the
  stream's handler that resolved to the stock method at attach) carries a one-shot `force` for
  that method, so its body runs natively even though the bit is set; its self-calls still
  dispatch through the mask. `HistoryScreen`'s hooks run natively only around methods whose bit
  is clear (an overridden one is reached through its Python `inner` wrapper, which runs them).
- **Taking the state out.** `ScreenBase` holds `Option<Box<Screen>>` and `Option<Box<Side>>`
  (the side state: last-synced Python objects, the `Char` cache, the view). An entry takes both
  out of the object, and every call out to Python puts them back first, so Python code,
  including a nested call into the same screen, always sees the real state; nothing is borrowed
  across Python code. The core tells the binding about the two places pyte replaces objects
  rather than mutating them, through `Host::on_reset` (new `cursor`, `mode`, `tabstops`, charsets;
  `title`/`icon_name` cleared) and `Host::on_cursor_restored` (the popped savepoint's `Cursor`
  object becomes `cursor`).
- **The view's classes** are `vtgrid._view.ViewBuffer` (a `defaultdict`) and `ViewRow` (a
  `StaticDefaultDict`), passed to `register_types`. They share one log list per screen:
  `[default_char, touched rows, moved line keys]`; Rust fills them through `dict` methods, which
  record nothing, and imports what the log names at the next entry. A buffer or row that is not
  one of these (assigned by user code) is imported whole at every entry.
- `Stream`/`ByteStream` subclass `StreamCore` (`#[pyclass(subclass, dict)]`), which owns the
  parser and an incremental UTF-8 decoder with `errors="replace"` semantics. On `attach` it
  snapshots the class tables and resolves each table handler on the listener (spec 03). For a
  `ScreenBase` listener, a handler that resolved to the stock bound method (unwrapping
  `HistoryScreen`'s `inner`) is dispatched natively with `force`; any other resolved handler,
  and any handler of a non-screen listener (`DebugScreen`, a user object), is the Python
  callable called with the spec's arguments. `draw`, `set_title`, `set_icon_name` and
  `define_charset` are looked up at each dispatch (through the mask for screens). `ESC % x`
  calls the stream's own `select_other_charset(x)` and rereads `use_utf8`.

## python/vtgrid

Everything that must be a real Python object of a particular kind: the `NamedTuple`s (`Char`,
`Margins`, `Savepoint`, `History`, `DebugEvent`), `Cursor` (a `__slots__` class),
`StaticDefaultDict`, the `Screen`, `HistoryScreen` (with the per-access `inner` wrappers of spec
07 for code that inspects them), `DiffScreen` and `DebugScreen` classes, `dis` and `python -m
vtgrid`. The constant modules (`modes`, `control`, `escape`, `graphics`, `charsets`) are generated
from `docs/spec/conformance/constants.json` by `scripts/gen-constants.py`; CI fails if they differ.

## Why not keep pyte's object model and speed up parts of it

pyte's time goes into one Python call per character-level operation and one `Char` object per
written cell. Rewriting only the parser in Rust leaves both. The design above keeps the Python
objects as the interface and moves the work behind them, paying for synchronisation at
boundaries (once per `feed` on the native path) instead of per character.

## The contract between the extension and the Python package

`vtgrid._vtgrid` exports:

| name | kind | role |
|---|---|---|
| `ScreenBase(*args, **kwargs)` (arguments ignored) | `#[pyclass(subclass, dict, weakref)]` | core state; every `Screen` handler method of spec 01 with pyte's signature (`#[pyo3(signature = ...)]`); `ensure_hbounds`, `ensure_vbounds`; the `buffer` property (get/set); `_display()` → `list[str]`; `_enable_history(size, ratio)` and the `HistoryScreen` methods `_history_index`, `_history_reverse_index`, `_history_erase_in_display`, `_history_reset`, `_prev_page`, `_next_page`, `_before_event`, `_after_event` plus the `history` property |
| `StreamCore(*args, **kwargs)` | `#[pyclass(subclass, dict)]` | arguments ignored (`Stream.__init__` takes pyte's); parser, decoder, read-only `listener`, `strict` and `use_utf8` (setting it false drops a half-received UTF-8 sequence), `attach`, `detach`, `_feed_text(str)`, `_feed_bytes(bytes)` |
| `register_types(*, char, cursor, margins, savepoint, history, static_default_dict, maps, view_row, view_buffer)` | function | the Python value types, charset maps and view classes, registered once at import |
| `char_width(ch: str) -> int` | function | the bundled `wcwidth` 0.9.6 table, for `display`-style code in Python and for tests |

`python/vtgrid/screens.py` defines `Screen(ScreenBase)` (`__init__` stores nothing itself and
calls `self.reset()`; `__repr__`; properties `display` and `default_char`), `HistoryScreen(Screen)`
whose `index`, `reverse_index`, `erase_in_display`, `reset`, `prev_page`, `next_page`,
`before_event`, `after_event` are the `_history_*`/`_*_page`/`_*_event` methods under pyte's
names, `DiffScreen`, `DebugScreen`, and the value types. `streams.py` defines
`Stream(StreamCore)` and `ByteStream(Stream)` with pyte's class tables (`basic`, `escape`,
`sharp`, `csi`, `events`) as class attributes, which `attach` reads from `type(self)`.

The instance attributes of spec 02's table (`cursor`, `mode`, `dirty`, `tabstops`,
`savepoints`, `margins`, `charset`, `g0_charset`, `g1_charset`, `title`, `icon_name`,
`saved_columns`, `columns`, `lines`) live in the instance `__dict__`, written by `reset()` and
the handlers through the boundary sync; the extension reads them by interned key and never
assumes they still hold the objects it last wrote.
