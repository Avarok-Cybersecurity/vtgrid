# 06 Modes, SGR, character sets

## `set_mode(*modes, **kwargs)` / `reset_mode(*modes, **kwargs)`

1. If `kwargs.get("private")` is truthy, every mode is shifted: `m << 5`
   (a non-int raises `TypeError` from `<<`). Otherwise modes are used as given
   (any hashable value is accepted and stored: `set_mode("a")` adds `"a"`).
2. `mode |= set(modes)` / `mode -= set(modes)`.
3. Side effects, in this fixed order (only for modes present in the shifted list):

| mode | set_mode | reset_mode |
|---|---|---|
| DECCOLM 96 (`?3`) | `saved_columns = columns`; `resize(columns=132)`; `erase_in_display(2)`; `cursor_position()` | if `saved_columns is not None`: `resize(columns=saved_columns)`, `saved_columns = None`; then always `erase_in_display(2)`, `cursor_position()` |
| DECOM 192 (`?6`) | `cursor_position()` | `cursor_position()` |
| DECSCNM 160 (`?5`) | every existing cell in every existing row (all keys, any range) → `cell._replace(reverse=True)`; `select_graphic_rendition(7)` | same with `reverse=False`; `select_graphic_rendition(27)` |
| DECTCEM 800 (`?25`) | `cursor.hidden = False` | `cursor.hidden = True` |

* DECSCNM dirty rule **[quirk]**: `dirty.update(range(lines))` happens only when
  the call was made with a truthy `private` kwarg and 160 is in the shifted
  list (`CSI ?5h`, `CSI ?5l`, `set_mode(5, private=True)`), even if the mode
  was already in that state. `set_mode(160)` (unshifted) reverses the cells but
  marks nothing dirty.
* Reversal *sets* (not toggles) the flag, so cells that were individually
  reversed lose that after `?5l`.
* `?3h` on a 132-column screen still records `saved_columns = 132` and clears.
  `?3l` without a preceding `?3h` clears the screen and homes, width unchanged.
  `?3l` after `?3h` plus a manual resize restores the saved width.
* Other modes have no side effect at set time; they are consulted elsewhere:
  IRM 4 (`draw` inserts), LNM 20 (`linefeed` adds CR), DECAWM 224 (`draw`
  wraps), DECOM 192 (`cursor_position`, `cursor_to_line`, DSR 6,
  `ensure_vbounds`). Any number may be set (e.g. `?1049h` stores 33568;
  `?1h` stores 32) with no effect.
* Because private numbers are shifted by 5 bits, an ANSI mode and a private
  mode can collide (`CSI 224 h` sets DECAWM; `CSI 800 l` hides the cursor;
  `CSI 96 h` triggers DECCOLM). **[quirk]**

## `select_graphic_rendition(*attrs)` (SGR)

```
base, replace = cursor.attrs, {}
attrs = list(reversed(attrs or [0]))           # no args means reset
while attrs:
    a = attrs.pop()
    if a == 0:                                  # also False
        base, replace = default_char, {}
    elif a in FG_ANSI:     replace["fg"] = FG_ANSI[a]
    elif a in BG_ANSI:     replace["bg"] = BG_ANSI[a]
    elif a in TEXT:        replace[TEXT[a][1:]] = TEXT[a].startswith("+")
    elif a in FG_AIXTERM:  replace["fg"] = FG_AIXTERM[a]
    elif a in BG_AIXTERM:  replace["bg"] = BG_AIXTERM[a]
    elif a in (38, 48):    extended colour, below
    # anything else (unknown ints, None, floats not equal to a key) is ignored
cursor.attrs = base._replace(**replace)          # always a new Char object
```
Reset (`0`, or no arguments) is positional: it discards changes accumulated so
far in this call **and** makes the result start from `default_char` — the
`data` field becomes `" "` and `reverse` becomes `True` while DECSCNM is set.
Later values in the same call apply on top (`SGR 0;1` → bold only;
`SGR 1;0` → plain). Without a reset, `data` and all untouched fields are kept.
Lookups are dict lookups, so `True` acts as 1 and `1.0` as 1.

Extended colour (38 → `fg`, 48 → `bg`): pop the selector `n`; if none, stop.
* `n == 5`: pop `m` (if none, ignore). If `m` is a valid Python list index for
  the 256-entry palette (−256…255; negative indexes count from the end, so
  `38;5;-1` → `eeeeee`), set the colour to `FG_BG_256[m]`; otherwise ignore
  (but `m` is consumed). A `str` `m` raises `TypeError: list indices must be
  integers or slices, not str`.
* `n == 2`: pop three values `r, g, b`; if fewer than three remain, ignore
  (what remained is consumed). Colour = `"%02x%02x%02x" % (r, g, b)` with no
  clamping: `38;2;256;-1;0` → `"100-100"`.
* any other `n` (including `0`, `9`): only the selector is consumed and ignored;
  following values are processed normally (`38;9;1` → bold).

Colour names: see 01 (`FG_ANSI` 30–37/39, `BG_ANSI` 40–47/49, `FG_AIXTERM`
90–97 `bright*`, `BG_AIXTERM` 100–107 with the `bfightmagenta` typo at 105).
Not supported (ignored): 2 (faint), 6, 8 (conceal), 10, 11, 21, 51, 53, 58/59,
colon forms. An ignored 58 does not consume its arguments: `SGR 58;5;1` sets
blink (5) and bold (1).

Via CSI the parser delivers `CSI m` as `(0,)` (reset).

## Character sets

* Two slots: `g0_charset`, `g1_charset` (256-char translation strings); `charset`
  selects which one `draw` uses (0 → G0, 1 → G1).
* `define_charset(code, mode)`: if `code` is a key of `pyte.charsets.MAPS`
  (`B` Latin-1/identity, `0` DEC Special Graphics, `U` IBM PC, `V` VAX42):
  `mode == "("` → `g0_charset = MAPS[code]`; `mode == ")"` → `g1_charset = MAPS[code]`;
  any other mode → nothing. Unknown codes are ignored. No dirty marking.
* `shift_in()` (SI) → `charset = 0`; `shift_out()` (SO) → `charset = 1`.
* Translation: `str.translate` with the 256-char string as table, i.e. code
  points 0–255 map through it; others pass unchanged. The translated char's
  width is what `draw` measures (VT100 map gives box-drawing chars of width 1).
* The stream only delivers `ESC (`/`ESC )`/SO/SI when `use_utf8` is false,
  which for a text `Stream` is never (unless the attribute is set by hand), and
  for `ByteStream` after `ESC % @`. Direct method calls always work.
* `save_cursor`/`restore_cursor` save and restore `g0_charset`, `g1_charset`,
  `charset`; `reset()` restores LAT1/VT100/0.

Map contents: `conformance/constants.json`. Highlights: VT100 map changes
`+ , - . 0` to arrows/block and `_` (0x5F) to U+00A0, `` ` `` … `~` to the
DEC graphics set (◆ ▒ ␉ ␌ ␍ ␊ ° ± ░ ␋ ┘ ┐ ┌ └ ┼ ⎺ ⎻ ─ ⎼ ⎽ ├ ┤ ┴ ┬ │ ≤ ≥ π ≠ £ ·);
IBM PC and VAX42 map C0 positions to CP437 glyphs and 0x7F–0xFF to CP437;
VAX42 additionally replaces some ASCII letters with Cyrillic look-alikes.
