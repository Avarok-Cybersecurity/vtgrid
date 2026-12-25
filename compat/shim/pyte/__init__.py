"""Test-only shim: makes ``import pyte`` (and ``pyte.screens``, ``pyte.streams``, ...) resolve to
vtgrid, so that pyte's own test suite can run against it (compat/run-upstream-suite.sh). Never
installed or shipped."""

import sys

import vtgrid
from vtgrid import (  # noqa: F401
    ByteStream,
    DebugScreen,
    DiffScreen,
    HistoryScreen,
    Screen,
    Stream,
    charsets,
    control,
    dis,
    escape,
    graphics,
    modes,
    screens,
    streams,
)

for _name in ("charsets", "control", "escape", "graphics", "modes", "screens", "streams"):
    sys.modules[__name__ + "." + _name] = sys.modules["vtgrid." + _name]

__all__ = vtgrid.__all__
