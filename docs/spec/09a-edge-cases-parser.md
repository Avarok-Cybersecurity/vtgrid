# 09a Edge cases: parser and dispatch (INPUT → OBSERVED)

Every row below was produced by feeding the input to a `Stream` (or
`ByteStream`) whose listener records each call; chunks joined by `+` were fed
in separate `feed` calls. Escapes are Python string escapes. `(nothing)` means
no listener call. All rows are also in `conformance/dispatch.jsonl` or are
reproducible from it; the JSONL is authoritative.

| input chunks | listener calls |
|---|---|
| `ab` + `cd` | draw('ab'); draw('cd') |
| `a\x00b\x7fc` | draw('a'); draw('b'); draw('c') |
| `\x1b[` + `5` + `A` | cursor_up(5) |
| `\x1b[5;` + `10H` | cursor_position(5, 10) |
| `\x1b[H` | cursor_position(0) |
| `\x1b[;H` | cursor_position(0, 0) |
| `\x1b[0;0H` | cursor_position(0, 0) |
| `\x1b[12345B` | cursor_down(9999) |
| `\x1b[?25l` | reset_mode(25, private=True) |
| `\x1b[?1049h` | set_mode(1049, private=True) |
| `\x1b[>0c` | report_device_attributes(0) |
| `\x1b[?0c` | report_device_attributes(0, private=True) |
| `\x1b[1 q` | debug(1) |
| `\x1b[!p` | debug(0); draw('p') |
| `\x1b[2$p` | (nothing) |
| `\x1b[1\x07A` | bell(); cursor_up(1) |
| `\x1b[1\x08A` | backspace(); cursor_up(1) |
| `\x1b[1\rB` | carriage_return(); cursor_down(1) |
| `\x1b[3\x18J` | draw('\x18'); draw('J') |
| `\x1b[3\x1aJ` | draw('\x1a'); draw('J') |
| `\x1b[3\x0eJ` | debug(3); draw('J') |
| `\x1b[1:2m` | debug(1); draw('2m') |
| `\x1b[38:5:1m` | debug(38); draw('5:1m') |
| `\x1b[=5h` | debug(0); draw('5h') |
| `\x1b[<1u` | debug(0); draw('1u') |
| `\x1b[s` | debug(0) |
| `\x1b[u` | debug(0) |
| `\x1b[2S` | debug(2) |
| `\x1b[2T` | debug(2) |
| `\x1b[4i` | debug(4) |
| `\x9b1;2r` | set_margins(1, 2) |
| `\x9d0;x\x9c` | set_icon_name('x'); set_title('x') |
| `\x1b]0;both\x07` | set_icon_name('both'); set_title('both') |
| `\x1b]1;icon\x1b\\` | set_icon_name('icon') |
| `\x1b]2;a` + `b\x07` | set_title('ab') |
| `\x1b]4;1;rgb:00/00/00\x07` | (nothing) |
| `\x1b]52;c;Zm9v\x07` | (nothing) |
| `\x1b]P0ffffff` | draw('0ffffff') |
| `\x1b]R` | (nothing) |
| `\x1b]2;x\x1bay\x07` | set_title('x\x1bay') |
| `\x1b]2;no end` | (nothing) |
| `\x1bc` | reset() |
| `\x1bD\x1bE\x1bM\x1bH` | index(); linefeed(); reverse_index(); set_tab_stop() |
| `\x1b7\x1b8` | save_cursor(); restore_cursor() |
| `\x1b#8` | alignment_display() |
| `\x1b#3` | debug() |
| `\x1b%G` | (nothing) |
| `\x1b(0` | (nothing) |
| `\x1b)B` | (nothing) |
| `\x0e\x0f` | (nothing) |
| `\x1bZ` | debug() |
| `\x1b=` | debug() |
| `\x1b>` | debug() |
| `\x1b\x1b[A` | debug(); draw('[A') |
| `\x1bP+q\x1b\\` | debug(); draw('+q'); debug() |
| `\x1b_apc\x1b\\` | debug(); draw('apc'); debug() |
| `\x1b^pm\x1b\\` | debug(); draw('pm'); debug() |
| `\x07\x08\t\n\x0b\x0c\r` | bell(); backspace(); tab(); linefeed(); linefeed(); linefeed(); carriage_return() |
| `\x85\x9c\x90` | draw('\x85\x9c\x90') |
| `x\x1b` | draw('x') |
| `\x1b` + `[` + `?` + `6` + `h` | set_mode(6, private=True) |
| `中́\u200b` | draw('中́\u200b') |

ByteStream:

| input chunks | listener calls |
|---|---|
| b`\xe4` + b`\xb8\xad` | draw('中') |
| b`\xff` | draw('�') |
| b`\x9b2J` | draw('�2J') |
| b`\x1b%@\x9b2J` | draw('�2J') |
| b`\x1b%@` + b`\x9b2J` | erase_in_display(2) |
| b`\x1b%@` + b`\x0e\x1b(0x` | shift_out(); define_charset('0', mode='('); draw('x') |
| b`\x1b%@\x1b%Gz\x0e` | draw('z') |
| b`\x1b%@` + b`\xe9` + b`\x1b%8` + b`\xc3\xa9` | draw('é'); draw('é') |
| b`\xc3` | (nothing) |
| b`\xc3` + b`A` | draw('�A') |

## Notes on the table
* `ESC[!p` (DECSTR) and other intermediates: `!`, `"`, `#`, `'`… are treated as
  the final byte (`!` → `debug(0)`), so the real final is drawn as text. Only
  `$` (swallow one more char) and SP / `>` (ignored) are special. `'` is a
  *real* final here (`cursor_to_column`).
* `ESC[1 q` (DECSCUSR) → SP is ignored, `q` is unknown → `debug(1)`.
* An unterminated OSC (`ESC]2;no end`) stays open across feeds; everything
  up to a terminator becomes the title, including newlines and later escape
  sequences (except the `ESC \` that terminates).
* A trailing lone ESC (`x ESC`) is held; the next feed continues the sequence.
* Only the first character after `ESC ]` is the code. OSC 4, 52, 7, 8 … are
  consumed silently (codes `4`, `5`, `7`, `8`). OSC 10/11/104/112 start with
  `1`, so they become `set_icon_name` with the rest minus one character:
  `ESC]11;? BEL` → `set_icon_name(";?")`, `ESC]104 BEL` → `set_icon_name("4")`.
  **[quirk]** OSC 2x/0x likewise set the title (`ESC]22;x` → `set_title(";x")`).
* `\x85` (NEL), `\x90` (DCS) and `\x9c` (ST) as C1 characters are **text**.
* In `ByteStream` UTF-8 mode, the byte 0x9B is invalid UTF-8 → U+FFFD and the
  rest is drawn. After `ESC % @` in a *previous* chunk, 0x9B is a CSI.
* An incomplete UTF-8 sequence at the end of a chunk is buffered; if the next
  byte cannot continue it, U+FFFD is emitted for the partial sequence and the
  byte is decoded normally (`\xc3` + `A` → `draw("\ufffdA")`).
* Exceptions: see 03. E.g. `ESC[1;2;3H` into a `Screen` raises `TypeError`
  (cursor_position takes at most 2 parameters).
