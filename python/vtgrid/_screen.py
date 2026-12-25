"""``Screen``: pyte's screen class over the extension's ``ScreenBase``.

Everything a handler does happens in the extension. This class adds what pyte's ``Screen`` has
beyond the handlers: the constructor, ``repr`` and the ``display`` and ``default_char``
properties. The state users touch (``cursor``, ``mode``, ``dirty``, ...) is ordinary instance
attributes, written by ``reset()`` and the handlers; see docs/design/02-architecture.md.
"""

from __future__ import annotations

from typing import TYPE_CHECKING, List, Optional, Set

from . import charsets
from ._types import Char, Cursor, History, Margins, Savepoint, StaticDefaultDict
from ._view import ViewBuffer, ViewRow
from ._vtgrid import ScreenBase, register_types
from .modes import DECSCNM

register_types(
    char=Char,
    cursor=Cursor,
    margins=Margins,
    savepoint=Savepoint,
    history=History,
    static_default_dict=StaticDefaultDict,
    maps=charsets.MAPS,
    view_row=ViewRow,
    view_buffer=ViewBuffer,
)


class Screen(ScreenBase):
    """An in-memory VT100/xterm screen of ``columns`` by ``lines`` cells.

    Feed it through a :class:`~vtgrid.Stream`; read ``display``, ``buffer``, ``cursor`` and
    ``dirty``. Subclasses may override any handler: the stream and the screen's own methods call
    handlers by ordinary attribute lookup, as pyte's do.
    """

    if TYPE_CHECKING:
        columns: int
        lines: int
        cursor: Cursor
        mode: Set[int]
        dirty: Set[int]
        tabstops: Set[int]
        savepoints: List[Savepoint]
        margins: Optional[Margins]
        charset: int
        g0_charset: str
        g1_charset: str
        title: str
        icon_name: str
        saved_columns: Optional[int]

    def __init__(self, columns: int, lines: int) -> None:
        self.savepoints = []
        self.columns = columns
        self.lines = lines
        self.reset()

    def __repr__(self) -> str:
        return f"{type(self).__name__}({self.columns}, {self.lines})"

    @property
    def display(self) -> List[str]:
        """The visible lines as text; a wide character's placeholder cell is skipped."""
        return self._display()

    @property
    def default_char(self) -> Char:
        """The blank cell: reverse video exactly while DECSCNM is set."""
        return Char(data=" ", fg="default", bg="default", reverse=DECSCNM in self.mode)
