# Security Policy

## Supported versions

| Version | Supported |
|---|---|
| default branch (`main`) | yes |
| latest 0.x minor | yes |
| anything else | no |

Security fixes ship in a patch release of the latest minor version.

## Reporting a vulnerability

Please report privately, not in a public issue: open a private security advisory at
<https://github.com/Avarok-Cybersecurity/vtgrid/security/advisories/new>.

Include the vtgrid version or commit, the Rust version, and a minimal program that shows
the problem. Expect an acknowledgement within a few days. Fixes are developed privately and
disclosed with the patched release, crediting the reporter unless you prefer otherwise.

## Threat model

vtgrid feeds untrusted terminal output (text and bytes with escape sequences) into an in-memory
screen. Its Rust core performs no I/O and forbids `unsafe` code; the Python extension is a thin
PyO3 layer. The only bytes it ever produces are the replies a real terminal would send (device
attributes, cursor reports), handed to the `write_process_input` method you supply.

**In scope:**

- memory unsafety of any kind, including in a dependency we rely on;
- a crash, abort or Python exception other than those pyte 0.8.2 raises for the same input;
- unbounded memory growth, a hang, or super-linear time on finite input (for example a huge
  numeric parameter or an endless escape sequence);
- a reply written to `write_process_input` that pyte 0.8.2 would not write for the same input.

**Out of scope:**

- Behaviour that matches pyte 0.8.2 and is documented in `docs/COMPAT.md`, such as storing a
  window title taken from the input: treat it as untrusted text if the input was.
