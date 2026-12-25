"""The value types of ``vtgrid.screens`` (spec 02): plain Python objects users read and write.

They are defined here, apart from the screen classes, so that the extension can be handed them
before any screen exists; ``vtgrid.screens`` re-exports them under pyte's module name.
"""

from __future__ import annotations

from collections import deque
from typing import Dict, NamedTuple, TypeVar

KT = TypeVar("KT")
VT = TypeVar("VT")


class Char(NamedTuple):
    """One cell: a character (or grapheme) and its rendition. Colours are strings."""

    data: str
    fg: str = "default"
    bg: str = "default"
    bold: bool = False
    italics: bool = False
    underscore: bool = False
    strikethrough: bool = False
    reverse: bool = False
    blink: bool = False


class Cursor:
    """The cursor: position, the rendition new characters get, and visibility.

    ``x`` may equal ``columns`` (a pending wrap). The default ``attrs`` object is shared by every
    cursor made without one; it is only ever replaced, never mutated.
    """

    __slots__ = ("x", "y", "attrs", "hidden")

    def __init__(self, x: int, y: int, attrs: Char = Char(" ")) -> None:
        self.x = x
        self.y = y
        self.attrs = attrs
        self.hidden = False


class Margins(NamedTuple):
    """The scrolling region: 0-based, inclusive top and bottom lines."""

    top: int
    bottom: int


class Savepoint(NamedTuple):
    """What ``save_cursor`` stores: a copy of the cursor, the charsets and two mode flags."""

    cursor: Cursor
    g0_charset: str
    g1_charset: str
    charset: int
    origin: bool
    wrap: bool


class StaticDefaultDict(Dict[KT, VT]):
    """A ``dict`` whose missing keys read as ``default``; reading never inserts the key."""

    def __init__(self, default: VT) -> None:
        super().__init__()
        self.default = default

    def __missing__(self, key: KT) -> VT:
        return self.default


class History(NamedTuple):
    """``HistoryScreen`` scrollback: rows above (``top``) and below (``bottom``) the screen.

    ``position == size`` means the live screen is shown; paging replaces the tuple and keeps the
    two deques.
    """

    top: deque[StaticDefaultDict[int, Char]]
    bottom: deque[StaticDefaultDict[int, Char]]
    ratio: float
    size: int
    position: int

