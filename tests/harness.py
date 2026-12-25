"""Runs inputs in the conformance-corpus format (docs/spec/10, section 1) against a library.

A *library* is any module shaped like pyte: ``Screen``, ``HistoryScreen``, ``DiffScreen``,
``DebugScreen``, ``Stream``, ``ByteStream``, ``dis`` and ``screens.Char``. The conformance test
passes vtgrid; the differential test passes vtgrid and pyte and compares what comes back.
Results are plain JSON-shaped values with buffers as mappings (key presence is compared, order
is not), ready for :func:`compare`.
"""

from __future__ import annotations

import base64
import contextlib
import io
import json
import re
import sys
import warnings
from pathlib import Path
from types import ModuleType
from typing import Any, Callable, Dict, List, Optional

CORPUS = Path(__file__).resolve().parent.parent / "docs" / "spec" / "conformance"
CONSTANTS: Dict[str, Any] = json.loads((CORPUS / "constants.json").read_text(encoding="utf-8"))
MAP_NAMES = {CONSTANTS["pyte.charsets"][n]: n for n in ("LAT1_MAP", "VT100_MAP", "IBMPC_MAP", "VAX42_MAP")}
EVENTS = frozenset(CONSTANTS["pyte.streams.Stream"]["events"])
# What the trace recorder wraps: every public method (spec 10, 1.2); properties are not methods.
TRACED = EVENTS | {"ensure_hbounds", "ensure_vbounds", "resize", "write_process_input"}
TRACED_HISTORY = TRACED | {"before_event", "after_event", "prev_page", "next_page"}
# The corpus was recorded on this interpreter (spec 00).
RECORDED_ON = (3, 12, 16)
ON_RECORDING_INTERPRETER = (sys.implementation.name == "cpython"
                            and sys.version_info[:3] == RECORDED_ON)
# Messages CPython itself words (argument counts, unbound locals, iteration, indexing, re,
# attribute lookup): their text differs between interpreter versions.
CPYTHON_WORDED = re.compile("|".join([
    r"positional argument", r"keyword argument", r"local variable", r"changed size during iteration",
    r"index out of range", r"indices must be integers", r"string pattern on a bytes-like object",
    r"can't concat", r"cannot be interpreted as an integer", r"object is not callable",
    r"has no attribute", r"multiple values for argument",
]))


def load(name: str) -> List[Dict[str, Any]]:
    text = (CORPUS / name).read_text(encoding="utf-8")
    return [json.loads(line) for line in text.splitlines() if line.strip()]


def canonical(value: object) -> Any:
    """JSON round trip: tuples become lists and mapping keys strings, on both sides alike."""
    return json.loads(json.dumps(value))


class Recorder:
    """A listener with every public attribute: each call is recorded as [name, args, kwargs]."""

    def __init__(self) -> None:
        self.calls: List[List[Any]] = []

    def __getattr__(self, name: str) -> Callable[..., None]:
        if name.startswith("_"):
            raise AttributeError(name)

        def record(*args: object, **kwargs: object) -> None:
            self.calls.append([name, list(args), dict(kwargs)])

        return record


def run_dispatch(lib: ModuleType, inp: Dict[str, Any]) -> Dict[str, Any]:
    listener = Recorder()
    stream = getattr(lib, inp["stream"])(listener)
    for attr, value in inp["stream_attrs"].items():
        setattr(stream, attr, value)
    for chunk in inp["chunks"]:
        data = chunk["feed"] if "feed" in chunk else base64.b64decode(chunk["feed_b64"])
        try:
            stream.feed(data)
        except Exception as e:  # recorded, as the corpus does, and the next chunk follows
            listener.calls.append(["EXCEPTION", [type(e).__name__, str(e)], {}])
    return {"calls": listener.calls, "use_utf8": stream.use_utf8}


def run_debug(lib: ModuleType, inp: Dict[str, Any]) -> Dict[str, Any]:
    if "feed" in inp:
        out = io.StringIO()
        lib.Stream(lib.DebugScreen(to=out, only=inp["only"])).feed(inp["feed"])
        return {"output": out.getvalue()}
    data = inp["data"].encode("utf-8") if inp["arg_is_bytes"] else inp["data"]
    captured = io.StringIO()
    with contextlib.redirect_stdout(captured):
        lib.dis(data)
    return {"stdout": captured.getvalue()}


def screen_class(lib: ModuleType, name: str, trace: bool) -> Any:
    """A subclass of ``lib.<name>`` capturing replies through ``write_process_input`` and, with
    ``trace``, logging [depth, name, args, kwargs] for every public method it calls."""
    base = getattr(lib, name)

    class Captured(base):  # type: ignore[misc, valid-type]
        def __init__(self, *args: Any, **kwargs: Any) -> None:
            self.replies: List[str] = []
            self.trace_log: List[List[Any]] = []
            self.trace_depth = 0
            super().__init__(*args, **kwargs)

        def write_process_input(self, data: str) -> None:
            self.replies.append(data)

    if not trace:
        return Captured

    def traced(method: str) -> Callable[..., Any]:
        def wrapper(self: Any, *args: Any, **kwargs: Any) -> Any:
            self.trace_log.append([self.trace_depth, method, list(args), dict(kwargs)])
            self.trace_depth += 1
            try:
                return getattr(Captured, method)(self, *args, **kwargs)
            finally:
                self.trace_depth -= 1

        wrapper.__name__ = wrapper.__qualname__ = method
        return wrapper

    names = TRACED_HISTORY if issubclass(base, lib.HistoryScreen) else TRACED
    return type("Traced", (Captured,), {n: traced(n) for n in sorted(names)})


