"""``DebugScreen`` and ``DebugEvent`` (spec 08): record a session as JSON lines and replay it."""

from __future__ import annotations

import json
import sys
from typing import Callable, Mapping, NamedTuple, Sequence, TextIO

from ._tables import EVENTS


class DebugEvent(NamedTuple):
    """One recorded listener call: ``str(event)`` is its JSON line, ``event(screen)`` replays it."""

    name: str
    args: Sequence[object]
    kwargs: Mapping[str, object]

    @staticmethod
    def from_string(line: str) -> DebugEvent:
        return DebugEvent(*json.loads(line))

    def __str__(self) -> str:
        return json.dumps(self)

    def __call__(self, screen: object) -> object:
        handler: Callable[..., object] = getattr(screen, self.name)
        return handler(*self.args, **self.kwargs)


class DebugScreen:
    """A listener that writes every event it receives to ``to`` as a JSON line.

    It is not a ``Screen``: it has no state. If ``only`` is non-empty, events not named in it are
    accepted and ignored. Any name in ``Stream.events`` is an attribute; others raise.
    """

    def __init__(self, to: TextIO = sys.stderr, only: Sequence[str] = ()) -> None:
        self.to = to
        self.only = only

    def only_wrapper(self, attr: str) -> Callable[..., None]:
        def wrapper(*args: object, **kwargs: object) -> None:
            if not self.only or attr in self.only:
                self.to.write(json.dumps([attr, list(args), kwargs]) + "\n")

        return wrapper

    def __getattr__(self, attr: str) -> Callable[..., None]:
        if attr not in EVENTS:
            raise AttributeError(f"'{type(self).__name__}' object has no attribute '{attr}'")
        return self.only_wrapper(attr)
