# vtgrid design

vtgrid is an in-memory VT100/xterm screen for Python with the interface and behaviour of the
Python package pyte 0.8.2, from a Rust core. These notes describe how it is built and how its
claims are proven. The chapters:

| Chapter | What it covers |
|---|---|
| [01 Interface](design/01-interface.md) | the exact interface matched, where it is specified, what differs |
| [02 Architecture](design/02-architecture.md) | the pure Rust core, the PyO3 binding, the Python package, who owns which state |
| [03 Speed](design/03-speed.md) | why it is faster: the mechanism, and what still costs time |
| [04 Proof](design/04-proof.md) | pyte's own suite, the conformance corpus, differential and property tests, fuzzing, negative controls |
| [05 Benchmarks](design/05-bench.md) | workloads, method, runner and the raw data |

The behaviour being matched is written down in [`docs/spec/`](spec/), a black-box specification
produced before any implementation existed (see [NOTICE](../NOTICE)). Item-by-item compatibility
is in [COMPAT.md](COMPAT.md).

## Rules the code follows

- The core (`crates/vtgrid-core`) is `no_std` + `alloc`, performs no I/O, holds no mutable global
  state and has no implicit defaults: screen size, history size and ratio are explicit; the
  Python layer supplies pyte's documented defaults.
- `#![forbid(unsafe_code)]` in both crates; every tracked source file is at most 250 lines
  (`scripts/guards.sh`, run in CI).
- One source for each fact: the constant modules are generated from
  `docs/spec/conformance/constants.json`, the width and Unicode tables from the named package
  versions, and the benchmark charts and tables from the committed JSON Lines.
- Every check was shown to fail once against deliberately broken code before it was trusted.

## Fuzzing

`fuzz/` holds two cargo-fuzz targets. Each runs for two minutes on every change and for half an hour every week, with
overflow checks on, from the seeds and what earlier runs collected.

- `parser`: any bytes in chunks of any size: cut anywhere, a text gives the same calls as in one piece.
- `screen`: any text on a screen of any size, with history: cut anywhere, a text gives the same display.

Without a target: the other direction (what a program answers to the terminal), screens with methods replaced in Python, and the Python layer.
