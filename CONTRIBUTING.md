# Contributing to vtgrid

Thanks for helping. Bug reports with a minimal program, benchmark results from other machines,
and fixes are all welcome.

## Ground rules

- **Clean room.** vtgrid is an independent implementation. Do not copy, paraphrase or consult
  the source code of pyte or any other copyleft library when writing code here.
  Its public documentation and black-box behaviour are fine. If you have read its source
  recently, say so in the PR and limit yourself to tests and documentation.
- **No `unsafe`.** The crate has `#![forbid(unsafe_code)]`; CI checks it.
- **Files stay at or under 250 lines.** Split along a real seam.
- **Tests first.** A bug fix starts with a failing test. A new check is shown to fail once
  (break the code, watch the test go red, restore) and the PR says how.
- **Compatibility.** Behaviour follows `docs/spec/` and `docs/COMPAT.md`. A deliberate
  difference from pyte 0.8 needs a row in `docs/COMPAT.md` and a named test.

## Before you open a pull request

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
maturin develop && python -m pytest -p no:cacheprovider tests
bash scripts/guards.sh
bash compat/run-upstream-suite.sh "$(mktemp -d)"
```

Benchmarks (`bench/`) are optional for most changes; if you claim a speed-up, include the
JSON lines from `python bench/run.py` for before and after, run on the same idle machine.

## Licence

vtgrid is licensed under either of MIT or Apache-2.0 at your option. Unless you explicitly
state otherwise, any contribution intentionally submitted for inclusion in vtgrid by you,
as defined in the Apache-2.0 licence, shall be dual licensed as above, without any additional
terms or conditions.
