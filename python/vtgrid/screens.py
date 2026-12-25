"""Screens: ``Screen``, ``HistoryScreen``, ``DiffScreen``, ``DebugScreen`` and their value types.

The module of pyte's name: every class pyte's ``screens`` defines is importable from here.
"""

from __future__ import annotations

import warnings
from typing import Any

from ._debug import DebugEvent as DebugEvent, DebugScreen as DebugScreen
from ._history import HistoryScreen as HistoryScreen
from ._screen import Screen as Screen
from ._types import (
    Char as Char,
    Cursor as Cursor,
    History as History,
    Margins as Margins,
    Savepoint as Savepoint,
    StaticDefaultDict as StaticDefaultDict,
)
from ._vtgrid import char_width as wcwidth  # noqa: F401  (pyte exposes wcwidth here, incidentally)


class DiffScreen(Screen):
    """Deprecated: ``Screen`` itself tracks dirty lines. Behaves exactly as ``Screen``."""

    def __init__(self, *args: Any, **kwargs: Any) -> None:
        # Text, category and stacklevel are pyte's (spec 08), down to the stale version.
        warnings.warn(
            "The functionality of ``DiffScreen` has been merged into "
            "``Screen`` and will be removed in 0.8.0. Please update your "
            "code accordingly.",
            DeprecationWarning,
        )
        super().__init__(*args, **kwargs)


# pyte defines all of these in its ``screens`` module; repr and pickling name it.
for _cls in (Char, Cursor, Margins, Savepoint, StaticDefaultDict, History, Screen, HistoryScreen,
             DebugEvent, DebugScreen):
    _cls.__module__ = __name__
del _cls
