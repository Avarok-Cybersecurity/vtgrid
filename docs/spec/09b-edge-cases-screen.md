# 09b Edge cases: screen state (INPUT → OBSERVED), quirk index, open points

Each row: a fresh `Screen(cols, lines)` (5×3 unless the row's output shows
otherwise), a text `Stream` fed the input, then `display` and the cursor
`(x, y)`. Extra columns are shown when relevant: `margins`, `dirty` (since
construction), `keys` (row → sorted cell keys present in `buffer`), `mode`,
`tabs`, `replies` (what `write_process_input` received). `!Error` means the
feed raised that exception (state shown is what remained). Sizes used: margins
rows 5×4; IL/DL rows 5×3; ICH/DCH/ECH rows 5×1; `ESC[44m ESC[2J` row 3×2;
mode rows 5×2; tab row 9×1; DECALN row 3×3.

| input (text stream into `Screen(cols, lines)`, default 5×3) | observed |
|---|---|
| `abcde` | ["abcde", "     ", "     "] cur=(5,0) |
| `abcdef` | ["abcde", "f    ", "     "] cur=(1,1) |
| `abcde\r\n` | ["abcde", "     ", "     "] cur=(0,1) |
| `\x1b[?7labcdefg` | ["abcdg", "     ", "     "] cur=(5,0) |
| `abcd中` | ["abcd中", "     ", "     "] cur=(5,0) |
| `abcde中` | ["abcde", "中   ", "     "] cur=(2,1) |
| `\x1b[?7labcde中` | ["abc中", "     ", "     "] cur=(5,0) |
| `a中b` | ["a中b ", "     ", "     "] cur=(4,0) |
| `é` | ["é    ", "     ", "     "] cur=(1,0) |
| `́a` | ["a    ", "     ", "     "] cur=(1,0) |
| `abcdé` | ["abcdé", "     ", "     "] cur=(0,1) |
| `ab\r\ń` | ["ab   ́", "     ", "     "] cur=(0,1) |
| `a\u200bbc` | ["a    ", "     ", "     "] cur=(1,0) |
| `a\x18bc` | ["a    ", "     ", "     "] cur=(1,0) |
| `a😀b` | ["a😀b ", "     ", "     "] cur=(4,0) |
| `中\x1b[1G\x1b[P` | "display !IndexError" cur=(0,0) |
| `ab\x1b[4h\x1b[1GXY` | ["XYab ", "     ", "     "] cur=(2,0) |
| `\x1b[20habc\n` | ["abc  ", "     ", "     "] cur=(0,1) |
| `abc\x1bE` | ["abc  ", "     ", "     "] cur=(3,1) |
| `\tX\tY` | ["    Y", "     ", "     "] cur=(5,0) |
| `abcde\t` | ["abcde", "     ", "     "] cur=(4,0) |
| `abcde\x08X` | ["abcXe", "     ", "     "] cur=(4,0) |
| `abcde\x1b[D\x1b[DX` | ["abXde", "     ", "     "] cur=(3,0) |
| `\x1b[3;3H\x1b[10A` | ["     ", "     ", "     "] cur=(2,0) |
| `\x1b[10;10H` | ["     ", "     ", "     "] cur=(4,2) |
| `\x1b[2;3r\x1b[?6h\x1b[5;1H` | ["     ", "     ", "     ", "     "] cur=(0,1) margins=(1, 2) |
| `\x1b[2;3r\x1b[?6h\x1b[2;1H` | ["     ", "     ", "     ", "     "] cur=(0,2) margins=(1, 2) |
| `\x1b[2;2r` | ["     ", "     ", "     ", "     "] cur=(0,0) margins=None |
| `\x1b[3;3H\x1b[r` | ["     ", "     ", "     ", "     "] cur=(2,2) margins=None |
| `\x1b[3;3H\x1b[2;3r` | ["     ", "     ", "     ", "     "] cur=(0,0) margins=(1, 2) |
| `a\r\nb\r\nc\x1b[2;3r\x1b[3;1H\n` | ["a    ", "c    ", "     ", "     "] cur=(0,2) margins=(1, 2) keys={0: [0], 1: [0], 2: [], 3: []} |
| `a\r\nb\r\nc\x1b[1;1H\x1b[L` | ["     ", "a    ", "b    "] cur=(0,0) dirty=[0, 1, 2] keys={2: [0], 1: [0], 0: []} |
| `a\r\nb\r\nc\x1b[2;1H\x1b[M` | ["a    ", "c    ", "     "] cur=(0,1) dirty=[0, 1, 2] keys={0: [0], 1: [0], 2: []} |
| `abcde\x1b[1;2H\x1b[2@` | ["a  bc"] cur=(1,0) keys={0: [0, 3, 4, 5]} |
| `abcde\x1b[1;2H\x1b[2P` | ["ade  "] cur=(1,0) keys={0: [0, 1, 2, 3]} |
| `abcde\x1b[1;2H\x1b[9X` | ["a    "] cur=(1,0) keys={0: [0, 1, 2, 3, 4]} |
| `abcde\x1b[1;3H\x1b[1K` | ["   de", "     ", "     "] cur=(2,0) |
| `abcde\x1b[1;3H\x1b[5K` | ["abcde", "     ", "     "] cur=(2,0) !UnboundLocalError |
| `ab\x1b[44m\x1b[2J` | ["   ", "   "] cur=(2,0) keys={0: [0, 1], 1: []} |
| `\x1b[6n` | ["     ", "     ", "     "] cur=(0,0) replies=['\x1b[1;1R'] |
| `abcde\x1b[6n` | ["abcde", "     ", "     "] cur=(5,0) replies=['\x1b[1;6R'] |
| `\x1b[2;3r\x1b[?6h\x1b[2;2H\x1b[6n` | ["     ", "     ", "     ", "     "] cur=(1,2) replies=['\x1b[2;2R'] |
| `\x1b[?6h\x1b[6n` | ["     ", "     ", "     "] cur=(0,0) !AssertionError |
| `\x1b[5n\x1b[c\x1b[0c\x1b[1c\x1b[?c\x1b[>c` | ["     ", "     ", "     "] cur=(0,0) replies=['\x1b[0n', '\x1b[?6c', '\x1b[?6c', '\x1b[?6c'] |
| `\x1b[1;2;3H` | ["     ", "     ", "     "] cur=(0,0) !TypeError |
| `\x1b[?1m` | ["     ", "     ", "     "] cur=(0,0) !TypeError |
| `\x1b[?3h` | ["                                                                                                                                    ", "                                                                                                                                    "] cur=(0,0) mode=[96, 224, 800] |
| `\x1b[?5h` | ["     ", "     "] cur=(0,0) dirty=[0, 1] mode=[160, 224, 800] |
| `\x1b[?25l\x1b[?25h\x1b[?25l` | ["     ", "     "] cur=(0,0) mode=[224] |
| `\x1b[96h` | ["                                                                                                                                    ", "                                                                                                                                    "] cur=(0,0) mode=[96, 224, 800] |
| `\x1b[3g\x1b[3Ga\x1bH\r\t` | ["  a      "] cur=(3,0) tabs=[3] |
| `\x1b#8\x1b[2;3r` | ["EEE", "EEE", "EEE"] cur=(0,0) margins=(1, 2) |
| `ab\x1b7\x1b[2;2H\x1bc\x1b8` | ["     ", "     "] cur=(2,0) |
| `\x1b[1;31mX\x1b[0mY` | ["XY   "] cur=(2,0) |