def run_step(lib: ModuleType, step: Dict[str, Any], screen: Any, stream: Any) -> None:
    if "feed" in step:
        stream.feed(step["feed"])
    elif "feed_b64" in step:
        stream.feed(base64.b64decode(step["feed_b64"]))
    elif "call" in step:
        getattr(screen, step["call"])(*step["args"], **step["kwargs"])
    elif "clear_dirty" in step:
        screen.dirty.clear()
    elif "setattr" in step:
        target, attr, value = step["setattr"]
        setattr({"screen": screen, "cursor": screen.cursor, "stream": stream}[target], attr, value)
    elif "add_tabstop" in step:
        screen.tabstops.add(step["add_tabstop"])
    elif "put" in step:
        y, x, data, attrs = step["put"]
        screen.buffer[y][x] = lib.screens.Char(data, **attrs)
    else:
        raise ValueError(f"unknown step {step!r}")


def run_screen(lib: ModuleType, inp: Dict[str, Any], trace: bool) -> Dict[str, Any]:
    spec = inp["screen"]
    cls = screen_class(lib, spec["cls"], trace)
    with warnings.catch_warnings():
        warnings.simplefilter("ignore", DeprecationWarning)  # DiffScreen's, by design
        screen = cls(spec["columns"], spec["lines"], **spec["kwargs"])
    stream = None
    if inp["stream"] is not None:
        options = dict(inp["stream"])
        stream = getattr(lib, options.pop("cls"))(screen, **options)
    log = [[-1, list(screen.trace_log)]]
    errors = []
    for index, step in enumerate(inp["steps"]):
        screen.trace_log.clear()
        try:
            run_step(lib, step, screen, stream)
        except Exception as e:  # recorded, as the corpus does, and the next step follows
            errors.append([index, type(e).__name__, str(e)])
        log.append([index, list(screen.trace_log)])
    result = snapshot(lib, screen, stream)
    result["errors"] = errors
    if trace:
        result["trace"] = log
    return result


def attrs_of(char: Any, blank: Any) -> Dict[str, Any]:
    return {f: getattr(char, f) for f in char._fields[1:] if getattr(char, f) != getattr(blank, f)}


def row_cells(row: Any, blank: Any) -> Dict[Any, List[Any]]:
    return {x: [cell.data, attrs_of(cell, blank)] for x, cell in row.items()}


def snapshot(lib: ModuleType, screen: Any, stream: Optional[Any]) -> Dict[str, Any]:
    """The fields of spec 10 section 1.2. ``buffer`` is read before ``display`` creates rows."""
    blank = lib.screens.Char(" ")
    snap: Dict[str, Any] = {"columns": screen.columns, "lines": screen.lines}
    snap["buffer"] = {y: row_cells(row, blank) for y, row in screen.buffer.items()}
    try:
        snap["display"] = list(screen.display)
    except Exception as e:  # part of the contract (spec 02)
        snap["display_error"] = [type(e).__name__, str(e)]
    c = screen.cursor
    snap["cursor"] = {"x": c.x, "y": c.y, "hidden": c.hidden, "data": c.attrs.data,
                      "attrs": attrs_of(c.attrs, blank)}
    for attr in ("dirty", "mode", "tabstops"):
        snap[attr] = sorted(getattr(screen, attr))
    snap["margins"] = None if screen.margins is None else list(screen.margins)
    snap["charset"] = screen.charset
    snap["g0"], snap["g1"] = MAP_NAMES.get(screen.g0_charset), MAP_NAMES.get(screen.g1_charset)
    for attr in ("title", "icon_name", "saved_columns"):
        snap[attr] = getattr(screen, attr)
    snap["savepoints"] = [
        {"x": s.cursor.x, "y": s.cursor.y, "hidden": s.cursor.hidden,
         "attrs": attrs_of(s.cursor.attrs, blank), "g0": MAP_NAMES.get(s.g0_charset),
         "g1": MAP_NAMES.get(s.g1_charset), "charset": s.charset, "origin": s.origin, "wrap": s.wrap}
        for s in screen.savepoints
    ]
    snap["default_char_reverse"] = screen.default_char.reverse
    snap["replies"] = list(screen.replies)
    if isinstance(screen, lib.HistoryScreen):
        h = screen.history
        snap["history"] = {"position": h.position, "size": h.size, "ratio": h.ratio,
                           "top_maxlen": h.top.maxlen, "bottom_maxlen": h.bottom.maxlen,
                           "top": [row_cells(r, blank) for r in h.top],
                           "bottom": [row_cells(r, blank) for r in h.bottom]}
    if stream is not None:
        snap["use_utf8"] = stream.use_utf8
    return snap
