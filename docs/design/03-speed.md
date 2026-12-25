# 03 Speed

## Where pyte spends its time

Measured black-box in [spec 11](../spec/11-performance.md): on a 1 MB recording the parser is
about 10% of pyte's time. The rest is the screen: `draw` is a per-character Python loop that
asks `wcwidth` for each character, builds a new `Char` tuple for every written cell and stores
it in a dict; every SGR builds a new `Char`; every wrap runs a chain of four Python method calls;
`HistoryScreen` wraps every one of those calls in two more.

## The mechanism

1. **One pass in Rust, no per-character Python.** The parser and the screen operations run in
   one native loop. A text run is drawn by a loop over `char`s against a width table: no call,
   no allocation per character.
2. **Cells are 8 bytes, styles are interned.** A written cell stores a character and a style
   id; SGR changes one small integer. No `Char` object exists until Python asks for one.
3. **Scrolling moves row ids.** A linefeed at the bottom rotates a vector of row ids; pyte
   re-keys every line of a dict.
4. **Python objects are made on demand.** `buffer` is materialised when it is read, row by
   row, and only rows that changed since the last read are refilled. `display` is computed in
   Rust from the grid.
5. **Synchronisation at boundaries, not per operation.** The Python-visible attributes
   (`cursor`, `mode`, `dirty`, ...) are read once when a `feed` starts and written back once
   when it returns.
6. **Overrides cost only where they are.** A subclass that overrides one handler pays a Python
   call for that handler and its self-calls; everything else stays native.

## Prediction

The Rust core alone should run the 1 MB headline recording in about 10 ms (the vetting
measurement of a comparable Rust crate on the same input class was 9.2 ms), against pyte's
0.67-0.84 s: the thesis is at least 10× end to end through Python. `HistoryScreen` should gain
more (pyte pays about 3× for its hooks; native hooks are a branch). A subclass overriding `draw`
pays one Python call per text run plus the synchronisation, so it should gain least; that case
is benchmarked and published either way.

## What still costs time

- Reading `buffer` after every feed rebuilds the changed rows as Python objects, as pyte has
  them; code that polls `buffer` pays for that, code that polls `display` does not.
- Each `feed` pays a fixed synchronisation cost (a few microseconds), visible with tiny reads.
