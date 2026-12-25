"""Replays every case of the black-box corpus, docs/spec/conformance/*.jsonl, against vtgrid.

The runner contract is spec 10 section 1. Nothing here skips: a case that cannot run fails.
Exception messages are compared exactly on the interpreter the corpus was recorded on
(CPython 3.12.16); elsewhere, messages CPython itself words are excused (see compare.py).
"""

from __future__ import annotations

from collections import Counter
from typing import Any, Dict, List, Tuple

import pytest

import vtgrid
from compare import differences, expected_form
from harness import ON_RECORDING_INTERPRETER, load, run_debug, run_dispatch, run_screen

# The corpus as spec 10 describes it: file -> number of cases.
FILES = {
    "dispatch.jsonl": 907,
    "screen-a.jsonl": 278,
    "screen-b.jsonl": 278,
    "screen-c.jsonl": 168,
    "history.jsonl": 60,
    "trace.jsonl": 146,
    "fuzz.jsonl": 340,
    "debug.jsonl": 17,
}
# Spec 10 says ids are unique within a file; these repeat (two verbatim copies, and "sgr-direct-1"
# names two different cases). Every line runs; a new repeat fails the completeness test.
KNOWN_REPEATED_IDS = {"screen-b.jsonl": {"sgr-p-38", "sgr-p-48", "sgr-direct-1"}}
CASES: List[Tuple[str, Dict[str, Any]]] = [(name, case) for name in FILES for case in load(name)]


def test_the_corpus_is_complete() -> None:
    counts = Counter(name for name, _ in CASES)
    assert dict(counts) == FILES
    assert sum(FILES.values()) == 2194
    for name in FILES:
        ids = Counter(case["id"] for n, case in CASES if n == name)
        repeated = {i for i, count in ids.items() if count > 1}
        assert repeated == KNOWN_REPEATED_IDS.get(name, set()), name


def run(name: str, case: Dict[str, Any]) -> Dict[str, Any]:
    if name == "dispatch.jsonl":
        return run_dispatch(vtgrid, case["input"])
    if name == "debug.jsonl":
        return run_debug(vtgrid, case["input"])
    return run_screen(vtgrid, case["input"], trace=name == "trace.jsonl")


@pytest.mark.parametrize(
    "name, case", CASES,
    ids=[f"{name[: -len('.jsonl')]}:{n}:{case['id']}" for n, (name, case) in enumerate(CASES)],
)
def test_case(name: str, case: Dict[str, Any]) -> None:
    got = run(name, case)
    diffs = differences(expected_form(case["expected"]), got, strict_messages=ON_RECORDING_INTERPRETER)
    assert not diffs, f"{case['id']} ({case.get('description') or name}):\n" + "\n".join(diffs)
