## What this changes

<!-- One or two sentences. Link the issue if there is one. -->

## Checklist

- [ ] `cargo fmt --all -- --check` passes
- [ ] `cargo clippy --all-targets --all-features -- -D warnings` passes
- [ ] `cargo test --all-features` and `python -m pytest tests` (after `maturin develop`) pass
- [ ] `cargo doc --no-deps --all-features` is warning-free, and new public items have doc comments
- [ ] Every tracked `.rs` file is still 250 lines or fewer
- [ ] No panic in library code beyond the ones the API documents (index out of bounds, …)
- [ ] No `unsafe` and no I/O (`#![forbid(unsafe_code)]` stays)
- [ ] Differential tests against pyte 0.8 and its own suite still pass, and new behaviour has a negative control
- [ ] `CHANGELOG.md` updated under `[Unreleased]` if this changes observable behaviour
- [ ] Title follows conventional commit style, e.g. `fix(screen): clamp cursor at the bottom margin`

## Notes for the reviewer

<!-- Anything non-obvious: a spec citation, a tradeoff, a fixture that had to be regenerated. -->
