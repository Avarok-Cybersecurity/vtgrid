# 03 `Stream` and `ByteStream`: the parser

## Construction and binding

`Stream(screen=None, strict=True)` sets `listener = None`, `strict`, `use_utf8 = True`,
then `attach(screen)` if `screen is not None`.

* `attach(screen)`: (1) if `strict`, check the listener (below); (2) bind the
  listener and **snapshot** the four class tables, resolving each handler name
  to the listener's attribute *now*; (3) reset the parser to ground state
  (discarding any half-parsed sequence). Re-attaching resets the parser too.
* `detach(screen)`: if `screen is self.listener`, set `listener = None`;
  anything else is silently ignored.
* `feed(data)` with no listener: `RuntimeError("Listener is not set")`.
* Bound-at-attach handlers: everything in the four tables (below). Looked up on
  the listener **at each dispatch** instead: `draw`, `set_title`,
  `set_icon_name`, `define_charset`. `debug` is bound at attach like the table
  handlers. (So monkey-patching `screen.draw` or `screen.set_title` on the
  instance after attach takes effect; patching `screen.index` or `screen.debug`
  does not.)
* Tables are class attributes, copied at attach: mutating `Stream.csi` after
  attaching has no effect on that stream; a subclass may define its own
  `basic`/`escape`/`sharp`/`csi` to add, remap or remove entries and the parser
  honours them (a char removed from `basic` becomes ordinary text; a key added
  to `escape` or `sharp` dispatches; a CSI final added to `csi` dispatches).

### Strict check (`strict=True`)
For every name in `Stream.events` (below), if the listener lacks the attribute,
raise `TypeError(f"{listener!r} is missing {name}")`. When several are missing,
*which* name is reported depends on set iteration order (hash-seed dependent);
tests should match only the prefix and that some missing name is named.

### Non-strict (`strict=False`)
No upfront check. `attach` raises `AttributeError` (CPython's
`'X' object has no attribute 'name'`) if the listener lacks `draw`, then `debug`,
then any handler named in `basic`, `escape`, `sharp`, `csi` (checked in that
order of tables; within a table in table order). `set_title`, `set_icon_name`
and `define_charset` are only needed when their sequence actually arrives; a
missing one raises `AttributeError` out of `feed` then.

### `events`
`Stream.events` is a `frozenset` of every handler name in the four tables plus
`define_charset`, `set_icon_name`, `set_title`, `draw`, `debug` (exact members in
`conformance/constants.json`).

## Tables (normative; also in constants.json)

`basic` (C0 executes): BEL→`bell`, BS→`backspace`, HT→`tab`, LF→`linefeed`,
VT→`linefeed`, FF→`linefeed`, CR→`carriage_return`, SO→`shift_out`, SI→`shift_in`.

`escape` (after ESC): `c`→`reset`, `D`→`index`, `E`→`linefeed`,
`M`→`reverse_index`, `H`→`set_tab_stop`, `7`→`save_cursor`, `8`→`restore_cursor`.

`sharp` (after `ESC #`): `8`→`alignment_display`.

`csi` (final byte → handler):
`@` insert_characters, `A` cursor_up, `B` cursor_down, `C` cursor_forward,
`D` cursor_back, `E` cursor_down1, `F` cursor_up1, `G` cursor_to_column,
`H` cursor_position, `J` erase_in_display, `K` erase_in_line, `L` insert_lines,
`M` delete_lines, `P` delete_characters, `X` erase_characters,
`a` cursor_forward, `c` report_device_attributes, `d` cursor_to_line,
`e` cursor_down, `f` cursor_position, `g` clear_tab_stop, `h` set_mode,
`l` reset_mode, `m` select_graphic_rendition, `n` report_device_status,
`r` set_margins, `'` cursor_to_column.

Not present (so they go to `debug`): `S`, `T`, `s`, `u`, `b`, `t`, `I`, `Z`, `q`, …

## Input types
* `Stream.feed(str)`. Passing `bytes` raises
  `TypeError("cannot use a string pattern on a bytes-like object")`.
* `ByteStream.feed(bytes)`. Passing `str` raises
  `TypeError("can't concat str to bytes")`.

## Grammar (ground state)

The parser is a resumable state machine: **every state survives across `feed`
calls**, so any split of the input gives the same listener calls as the joined
input, *except* that text runs are never merged across feeds (`feed("ab")`,
`feed("cd")` → `draw("ab")`, `draw("cd")`).

Ground state, character `ch`:
1. NUL (U+0000) and DEL (U+007F): dropped. They do end the current text run.
2. ESC → escape state. U+009B → CSI state. U+009D → OSC state.
3. `ch` in `basic`:
   * SO/SI: if `use_utf8` is true they are swallowed (no call); otherwise
     `shift_out()`/`shift_in()`.
   * otherwise call the mapped handler with no arguments.
4. Anything else is text. A maximal run of text characters (everything except
   the characters named in 1–3) is delivered as **one** `draw(run)` call. Text
   therefore includes CAN, SUB, every other C0 control, U+0080–U+009F except
   9B/9D (including ST_C1 U+009C, NEL U+0085), and all printable characters.

