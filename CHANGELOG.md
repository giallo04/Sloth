# Changelog

All notable changes to this project will be documented in this file.

## [1.2.0] - Unreleased

### Removed
- Broken examples (`jotaro_ex/`, `bomb_devil_funko.sloth`), trivial or defective ones (`knob_loft.sloth`, `Doppia_Spirale.sloth`), development logs, one-off scripts and a stray crate lockfile.

### Changed
- Documentation realigned with the code: `docs/cli.md` lists `sloth inspect`, `sloth tokens`, `sloth serve`, `sloth docs --card` and `--grammar gbnf`; builtin count is 245 in `docs/language.md`, `docs/language-full.md` and `docs/LLM/prompt.txt` (matches `sloth builtins --json`; `docs/reference.md` regenerated, unchanged); `docs/specs/README.md` decision range is `D-01`..`D-56` and the M2 status row covers D-54..D-56; `docs/specs/idiomi.md` next-step list and `docs/specs/valutazione-proposte.md` (update note) follow D-54..D-56. Orphan documents are linked from `CONTRIBUTING.md`, `docs/cli.md` and `docs/specs/README.md`. Documentation only.
- Removed a UTF-8 BOM from `examples/logo.sloth` (same STL and `ir_hash`).
- Architecture review (documentation only, no code changed, nothing built or run): `docs/architecture.md` now describes the `sloth 2.0;` AST rewrites (short forms, implicit units) and the full CLI command list; `docs/specs/architettura-to-be.md` has the As-Is column realigned and a new section 7 with the findings; `docs/specs/decisioni.md` records proposals D-57..D-60 (single front-end function and `sloth-lower` crate, MSRV vs toolchain, builtin counting rule after `hole_at`, BPE as an exit metric); `docs/specs/idiomi.md` states that measures stop at 17 December 2026 and that the registry has 245 builtins; `Roadmap.md` baseline table updated for `sloth serve` and the builtin count. The stray, already-applied `docs_cleanup.patch` was removed from the repository root.
- Added the `sloth-lower` crate (D-57): the `sloth 2.0;` AST rewrites (`sugar`, `units`) moved there from `sloth-typeck`; `sloth-core` now runs the front end through one `frontend()` function for both `check` and `build`; the closed-mesh classification moved to `sloth-core::gate` (same behavior, threshold now the named constant `MAX_WARN_BOUNDARY_EDGES`).
- Fixed (D-61): implicit `Field` to `Solid` conversion (D-49) turned `field.move(...)` into a `Solid`, so nested `smooth_union` failed with `FRM-E4010`; 12 examples did not build. The conversion now applies only where no overload of the builtin accepts a `Field`. Before/after on all 72 examples and recipes: 60 byte-identical in `ir_hash`, triangles, volume and closure, 12 fixed, none worse.
- Measured the migrated corpus and benchmarks per domain (`docs/specs/idiomi.md`) and drafted RFC O4 for intent-level holes (D-46; implemented later, see the `.hole(...)` entry below).
- RFCs A1, A2/A3 and A8 are accepted by the maintainer; decisions D-43, D-44 and D-45 are now final. Documentation only.
- CI: macOS added to the cross-OS matrix (D-33); the Rust toolchain is read from `rust-toolchain.toml`; the redundant `manifold` job is replaced by `kit-example`; workflow `permissions` and `concurrency` added.
- `SECURITY.md` rewritten (it was the GitHub template text with broken links); contact placeholders in `COMMERCIAL.md` and `CONTRIBUTING.md` filled; stale `forma` link in `.github/FUNDING.yml` fixed.
- Guides and LLM prompt are titled with the language version (1.2) instead of the legacy `v1.9`.
- `docs/specs/README.md`: M2 has 69 acceptance criteria (total 222, was 216).
- SPDX headers added to `sloth-serve`, `hull3.rs` and `scripts/gen_language_ref.py`.
- `docs/diagrams/crates.puml` lists `sloth-serve` (the SVG renders still need regenerating with `scripts/render_diagrams.ps1`).
- `scripts/mine_idioms.py` reports a missing path instead of a Python traceback.
- `.gitattributes`: the `*.wasm` and `*.gz` rules were merged on one line.
- Examples, cookbook and guides use method chains (`x.move(...)`, `x.paint(...)`) and `+` for unions. Geometry is unchanged (same `ir_hash` for all 72 files).
- `examples/logo.sloth`, `docs/cookbook/mascot_sloth.sloth` and `docs/cookbook/gallery_low_poly_penguin.sloth` use `hull(points)` instead of the local `sfaccettato` helper (0.3 mm node spheres). **Geometry changes** (volume -2.9% to -3.1%, roughly half the triangles); the penguin part is now closed.
- LLM guide (`docs/LLM/prompt.txt`): faceted forms are taught as a hull of points instead of a hull of tiny cubes.
- `scripts/mine_idioms.py` no longer counts `fn` definitions as calls.
- Renamed the README showcase example (a third-party character) to `mech_statue.sloth` (part `MechStatue`) and removed third-party trademark references; geometry is unchanged. README triangle count corrected to 12,543.
- Documentation and CLI help aligned with the binaries (`sloth-serve`, export formats, build options).
- Fixed double-encoded UTF-8 in Italian diagnostics.
- Renamed project, CLI binary, language header (`sloth 1.2;`), file extension (`.sloth`), configuration (`sloth.toml`), and workspace crates (`sloth-*`) from Forma to Sloth.
- Switched project license to dual licensing: `AGPL-3.0-only` or a separate commercial license (`COMMERCIAL.md`).

