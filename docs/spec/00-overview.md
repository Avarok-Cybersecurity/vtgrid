# vtgrid behavioural specification — 00 Overview

This directory specifies, from the outside, the observable behaviour of the Python
package **pyte 0.8.2** (PyPI, LGPL-3.0), an in-memory VT100/xterm screen emulator,
so that **vtgrid** (Rust + PyO3, MIT OR Apache-2.0) can be a drop-in replacement.

## Clean-room statement

The author of these documents never opened pyte's implementation source (no `.py`
files of the package, no `inspect.getsource`, no GitHub views of pyte's source or
of its tests). Everything here comes from: pyte's public documentation, rendered
docstrings and signatures, public constant values, published standards, and
black-box experiments against the installed wheel. Wording is original. See
`SOURCES.md` for the full list and for one disclosed incident.

Where a rule below is phrased as a procedure ("for each cell from A down to B …"),
it is a *model that reproduces the recorded observations*, not a transcription.
When the prose and the JSON conformance data disagree, the JSON data wins: it
was produced mechanically from the reference build.

## Reference environment

| item | value |
|---|---|
| package | pyte 0.8.2 wheel `pyte-0.8.2-py3-none-any.whl`, sha256 `85db42a3…0135` |
| width source | `wcwidth` 0.9.6 (`wcwidth.wcwidth` per code point; pyte's only dependency) |
| interpreter | CPython 3.12.16, macOS arm64 |
| conformance data | `conformance/*.jsonl`, 2,194 cases (see 10-conformance-and-tests.md) |

Exception *messages* that come from CPython itself (argument-count `TypeError`s,
`UnboundLocalError`, `RuntimeError: dictionary changed size during iteration`)
are quoted as observed on 3.12; their wording differs on other CPython versions.
The exception *type* and the point at which it is raised are the contract.

Character widths are whatever `wcwidth.wcwidth()` returns. vtgrid must use the
same table as the `wcwidth` version installed beside it (or bundle 0.9.6 data and
say so); the conformance data assumes 0.9.6. Unicode normalisation (NFC) and
`unicodedata.combining()` follow the interpreter's Unicode database (Unicode 15.0.0 on CPython 3.12).

## File map

| file | content |
|---|---|
| 01-public-api.md | modules, names, signatures, constants |
| 02-char-cursor-margins.md | value types, Screen attributes, buffer model, `display` |
| 03-stream-parser.md | `Stream`/`ByteStream`, grammar, tables, decoding |
| 04-dispatch-and-overrides.md | exactly what the listener receives; subclass overrides; internal self-calls |
| 05a-screen-draw-cursor.md | `draw`, cursor motion, bounds, index/linefeed, tabs |
| 05b-screen-editing.md | erase/insert/delete, margins, save/restore, reset, resize, reports |
| 06-modes-charsets-graphics.md | modes and side effects, SGR, character sets |
| 07-history-screen.md | `HistoryScreen` |
| 08-diff-debug-misc.md | `DiffScreen`, `DebugScreen`, `DebugEvent`, `dis`, `python -m pyte` |
| 09a/09b-edge-cases.md | input → observed output tables |
| 10-conformance-and-tests.md | JSON format, runner contract, upstream test suite pin |
| 11-performance.md | timings and performance notes |

## Conventions

* Coordinates are 0-based: `x` = column, `y` = line. Escape-sequence parameters
  are 1-based as in ECMA-48; handlers convert.
* `ESC` = U+001B, `CSI` = `ESC [` (or U+009B), `OSC` = `ESC ]` (or U+009D),
  `ST` = `ESC \` (or U+009C), `BEL` = U+0007.
* "the listener" = the object a `Stream` dispatches to (normally a `Screen`).
* "row" = the per-line mapping inside `Screen.buffer`; "cell" = a `Char` in it.
* `columns`/`lines` mean the screen's current size attributes.
* "pending wrap": after a character is drawn into the last column the cursor `x`
  equals `columns` (one past the end). This is a real, observable value.
* Mode numbers: ANSI modes are stored as-is; DEC private modes are stored
  multiplied by 32 (`n << 5`). So `?7` is 224 (`DECAWM`), `?25` is 800.

## Scope of compatibility

vtgrid must reproduce, for the `pyte` import name (via a compatibility package or
module alias, see 10-…):

1. every public name, signature, default and constant value (01);
2. the exact sequence of listener calls for any input, including split feeds (03, 04);
3. the resulting screen state — including the *sparse* shape of `buffer`
   (which keys exist), `dirty`, `mode`, cursor, margins, tab stops, savepoints,
   history — for any sequence of feeds and direct method calls (05–07);
4. the quirks and bugs listed in 09, because downstream code and pyte's own test
   suite observe them. Each is flagged **[quirk]** where it appears.

Ordering of keys inside `buffer` and its rows (dict insertion order) is recorded
in the JSON for information; it is *not* part of the contract unless a consumer
iterates rows and depends on order. Compare rows as mappings.

Not in scope: rendering, real I/O, terminal input encoding (pyte has none).
