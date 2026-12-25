"""Regenerate the data tables of crates/vtgrid-core/data/ (fixed-width text records, sorted, so
the core can binary-search them in place without parsing):

* width.ranges    ``SSSSSS W``: runs of ``wcwidth.wcwidth`` (0.9.6) over every code point;
                  W is ``-``, ``0``, ``1`` or ``2`` (``-`` is -1);
* ccc.ranges      ``SSSSSS CCC``: runs of ``unicodedata.combining`` (canonical combining class);
* decomp.table    ``CCCCCC AAAAAA BBBBBB``: one level of canonical decomposition (``------`` for
                  a singleton);
* compose.table   ``AAAAAA BBBBBB CCCCCC``: primary composites, sorted by (A, B): the pairs
                  that NFC composes;
* charsets.table  ``XXXX``: the four 256-entry maps of ``conformance/constants.json`` in the
                  order B (LAT1), 0 (VT100), U (IBMPC), V (VAX42);
* nfc.vectors     ``input<TAB>NFC(input)``, code points as space-separated hex: seeded random
                  strings for the core's normalisation test.

Run with CPython 3.12 (Unicode 15.0.0) and ``wcwidth==0.9.6`` installed. ``--check`` compares
instead of writing and fails if anything is stale."""

import json
import random
import sys
import unicodedata
from pathlib import Path

import wcwidth

ROOT = Path(__file__).resolve().parent.parent
DATA = ROOT / "crates" / "vtgrid-core" / "data"
CONSTANTS = ROOT / "docs" / "spec" / "conformance" / "constants.json"
WCWIDTH_VERSION = "0.9.6"
UNICODE_VERSION = "15.0.0"
MAX = sys.maxunicode + 1


def runs(value) -> list:
    out = []
    prev = object()
    for cp in range(MAX):
        v = value(cp)
        if v != prev:
            out.append((cp, v))
            prev = v
    return out


def width_text() -> str:
    sym = {-1: "-", 0: "0", 1: "1", 2: "2"}
    return "".join(f"{cp:06x} {sym[w]}\n" for cp, w in runs(lambda c: wcwidth.wcwidth(chr(c))))


def ccc_text() -> str:
    return "".join(f"{cp:06x} {c:03d}\n" for cp, c in runs(lambda c: unicodedata.combining(chr(c))))


def canonical(cp: int) -> list:
    d = unicodedata.decomposition(chr(cp))
    if not d or d.startswith("<"):
        return []
    return [int(p, 16) for p in d.split()]


def decomp_text() -> str:
    out = []
    for cp in range(MAX):
        parts = canonical(cp)
        if parts:
            second = f"{parts[1]:06x}" if len(parts) == 2 else "------"
            out.append(f"{cp:06x} {parts[0]:06x} {second}\n")
    return "".join(out)


def compose_text() -> str:
    pairs = []
    for cp in range(MAX):
        parts = canonical(cp)
        if len(parts) == 2 and unicodedata.normalize("NFC", chr(parts[0]) + chr(parts[1])) == chr(cp):
            pairs.append((parts[0], parts[1], cp))
    return "".join(f"{a:06x} {b:06x} {c:06x}\n" for a, b, c in sorted(pairs))


def charsets_text() -> str:
    maps = json.loads(CONSTANTS.read_text())["pyte.charsets"]
    out = []
    for name in ("LAT1_MAP", "VT100_MAP", "IBMPC_MAP", "VAX42_MAP"):
        table = maps[name]
        assert len(table) == 256 and all(ord(c) <= 0xFFFF for c in table), name
        out.extend(f"{ord(c):04x}\n" for c in table)
    return "".join(out)


def nfc_vectors() -> str:
    rng = random.Random(20261225)
    marks = [c for c in range(0x300, 0x370)] + [0x1DC0, 0x20D0, 0x302A, 0x3099, 0x309A, 0x0F71, 0x05B0]
    bases = [*range(0x41, 0x5B), *range(0x61, 0x7B), 0xC5, 0x1E00, 0x3B1, 0x415, 0x1100, 0xAC00,
             0x304B, 0x0F40, 0x05D0, 0x0B47, 0x0DD9, 0x1161, 0x11A8, 0x212B, 0x2ADC, 0x1E9B]
    lines = []
    for _ in range(3000):
        s = [rng.choice(bases)] + [rng.choice(marks + bases[:8]) for _ in range(rng.randint(1, 4))]
        text = "".join(map(chr, s))
        out = unicodedata.normalize("NFC", text)
        lines.append(" ".join(f"{ord(c):x}" for c in text) + "\t" + " ".join(f"{ord(c):x}" for c in out))
    return "\n".join(lines) + "\n"


def main() -> None:
    if unicodedata.unidata_version != UNICODE_VERSION:
        sys.exit(f"needs Unicode {UNICODE_VERSION} (CPython 3.12); this is {unicodedata.unidata_version}")
    from importlib.metadata import version

    if version("wcwidth") != WCWIDTH_VERSION:
        sys.exit(f"needs wcwidth=={WCWIDTH_VERSION}; installed {version('wcwidth')}")
    files = {
        "width.ranges": width_text(),
        "ccc.ranges": ccc_text(),
        "decomp.table": decomp_text(),
        "compose.table": compose_text(),
        "charsets.table": charsets_text(),
        "nfc.vectors": nfc_vectors(),
    }
    stale = []
    for name, text in files.items():
        path = DATA / name
        if "--check" in sys.argv:
            if not path.exists() or path.read_text() != text:
                stale.append(name)
        else:
            DATA.mkdir(parents=True, exist_ok=True)
            path.write_text(text)
    if stale:
        sys.exit(f"stale: {', '.join(stale)}; rerun scripts/gen-unicode.py without --check")


if __name__ == "__main__":
    main()