### Added
- M2 O1: `.fillet([r0, r1], along: z)` in `sloth 2.0;` (rewritten to `variable_fillet`, with `from`/`to` inferred from bbox when omitted) (D-56).
- M2 O1/O4: `.color([c1, c2], along: z)` (rewritten to `gradient`) and `.engrave("A1" | shape2, on: top)` / `.emboss(..., on: ...)` (rewritten with `anchor`/`text2d`) in `sloth 2.0;` (D-55).
- M6 US-07: `GOVERNANCE.md` and `rfcs/0000-template.md`.
- M2 A9/O1: `box(x, y, z)` positional form and `[1, s]` / `[0, a]` ramp forms on `taper` and `twist` in `sloth 2.0;` (D-54).
- M4 US-01/US-03/US-05: `sloth inspect <file.sloth> [--part A,B] [--contacts] [--format text|json]` and `sloth docs --grammar gbnf`.
- M2 US-14: `sloth docs --card` (compact Sloth 2.0 Language Card).
- M2 O2/O3/O4: semantic selectors (`edges: vertical|convex|concave`, `faces: top|bottom|left|right|front|back`), `.shell(w, open: top)`, and `.on(a.top)` (rewritten to `place_on`), behind `sloth 2.0;` (D-52, D-53).
- M2 A4/A5/A6/A9/O6: `sym x { ... }` (D-51), `soft(k) { ... }` / `hard { ... }` (D-48), implicit `Field -> Solid` conversion (D-49), `.rot(x:, y:, z:)` with migration, and implicit `center`/`over` on `twist`/`taper`/`bend`/`shear`/`wave` (D-50).
- M2 O4 (D-46): `.hole(...)` on solids in `sloth 2.0;` (rewritten to `hole_at`), supporting `d:` or screw size (`"M3"`), `at:` `[x, y]` list / `rows`, optional `depth:` (through-hole when omitted), `head:`, `insert:`.
- M2 A11 (D-47): indexed and multi-binding `for i, x in L` and `for i in A, j in B` loops, and iteration over `Path2`/`Path3`.
- M1 US-02/BR-05: `defect_center` on `ManifoldCheck` (reported in open-mesh diagnostics) and atomic staged writes in `sloth build`.
- M0 US-03: `sloth serve` subcommand launching `sloth-serve`.
- M2 A8 (RFC A8, US-05), behind the `sloth 2.0;` header, still in development: compact tables `rows { 1 2 3; 4 5 6 }` for a list of lists of numbers (negative and unit cells allowed, same row width, `;` separates rows). Rewritten after parsing, so the same `ir_hash` as the list; `sloth fmt` keeps them and `sloth fmt --migrate` converts literal numeric lists with verification. Codes `E2012` and `E2013`. Measured on the migrated corpus: 24584 to 23536 lexical tokens, same geometry on 72 files.
- M2 A2/A3 (RFC A2/A3, US-03), behind the `sloth 2.0;` header, still in development: `.at(x, y, z)` for `.move(by: [x, y, z])` (omitted axes are 0, also `x:`/`y:`/`z:`, a list, or `by:`), `.color(c)` for `.paint(color: c)` and `material`, and `#RRGGBB`/`#RRGGBBAA` color literals for `hex("...")`. They are rewritten after parsing, so no new builtin and the same `ir_hash` as the 1.x form; `sloth fmt` keeps the short forms and `sloth fmt --migrate` uses them where it can prove the program is unchanged. Codes `E2008` and `E2009`. 1.x files are unchanged.
- M2 A1, implicit units (RFC A1, US-02), behind the `sloth 2.0;` header, still in development: bare numbers used as lengths or angles take `mm`/`deg`; `unit cm;`; `sloth fmt --migrate`; codes `E2006`, `E2007`, `E4016`, `E4017`. `--set` without a unit follows the file unit. 1.x files are unchanged. Measured on a migrated copy of the corpus: cookbook token median 55 to 50, examples 1035 to 918, same `ir_hash` on the 83 files that build.
- `scripts/check_docs.py` and CI job `docs-consistency`: links, decision identifiers, specification totals, the guide embedded in `docs/LLM/prompt.txt`, versions, SPDX headers and builtin counts.
- `docs/specs/architettura-to-be.md`: target architecture for 2.0 compared with the current one.
- `scripts/check_equivalence.py`: checks that rewriting examples and recipes leaves `ir_hash` and part measurements unchanged.
- Accepted RFC for implicit units (`docs/specs/rfc-a1-unita-implicite.md`, D-18); implemented, see M2 A1 above.
- All pending decisions and open questions in `docs/specs/` are resolved (D-07 to D-42).
- Rendering benchmarks `bench/` (B-01 to B-13, listed in `bench/banchi.json`) with a measured 1.x baseline; B-01 to B-03 are read from git history.
- `scripts/measure_baseline.py` reports lexical and BPE (`o200k_base`, vendored in `scripts/tokenizer/`) tokens per benchmark and per domain, and exits non-zero when a file does not build or a benchmark is missing. It needs `tiktoken==0.14.0` and a full clone.
- `scripts/audit_std.py` and audit sheets for the 11 `std::*` modules in `docs/specs/idiomi.md`.
- Two open-mesh regression cases for M1 in `tests/regressions/open_mesh/`.
- `hull` accepts a list of `Vec3<Length>` points and returns the closed convex solid of the point cloud (interior and coplanar-with-a-face points are dropped; fewer than 4 or fully coplanar points give `E5310`). New 3D convex hull routine in `sloth-eval` (`hull3`, deterministic incremental algorithm with tests).
- `sloth tokens <file|dir>... [--items] [--top N] [--format text|json]`: lexical token cost per file and per top-level item, same rule as `scripts/measure_baseline.py`.
- `scripts/mine_idioms.py`: ranks repeated calls and local helper functions of a `.sloth` corpus by token cost; first measurement recorded in `docs/specs/idiomi.md`.
- `docs/specs/`: measured baseline, decision log and 14-section specifications for roadmap milestones M0-M6.
- `Roadmap.md` extended to milestones M0-M6 (intent operations, parametric forms, semantic kits), with proposed decisions D-18 to D-31.
- `scripts/measure_baseline.py`: reproducible measurement of mesh closure, triangles, build time and token counts over all examples and cookbook recipes.
- `sloth-serve` web studio backend (`compiler` subprocess runner for `check`/`build --export glb`/`--fix` and validated UI `options` schema).
- Spatial and anchor builtins (`anchors`, `has_anchor`, `ground`, `place_on`, `rotate_to`, `look_at`).
- `offset_path` support for `join: "miter" | "bevel" | "round"` (with `segments:`) and `Path3` (with optional `up:`).
- `CHANGELOG.md`, `CONTRIBUTING.md`, `COMMERCIAL.md`, and SPDX headers across Rust sources.

### Fixed
- Enabled `ExportKind::Plate` selection in `sloth-core` when a file defines a `plate`, fixing `plate` 3MF and PNG preview exports.
- Updated `curve_deform` tangent extrapolation and extent bounds so deformed fields close cleanly.
- Updated `sloth-typeck` list literal inference for `Vec2`/`Vec3` elements involving `Ty::Error`.
- Fixed and re-enabled `m16c_preview_options`, `m32d_pose`, `m41d_plate_3mf`, `m44d_faces_select`, `m56_ops`, `cookbook`, and `examples_gate` (with `bomb_devil_funko.sloth` tracked as a known `E9900` kernel limit).