"""The public surface of spec 01, 02 and 08: names, signatures, constants, value types, reprs."""

from __future__ import annotations

import inspect
from typing import Any, Callable, Dict

import pytest

import vtgrid
from harness import CONSTANTS
from vtgrid import _version, charsets, control, escape, graphics, modes, screens, streams
from vtgrid.screens import Char, Cursor, History, Margins, Savepoint, StaticDefaultDict

MODULES = {"modes": modes, "control": control, "escape": escape, "graphics": graphics,
           "charsets": charsets}
SCREEN_METHODS = {
    "draw": "data", "set_title": "param", "set_icon_name": "param", "carriage_return": "",
    "index": "", "reverse_index": "", "linefeed": "", "tab": "", "backspace": "",
    "save_cursor": "", "restore_cursor": "", "reset": "", "bell": "*args",
    "insert_lines": "count=None", "delete_lines": "count=None", "insert_characters": "count=None",
    "delete_characters": "count=None", "erase_characters": "count=None",
    "erase_in_line": "how=0, private=False", "erase_in_display": "how=0, *args, **kwargs",
    "set_tab_stop": "", "clear_tab_stop": "how=0", "ensure_hbounds": "",
    "ensure_vbounds": "use_margins=None", "cursor_up": "count=None", "cursor_up1": "count=None",
    "cursor_down": "count=None", "cursor_down1": "count=None", "cursor_back": "count=None",
    "cursor_forward": "count=None", "cursor_position": "line=None, column=None",
    "cursor_to_column": "column=None", "cursor_to_line": "line=None", "alignment_display": "",
    "select_graphic_rendition": "*attrs", "set_margins": "top=None, bottom=None",
    "set_mode": "*modes, **kwargs", "reset_mode": "*modes, **kwargs", "define_charset": "code, mode",
    "shift_in": "", "shift_out": "", "resize": "lines=None, columns=None",
    "report_device_attributes": "mode=0, **kwargs", "report_device_status": "mode",
    "write_process_input": "data", "debug": "*args, **kwargs",
}
HISTORY_METHODS = {"before_event": "event", "after_event": "event", "prev_page": "",
                   "next_page": "", "index": "", "reverse_index": "", "reset": "",
                   "erase_in_display": "how=0, *args, **kwargs"}


def params(fn: Callable[..., Any], drop_self: bool = False) -> str:
    """A signature as 'a, b=1, *args, **kwargs' (annotations ignored, '/' kept if present)."""
    found = list(inspect.signature(fn).parameters.values())[1 if drop_self else 0:]
    out = []
    for p in found:
        text = {p.VAR_POSITIONAL: "*", p.VAR_KEYWORD: "**"}.get(p.kind, "") + p.name
        if p.default is not p.empty:
            text += "=" + repr(p.default)
        out.append(text)
        if p.kind is p.POSITIONAL_ONLY:
            out.append("/")
    return ", ".join(out)


def test_package_surface() -> None:
    assert vtgrid.__all__ == ("Screen", "DiffScreen", "HistoryScreen", "DebugScreen", "Stream",
                              "ByteStream")
    assert tuple(CONSTANTS["pyte.__all__"]) == vtgrid.__all__
    for name in vtgrid.__all__:
        home = streams if name.endswith("Stream") else screens
        assert getattr(vtgrid, name) is getattr(home, name)
    for module in ("charsets", "control", "escape", "graphics", "modes", "screens", "streams"):
        assert getattr(vtgrid, module).__name__ == "vtgrid." + module
    assert not hasattr(vtgrid, "__version__")  # pyte has none (spec 01)
    assert _version.compat_version == "0.8.2"
    for name in ("Char", "Cursor", "Margins", "Savepoint", "StaticDefaultDict", "Screen",
                 "DiffScreen", "History", "HistoryScreen", "DebugEvent", "DebugScreen"):
        assert getattr(screens, name).__module__ == "vtgrid.screens"


@pytest.mark.parametrize("section", sorted(MODULES))
def test_constants_equal_the_recorded_values(section: str) -> None:
    for name, value in CONSTANTS["pyte." + section].items():
        actual = getattr(MODULES[section], name)
        if name == "MAPS":
            assert actual == {code: getattr(charsets, ref) for code, ref in value.items()}
            assert all(actual[code] is getattr(charsets, ref) for code, ref in value.items())
        elif isinstance(value, dict):
            assert actual == {int(k): v for k, v in value.items()}, name
            assert list(actual) == [int(k) for k in value], name
        elif name == "valuerange":
            assert actual == tuple(value) and isinstance(actual, tuple)
        else:
            assert actual == value and type(actual) is type(value), name


