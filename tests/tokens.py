"""Seeded random terminal input for the differential test: token soups and random splits.

Tokens favour what is easy to get wrong: wraps on small screens, wide and combining characters,
zero-width characters that end a draw, every CSI final with odd parameters, private modes with
side effects, margins, charsets, OSC titles and byte-level UTF-8 split points.
"""

from __future__ import annotations

import base64
import random
from typing import Any, Callable, Dict, List

TEXT = ["a", "b", "xyz", "hello", "\u4e2d", "\u6587", "e\u0301", "\u0301", "\u200b", "\U0001f600",
        "\u00e9", "\x18", "\x01", " ", "~", "\u00a0", "\x85", "\x9c"]
C0 = ["\x07", "\x08", "\t", "\n", "\x0b", "\x0c", "\r", "\x0e", "\x0f", "\x00", "\x7f"]
ESC_FINALS = "cDEMH78Z=>"
CSI_FINALS = "@ABCDEFGHJKLMPXacdefghlmnrSTsu'`b:<=q$"
MODES = [4, 20, 1, 3, 5, 6, 7, 25, 1049, 96, 224]
SGR = [0, 1, 3, 4, 5, 7, 9, 22, 27, 31, 39, 42, 49, 91, 105, 38, 48, 2, 5, 256, -1, 9999]


def param(rng: random.Random) -> str:
    return rng.choice(["", "0", "1", "2", "3", "5", "8", "12", "99999", "007"])


def csi(rng: random.Random) -> str:
    params = ";".join(param(rng) for _ in range(rng.choice([0, 1, 1, 2, 3])))
    private = "?" if rng.random() < 0.15 else (">" if rng.random() < 0.05 else "")
    return "\x1b[" + private + params + rng.choice(CSI_FINALS)


def mode(rng: random.Random) -> str:
    n = rng.choice(MODES)
    private = "?" if n < 50 and rng.random() < 0.8 else ""
    return f"\x1b[{private}{n}{rng.choice('hl')}"


def sgr(rng: random.Random) -> str:
    return "\x1b[" + ";".join(str(rng.choice(SGR)) for _ in range(rng.randint(0, 5))) + "m"


def margins(rng: random.Random) -> str:
    return f"\x1b[{rng.randint(0, 6)};{rng.randint(0, 6)}r" if rng.random() < 0.8 else "\x1b[r"


def osc(rng: random.Random) -> str:
    end = rng.choice(["\x07", "\x1b\\", "\x9c"])
    return "\x1b]" + rng.choice("0125P") + ";" + rng.choice(["t", "title", "x\x1bay", ""]) + end


def misc(rng: random.Random) -> str:
    return rng.choice(["\x1b#8", "\x1b#3", "\x1b(0", "\x1b)B", "\x1b(U", "\x1b%@", "\x1b%G",
                       "\x1bc", "\x1b\x1b[A", "\x1bP+q\x1b\\", "\x1b[1:2m", "\x1b[2$p",
                       "\x1b[1\x07A", "\x1b[3\x18J", "\x1b[38;5;1m", "\x1b[48;2;1;2;3m"])


def esc(rng: random.Random) -> str:
    return "\x1b" + rng.choice(ESC_FINALS)


GENERATORS: List[Callable[[random.Random], str]] = [
    lambda r: r.choice(TEXT) * r.randint(1, 4), lambda r: r.choice(C0), csi, csi, mode, sgr,
    margins, osc, misc, esc,
]


def soup(rng: random.Random, tokens: int) -> str:
    return "".join(rng.choice(GENERATORS)(rng) for _ in range(tokens))


def split(rng: random.Random, data: Any) -> List[Any]:
    """``data`` (str or bytes) cut at random points, possibly inside a sequence or character."""
    count = min(len(data) - 1, rng.randint(0, 6)) if len(data) > 1 else 0
    cuts = sorted(rng.sample(range(1, len(data)), count)) if count else []
    bounds = [0, *cuts, len(data)]
    return [data[a:b] for a, b in zip(bounds, bounds[1:])]


def screen_case(rng: random.Random, history: bool, binary: bool) -> Dict[str, Any]:
    """An input in the corpus format: a small screen, random feeds and paging calls."""
    columns, lines = rng.choice([(5, 3), (10, 5), (3, 2), (8, 4)])
    kwargs = {"history": rng.choice([0, 3, 10]), "ratio": rng.choice([0.5, 1.0, 0.3])} if history else {}
    steps: List[Dict[str, Any]] = []
    for _ in range(rng.randint(1, 4)):
        data = soup(rng, rng.randint(1, 40))
        if binary:
            encoded = data.encode("utf-8")
            steps += [{"feed_b64": base64.b64encode(c).decode()} for c in split(rng, encoded)]
        else:
            steps += [{"feed": chunk} for chunk in split(rng, data)]
        if history and rng.random() < 0.6:
            steps += [{"call": rng.choice(["prev_page", "next_page"]), "args": [], "kwargs": {}}
                      for _ in range(rng.randint(1, 3))]
    return {"screen": {"cls": "HistoryScreen" if history else "Screen", "columns": columns,
                       "lines": lines, "kwargs": kwargs},
            "stream": {"cls": "ByteStream" if binary else "Stream"}, "steps": steps}
