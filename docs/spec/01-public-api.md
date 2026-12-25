# 01 Public API surface

All names below must be importable under the same dotted paths. Values of all
public constants are in `conformance/constants.json` (machine-readable; use it as
the single source of truth for tables such as charsets and the 256-colour palette).

## Package `pyte`

* `pyte.__all__ == ('Screen', 'DiffScreen', 'HistoryScreen', 'DebugScreen', 'Stream', 'ByteStream')`
  (a **tuple**, in this order).
* Re-exports: `Screen`, `DiffScreen`, `HistoryScreen`, `DebugScreen` (defined in
  `pyte.screens`), `Stream`, `ByteStream` (defined in `pyte.streams`).
* Submodules: `charsets`, `control`, `escape`, `graphics`, `modes`, `screens`,
  `streams` (all loaded, and reachable as attributes, by `import pyte`), and
  `__main__` (only loaded by `python -m pyte` or an explicit import).
* `pyte.dis(chars: bytes | str) -> None` — see 08.
* `pyte.__version__` does **not** exist. (Distribution metadata reports `0.8.2`.)
* Incidental module-level names visible in `dir(pyte)`: `Union`, `io` (typing/io
  imports). Not part of the contract.
* The wheel ships `pyte/py.typed` (PEP 561 marker). vtgrid's compatibility
  package should ship a `py.typed` plus stubs that type-check under `mypy --strict`.

## `pyte.screens`

| name | kind | signature / value |
|---|---|---|
| `Char` | NamedTuple | `Char(data: str, fg: str = "default", bg: str = "default", bold: bool = False, italics: bool = False, underscore: bool = False, strikethrough: bool = False, reverse: bool = False, blink: bool = False)` |
| `Cursor` | class, `__slots__ = ('x','y','attrs','hidden')` | `Cursor(x: int, y: int, attrs: Char = Char(" "))` |
| `Margins` | NamedTuple | `Margins(top: int, bottom: int)` |
| `Savepoint` | NamedTuple | `Savepoint(cursor: Cursor, g0_charset: str, g1_charset: str, charset: int, origin: bool, wrap: bool)` |
| `StaticDefaultDict` | `dict` subclass, generic | `StaticDefaultDict(default)` |
| `Screen` | class | `Screen(columns: int, lines: int)` |
| `DiffScreen` | `Screen` subclass | `DiffScreen(*args, **kwargs)` (deprecated) |
| `History` | NamedTuple | `History(top: deque, bottom: deque, ratio: float, size: int, position: int)` |
| `HistoryScreen` | `Screen` subclass | `HistoryScreen(columns: int, lines: int, history: int = 100, ratio: float = 0.5)` |
| `DebugEvent` | NamedTuple | `DebugEvent(name: str, args, kwargs)`; staticmethod `from_string(line: str) -> DebugEvent` |
| `DebugScreen` | class (not a Screen) | `DebugScreen(to: TextIO = sys.stderr, only: Sequence[str] = ())` |

The module also exposes, incidentally, `wcwidth` (the `wcwidth.wcwidth` function),
`_DEFAULT_MODE == {224, 800}` (private) and many typing names; not contractual.

### `Screen` public methods (all return `None` unless noted)

```
draw(data: str)                         set_title(param: str)       set_icon_name(param: str)
carriage_return()  index()  reverse_index()  linefeed()  tab()  backspace()
save_cursor()  restore_cursor()         reset()                     bell(*args)
insert_lines(count=None)  delete_lines(count=None)
insert_characters(count=None)  delete_characters(count=None)  erase_characters(count=None)
erase_in_line(how=0, private=False)     erase_in_display(how=0, *args, **kwargs)
set_tab_stop()  clear_tab_stop(how=0)
ensure_hbounds()  ensure_vbounds(use_margins=None)
cursor_up(count=None)  cursor_up1(count=None)  cursor_down(count=None)  cursor_down1(count=None)
cursor_back(count=None)  cursor_forward(count=None)
cursor_position(line=None, column=None)  cursor_to_column(column=None)  cursor_to_line(line=None)
alignment_display()                     select_graphic_rendition(*attrs)
set_margins(top=None, bottom=None)      set_mode(*modes, **kwargs)  reset_mode(*modes, **kwargs)
define_charset(code: str, mode: str)    shift_in()  shift_out()
resize(lines=None, columns=None)        report_device_attributes(mode=0, **kwargs)
report_device_status(mode)              write_process_input(data: str)
debug(*args, **kwargs)
```

Properties (read-only, no setter): `display -> list[str]`, `default_char -> Char`.
`__repr__` returns `f"{type(self).__name__}({columns}, {lines})"`, e.g. `Screen(80, 24)`,
`HistoryScreen(4, 2)`. No `__eq__` (identity comparison), not hashable-by-value.

