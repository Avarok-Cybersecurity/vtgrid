"""Behaviour of the public objects themselves (spec 02, 03 and 08): initial screen state, reprs,
DiffScreen's warning, stream errors, HistoryScreen's wrapped attributes, DebugScreen, -m."""

from __future__ import annotations

import collections
import subprocess
import sys
import warnings

import pytest

import vtgrid
from vtgrid import charsets, screens
from vtgrid.screens import Char, History


def test_screen_initial_state() -> None:
    s = vtgrid.Screen(80, 24)
    assert repr(s) == "Screen(80, 24)" and repr(vtgrid.HistoryScreen(4, 2)) == "HistoryScreen(4, 2)"
    assert isinstance(s.buffer, collections.defaultdict) and len(s.buffer) == 0
    assert s.dirty == set(range(24)) and s.mode == {224, 800} and s.margins is None
    assert s.charset == 0 and s.g0_charset is charsets.LAT1_MAP and s.g1_charset is charsets.VT100_MAP
    assert s.tabstops == set(range(8, 80, 8)) and s.savepoints == []
    assert (s.title, s.icon_name, s.saved_columns) == ("", "", None)
    assert (s.cursor.x, s.cursor.y, s.cursor.attrs, s.cursor.hidden) == (0, 0, Char(" "), False)
    assert s.default_char == Char(" ") and s.display == [" " * 80] * 24
    assert s != vtgrid.Screen(80, 24)
    with pytest.raises(AttributeError):
        s.display = []  # type: ignore[misc]
    with pytest.raises(TypeError, match="'float' object cannot be interpreted as an integer"):
        vtgrid.Screen(80.0, 24)  # type: ignore[arg-type]
    assert vtgrid.Screen(0, 0).display == []


def test_diffscreen_warns_from_vtgrid() -> None:
    with warnings.catch_warnings(record=True) as caught:
        warnings.simplefilter("always")
        screen = vtgrid.DiffScreen(4, 2)
    assert [w.category for w in caught] == [DeprecationWarning]
    assert str(caught[0].message) == (
        "The functionality of ``DiffScreen` has been merged into ``Screen`` and will be removed "
        "in 0.8.0. Please update your code accordingly.")
    assert caught[0].filename == screens.__file__
    assert vtgrid.DiffScreen.__mro__[1] is vtgrid.Screen and repr(screen) == "DiffScreen(4, 2)"


def test_streams_and_listeners() -> None:
    with pytest.raises(RuntimeError, match="^Listener is not set$"):
        vtgrid.Stream().feed("x")
    with pytest.raises(TypeError, match=r"^<object object at 0x[0-9a-fA-F]+> is missing \w+$"):
        vtgrid.Stream(object())
    with pytest.raises(AttributeError):
        vtgrid.Stream(object(), strict=False)
    with pytest.raises(TypeError):
        vtgrid.ByteStream(use_utf8=True)
    screen = vtgrid.Screen(4, 2)
    stream = vtgrid.Stream(screen)
    assert (stream.listener, stream.strict, stream.use_utf8) == (screen, True, True)
    stream.detach(vtgrid.Screen(4, 2))
    assert stream.listener is screen
    stream.detach(screen)
    assert stream.listener is None
    with pytest.raises(TypeError, match="^can't concat str to bytes$"):
        vtgrid.ByteStream(screen).feed("x")  # type: ignore[arg-type]


def test_history_attribute_access_is_wrapped() -> None:
    screen = vtgrid.HistoryScreen(4, 2, history=3, ratio=0.5)
    assert screen.draw.__name__ == "inner" and screen.draw is not screen.draw
    assert screen.prev_page.__name__ == "inner"
    assert screen.ensure_hbounds.__name__ != "inner" and isinstance(screen.display, list)
    h = screen.history
    assert isinstance(h, History) and (h.size, h.position, h.ratio) == (3, 3, 0.5)
    assert h.top.maxlen == h.bottom.maxlen == 3


def test_debug_screen_and_event() -> None:
    debug = vtgrid.DebugScreen(only=["draw"])
    assert vtgrid.DebugScreen.__mro__ == (vtgrid.DebugScreen, object)
    assert [n for n in dir(debug) if not n.startswith("__")] == ["only", "only_wrapper", "to"]
    with pytest.raises(AttributeError, match="^'DebugScreen' object has no attribute 'foo'$"):
        debug.foo  # noqa: B018
    event = screens.DebugEvent.from_string('["cursor_position", [2, 3], {}]')
    assert event == ("cursor_position", [2, 3], {}) and str(event) == '["cursor_position", [2, 3], {}]'
    screen = vtgrid.Screen(5, 5)
    assert event(screen) is None and (screen.cursor.y, screen.cursor.x) == (1, 2)


def test_python_dash_m() -> None:
    run = [sys.executable, "-m", "vtgrid"]
    out = subprocess.run(run + ["a b", "c"], capture_output=True, text=True, check=True)
    assert out.stdout == '["draw", ["a bc"], {}]\n\n'
    out = subprocess.run(run, input="a\x1b[1m", capture_output=True, text=True, check=True)
    assert out.stdout == '["draw", ["a"], {}]\n["select_graphic_rendition", [1], {}]\n\n'
