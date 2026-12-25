"""Differential tests: vtgrid against pyte 0.8.2, imported as a black-box oracle.

pyte is installed only in CI's differential job (``pip install pyte==0.8.2 wcwidth==0.9.6``);
without it these tests skip, and that job fails on any skip. Seeded random token soups, cut at
random points, go to both libraries through the corpus runner (tests/harness.py): listener call
lists, the full screen state, and every self-call through a tracing subclass are compared.

Clean room: the oracle is only called. Every call into it is wrapped so that an exception is
reduced to its type and message; no traceback (which would print oracle source) is shown.
"""

from __future__ import annotations

import base64
import importlib.metadata
import os
import random
from types import ModuleType
from typing import Any, Callable, Dict

import pytest

import tokens
import vtgrid
from compare import differences
from harness import run_dispatch, run_screen

try:
    PYTE_VERSION = importlib.metadata.version("pyte")
except importlib.metadata.PackageNotFoundError:
    pytest.skip("pyte 0.8.2 is not installed (the differential CI job installs it)",
                allow_module_level=True)
import pyte  # noqa: E402

if PYTE_VERSION != "0.8.2" or getattr(pyte, "Screen", None) is vtgrid.Screen:
    raise RuntimeError(f"the oracle must be pyte 0.8.2 itself, found {PYTE_VERSION} at {pyte.__file__}")

CHUNKS = 8
# 2,000 cases per kind keep CI quick; VTGRID_DIFF_CASES=100000 searches deeper.
CASES_PER_CHUNK = int(os.environ.get("VTGRID_DIFF_CASES", "2000")) // CHUNKS
# The first seed; 0 replays the CI corpus, another value (VTGRID_DIFF_SEED) searches afresh.
FIRST_SEED = int(os.environ.get("VTGRID_DIFF_SEED", "0"))
KINDS = {
    "screen": dict(history=False, binary=False, trace=False),
    "screen-bytes": dict(history=False, binary=True, trace=False),
    "screen-traced": dict(history=False, binary=False, trace=True),
    "history": dict(history=True, binary=False, trace=False),
    "history-traced": dict(history=True, binary=True, trace=True),
}


def guarded(fn: Callable[[], Dict[str, Any]]) -> Dict[str, Any]:
    """Runs ``fn``; an exception escaping the runner becomes a value, never a traceback."""
    try:
        return fn()
    except Exception as e:  # compared like any other result
        return {"escaped": [type(e).__name__, str(e)]}


def both(run: Callable[[ModuleType], Dict[str, Any]]) -> Dict[str, Dict[str, Any]]:
    return {"pyte": guarded(lambda: run(pyte)), "vtgrid": guarded(lambda: run(vtgrid))}


@pytest.mark.parametrize("chunk", range(CHUNKS))
@pytest.mark.parametrize("kind", sorted(KINDS))
def test_screens_match(kind: str, chunk: int) -> None:
    options = KINDS[kind]
    start = FIRST_SEED + chunk * CASES_PER_CHUNK
    for seed in range(start, start + CASES_PER_CHUNK):
        rng = random.Random(f"{kind}:{seed}")
        inp = tokens.screen_case(rng, history=options["history"], binary=options["binary"])
        results = both(lambda lib: run_screen(lib, inp, trace=options["trace"]))
        diffs = differences(results["pyte"], results["vtgrid"], strict_messages=False)
        assert not diffs, f"{kind} seed {seed}, input {inp!r}:\n" + "\n".join(diffs)


@pytest.mark.parametrize("chunk", range(CHUNKS))
@pytest.mark.parametrize("stream", ["Stream", "ByteStream"])
def test_listener_calls_match(stream: str, chunk: int) -> None:
    start = FIRST_SEED + chunk * CASES_PER_CHUNK
    for seed in range(start, start + CASES_PER_CHUNK):
        rng = random.Random(f"dispatch-{stream}:{seed}")
        data = tokens.soup(rng, rng.randint(1, 60))
        if stream == "ByteStream":
            pieces = tokens.split(rng, data.encode("utf-8"))
            chunks = [{"feed_b64": base64.b64encode(p).decode()} for p in pieces]
        else:
            chunks = [{"feed": p} for p in tokens.split(rng, data)]
        attrs = {"use_utf8": False} if rng.random() < 0.1 else {}
        inp = {"stream": stream, "stream_attrs": attrs, "chunks": chunks}
        results = both(lambda lib: run_dispatch(lib, inp))
        diffs = differences(results["pyte"], results["vtgrid"], strict_messages=False)
        assert not diffs, f"{stream} seed {seed}, input {inp!r}:\n" + "\n".join(diffs)
