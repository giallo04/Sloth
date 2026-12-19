# Architecture

Sloth is a compiler: a `.sloth` text file goes in, print-ready files come out, and the same source always produces the same bytes. This page explains how the workspace is split and where that guarantee comes from. For the language see [language.md](language.md), for the command line [cli.md](cli.md), for error codes [diagnostics.md](diagnostics.md).

## The pipeline

![Sloth pipeline](img/pipeline.svg#gh-light-mode-only)
![Sloth pipeline](img/pipeline-dark.svg#gh-dark-mode-only)

| Stage | Crates | What it does |
|---|---|---|
| Front end | `sloth-syntax`, `sloth-lower`, `sloth-resolve`, `sloth-typeck` | Parses the source into an AST (the same crate formats code for `sloth fmt`). In files that start with `sloth 2.0;` two AST rewrites then run, in this order: the short forms (`.at`, `.color`, `#color`, `rows`, `sym`, `soft`/`hard`, `.hole`, `.shell`, `.on`, `.engrave`, ramps; `sloth_lower::sugar`) and implicit units (`sloth_lower::units`). Name resolution follows (`use std::...` modules, method-style calls such as `post.move(...)`, recursion check), then type, physical-dimension and `body`/`void` checks. The later stages never see the short forms: they get the same AST as the long form and therefore the same IR hash. `sloth-core` runs all front-end steps in one function (`frontend()`), shared by `check_source` and `build_source`. |
| Evaluate | `sloth-eval`, `sloth-ir` | Runs the program and the standard library and builds a geometry IR. Identical subtrees are stored once (hash-consing with BLAKE3). |
| Kernel | `sloth-kernel-manifold`, `sloth-kernel` | Turns the IR into triangle meshes: booleans and meshing through Manifold, SDF fields sampled on a grid (`cell:` or `quality:`). |
| Analysis | `sloth-analysis` | Design-for-additive checks (DFAM), print orientation and plate packing, on the finished meshes. |
| Export | `sloth-export` | Writes STL, 3MF, OBJ/MTL, PLY, GLB, PNG previews and `report.json`. |

`sloth-core` drives the stages for every part, assembly and plate, builds parts in parallel (`--jobs`), checks that each final mesh is closed and free of self-intersections and degenerate triangles (`sloth-core::gate`, `SLO-E9901`…`SLO-E9906`, `SLO-W9900`) and turns analysis results into diagnostics.

`sloth check` runs the front end only. It is fast and needs no geometry, but it cannot see problems that appear only while the model runs, such as a wrong value passed to a builtin or an unknown anchor. Those, and every DFAM finding, come from `sloth build`.

## Crates

![Sloth crates](img/crates.svg#gh-light-mode-only)
![Sloth crates](img/crates-dark.svg#gh-dark-mode-only)

An arrow means "uses". Edges already implied by a longer path are left out, so `sloth-eval` also uses `sloth-ir`, `sloth-diag` and the others below it.

| Crate | Role |
|---|---|
| `sloth-cli` | The `sloth` binary: `check`, `build`, `estimate`, `preview`, `fmt`, `inspect`, `tokens`, `docs`, `builtins`, `schema`, `serve`, `calibrate`, `version` (see [cli.md](cli.md)). `tokens` counts lexical tokens for the idiom method. |
| `sloth-serve` | The `sloth-serve` binary: local web studio. It runs the `sloth` binary as a subprocess (`SLOTH_BIN`). |
| `sloth-mcp` | Model Context Protocol server: JSON-RPC 2.0 on stdio. It runs the `sloth` binary as a subprocess and does not link the compiler. |
| `sloth-core` | End-to-end pipeline, parallel builds, open-mesh classification (`gate`), import expansion and `sloth fmt --migrate` (`migrate`, `migrate_sugar`). |
| `sloth-syntax` | Lexer, parser, AST, formatter. The lexer is fuzzed weekly in CI. |
| `sloth-resolve` | Symbols, standard-library modules, method-call syntax, recursion check. |
| `sloth-lower` | The `sloth 2.0;` AST rewrites that run before resolution: short forms (`sugar`) and implicit units (`units`). Depends on `sloth-syntax`, `sloth-diag`, `sloth-units` and `sloth-builtins`. |
| `sloth-typeck` | Static types, dimensional analysis, `body`/`void` roles. |
| `sloth-units` | Dimensions as integer exponents of length, angle and mass; canonical units mm, rad, g. |
| `sloth-eval` | Evaluator and standard library: AST to IR. |
| `sloth-ir` | Geometry IR with BLAKE3 hash-consing. |
| `sloth-geom2` | 2D regions in canonical form on an integer grid of 1e-6 mm. |
| `sloth-spatial` | BVH, closest point, signed distance and ray queries on meshes. |
| `sloth-kernel` | Mesh type, tessellation, a native BSP CSG and the in-memory mesh cache. |
| `sloth-kernel-manifold` | Default geometry backend: Manifold compiled to WebAssembly and run with wasmtime. |
| `sloth-analysis` | DFAM, orientation, plate packing. Works only on meshes. |
| `sloth-export` | File writers and previews. |
| `sloth-diag` | The `Diagnostic` type and the English/Italian message catalog. |
| `sloth-builtins` | The single registry of builtins: names, modules, signatures, docs. |

## Where this is going

The target architecture for 2.0 (closed-mesh gate, adaptive mesher, migration tool, embedded `std/*.sloth` kits, conformance suite) is modelled in [specs/architettura-to-be.md](specs/architettura-to-be.md), in Italian like the other specifications. This page describes only what exists today. Known gaps between the two, found by reading the code, are listed in section 7 of that document (the closed-mesh gate still allowing up to 32 open edges, the remaining proposals).

## Determinism

"Same source, same bytes" is a property of every stage, not a post-processing step.

- **IR.** Nodes are identified by a BLAKE3 hash of their content, not by allocation order, so the same model gives the same IR whatever the evaluation order or the number of threads.
- **2D geometry.** `sloth-geom2` quantizes coordinates to integers (1e-6 mm), so comparing, hashing and ordering profiles is exact and does not depend on the backend or on `--jobs`.
- **Spatial queries.** `sloth-spatial` builds its BVH with total orderings and uses only exact IEEE operations and `sqrt`; its one transcendental function (`atan2`) comes from `libm`.
- **Kernel.** The default backend runs Manifold as a WebAssembly module inside wasmtime, so the same code executes on every platform.
- **Analysis.** Iteration orders are fixed; no hash map influences the output.
- **Cache.** The mesh cache lives in memory and is keyed by the IR hash, so a hit returns exactly what a miss would compute. Nothing is cached on disk.

How this is tested: every cookbook recipe is built twice and the STL and 3MF bytes are compared ([`cookbook.rs`](../crates/sloth-core/tests/cookbook.rs)), and CI runs the test suite on Linux, macOS and Windows.

## Geometry backend

`--kernel auto|manifold` (also `SLOTH_KERNEL` and `[kernel] backend` in `sloth.toml`). `auto` is the same as `manifold`, and there is no automatic fallback: a backend failure is reported as `FRM-E6105`. The BSP kernel in `sloth-kernel` is still used internally to realize the source solids of fields, and in tests.

Fields (`field_*`, `lattice`, `pose`, `warp`, ...) are sampled on a grid. `sloth estimate` predicts cells and triangles before meshing, and the `max_cells` and `max_triangles` limits stop a build that would grow too large.

## Documentation from the registry

- `sloth builtins --json` and `sloth docs` read `sloth-builtins`.
- [`reference.md`](reference.md) is regenerated with `scripts/gen_language_ref.py`.
- A test checks that every builtin in the registry appears in [`language-full.md`](language-full.md) and that the guide states the right count.
- `sloth docs --bundle min|full` prints the guide as one text for an LLM; `sloth-mcp` serves the same texts as `sloth://llms-min.txt` and `sloth://llms-full.txt`.

## Diagrams

The diagrams on this page and in the README are rendered from [`docs/diagrams/`](diagrams/) with `scripts/render_diagrams.ps1` (Java only: PlantUML is downloaded on first use and Graphviz is not needed). Edit the `.puml` sources, never the SVGs.