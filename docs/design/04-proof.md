# 04 Proof

"Drop-in" rests on these checks, all in CI on every change.

1. **pyte's own test suite, unmodified.** `upstream-suite.yml` fetches pyte's `tests/` at tag
   `0.8.2` (commit `b106bb7bd23ab31ec7709c5e6788117dcc07203c`, checked) into the job's scratch
   directory and runs it against vtgrid through a test-only `pyte` shim (`compat/shim/pyte`,
   which re-exports vtgrid's modules under pyte's names). The suite is LGPL-3.0; it is never
   committed here, and only test names and pass/fail are read (`--tb=no`).
2. **The conformance corpus.** `tests/test_conformance.py` replays every case of
   `docs/spec/conformance/*.jsonl` (2,192 black-box recordings of pyte 0.8.2: listener call
   lists, full screen state after feeds and direct calls, nested self-call traces through a
   subclass, `HistoryScreen` paging, `DebugScreen` output) and fails if any case is skipped.
   Exception types are compared exactly; messages written by CPython itself only on the
   CPython version they were recorded on.
3. **Differential tests.** `tests/test_differential.py` feeds seeded random token streams
   (escape sequences, controls, wide and combining characters, random splits) to vtgrid and
   to pyte 0.8.2 side by side, comparing listener calls, the full state and, through a tracing
   subclass, every self-call. The CI job installs pyte only for this job.
4. **Rust tests.** Unit tests per module; property tests that any split of an input gives the
   same events as the whole input (text runs aside) and that the native path and the
   dynamic-dispatch path end in the same state; the conformance corpus replayed against the
   core alone for the cases that need no Python object.
5. **Fuzzing.** `cargo-fuzz` targets for the parser and for parser plus screen (no panic, no
   hang, bounded memory, the same result for a text cut anywhere), two minutes each on every change and
   half an hour each every week.
6. **Negative controls.** Every new check was first run against deliberately broken code (a
   wrong cap on parameters, a dropped self-call, a stale row in the `buffer` view) and seen to
   fail; each PR says which.
