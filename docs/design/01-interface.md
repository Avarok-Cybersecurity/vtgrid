# 01 Interface

vtgrid matches the public interface of pyte 0.8.2 as specified in
[`docs/spec/01-public-api.md`](../spec/01-public-api.md): the package `vtgrid` has the same
modules as `pyte` (`screens`, `streams`, `modes`, `control`, `escape`, `graphics`, `charsets`,
`__main__`), the same names in them, the same signatures, defaults, constant values, exceptions
and warnings, and the same observable state after any sequence of feeds and method calls.

Migration is one import:

```diff
- import pyte
+ import vtgrid as pyte
```

What is matched, in the spec's terms:

1. every public name, signature, default and constant (spec 01);
2. the exact sequence of listener calls for any input, split across feeds in any way (03, 04);
3. the resulting state, including which keys exist in the sparse `buffer`, `dirty`, `mode`,
   the cursor, margins, tab stops, savepoints and history (05-07);
4. the calls a screen makes to its own methods, so a subclass that overrides a handler sees
   exactly what it sees with pyte (04, 07);
5. the documented quirks (spec 09a/09b), because downstream code and pyte's tests observe them.

Differences are listed, each with its reason and its test, in [COMPAT.md](../COMPAT.md). The ones
by design: `buffer` and `history` are properties rather than entries in the instance
`__dict__` (they are materialised lazily); `Char` objects with equal fields may be the same
object; character widths come from a bundled `wcwidth` 0.9.6 table whatever `wcwidth` is
installed; and messages that CPython itself writes (argument-count `TypeError`s) use CPython
3.12's wording on every interpreter.