## Quirk index (behaviour that differs from xterm but must be reproduced)
1. Zero-width non-combining characters and controls inside `draw` stop the
   rest of that `draw` call (`a\u200bbc` → only `a`). (05a)
2. A wide character in the last column is not wrapped; it is drawn there and
   overflows (`abcd中`). With DECAWM off, a wide char at the edge overwrites
   the last two cells. (05a)
3. Combining marks at column 0 attach to the last cell of the previous line,
   whether or not that line wrapped. (05a)
4. NEL (`ESC E`) is `linefeed`: column unchanged unless LNM. (05a)
5. ED/EL erase with `cursor.attrs`, including its `data`; ED's whole-row part
   only rewrites cells that already exist. (05b)
6. `ICH` can move a cell to key `columns`; `DCH` can leave orphan wide-char
   placeholders that make `display` raise `IndexError`. (05b)
7. `EL`/`ED` with an unknown mode raise `UnboundLocalError`; EL first creates
   the cursor's row and marks it dirty. (05b)
8. DECOM without margins: `cursor_to_line` and DSR 6 raise `AssertionError`.
9. `reset()` keeps `savepoints` and the current width. (05b)
10. `resize` to fewer lines with a top margin below line 0 discards nothing;
    cells beyond the old width survive a narrowing. (05b)
11. DECSCNM: cells are set/cleared (not toggled); dirty only for private calls;
    SGR 0 under DECSCNM yields reverse video attrs. (06)
12. ANSI and shifted private mode numbers share one set (`CSI 96 h` = DECCOLM).
13. SGR 38;2 is not clamped (`"100-100"`); `38;5;-1` indexes from the end;
    BG 105 is `bfightmagenta`. (06)
14. OSC code is one character (OSC 11 sets the icon name). (09a)
15. CSI CAN/SUB draw the control character; `$` swallows one character. (03)
16. `HistoryScreen.reverse_index` pushes to the wrong end of `bottom`;
    paging with over-wide rows raises `RuntimeError`. (07)
17. The `DiffScreen` warning text names 0.8.0 and has unbalanced backticks. (08)

## Points that could not be fully determined black-box
* **Exception message wording** for Python-raised errors (argument-count
  `TypeError`, `UnboundLocalError`, dict-iteration `RuntimeError`) is
  CPython-version dependent; recorded on 3.12.16 only.
* **Which name the strict check reports** when several are missing depends on
  `frozenset` iteration order (hash randomisation of `str`); only the message
  shape is determinable.
* **UTF-8 decoder discard point**: a partial UTF-8 sequence pending at
  `ESC % @` is dropped (03); whether pyte drops it at the switch to Latin-1
  or at the switch back is not distinguishable through the public API, and
  both give identical output.
* **Changelog vs behaviour**: the published changelog (0.8.1/0.8.2 entries)
  describes fixes in prose; where its wording and the observed behaviour
  differ, this spec follows the observed behaviour.
* **wcwidth dependence**: widths (and therefore cursor movement for emoji,
  CJK, ZWJ sequences) follow the installed `wcwidth` (0.9.6 here). Results
  with other `wcwidth` versions were not measured.
* Internal structure (e.g. whether handlers are cached, how the parser is
  coded) is deliberately not specified beyond what is observable.
