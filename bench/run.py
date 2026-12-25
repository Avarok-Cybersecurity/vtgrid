"""Runs every benchmark cell in fresh processes and appends one JSON line per process to
bench/results/<date>-<runner>.jsonl.

Usage: python bench/run.py --max-load N [--label github-ubuntu-24.04-x64]

It first checks that vtgrid's final screen equals pyte's (every cell, the cursor, the display and,
for HistoryScreen, the scrollback) for every workload, and before each process it waits for the
1-minute load average to fall to --max-load (required; the load is recorded in every line). Any
difference, or a load that stays higher, stops the run. Within a repetition the contenders run
back to back, so each comparison is made under the same machine conditions.
"""

import argparse
import datetime
import json
import os
import platform
import re
import subprocess
import sys
import time
from pathlib import Path
from typing import Any, Dict, List

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import contenders  # noqa: E402
import workloads  # noqa: E402

LOAD_WAIT = 3600  # seconds to wait for the load to fall before giving up
REPS = 5  # fresh processes per cell; each cell reports their median
CONTENDERS = ("vtgrid", "pyte")


def command(*args: str) -> str:
    return subprocess.run(args, check=True, capture_output=True, text=True).stdout.strip()


def machine() -> Dict[str, Any]:
    system = platform.system()
    if system == "Darwin":
        cpu = command("sysctl", "-n", "machdep.cpu.brand_string")
        ram = int(command("sysctl", "-n", "hw.memsize"))
    elif system == "Linux":
        info = Path("/proc/cpuinfo").read_text()
        cpu = re.search(r"model name\s*:\s*(.*)", info).group(1)  # type: ignore[union-attr]
        ram = int(re.search(r"MemTotal:\s*(\d+)", Path("/proc/meminfo").read_text()).group(1)) * 1024  # type: ignore[union-attr]
    else:
        raise SystemExit(f"no machine probe for {system}")
    return {
        "machine": cpu.strip(),
        "cores": os.cpu_count(),
        "ramGB": round(ram / 2**30),
        "os": f"{system} {platform.release()} {platform.machine()}",
        "python": platform.python_version(),
    }


def check_load(max_load: float) -> float:
    """Waits (up to LOAD_WAIT seconds) for the 1-minute load to fall to max_load; returns it."""
    deadline = time.monotonic() + LOAD_WAIT
    while True:
        load1 = os.getloadavg()[0]
        if load1 <= max_load:
            return load1
        if time.monotonic() > deadline:
            raise SystemExit(f"1-minute load is {load1:.2f} (limit {max_load}); not benchmarking")
        time.sleep(10)


def snapshot(screen: Any) -> List[Any]:
    cells = [[tuple(screen.buffer[y][x]) for x in range(screen.columns)] for y in range(screen.lines)]
    state: List[Any] = [cells, list(screen.display), screen.cursor.x, screen.cursor.y]
    history = getattr(screen, "history", None)
    if history is not None:
        for side in (history.top, history.bottom):
            state.append([[tuple(c) for _, c in sorted(line.items())] for line in side])
    return state


def verify() -> None:
    ours, theirs = contenders.load("vtgrid"), contenders.load("pyte")
    for name in workloads.NAMES:
        work = workloads.load(name)
        mine, feed_mine = ours.make(work.screen, work.columns, work.lines)
        reference, feed_reference = theirs.make(work.screen, work.columns, work.lines)
        feed_mine(work.chunks)
        feed_reference(work.chunks)
        if snapshot(mine) != snapshot(reference):
            raise SystemExit(f"vtgrid and pyte end in different screens on {name}")
        print(f"verified: {name} ({len(work.chunks)} feeds) ends in the same screen as pyte")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--max-load", required=True, type=float, help="highest 1-minute load to start a process at")
    parser.add_argument("--label", help="results file label (default: the CPU model)")
    args = parser.parse_args()
    check_load(args.max_load)
    verify()
    info = machine()
    slug = args.label or re.sub(r"[^a-z0-9]+", "-", info["machine"].lower()).strip("-")
    out = HERE / "results" / f"{datetime.date.today().isoformat()}-{slug}.jsonl"
    out.parent.mkdir(exist_ok=True)
    with out.open("a", encoding="utf-8") as sink:
        for name in workloads.NAMES:
            for rep, contender in ((r, c) for r in range(1, REPS + 1) for c in CONTENDERS):
                load1 = check_load(args.max_load)
                result = command(sys.executable, str(HERE / "cell.py"), "--contender", contender, "--workload", name)
                record = {**json.loads(result), "rep": rep, "load1": round(load1, 2), **info}
                sink.write(json.dumps(record) + "\n")
                sink.flush()
                print(f"{contender:>8} {name:>22} rep {rep}: {record['ms']:.1f} ms, {record['MBps']:.2f} MB/s")
    print(f"wrote {out}")


if __name__ == "__main__":
    main()
