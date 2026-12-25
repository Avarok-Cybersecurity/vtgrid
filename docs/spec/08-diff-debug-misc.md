# 08 `DiffScreen`, `DebugScreen`, `DebugEvent`, `dis`, `python -m pyte`

Data: `conformance/debug.jsonl`.

## `DiffScreen(*args, **kwargs)`
A `Screen` subclass (`__mro__ == (DiffScreen, Screen, object)`) whose
constructor first issues
```
warnings.warn("The functionality of ``DiffScreen` has been merged into "
              "``Screen`` and will be removed in 0.8.0. Please update your "
              "code accordingly.", DeprecationWarning)
```
— exact text, including the unbalanced backticks and the stale "0.8.0". The
warning is attributed to the library module (stacklevel 1: the reported
filename is pyte's `screens.py`, not the caller), so under default filters it
is not shown. Then `Screen.__init__(*args, **kwargs)`. Behaviour is otherwise
identical to `Screen` (the dirty-line tracking it once added is now in `Screen`).
vtgrid should report its own `screens` module file as the filename.

## `DebugScreen(to=sys.stderr, only=())`
Not a `Screen` (its MRO is `(DebugScreen, object)`); it has **no** `cursor`,
`buffer`, `display`, `write_process_input`, etc. Public attributes: `to`, `only`,
method `only_wrapper(attr)`. `dir()` lists only those (plus dunders).

* Accessing any name in `Stream.events` returns a callable. When called with
  `(*args, **kwargs)` it writes
  `json.dumps([name, list(args), kwargs]) + "\n"` to `to` (via `to.write`; no
  flush). Standard `json.dumps` settings: `ensure_ascii=True` (`é` → `\u00e9`),
  `", "` / `": "` separators, `true`/`false`, key order as given. Returns `None`.
  Non-JSON-serialisable arguments raise `TypeError` ("Object of type X is not
  JSON serializable").
* If `only` is non-empty and `name` is not in it, the callable does nothing
  (but still exists, so the stream's strict check passes). Output from the
  stream example `"a\u00e9 ESC[?1;2h ESC]2;t BEL ESC[m LF"`:
  ```
  ["draw", ["a\u00e9"], {}]
  ["set_mode", [1, 2], {"private": true}]
  ["set_title", ["t"], {}]
  ["select_graphic_rendition", [0], {}]
  ["linefeed", [], {}]
  ```
* Any other missing attribute raises
  `AttributeError("'DebugScreen' object has no attribute 'foo'")`.
* Passed to `Stream` it satisfies `strict=True`.

## `DebugEvent(name, args, kwargs)` (NamedTuple)
* `DebugEvent.from_string(line)` (staticmethod): `DebugEvent(*json.loads(line))`.
* `str(event)` → `json.dumps(event)` of the 3-tuple, e.g.
  `["cursor_position", [2, 3], {}]`. `repr` is the namedtuple repr.
* `event(screen)` → `getattr(screen, name)(*args, **kwargs)`; returns its result.
  Together with `DebugScreen` this replays a recorded session.

## `pyte.dis(chars)`
```
def dis(chars: bytes | str) -> None
```
Creates `DebugScreen(to=sys.stdout)` (stdout looked up at call time), a
`ByteStream` if `chars` is `bytes` else a `Stream`, feeds `chars` once, then
prints one extra empty line. Output for `b"a\x1b[1m\xe2\x82\xac"`:
```
["draw", ["a"], {}]
["select_graphic_rendition", [1], {}]
["draw", ["\u20ac"], {}]
<empty line>
```

## `python -m pyte`
* With arguments: `dis("".join(sys.argv[1:]))` — the arguments are
  concatenated **without separators** as text (`python -m pyte "a b" c` →
  `["draw", ["a bc"], {}]`). No escape processing of the arguments.
* Without arguments: reads all of standard input as bytes and calls `dis(bytes)`.
* Exit status 0 in both cases (unless an exception escapes).

## Other observable odds and ends
* `Screen.write_process_input` is the only output channel; it is a no-op.
* No module defines `__version__`; `importlib.metadata.version("pyte")` gives
  `"0.8.2"`. vtgrid's compatibility distribution may report its own version.
* There is no input-encoding helper and no `Screen.__eq__`. `pickle.dumps` of
  a `Screen` fails (`AttributeError`, the row default is not picklable); vtgrid
  need not support pickling.
