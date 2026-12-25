"""``python -m vtgrid [TEXT ...]``: disassemble TEXT (the arguments joined), or standard input."""

from __future__ import annotations

import sys

from . import dis


def main() -> None:
    if len(sys.argv) > 1:
        dis("".join(sys.argv[1:]))
    else:
        dis(sys.stdin.buffer.read())


if __name__ == "__main__":
    main()
