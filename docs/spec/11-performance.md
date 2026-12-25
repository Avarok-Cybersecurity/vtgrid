# 11 Performance

## What pyte documents
pyte makes no performance claims or guarantees in its README or documentation.
The only performance statement in the changelog is in the 0.5.0 entry: the
`Stream` state machine was rewritten as a coroutine to make it faster. The
repository at the pinned tag contains a `benchmark.py` and lists `pyperf ==
1.7.1` in `requirements_dev.txt` (file names and requirement lines only; the
benchmark script was not read).

## Measured on the reference build (black-box timing)

**Machine:** Apple M3 Max, 16 cores, 64 GiB, macOS 27.2 (Darwin 27.2.0,
arm64); CPython 3.12.16; pyte 0.8.2; wcwidth 0.9.6. The Mac is shared and was
heavily loaded during the runs (1-minute load average 46–57), and the process
ran at `nice 10`. **All numbers are indicative only**; expect better and less
noisy figures on an idle machine. Each figure is the minimum of 3 runs
(median in brackets), timed with `time.perf_counter()` around `feed()` only.

**Input:** a synthetic but realistic 1,000,000-byte terminal recording made
by the lab script `perf.py` (deterministic, `random.Random(42)`): coloured
`ls` output, compiler error blocks with SGR, CR-driven progress bars,
full-screen redraws (`?1049h`, CUP per row, `EL`, `ED 2`), CJK, accented and
emoji text, and plain shell lines. 3,230 newlines, 49,990 ESC bytes, 88,042
listener calls (draw 27,984; SGR 25,714; CUP 11,900; EL 10,948; CR 6,838; LF
3,230; set_mode 476; ED 476). sha256 prefix `32647c9fabbfbfb4`.

| workload | time | throughput |
|---|---|---|
| `ByteStream(Screen(80, 24)).feed(data)` (one call) | 0.666 s (0.715) | 1.50 MB/s |
| same, fed in 4 KiB chunks | 0.797 s | 1.25 MB/s |
| `ByteStream(Screen(200, 60)).feed(data)` | 0.716 s (0.762) | 1.40 MB/s |
| `ByteStream(HistoryScreen(80, 24, history=100)).feed(data)` | 1.977 s (2.017) | 0.51 MB/s |
| `ByteStream(HistoryScreen(80, 24, history=1000)).feed(data)` | 1.747 s (2.039) | 0.57 MB/s |
| parser only: `ByteStream(<no-op listener>).feed(data)` | 0.070 s | 14 MB/s |
| 1 MB plain ASCII, no newlines, `Screen(80, 24)` | 1.219 s | 0.82 MB/s |
| `Screen(80, 24).display`, 1,000 reads | 1.527 s | 1.5 ms per read |

### Observations (useful for vtgrid's design)
* The parser itself is cheap (about 10% of the `Screen` run); the time goes
  into the screen handlers, chiefly `draw` (a per-character loop that calls
  `wcwidth`, builds a new `Char` per cell and updates a dict) and SGR (a new
  `Char` per call).
* `HistoryScreen` costs about 3× `Screen` on the same input: every listener
  call and every internal self-call goes through the before/after hooks, and
  `cursor.hidden` is recomputed after each one. The history size barely matters.
* Text without line breaks is the slowest case per byte measured: every
  character goes through `draw`, and every 80 characters the wrap runs the
  CR/LF/index/cursor_down call chain.
* `display` is costly (it rebuilds every line, calling `wcwidth` per cell);
  callers that poll it frequently pay for it.
* Splitting input into small chunks adds roughly 20% (more, shorter `draw`
  runs; the per-feed decode).

### Guidance for vtgrid
* Any fast path must still honour the observable contract of 04 and 07: when a
  subclass overrides a handler, or `HistoryScreen` hooks are in play, the
  internal self-calls must happen as Python calls. A reasonable approach is to
  detect, per screen type, whether any method in a call chain is overridden
  and use the native path only when none is.
* `buffer` sparseness and row identity are observable (02), so a dense grid
  needs a lazily materialised `buffer` view that reproduces key presence.
* To compare, run both implementations on the same machine, sequentially,
  with the same input, and report min-of-N. The generator script and the
  1 MB file stay in the spec author's lab (they are not part of the spec);
  any recording with a similar mix of SGR-heavy text, CR progress bars and
  full-screen CUP/EL redraws gives comparable ratios.
