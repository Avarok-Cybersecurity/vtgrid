#!/usr/bin/env bash
# Run pyte 0.8.2's own test suite (LGPL-3.0) against vtgrid (docs/spec/10, section 2).
#
# The suite's tests/ directory is fetched at the pinned commit (checked) into a scratch
# directory, run there through the test-only `pyte` shim in compat/shim (a re-export of vtgrid),
# and deleted. It is never committed to this repository, and nobody working on vtgrid reads it:
# --tb=no -rfE reports test names and outcomes, never test source.
#
# Usage: compat/run-upstream-suite.sh [PYTEST ARGS]   (uses `python` on PATH)
#        PYTHON=/path/to/python compat/run-upstream-suite.sh
# The interpreter must have vtgrid, pytest and wcwidth installed, and not the real pyte.
set -euo pipefail

PY="${PYTHON:-python}"
PY="$("$PY" -c 'import sys; print(sys.executable)')"
REPO="https://github.com/selectel/pyte.git"
PIN="b106bb7bd23ab31ec7709c5e6788117dcc07203c"  # tag 0.8.2
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

if "$PY" -c 'import importlib.metadata as m, sys; m.distribution("pyte"); sys.exit(0)' 2>/dev/null; then
  echo "the real pyte is installed for $PY; use an environment without it" >&2
  exit 1
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

git -C "$work" init -q upstream
git -C "$work/upstream" remote add origin "$REPO"
git -C "$work/upstream" fetch -q --depth 1 origin "$PIN"
actual="$(git -C "$work/upstream" rev-parse FETCH_HEAD)"
if [ "$actual" != "$PIN" ]; then
  echo "fetched $actual, expected $PIN" >&2
  exit 1
fi
git -C "$work/upstream" checkout -q FETCH_HEAD -- tests

export PYTHONPATH="$here/shim${PYTHONPATH:+:$PYTHONPATH}"
resolved="$("$PY" -c 'import pyte, pyte.screens, vtgrid; print(pyte.Screen is vtgrid.Screen and pyte.screens is vtgrid.screens)')"
if [ "$resolved" != "True" ]; then
  echo "pyte does not resolve to the vtgrid shim" >&2
  exit 1
fi

# As upstream runs it: from inside tests/, so the checkout root is not importable.
cd "$work/upstream/tests"
"$PY" -m pytest -q --pyargs . --tb=no -rfE -p no:cacheprovider "$@"
