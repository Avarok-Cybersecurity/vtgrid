# Changelog

All notable changes to vtgrid are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2026-12-25

### Added

- The pyte 0.8.2 interface: the `screens`, `streams`, `modes`, `control`, `escape`, `graphics` and
  `charsets` modules with every public name; `Screen`, `HistoryScreen`, `DiffScreen` and
  `DebugScreen`; `Stream` and `ByteStream` with their class tables; `Char`, `Cursor`, `Margins`,
  `Savepoint`, `History` and `StaticDefaultDict`; `dis` and `python -m vtgrid`.
- A Rust core (`no_std`, no `unsafe`): a resumable parser, a sparse screen with interned styles,
  and every screen operation with the calls a pyte screen makes to itself, so subclass overrides
  see the same calls.
- A PyO3 binding that keeps the attributes users touch as Python objects, builds `buffer` and
  `history` when they are read, and calls overridden methods from Rust with pyte's arguments.
- Proof: pyte's own test suite (114 passed, 1 expected failure) run in CI, 2,192 recorded
  behaviours, differential tests against pyte, property tests and two fuzz targets.

[Unreleased]: https://github.com/Avarok-Cybersecurity/vtgrid/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/Avarok-Cybersecurity/vtgrid/releases/tag/v0.1.0
