"""vtgrid: an in-memory VT100/xterm screen with the interface and behaviour of pyte 0.8.2.

Migration is one import: ``import vtgrid as pyte``.
"""

from __future__ import annotations

import sys
from typing import Union

from . import charsets as charsets
from . import control as control
from . import escape as escape
from . import graphics as graphics
from . import modes as modes
from . import screens as screens
from . import streams as streams
from .screens import DebugScreen as DebugScreen
from .screens import DiffScreen as DiffScreen
from .screens import HistoryScreen as HistoryScreen
from .screens import Screen as Screen
from .streams import ByteStream as ByteStream
from .streams import Stream as Stream

__all__ = ("Screen", "DiffScreen", "HistoryScreen", "DebugScreen", "Stream", "ByteStream")


def dis(chars: Union[bytes, str]) -> None:
    """Print, one JSON line each, the listener calls ``chars`` produces; then an empty line."""
    screen = DebugScreen(to=sys.stdout)
    if isinstance(chars, bytes):
        ByteStream(screen).feed(chars)
    else:
        Stream(screen).feed(chars)
    print()