Keyword-argument handling matters for dispatch (see 04): methods with no
`**kwargs` reject `private=True` with `TypeError` ("… got an unexpected keyword
argument 'private'"); methods given too many positional parameters raise the
usual `TypeError` (e.g. `ESC[1;2;3H` → `cursor_position()` with 3 arguments).

### `HistoryScreen` additions
`history` attribute; methods `before_event(event: str)`, `after_event(event: str)`,
`prev_page()`, `next_page()`; overrides `reset`, `erase_in_display`, `index`,
`reverse_index`. See 07.

### `DebugScreen`
Attributes `to`, `only`; method `only_wrapper(attr: str)`. See 08.

## `pyte.streams`

| name | signature |
|---|---|
| `Stream` | `Stream(screen: Screen | None = None, strict: bool = True)` |
| `ByteStream` | `ByteStream(*args, **kwargs)` — forwards to `Stream.__init__` (so `screen`, `strict` only; `use_utf8=` is rejected with `TypeError`) |

`Stream` methods: `attach(screen)`, `detach(screen)`, `feed(data: str)`,
`select_other_charset(code: str)`. `ByteStream` overrides `feed(data: bytes)` and
`select_other_charset`. Class attributes `basic`, `escape`, `sharp`, `csi`
(dicts), `events` (frozenset). Instance attributes `listener`, `strict`,
`use_utf8` (both classes, default `True`), and on `ByteStream` `utf8_decoder`
(an incremental UTF-8 decoder object; informative). See 03.

## `pyte.modes` (ints)
`LNM = 20`, `IRM = 4`, `DECTCEM = 800`, `DECSCNM = 160`, `DECOM = 192`,
`DECAWM = 224`, `DECCOLM = 96`. (The DEC ones are the private numbers ×32.)

## `pyte.control` (str)
`SP ' '`, `NUL`, `BEL`, `BS`, `HT`, `LF`, `VT`, `FF`, `CR`, `SO`, `SI`, `CAN`
(U+0018), `SUB` (U+001A), `ESC`, `DEL` (U+007F), `CSI_C0 = CSI = '\x1b['`,
`CSI_C1 = '\x9b'`, `ST_C0 = ST = '\x1b\\'`, `ST_C1 = '\x9c'`, `OSC_C0 = OSC = '\x1b]'`,
`OSC_C1 = '\x9d'`. (`CSI is CSI_C0`.)

## `pyte.escape` (single-char str final bytes)
`RIS 'c'`, `IND 'D'`, `NEL 'E'`, `HTS 'H'`, `RI 'M'`, `DECSC '7'`, `DECRC '8'`,
`DECALN '8'`, `ICH '@'`, `CUU 'A'`, `CUD 'B'`, `CUF 'C'`, `CUB 'D'`, `CNL 'E'`,
`CPL 'F'`, `CHA 'G'`, `CUP 'H'`, `ED 'J'`, `EL 'K'`, `IL 'L'`, `DL 'M'`, `DCH 'P'`,
`ECH 'X'`, `HPR 'a'`, `DA 'c'`, `VPA 'd'`, `VPR 'e'`, `HVP 'f'`, `TBC 'g'`,
`SM 'h'`, `RM 'l'`, `SGR 'm'`, `DSR 'n'`, `DECSTBM 'r'`, `HPA "'"`.

## `pyte.graphics`
* `TEXT`: `{1:'+bold', 3:'+italics', 4:'+underscore', 5:'+blink', 7:'+reverse', 9:'+strikethrough', 22:'-bold', 23:'-italics', 24:'-underscore', 25:'-blink', 27:'-reverse', 29:'-strikethrough'}`
* `FG_ANSI` (30–37 → black, red, green, brown, blue, magenta, cyan, white; 39 → default); `FG is FG_ANSI`.
* `BG_ANSI` (40–47 same names; 49 → default); `BG is BG_ANSI`.
* `FG_AIXTERM` (90–97 → `bright` + name, e.g. `brightbrown`).
* `BG_AIXTERM` (100–107) — **[quirk]** key 105 maps to the misspelt `'bfightmagenta'`;
  SGR 105 really sets `bg='bfightmagenta'`.
* `FG_256 = 38`, `BG_256 = 48`.
* `FG_BG_256`: list of 256 lowercase 6-hex-digit strings (xterm palette: 16 system
  colours `000000, cd0000, 00cd00, cdcd00, 0000ee, cd00cd, 00cdcd, e5e5e5, 7f7f7f,
  ff0000, 00ff00, ffff00, 5c5cff, ff00ff, 00ffff, ffffff`, then the 6×6×6 cube over
  `valuerange = (0, 95, 135, 175, 215, 255)`, then 24 greys `080808 … eeeeee` step 10).
* Leaked loop variables, present with these values: `i = 23`, `r = g = b = 255`,
  `v = 238`. Private `_FG_BG_256` (list of RGB tuples) also exists.

## `pyte.charsets`
`LAT1_MAP`, `VT100_MAP`, `IBMPC_MAP`, `VAX42_MAP`: each a 256-character `str`
used as a translation table indexed by code point 0–255 (exact contents in
constants.json). `MAPS = {'B': LAT1_MAP, '0': VT100_MAP, 'U': IBMPC_MAP, 'V': VAX42_MAP}`
(same objects). `LAT1_MAP` is the identity map.

## `pyte.__main__`
Running `python -m pyte` disassembles input; see 08.
