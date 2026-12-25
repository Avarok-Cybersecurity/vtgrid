# 05 Benchmarks

`bench/run.py` runs every cell in fresh processes: for each workload, five repetitions, the two
contenders back to back inside each repetition. Before timing it checks that vtgrid's final screen
equals pyte's on every workload (every cell, the cursor, `display` and the scrollback). A cell
warms up on one screen, then times feeding the whole workload into a new one.

Workloads (`bench/workloads.py`, deterministic, fixed seeds, no network):

| workload | what it is |
|---|---|
| `recording` | the headline: a 1 MB recorded terminal session (shell prompts with line editing, coloured logs, full-screen process-monitor redraws, an editor scrolling a region, wide characters) fed in one call to `ByteStream(Screen(80, 24))` |
| `recording-history` | the same into `HistoryScreen(80, 24, history=1000)` |
| `recording-overridden` | the same into a `Screen` subclass that overrides `draw` and calls the base class: the slow path |
| `pty-reads` | the same session cut into 3,790 reads of 16-511 bytes, as a pty delivers it |
| `plain` | 1 MB of plain text lines |
| `large-screen` | a 1 MB session on a 240×70 screen |

Runner: the numbers are measured on a GitHub-hosted `ubuntu-24.04` runner by
`.github/workflows/bench.yml`, a shared virtual machine; its CPU model, core count and Python
version are recorded in every line of `bench/results/*.jsonl`. Contender versions are pinned in
`bench/requirements.txt`. Charts and tables are generated from the JSON Lines by
`scripts/bench-charts.mjs`, which CI re-runs and diffs.