## Escape state (after ESC)
Next char `c`:
* `[` → CSI state; `]` → OSC state.
* `#` → read one more char `d`: `sharp[d]()` if present, else `debug()`.
* `%` → read one more char `d`: call **the stream's own**
  `select_other_charset(d)`; nothing reaches the listener.
* `(` or `)` → read one more char `d`: if `use_utf8`, ignore; else
  `listener.define_charset(d, mode=c)` (code positional, `mode` keyword).
* `c` in `escape` → that handler, no args.
* anything else (any char, including a control or another ESC) is consumed and
  `debug()` is called with no args; then ground.

There is no DCS/PM/APC/SOS support: `ESC P`, `ESC ^`, `ESC _`, `ESC X` produce
`debug()`, their payload is drawn as text, and the closing `ESC \` is another
`debug()`.

## CSI state (after `ESC [` or U+009B)
State: `params = []`, `current = ""`, `private = False`. For each char:
* `?` → `private = True`.
* `>` and SP → ignored.
* `$` → consume the next char (whatever it is) and return to ground **without
  any call** (swallows DECRQM / DECSCA style sequences, e.g. `ESC[1$pX` → `draw("X")`).
* BEL, BS, HT, LF, VT, FF, CR → call its `basic` handler immediately, stay in CSI.
  (SO, SI are *not* in this set; see "final".)
* CAN, SUB → abort the sequence and call `draw(ch)` (the control itself is drawn).
* digit → `current += ch`.
* `;` → push `min(int(current or 0), 9999)`, reset `current`.
* anything else is the **final**: push `min(int(current or 0), 9999)` (so a CSI
  with no parameters still has one parameter, `0`), then
  `csi[final](*params, private=True)` if `private`, else `csi[final](*params)`;
  if `final` is not in `csi`, the same arguments go to `debug(*params[, private=True])`.
  Then ground. Finals include `:`, `<`, `=`, SO, SI, NUL, DEL, ESC, U+009B —
  e.g. `ESC[1ESC[2A` → `debug(1)` then `draw("[2A")` (the inner ESC was eaten
  as a final; parsing resumes in ground).

Values: leading zeros allowed (`00012` → 12); each value is capped at 9999
(`99999` → 9999). No upper limit on the number of parameters; handlers raise
`TypeError` when given too many (see 04). There is no sub-parameter support
(`ESC[1:2m` → `debug(1)`, then `draw("2m")`).

## OSC state (after `ESC ]` or U+009D)
1. Read one char `code`. If `code` is `P` or `R`, return to ground immediately
   (the following characters are ordinary input: `ESC]Pabc` → `draw("abc")`).
2. Collect characters until a terminator: BEL, ST_C1 (U+009C), or ESC followed
   by `\`. ESC followed by anything else appends **both** characters and goes on.
3. Drop the first collected character (normally the `;`), call it `param`.
4. `code == "0"` → `set_icon_name(param)` then `set_title(param)`;
   `"1"` → `set_icon_name(param)`; `"2"` → `set_title(param)`; any other code:
   nothing. So `ESC]10;foo BEL` → `set_icon_name(";foo")` (code `1`, `0` dropped);
   `ESC]2 BEL` → `set_title("")`.

The payload is passed as-is (no length limit, may contain controls).

## `ByteStream`

* `feed(data: bytes)`: decode the whole chunk with the decoding chosen by
  `use_utf8` **as it was when `feed` was entered**, then parse the text exactly
  as `Stream.feed`. UTF-8 decoding is incremental with `errors="replace"`: an
  incomplete trailing sequence is held until the next feed (`b"\xe4\xb8"` +
  `b"\xad"` → one `draw("中")`); invalid bytes become U+FFFD (so a raw `0x9B`
  byte is **not** a C1 CSI in UTF-8 mode). Latin-1 mode maps each byte to the
  same code point (so `0x9B` is CSI there).
* `select_other_charset(code)`: `"@"` → `use_utf8 = False`; `"G"` or `"8"` →
  `use_utf8 = True`; other codes ignored. The change affects *parsing* (SO/SI,
  `ESC (`/`ESC )`) immediately, within the same chunk, but *decoding* only from
  the next `feed`.
* `Stream.select_other_charset` (text stream) has no observable effect.

Pending UTF-8 bytes and mode switches (cases `dispatch-bytes-switch-*`):
* The chunk containing `ESC % x` is itself decoded with the old mode, so a
  partial sequence from the previous chunk is resolved by it (normally to
  U+FFFD, since ESC cannot continue a sequence).
* A partial sequence still pending in the UTF-8 decoder when the stream goes
  to Latin-1 (`ESC % @`) is **discarded**: it is never emitted, even if UTF-8
  is selected again before any Latin-1 chunk is fed. (Whether the discard is
  tied to the `@` or to the later return to UTF-8 is not distinguishable.)
* `ESC % G` / `ESC % 8` while already in UTF-8 keeps a pending sequence.

## Exceptions during `feed`
An exception raised by a handler propagates out of `feed`. The rest of that
chunk is discarded, and the parser is back in ground state for the next call
(an in-progress sequence is lost). Exceptions raised by `draw` behave the same.
Example: a `bell` that raises, `feed("a\x07b\x1b[2")` raises after `draw("a")`;
then `feed("Cz")` → `draw("Cz")` (the `b` and the partial CSI are gone).
