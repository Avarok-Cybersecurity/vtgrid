"""The ``buffer`` view's row and buffer classes: plain ``dict`` subclasses that note changes.

The extension keeps the screen in Rust and shows it to Python as a ``defaultdict`` of rows, made
and refilled on demand (docs/design/02-architecture.md). User code may change that view as it may
change pyte's buffer; these classes record every change so that the extension imports it on its
next entry. The extension itself fills them through the C API, which records nothing.

``log`` is shared by every row and the buffer of one screen: ``log[0]`` is the screen's
``default_char`` (what a missing cell reads as), ``log[1]`` collects rows whose cells user code
changed, ``log[2]`` collects line keys whose rows user code assigned, created or removed.
"""

from __future__ import annotations

from collections import defaultdict
from typing import Any, Iterable, List, Mapping, Tuple, Union

from ._types import Char, StaticDefaultDict

Log = List[Any]
Pairs = Union[Mapping[Any, Any], Iterable[Tuple[Any, Any]]]


class ViewRow(StaticDefaultDict[int, Char]):
    """A row of the view: a missing cell reads as the screen's current ``default_char``."""

    def __init__(self, log: Log) -> None:
        dict.__init__(self)
        self._vt = log

    @property
    def default(self) -> Char:
        default: Char = self._vt[0]
        return default

    @default.setter
    def default(self, value: Char) -> None:
        # This row alone stops following the screen: its own log head, the same change lists.
        self._vt = [value, self._vt[1], self._vt[2]]

    def __missing__(self, key: int) -> Char:
        default: Char = self._vt[0]
        return default

    def _touched(self) -> None:
        self._vt[1].append(self)

    def __setitem__(self, key: int, value: Char) -> None:
        dict.__setitem__(self, key, value)
        self._touched()

    def __delitem__(self, key: int) -> None:
        dict.__delitem__(self, key)
        self._touched()

    def pop(self, *args: Any) -> Any:
        self._touched()
        return dict.pop(self, *args)

    def popitem(self) -> Tuple[int, Char]:
        self._touched()
        return dict.popitem(self)

    def clear(self) -> None:
        dict.clear(self)
        self._touched()

    def update(self, *args: Any, **kwargs: Any) -> None:
        dict.update(self, *args, **kwargs)
        self._touched()

    def setdefault(self, key: int, default: Any = None) -> Any:
        self._touched()
        return dict.setdefault(self, key, default)

    def __ior__(self, other: Any) -> ViewRow:  # type: ignore[override,misc]
        dict.update(self, other)
        self._touched()
        return self


class ViewBuffer(defaultdict):  # type: ignore[type-arg]
    """The view's ``buffer``: reading a missing line creates (and records) an empty row."""

    def __init__(self, log: Log) -> None:
        super().__init__(lambda: ViewRow(log))
        self._vt = log

    def _moved(self, key: Any) -> None:
        self._vt[2].append(key)

    def __missing__(self, key: Any) -> Any:
        # defaultdict's own __missing__ skips __setitem__ on newer CPythons; record it here.
        if self.default_factory is None:
            raise KeyError(key)
        row = self.default_factory()
        self[key] = row
        return row

    def __setitem__(self, key: Any, value: Any) -> None:
        dict.__setitem__(self, key, value)
        self._moved(key)

    def __delitem__(self, key: Any) -> None:
        dict.__delitem__(self, key)
        self._moved(key)

    def pop(self, *args: Any) -> Any:
        self._moved(args[0] if args else None)
        return dict.pop(self, *args)

    def popitem(self) -> Tuple[Any, Any]:
        self._moved(None)
        return dict.popitem(self)

    def clear(self) -> None:
        dict.clear(self)
        self._moved(None)

    def update(self, *args: Any, **kwargs: Any) -> None:
        dict.update(self, *args, **kwargs)
        self._moved(None)

    def setdefault(self, key: Any, default: Any = None) -> Any:
        self._moved(key)
        return dict.setdefault(self, key, default)

    def __ior__(self, other: Any) -> ViewBuffer:  # type: ignore[misc]
        dict.update(self, other)
        self._moved(None)
        return self
