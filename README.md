# Forma

**A typed language and compiler for 3D-printable parts, designed to be written by LLM agents.**

Forma turns a short, readable `.forma` source into a print-ready binary STL plus a machine-readable `report.json`. Every mistake an LLM (or a human) typically makes in CAD code (missing units, ambiguous origins, forgotten tolerances, unprintable geometry) is turned into a **structured diagnostic with a stable code, a plain-language hint and, where possible, a machine-applicable fix**.

[![ci](https://github.com/OWNER/REPO/actions/workflows/ci.yml/badge.svg)](https://github.com/OWNER/REPO/actions/workflows/ci.yml)
![license](https://img.shields.io/badge/license-Apache--2.0-blue)
![status](https://img.shields.io/badge/status-pre--release-orange)

> **Status: pre-release (spec v1.2).** The core pipeline works end to end (source → STL + report), but the project is under active development. See [Project status](#project-status) for exactly what exists today. APIs, diagnostics codes and file formats may still change.

---

## Why Forma

| Typical failure | How Forma handles it |
| --- | --- |
| Implicit units, magic numbers | Units are mandatory (`12.5mm`, `45deg`). A bare number is an error with a one-click fix. |
| Ambiguous origin, hand-computed coordinates | Explicit `align:`, named anchors and frames. |
| Computed values silently dropped | An unused value is an error; shapes carry explicit `body` / `void` roles. |
| Geometry that cannot be printed | Built-in DFAM validators (overhangs, bridges, thin walls, build volume, …). |
| Ignored tolerances | First-class `tol`, `fit` and calibratable printer/material/quality profiles. |
| Unfixable text errors | JSON-first diagnostics, stable `FRM-Xnnnn` codes, machine fixes (`check --fix`). |
| Huge APIs, I/O, non-determinism | One way to do things, a total language (no recursion, no I/O), bit-for-bit reproducible output. |
| Requirements nobody checks | `assert`, `expect`, `assume` and measurement functions (`bbox`, `volume`, `min_distance`, …). |

The design goal is that an agent reaches a correct, printable model in **three or fewer "compile → read diagnostics → fix" cycles**, while a human can still read and edit the source without knowing the compiler.

## A taste of Forma

```forma
forma 1.0;

param side: Length = 40mm in 20mm..=100mm;

part Cube {
    let body = box([side, side, side]);
    drill(body, at: anchor(body, "top"), d: 8mm, depth: "through", fit: "slide")
}
```

```text
$ forma build cube.forma --set side=50mm --out out/
out/Cube.stl      (binary, <n> triangles, bbox 50.000 x 50.000 x 50.000 mm)
out/report.json   (metrics, diagnostics, project hash)
```

`d: 8mm` is the *desired printed* diameter: the compiler enlarges the hole by the `slide` fit gap and the process hole compensation, and records what it did in the report. Bodies are never silently compensated.

A larger example, a lidded Arduino Uno enclosure, lives in [`examples/arduino_enclosure.forma`](examples/arduino_enclosure.forma).

## Features

- **Typed, dimensional language**: `Length`, `Angle`, … are distinct types; mixing them is a compile-time error.
- **Declarative geometry**: primitives, booleans, transforms, hull, patterns, drilling features, fasteners and enclosures in the standard library.
- **Tolerances and profiles**: printer / material / quality profiles as TOML data (built-ins for Bambu Lab printers and PLA, PETG, ABS, ASA, TPU), with a calibration workflow planned.
- **Structured diagnostics**: stable codes (`E` error, `W` warning, `I` info, `P` DFAM), spans, labels, help text, fixes and extra `data`. Output as text or JSON; messages in English and Italian (`--lang en|it`).
- **Reproducible builds**: hash-consed IR, canonicalized meshes, deterministic algorithms. The same input yields the same STL, byte for byte.
- **Report for tools and agents**: `report.json` with parameters, assumptions, inspections, per-part metrics (volume, mass, bounding box, center of mass), applied tolerances and diagnostics. Its JSON Schema is available via `forma schema report`.

## Project status

Forma is implemented as a Rust workspace following [the specification](Forma_Linguaggio_e_compilatore_v1_2.md) (Italian). Live progress is tracked in [`STATUS.md`](STATUS.md).

| Area | State |
| --- | --- |
| Lexer, parser, formatter, resolver, type checker | Working (lexer fuzzing run pending) |
| IR with hash-consing, evaluator, standard library | Working |
| Geometry kernel | Working with a pure-Rust fallback CSG kernel; the Manifold/WASM backend (spike M-00) is still open |
| Profiles, tolerances, features, fasteners, enclosures | Working |
| STL exporter and `report.json` | Working |
| CLI: `build`, `check` (with `--fix`), `fmt`, `schema` | Working |
| DFAM analysis, auto-orientation, `plate` packing | In progress (analysis crate written, pipeline wiring pending) |
| `inspect`, `preview` (PNG), `calibrate`, `explain`, text/fonts | Planned |
| MCP server, JS/npm host and WASM sandbox, generated docs, LLM benchmark | Planned |

Milestones reached: **M1** (drilled cube and NEMA-17 bracket compile to STL + report) and **M2** (the Arduino enclosure compiles to base and lid STLs).

## Getting started

Requirements: a Rust toolchain (edition 2024, MSRV **1.85**).

```bash
git clone https://github.com/OWNER/REPO.git
cd REPO
cargo build --release

# Check a file (diagnostics only)
cargo run --release -p forma-cli -- check examples/arduino_enclosure.forma

# Build STL files and report.json
cargo run --release -p forma-cli -- build examples/arduino_enclosure.forma --out out/

# Format a file / inspect the JSON Schemas
cargo run --release -p forma-cli -- fmt examples/arduino_enclosure.forma
cargo run --release -p forma-cli -- schema report
```

### Useful options

| Option | Meaning |
| --- | --- |
| `--set name=value` | override a `param` (units required, e.g. `--set wall=2.4mm`) |
| `--only Name,…` | export only the named parts |
| `--lang en\|it` | diagnostic language (also `FORMA_LANG`) |
| `--format text\|json` | human-readable or JSON diagnostics |
| `--deny-warnings` | treat warnings as errors |

Exit codes: `0` success, `1` source errors, `2` CLI misuse, `3` configuration errors, `4` I/O or sandbox errors, `5` resource limit exceeded, `70` internal bug.

## DFAM validation

Diagnostics `P0001`–`P0010` analyze the *oriented, placed* mesh of each `part`:

| Code | Rule |
| --- | --- |
| P0001 | oriented bounding box exceeds the build volume |
| P0002 | overhang steeper than the material limit |
| P0003 | bridge longer than the allowed span |
| P0004 | wall thinner than the minimum |
| P0005 | gap narrower than the minimum |
| P0006 | first-layer contact area too small or missing |
| P0007 | part likely to tip over (center of mass / slenderness) |
| P0008 | floating body |
| P0009 | multiple bodies where one is expected |
| P0010 | triangle budget exceeded |

Severities can be overridden in `forma.toml` under `[dfam]`. The algorithms are deterministic (median-split BVH, fixed traversal order) and documented in §12 of the specification.

## Repository layout

```text
crates/
  forma-diag      structured diagnostics, i18n, JSON Schema
  forma-units     units and dimensions
  forma-syntax    lexer, parser, AST, canonical formatter
  forma-resolve   name resolution
  forma-typeck    type and dimension checking
  forma-ir        intermediate representation, hash-consing
  forma-kernel    geometry kernel and tessellation
  forma-eval      evaluator and standard library
  forma-export    binary STL and report.json
  forma-core      end-to-end pipeline orchestration
  forma-cli       command-line interface
  forma-analysis  DFAM analysis, orientation, plate (in progress)
examples/         sample .forma programs
STATUS.md         module-by-module progress
```

## Development

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check
```

These four checks run in CI on every push and pull request. The lexer has a deterministic fuzz test and a `cargo-fuzz` harness in `crates/forma-syntax/fuzz/`, run weekly (and on demand) by the `fuzz` workflow.

Before opening a pull request, update the relevant row and notes in `STATUS.md`.

## Roadmap

1. Finish DFAM analysis, auto-orientation and `plate` (M-13, M-14), then limits and parallel builds (`--jobs`, M-20).
2. Diagnostic catalog and generated documentation (M-21, M-22).
3. Preview rendering, calibration, MCP server and the JS/WASM distribution (M3).
4. Release hardening (M4); later 3MF export, general fillets/shells and `std::mech`.

Non-goals for v1: slicing and G-code, STEP/B-rep, organic modeling, simulation, a GUI editor.

## License

Licensed under the [Apache License 2.0](LICENSE).