"""Streams: ``Stream`` parses text, ``ByteStream`` decodes bytes first (spec 03).

The parser and the UTF-8 decoder are the extension's ``StreamCore``. The dispatch tables are
class attributes, as in pyte: ``attach`` reads ``basic``, ``escape``, ``sharp``, ``csi`` and
``events`` from ``type(self)``, so a subclass may add, remap or remove entries. ``ESC % x``
calls the stream's own ``select_other_charset(x)``.
"""

from __future__ import annotations

from typing import Any, ClassVar, Dict, FrozenSet, Optional

from . import _tables
from ._vtgrid import StreamCore


class Stream(StreamCore):
    """Parses text into calls on a listener (normally a :class:`~vtgrid.Screen`).

    ``strict`` makes ``attach`` check up front that the listener has every name in ``events``.
    """

    basic: ClassVar[Dict[str, str]] = dict(_tables.BASIC)
    escape: ClassVar[Dict[str, str]] = dict(_tables.ESCAPE)
    sharp: ClassVar[Dict[str, str]] = dict(_tables.SHARP)
    csi: ClassVar[Dict[str, str]] = dict(_tables.CSI)
    events: ClassVar[FrozenSet[str]] = _tables.EVENTS

    def __init__(self, screen: Optional[object] = None, strict: bool = True) -> None:
        self.strict = strict
        self.use_utf8 = True
        if screen is not None:
            self.attach(screen)

    def feed(self, data: str) -> None:
        """Parse ``data``; state carries over to the next call, text runs do not."""
        self._feed_text(data)

    def select_other_charset(self, code: str) -> None:
        """``ESC % code``: no effect on a text stream."""


class ByteStream(Stream):
    """A :class:`Stream` fed bytes: UTF-8 (errors replaced) until ``ESC % @`` selects Latin-1."""

    def __init__(self, *args: Any, **kwargs: Any) -> None:
        super().__init__(*args, **kwargs)

    def feed(self, data: bytes) -> None:  # type: ignore[override]
        """Decode ``data`` as ``use_utf8`` was on entry, then parse it."""
        self._feed_bytes(data)

    def select_other_charset(self, code: str) -> None:
        """``ESC % @`` selects Latin-1, ``ESC % G`` and ``ESC % 8`` UTF-8; others are ignored."""
        if code == "@":
            self.use_utf8 = False
        elif code in ("G", "8"):
            self.use_utf8 = True
