"""``HistoryScreen``: a ``Screen`` with scrollback and paging (spec 07).

Paging, the history-keeping ``index``/``reverse_index``/``erase_in_display``/``reset`` and the
two hooks are the extension's ``_history_*``, ``_*_page`` and ``_*_event`` methods under pyte's
names. What stays in Python is the observable event wrapping: reading any event name (or
``prev_page``/``next_page``) from an instance returns a fresh function named ``inner`` that
calls ``before_event(name)``, the attribute, then ``after_event(name)``.
"""

from __future__ import annotations

from typing import Callable, FrozenSet

from ._screen import Screen
from ._tables import EVENTS
from ._vtgrid import ScreenBase

#: Every name whose attribute access is wrapped in the before/after hooks.
WRAPPED: FrozenSet[str] = EVENTS | {"prev_page", "next_page"}


def event_wrapper(screen: HistoryScreen, event: str, original: Callable[..., object]) -> Callable[..., object]:
    """The per-access wrapper of spec 07. ``after_event`` is skipped if ``original`` raises.

    ``__wrapped__`` and ``__vtgrid_event__`` let the extension recognise a wrapper around the
    stock handler (and run the same hooks natively) instead of treating it as an override.
    """

    def inner(*args: object, **kwargs: object) -> object:
        screen.before_event(event)
        result = original(*args, **kwargs)
        screen.after_event(event)
        return result

    inner.__wrapped__ = original  # type: ignore[attr-defined]
    inner.__vtgrid_event__ = event  # type: ignore[attr-defined]
    return inner


class HistoryScreen(Screen):
    """A screen that keeps lines scrolled off the top (and bottom) and pages through them.

    ``history`` is the number of lines kept in each direction; ``ratio`` is the fraction of the
    screen one page moves.
    """

    def __init__(self, columns: int, lines: int, history: int = 100, ratio: float = 0.5) -> None:
        # The deques exist before Screen.__init__ calls reset(), which the hooks and the
        # history-clearing reset both read.
        self._enable_history(history, ratio)
        super().__init__(columns, lines)

    def __getattribute__(self, attr: str) -> object:
        value = super().__getattribute__(attr)
        if attr in WRAPPED:
            return event_wrapper(self, attr, value)
        return value

    index = ScreenBase._history_index
    reverse_index = ScreenBase._history_reverse_index
    erase_in_display = ScreenBase._history_erase_in_display
    reset = ScreenBase._history_reset
    prev_page = ScreenBase._prev_page
    next_page = ScreenBase._next_page
    before_event = ScreenBase._before_event
    after_event = ScreenBase._after_event
