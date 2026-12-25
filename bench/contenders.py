"""The packages compared. Each contender builds a screen of the workload's size and class and a
byte stream attached to it, then feeds it every chunk, the way callers use these libraries."""

from dataclasses import dataclass
from importlib import import_module
from importlib.metadata import version
from typing import Any, Callable, List, Tuple

Feed = Callable[[List[bytes]], Any]

# Scrollback kept by the HistoryScreen workload, the same for every contender.
HISTORY = 1000


@dataclass(frozen=True)
class Contender:
    id: str
    version: str
    make: Callable[[str, int, int], Tuple[Any, Feed]]


def _overridden(module: Any) -> type:
    # A subclass that overrides one handler and defers to the base class: the common way users
    # observe a screen, and the case that cannot take a library's fast path.
    class OverriddenScreen(module.Screen):  # type: ignore[misc, name-defined]
        drawn = 0

        def draw(self, data: str) -> None:
            self.drawn += len(data)
            super().draw(data)

    return OverriddenScreen


def _screen_maker(name: str) -> Callable[[str, int, int], Tuple[Any, Feed]]:
    def make(kind: str, columns: int, lines: int) -> Tuple[Any, Feed]:
        module = import_module(name)
        if kind == "Screen":
            screen = module.Screen(columns, lines)
        elif kind == "HistoryScreen":
            screen = module.HistoryScreen(columns, lines, history=HISTORY)
        elif kind == "OverriddenScreen":
            screen = _overridden(module)(columns, lines)
        else:
            raise SystemExit(f"unknown screen kind {kind}")
        stream = module.ByteStream(screen)

        def feed(chunks: List[bytes]) -> None:
            for chunk in chunks:
                stream.feed(chunk)
        return screen, feed
    return make


def load(name: str) -> Contender:
    if name in ("vtgrid", "pyte"):
        return Contender(name, version(name), _screen_maker(name))
    raise SystemExit(f"unknown contender {name}")
