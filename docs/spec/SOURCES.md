# Sources

Spec author: the "dirty side" of the vtgrid clean-room process. All sources
were accessed between 2026-12-24 and 2026-12-25 unless stated. Raw downloads,
probe scripts and their outputs are kept in the author's lab directory, outside
the vtgrid repository.

## Documentation of pyte (allowed: public docs, changelog, README, docstrings)

| source | version / date | used for |
|---|---|---|
| https://pyte.readthedocs.io/en/latest/ (index), `/en/latest/api.html`, `/en/latest/tutorial.html`, `/en/latest/changelog.html` | rendered as "pyte 0.8.1-dev documentation"; fetched 2026-12-25 | API reference (signatures, constant values, docstring prose — paraphrased, never copied), tutorial usage, changelog history |
| https://pyte.readthedocs.io/en/stable/ | rendered as "pyte 0.8.0 documentation"; fetched 2026-12-25 | cross-check only |
| `README` at https://raw.githubusercontent.com/selectel/pyte/b106bb7bd23ab31ec7709c5e6788117dcc07203c/README | tag 0.8.2 | project description (same text as the PyPI long description) |
| `CHANGES` at https://raw.githubusercontent.com/selectel/pyte/b106bb7bd23ab31ec7709c5e6788117dcc07203c/CHANGES | tag 0.8.2 (0.8.2 released 2023-11-13 per the file) | changelog entries for 0.8.1 and 0.8.2, the 0.5.0 performance note |
| Rendered docstrings via `__doc__` / `help()` on the installed package, and `inspect.signature` | pyte 0.8.2 wheel | signatures, defaults, documented intent |
| https://pypi.org/pypi/pyte/0.8.2/json | fetched 2026-12-25 | licence classifier (LGPLv3), `requires_dist` (`wcwidth`), `requires_python` (`>=3.8`), file names, sha256 digests, upload times (2023-11-12) |

## Repository metadata (no source views)

| source | used for |
|---|---|
| `git ls-remote https://github.com/selectel/pyte 'refs/tags/*'` | tag `0.8.2` → `b106bb7bd23ab31ec7709c5e6788117dcc07203c` |
| https://api.github.com/repos/selectel/pyte/commits/b106bb7bd23ab31ec7709c5e6788117dcc07203c | commit date and subject line, changed-file names |
| https://api.github.com/repos/selectel/pyte/git/trees/b106bb7bd23ab31ec7709c5e6788117dcc07203c?recursive=1 | file names and byte sizes (tests and fixtures listed by name only) |
| https://api.github.com/repos/selectel/pyte | licence id `LGPL-3.0`, default branch |
| raw files at the pin: `.github/workflows/ci.yml`, `requirements_dev.txt`, `setup.cfg`, `mypi.ini` | how upstream installs and runs its tests (CI configuration, not test code) |
| a shallow `git fetch` of the pinned commit, checking out only `README` | to verify the CI recipe in 10 works; deleted afterwards |

## Distribution archives

| source | what was looked at |
|---|---|
| `pyte-0.8.2-py3-none-any.whl` (sha256 `85db42a3…0135`), installed in a lab venv with `wcwidth 0.9.6`, CPython 3.12.16 | black-box only: calls, inputs/outputs, public attributes, `dir()`, `__mro__`, namedtuple fields, public constant values, warning and exception messages |
| `pyte-0.8.2.tar.gz` (sha256 `5af970e8…083f`) | `tar -t` file list with sizes, and the opening lines of `LICENSE`; the archive was then deleted |

## Standards and references (terminology)

Not fetched for this work; the spec uses their names for controls and modes,
and the author's general familiarity with them guided which inputs to probe.
Every behavioural statement in this spec comes from the observed behaviour of
pyte, not from these documents.

* ECMA-48, *Control Functions for Coded Character Sets*, 5th edition (June 1991), https://ecma-international.org/publications-and-standards/standards/ecma-48/
* ECMA-35, *Character Code Structure and Extension Techniques*, 6th edition (1994)
* Thomas E. Dickey, *XTerm Control Sequences* (ctlseqs), https://invisible-island.net/xterm/ctlseqs/ctlseqs.html
* DEC VT100 / VT220 user and programmer manuals as published at https://vt100.net/docs/
* Unicode Standard Annex #11 (East Asian Width) and the `wcwidth` package
  (https://pypi.org/project/wcwidth/, version 0.9.6) for width terminology;
  Python's `unicodedata` (Unicode 15.0.0 on CPython 3.12) for NFC and
  combining classes.

The pyte issue tracker was **not** consulted (issue numbers appear only as
references inside the changelog).

## What was not read

* No pyte implementation source: no `pyte/*.py` file from site-packages, the
  sdist or GitHub was opened, displayed or searched; no `inspect.getsource`,
  `dis`-assembly or bytecode inspection of pyte functions.
* No test source: `tests/test_*.py`, the `tests/captured/*` fixtures,
  `benchmark.py`, `examples/*.py` and `docs/conf.py` were not opened (names and
  sizes from listings only).
* No sdist content beyond its file list and the `LICENSE` header.
* No third-party reimplementations or ports of pyte.

## Disclosed incident

Earlier in this work, an uncaught exception in one of the author's probe
scripts printed a Python traceback which, by default, includes source lines.
Roughly five lines of pyte's `streams.py` (around stream attachment and handler
lookup) were displayed in the terminal that way. Nothing from them was copied
or used: the behaviour they concern (handlers are resolved when the stream is
attached, except a few that are looked up per call) was established
independently by black-box probes (monkey-patching listener methods before and
after `attach`, 03). Since then every probe has run with `python -I` and
`sys.tracebacklimit = 0`, so tracebacks show only the exception type and
message.

Copies of `README` and `CHANGES` in the lab that may have come from the sdist
earlier in this work were replaced, for citation purposes, by the GitHub
copies at the pinned commit listed above; the two are byte-identical.
