"""Benchmark workloads, generated deterministically (fixed seeds, no network).

Each workload is a list of byte chunks fed one feed() call at a time, the screen size and the
screen class. The generators write the terminal output people record: a shell session with
coloured build logs, full-screen redraws of a process monitor, an editor scrolling inside a
region, plain text, and the same session cut into small reads as a pty delivers it.
"""

import random
from dataclasses import dataclass
from typing import Callable, Dict, List

MB = 1_000_000
CSI = "\x1b["
WORDS = ("compiling", "running", "test", "ok", "warning", "error", "module", "passed", "failed",
         "src/lib.rs", "assert", "expected", "found", "network", "cache", "fetch", "build", "done")
WIDE = ("漢字", "表示", "端末", "😀", "测试", "한글")


@dataclass(frozen=True)
class Workload:
    name: str
    chunks: List[bytes]
    columns: int
    lines: int
    screen: str  # "Screen", "HistoryScreen" or "OverriddenScreen" (see contenders.py)


def _words(rng: random.Random, n: int) -> str:
    return " ".join(rng.choice(WORDS) for _ in range(n))


def _log_line(rng: random.Random) -> str:
    level = rng.choice(((32, "INFO"), (33, "WARN"), (31, "ERROR"), (36, "DEBUG")))
    parts = [f"{CSI}2m{rng.randrange(10**6):06d}{CSI}0m {CSI}1;{level[0]}m{level[1]:<5}{CSI}0m "]
    for _ in range(rng.randrange(1, 4)):
        colour = rng.choice((31, 32, 33, 34, 35, 36, 90, 94, "38;5;208", "38;2;120;200;80"))
        parts.append(f"{_words(rng, rng.randrange(1, 4))} {CSI}{colour}m{_words(rng, 2)}{CSI}0m ")
    if rng.random() < 0.05:
        parts.append(rng.choice(WIDE) * rng.randrange(1, 4))
    return "".join(parts).rstrip() + "\r\n"


def _prompt(rng: random.Random) -> str:
    command = _words(rng, rng.randrange(1, 4))
    # Typed with a typo corrected by backspace, then a line edit: the pty echo of a real shell.
    typed = command[:-1] + "x\b \b" + command[-1]
    return f"{CSI}1;32muser@host{CSI}0m:{CSI}1;34m~/src{CSI}0m$ {typed}\r\n"


def _monitor_frame(rng: random.Random, columns: int, lines: int) -> str:
    out = [f"{CSI}H{CSI}7m{'  PID USER      CPU%  MEM%  COMMAND':<{columns}}{CSI}27m"]
    for row in range(2, lines + 1):
        cpu = rng.random() * 100
        colour = "31" if cpu > 80 else "33" if cpu > 40 else "32"
        text = f"{rng.randrange(1, 99999):>5} user     {CSI}{colour}m{cpu:5.1f}{CSI}39m {rng.random() * 9:5.1f}  {_words(rng, 2)}"
        out.append(f"{CSI}{row};1H{text}{CSI}K")
    return "".join(out)


def _editor_scroll(rng: random.Random, lines: int) -> str:
    # Scroll a region of the editor up and down a line at a time, redrawing the exposed line.
    region = f"{CSI}2;{lines - 1}r"
    out = [region]
    for _ in range(20):
        if rng.random() < 0.6:
            out.append(f"{CSI}{lines - 1};1H\n{CSI}38;5;{rng.randrange(256)}m{_words(rng, 6)}{CSI}m{CSI}K")
        else:
            out.append(f"{CSI}2;1H\x1bM{CSI}1m{_words(rng, 5)}{CSI}22m{CSI}K")
    out.append(f"{CSI}r{CSI}{lines};1H{CSI}7m-- INSERT --{CSI}27m{CSI}K")
    return "".join(out)


def _session(seed: int, size: int, columns: int, lines: int) -> bytes:
    rng = random.Random(seed)
    parts: List[str] = []
    total = 0
    while total < size:
        kind = rng.random()
        if kind < 0.5:
            block = _prompt(rng) + "".join(_log_line(rng) for _ in range(rng.randrange(5, 40)))
        elif kind < 0.8:
            block = f"{CSI}?1049h{CSI}2J" + "".join(_monitor_frame(rng, columns, lines) for _ in range(3)) + f"{CSI}?1049l"
        else:
            block = f"{CSI}?1049h{CSI}2J" + _editor_scroll(rng, lines) + f"{CSI}?1049l"
        parts.append(block)
        total += len(block.encode("utf-8"))
    return "".join(parts).encode("utf-8")


def _plain(seed: int, size: int) -> bytes:
    rng = random.Random(seed)
    out: List[str] = []
    total = 0
    while total < size:
        line = _words(rng, rng.randrange(3, 12)) + "\r\n"
        out.append(line)
        total += len(line)
    return "".join(out).encode("ascii")


def _cut(data: bytes, seed: int, low: int, high: int) -> List[bytes]:
    # Reads of a pty: arbitrary sizes, cutting escape sequences and UTF-8 characters in half.
    rng = random.Random(seed)
    chunks, i = [], 0
    while i < len(data):
        step = rng.randrange(low, high)
        chunks.append(data[i:i + step])
        i += step
    return chunks


def _recording() -> bytes:
    return _session(1, MB, 80, 24)


BUILDERS: Dict[str, Callable[[], Workload]] = {
    "recording": lambda: Workload("recording", [_recording()], 80, 24, "Screen"),
    "recording-history": lambda: Workload("recording-history", [_recording()], 80, 24, "HistoryScreen"),
    "recording-overridden": lambda: Workload("recording-overridden", [_recording()], 80, 24, "OverriddenScreen"),
    "pty-reads": lambda: Workload("pty-reads", _cut(_recording(), 2, 16, 512), 80, 24, "Screen"),
    "plain": lambda: Workload("plain", [_plain(3, MB)], 80, 24, "Screen"),
    "large-screen": lambda: Workload("large-screen", [_session(4, MB, 240, 70)], 240, 70, "Screen"),
}
NAMES = tuple(BUILDERS)


def load(name: str) -> Workload:
    return BUILDERS[name]()
