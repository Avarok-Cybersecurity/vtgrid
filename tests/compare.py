"""Compares a recorded (or oracle) result with vtgrid's, field by field.

Exception types are always compared. Messages are compared exactly when ``strict_messages``
(the conformance test on the interpreter the corpus was recorded on) or when CPython did not
word them; otherwise a message CPython wrote is excused, since its text changes between versions.
"""

from __future__ import annotations

from typing import Any, Dict, List

from harness import CPYTHON_WORDED, canonical

_MISSING = "<missing>"


def cells_map(cells: List[List[Any]]) -> Dict[Any, List[Any]]:
    """A corpus row, ``[[x, data], [x, data, {attr: value}], ...]``, as {x: [data, attrs]}."""
    return {c[0]: [c[1], c[2] if len(c) > 2 else {}] for c in cells}


def expected_form(expected: Dict[str, Any]) -> Dict[str, Any]:
    """The corpus's ``expected`` with rows as mappings, as :func:`harness.snapshot` gives them."""
    want = dict(expected)
    if "buffer" in want:
        want["buffer"] = {y: cells_map(cells) for y, cells in want["buffer"]}
    if "history" in want:
        history = dict(want["history"])
        history["top"] = [cells_map(r) for r in history["top"]]
        history["bottom"] = [cells_map(r) for r in history["bottom"]]
        want["history"] = history
    return want


def _excuse(want: List[Any], got: List[Any], strict_messages: bool) -> None:
    """``want``/``got`` end with [type, message]; copy the message over when it is excused."""
    if strict_messages or len(want) != len(got) or want[:-1] != got[:-1]:
        return
    if isinstance(want[-1], str) and CPYTHON_WORDED.search(want[-1]):
        got[-1] = want[-1]


def _reconcile(want: Dict[str, Any], got: Dict[str, Any], strict_messages: bool) -> None:
    for w, g in zip(want.get("errors") or [], got.get("errors") or []):
        _excuse(w, g, strict_messages)
    if "display_error" in want and "display_error" in got:
        _excuse(want["display_error"], got["display_error"], strict_messages)
    for w, g in zip(want.get("calls") or [], got.get("calls") or []):
        if w[0] == g[0] == "EXCEPTION":
            _excuse(w[1], g[1], strict_messages)


def _short(value: object, limit: int = 600) -> str:
    text = repr(value)
    return text if len(text) <= limit else text[:limit] + "..."


def differences(want: Dict[str, Any], got: Dict[str, Any], strict_messages: bool) -> List[str]:
    """One line per field whose values differ; empty when everything matches."""
    w, g = canonical(want), canonical(got)
    _reconcile(w, g, strict_messages)
    out = []
    for key in sorted(set(w) | set(g)):
        if w.get(key, _MISSING) != g.get(key, _MISSING):
            out.append(f"{key}:\n  want {_short(w.get(key, _MISSING))}\n  got  {_short(g.get(key, _MISSING))}")
    return out