def test_constant_identities_and_leaks() -> None:
    assert control.CSI is control.CSI_C0 and control.ST is control.ST_C0
    assert control.OSC is control.OSC_C0
    assert graphics.FG is graphics.FG_ANSI and graphics.BG is graphics.BG_ANSI
    assert graphics.BG_AIXTERM[105] == "bfightmagenta"
    assert (graphics.i, graphics.r, graphics.g, graphics.b, graphics.v) == (23, 255, 255, 255, 238)
    assert len(graphics.FG_BG_256) == 256 and graphics.FG_BG_256[-1] == "eeeeee"
    assert charsets.LAT1_MAP == "".join(map(chr, range(256)))
    assert all(len(m) == 256 for m in charsets.MAPS.values())
    assert modes.DECAWM == 7 << 5 and modes.DECTCEM == 25 << 5


def test_stream_tables() -> None:
    recorded = CONSTANTS["pyte.streams.Stream"]
    for name in ("basic", "escape", "sharp", "csi"):
        table = getattr(vtgrid.Stream, name)
        assert table == recorded[name] and list(table) == list(recorded[name]), name
    assert vtgrid.Stream.events == frozenset(recorded["events"])
    assert isinstance(vtgrid.Stream.events, frozenset)
    assert vtgrid.ByteStream.csi is vtgrid.Stream.csi


@pytest.mark.parametrize("name", sorted(SCREEN_METHODS))
def test_screen_method_signatures(name: str) -> None:
    assert params(getattr(vtgrid.Screen, name), drop_self=True) == SCREEN_METHODS[name]


@pytest.mark.parametrize("name", sorted(HISTORY_METHODS))
def test_history_method_signatures(name: str) -> None:
    method = inspect.getattr_static(vtgrid.HistoryScreen, name)
    assert params(method, drop_self=True) == HISTORY_METHODS[name]


def test_class_and_function_signatures() -> None:
    expected: Dict[Callable[..., Any], str] = {
        vtgrid.Screen: "columns, lines",
        vtgrid.HistoryScreen: "columns, lines, history=100, ratio=0.5",
        vtgrid.DiffScreen: "*args, **kwargs",
        vtgrid.Stream: "screen=None, strict=True",
        vtgrid.ByteStream: "*args, **kwargs",
        vtgrid.dis: "chars",
        screens.DebugEvent.from_string: "line",
        StaticDefaultDict: "default",
        Margins: "top, bottom",
        Savepoint: "cursor, g0_charset, g1_charset, charset, origin, wrap",
        History: "top, bottom, ratio, size, position",
        screens.DebugEvent: "name, args, kwargs",
    }
    for fn, shape in expected.items():
        assert params(fn) == shape, fn
    for name, shape in (("attach", "screen"), ("detach", "screen"), ("feed", "data"),
                        ("select_other_charset", "code")):
        assert params(getattr(vtgrid.Stream, name), drop_self=True) == shape
    assert params(vtgrid.ByteStream.feed, drop_self=True) == "data"
    assert params(vtgrid.DebugScreen.only_wrapper, drop_self=True) == "attr"
    debug = inspect.signature(vtgrid.DebugScreen).parameters
    assert list(debug) == ["to", "only"] and debug["only"].default == ()
    assert hasattr(debug["to"].default, "write")
    assert params(Cursor) == "x, y, attrs=" + repr(Char(" "))


def test_char_is_a_namedtuple() -> None:
    assert Char._fields == ("data", "fg", "bg", "bold", "italics", "underscore", "strikethrough",
                            "reverse", "blink")
    a = Char("a")
    assert a == ("a", "default", "default", False, False, False, False, False, False)
    assert repr(a) == ("Char(data='a', fg='default', bg='default', bold=False, italics=False, "
                       "underscore=False, strikethrough=False, reverse=False, blink=False)")
    assert a._replace(fg="red").fg == "red" and a._asdict()["bg"] == "default"
    assert hash(a) == hash(tuple(a)) and Char("a") < Char("b") and isinstance(a, tuple)


def test_cursor() -> None:
    c = Cursor(1, 2)
    assert (c.x, c.y, c.attrs, c.hidden) == (1, 2, Char(" "), False)
    assert Cursor.__slots__ == ("x", "y", "attrs", "hidden")
    assert Cursor(0, 0).attrs is Cursor(5, 5).attrs
    with pytest.raises(AttributeError, match="'Cursor' object has no attribute 'foo'"):
        c.foo = 1  # type: ignore[attr-defined]
    assert c != Cursor(1, 2) and repr(c).startswith("<vtgrid.screens.Cursor object at 0x")


def test_static_default_dict() -> None:
    row: StaticDefaultDict[int, str] = StaticDefaultDict("d")
    assert row[5] == "d" and 5 not in row and len(row) == 0 and row.default == "d"
    assert row.get(5) is None and row.pop(5, "x") == "x"
    with pytest.raises(KeyError):
        row.pop(5)
    row[1] = "a"
    assert dict(row) == {1: "a"} and isinstance(row, dict)
