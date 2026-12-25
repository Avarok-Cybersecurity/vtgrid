"""The ``buffer`` and ``history`` objects as user code holds them (spec 02 "Buffer model", spec 07):
rows read earlier show later writes, writes into the buffer reach the screen, and the history
deques are the same objects across feeds. Each expectation was checked against pyte 0.8.2."""

from __future__ import annotations

import vtgrid
from vtgrid.screens import Char


def text(row: object, columns: int) -> str:
    return "".join(row[x].data for x in range(columns))  # type: ignore[index]


def test_a_held_row_shows_later_writes() -> None:
    s = vtgrid.Screen(5, 3)
    st = vtgrid.Stream(s)
    st.feed("ab")
    row = s.buffer[0]
    st.feed("\rxy")
    assert text(row, 5) == "xy   "
    st.feed("\x1b[2J")
    assert [row[x].data for x in sorted(row)] == [" ", " "]


def test_writes_into_the_buffer_reach_the_screen() -> None:
    s = vtgrid.Screen(5, 3)
    st = vtgrid.Stream(s)
    s.buffer[1][2] = Char("Q")
    assert s.display == ["     ", "  Q  ", "     "]
    st.feed("\n\x1b[3Gz")
    assert s.display == ["     ", "  z  ", "     "]


def test_a_row_scrolled_off_keeps_its_cells() -> None:
    s = vtgrid.Screen(5, 3)
    st = vtgrid.Stream(s)
    st.feed("\n  z")
    r1 = s.buffer[1]
    st.feed("\n\n\n")
    assert r1 is not s.buffer[0] and text(r1, 5) == "  z  "


def test_held_history_deques_fill() -> None:
    h = vtgrid.HistoryScreen(3, 2, history=4)
    st = vtgrid.Stream(h)
    top = h.history.top
    st.feed("a\r\nb\r\nc\r\nd\r\n")
    assert [r[0].data for r in top] == ["a", "b", "c"] and h.history.top is top


def test_a_row_inserted_without_setitem_reaches_the_screen() -> None:
    # Newer CPythons insert defaultdict's missing rows without calling ``__setitem__``; a row
    # placed by ``dict.__setitem__`` exercises the same path on every version.
    s = vtgrid.Screen(3, 2)
    row = s.buffer.default_factory()  # type: ignore[misc]
    row[0] = Char("x")
    dict.__setitem__(s.buffer, 1, row)
    assert s.display == ["   ", "x  "]
