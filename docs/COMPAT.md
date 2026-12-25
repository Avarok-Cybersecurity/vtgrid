# Compatibility with pyte 0.8.2

vtgrid reproduces the public interface of the Python package
[pyte 0.8.2](https://pypi.org/project/pyte/0.8.2/) (LGPL-3.0). Every public name has a row
here. "Same" means the same name, signature, defaults, return value, resulting state,
exceptions and the same calls to overridden methods, as specified in [`docs/spec/`](spec/).

Migration is one import:

```diff
- import pyte
+ import vtgrid as pyte
```

Evidence: pyte's own test suite at tag 0.8.2 runs unmodified against vtgrid in CI
(`upstream-suite.yml`); `tests/test_conformance.py` replays the 2,192 recorded behaviours of
`docs/spec/conformance/`; `tests/test_differential.py` compares vtgrid with pyte 0.8.2 on seeded
random input, including every self-call seen by a tracing subclass.

## `pyte` (package)

| pyte | vtgrid | status |
|---|---|---|
| `__all__` | the same tuple, same order | same |
| `Screen`, `DiffScreen`, `HistoryScreen`, `DebugScreen`, `Stream`, `ByteStream` | re-exported from `vtgrid.screens` / `vtgrid.streams` | same |
| `dis(chars)` | `vtgrid.dis` | same |
| submodules `charsets`, `control`, `escape`, `graphics`, `modes`, `screens`, `streams`, `__main__` | same names under `vtgrid` | same |
| `__version__` (absent) | absent; the version is `vtgrid._version` | same |
| `python -m pyte` | `python -m vtgrid` | same output |

## `pyte.screens`

| pyte | vtgrid | status |
|---|---|---|
| `Char` | NamedTuple, same fields, defaults, repr, equality | same; equal `Char`s read from `buffer` may be one shared object |
| `Cursor` | `__slots__` class, same attributes and defaults | same |
| `Margins`, `Savepoint`, `History` | NamedTuples, same fields | same |
| `StaticDefaultDict` | dict subclass, `default`, no insertion on a missing key | same |
| `DebugEvent`, `DebugEvent.from_string` | NamedTuple and parser | same |
| `Screen(columns, lines)` | same constructor; `__init__` calls `reset()` | same |
| `Screen.buffer` | `defaultdict` of `StaticDefaultDict` rows, same sparse keys, same row identity when scrolling | differs: a property materialised on first read, not an entry of `vars(screen)` |
| `Screen.display`, `Screen.default_char` | properties, same values and the same `IndexError`/`AssertionError` cases | same |
| `Screen.dirty`, `mode`, `tabstops`, `savepoints`, `margins`, `cursor`, `charset`, `g0_charset`, `g1_charset`, `title`, `icon_name`, `saved_columns`, `columns`, `lines` | plain instance attributes users may read, replace and mutate | same |
| every handler: `draw`, `carriage_return`, `index`, `reverse_index`, `linefeed`, `tab`, `backspace`, `save_cursor`, `restore_cursor`, `insert_lines`, `delete_lines`, `insert_characters`, `delete_characters`, `erase_characters`, `erase_in_line`, `erase_in_display`, `set_tab_stop`, `clear_tab_stop`, `ensure_hbounds`, `ensure_vbounds`, `cursor_up`, `cursor_up1`, `cursor_down`, `cursor_down1`, `cursor_back`, `cursor_forward`, `cursor_position`, `cursor_to_column`, `cursor_to_line`, `bell`, `alignment_display`, `select_graphic_rendition`, `set_margins`, `set_mode`, `reset_mode`, `define_charset`, `shift_in`, `shift_out`, `set_title`, `set_icon_name`, `resize`, `report_device_attributes`, `report_device_status`, `write_process_input`, `debug`, `reset` | same signatures, behaviour and self-calls (a subclass override sees the same calls, in the same order, with the same arguments) | same |
| replacing a method on the class after an instance was first used (`Screen.draw = f`) | pyte sees the new method at once | differs: an instance caches which class methods are overridden at its first use; patches on the instance itself (`screen.draw = f`) and subclasses are always seen |
| `HistoryScreen(columns, lines, history=100, ratio=0.5)` | same paging, hooks, deques and `inner` wrappers | same |
| `HistoryScreen.history` | same `History` tuple and deque objects | differs: a property, materialised on read |
| `DiffScreen` | deprecated `Screen` subclass, same warning | same |
| `DebugScreen(to, only)` | same output format | same |
| character widths | bundled table from `wcwidth` 0.9.6 | differs only if another `wcwidth` version is installed beside pyte |
| NFC of combining characters | Unicode 15.0 tables (CPython 3.12) | differs only for characters whose composition changed in the interpreter's newer Unicode version |

## `pyte.streams`

| pyte | vtgrid | status |
|---|---|---|
| `Stream(screen=None, strict=True)` | same attach, detach, strict check, class tables, split-feed behaviour | same |
| `ByteStream` | same incremental UTF-8 decoding with replacement, latin-1 switching | same; `utf8_decoder` (spec: informative) is not provided |
| `Stream.basic`, `escape`, `sharp`, `csi`, `events` | same contents; subclasses may customise them | same |
| `select_other_charset` | same | same |
| exceptions from handlers during `feed` | propagate; the rest of the chunk is discarded and the parser returns to ground | same |

## Constant modules

| pyte | vtgrid | status |
|---|---|---|
| `pyte.modes`, `pyte.control`, `pyte.escape` | same names and values (generated from the spec's constants) | same |
| `pyte.graphics` | same tables, including the misspelt `bfightmagenta` and the leaked loop names | same |
| `pyte.charsets` | same four maps and `MAPS` | same |

## Messages written by CPython

Argument-count and unexpected-keyword `TypeError`s raised when a sequence carries more
parameters than its handler accepts are produced with CPython 3.12's wording for pyte's class
names; on other CPython versions pyte's own wording follows that interpreter, so the type is the
contract, as the spec says.
