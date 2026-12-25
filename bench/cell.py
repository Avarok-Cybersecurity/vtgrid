"""One benchmark cell in one fresh process: warm up on one screen, then time feeding the whole
workload into a new screen. Prints one JSON object."""

import argparse
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import contenders  # noqa: E402
import workloads  # noqa: E402


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--contender", required=True)
    parser.add_argument("--workload", required=True, choices=workloads.NAMES)
    args = parser.parse_args()
    contender = contenders.load(args.contender)
    work = workloads.load(args.workload)
    _, warm = contender.make(work.screen, work.columns, work.lines)
    warm(work.chunks)  # warm-up: imports, caches, allocator
    _, feed = contender.make(work.screen, work.columns, work.lines)
    start = time.perf_counter()
    feed(work.chunks)
    seconds = time.perf_counter() - start
    size = sum(len(chunk) for chunk in work.chunks)
    print(json.dumps({
        "contender": contender.id,
        "version": contender.version,
        "workload": args.workload,
        "screen": f"{work.screen} {work.columns}x{work.lines}",
        "feeds": len(work.chunks),
        "bytes": size,
        "seconds": seconds,
        "ms": seconds * 1000,
        "MBps": size / 1e6 / seconds,
    }))


if __name__ == "__main__":
    main()
