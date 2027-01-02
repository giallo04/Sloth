# Command line

`sloth` is the compiler (crate `sloth-cli`). Build it with `cargo build --release`: the binary is `target/release/sloth`. During development, use `cargo run -p sloth-cli -- <command>`.

## Commands

| Command | What it does |
|---|---|
| `sloth build <file>` | Compiles every part and exports files |
| `sloth check <file>` | Front-end diagnostics, without building geometry |
| `sloth estimate <file>` | Estimates cells and triangles of each field before meshing (same as `build --dry-run`) |
| `sloth preview <file>` | Deterministic PNG previews, without writing meshes |
| `sloth fmt <file>` | Formats the source |
| `sloth calibrate` | Writes a calibration file: holes, pegs, bridges, overhangs |
| `sloth inspect <file>` | Volume, bounding box, components, minimum thickness and contacts of each part |
| `sloth idioms <dir>` | Ranks cloned calls across `.sloth` files by tokens × occurrences |
| `sloth tokens <file\|dir>...` | Lexical token cost per file and per top-level item |
| `sloth docs` | Documentation of builtins and diagnostics, as Markdown or JSON; also the compact Language Card and the GBNF grammar |
| `sloth serve [file]` | Starts the local web studio (`sloth-serve`) |
| `sloth builtins [--json]` | The builtin registry |
| `sloth schema diagnostic\|report` | JSON Schema of a diagnostic or of `report.json` |
| `sloth version` | Version and kernel backend |

`sloth <command> --help` prints the options of one command. Today the help of `build` lists only part of its options; the complete list is below and in `sloth --help`.

## `sloth build`

```text
sloth build <file> [--out dir] [--set name=value]... [--only A,B] [--kernel auto|manifold]
                   [--jobs N] [--limit k=v]... [--format text|json] [--lang en|it] [--deny-warnings]
                   [--dfam P0008=warning]... [--lenient] [--allow-open-mesh]
                   [--export stl,3mf,obj,ply,glb,png] [--stats] [--dry-run]
```

| Option | Meaning |
|---|---|
| `-o`, `--out <dir>` | output folder (default `out`) |
| `--set name=value` | overrides a `param`; quantities need a unit, for example `--set wall=2.4mm` |
| `--only A,B` | builds only these parts |
| `--kernel auto\|manifold` | geometry backend; `auto` is `manifold` |
| `-j`, `--jobs <n>` | number of parallel workers |
| `--limit k=v` | overrides a limit: `max_steps`, `max_loop_iterations`, `max_triangles`, `max_cells`, `timeout_ms` |
| `--export <formats>` | any of `stl`, `3mf`, `obj`, `ply`, `glb`, `png` |
| `--format text\|json`, `--lang en\|it` | diagnostic format and language |
| `--deny-warnings` | warnings become errors |
| `--dfam CODE=level` | severity of one DFAM rule: `off`, `info`, `warning`, `error` |
| `--lenient` | permissive export |
| `--allow-open-mesh` | exports meshes that are not closed (for rendering, not for slicing) |
| `--stats` | time per stage and triangle counts on stderr |
| `--dry-run` | estimate only, like `sloth estimate` |

Output, for each part: `<Part>.stl` and, with `--export`, `<Part>.3mf`, `<Part>.obj` (with `.mtl`), `<Part>.ply`, `<Part>.glb` and `<Part>.png` (a 2x2 preview with a color legend), plus one `report.json` for the build. 3MF keeps per-triangle colors; a file that defines a `plate` exports the plate as one 3MF with one object per copy. Default formats can be set in `sloth.toml`.

## `sloth check`

```text
sloth check <file> [--fix] [--format text|json] [--lang en|it] [--deny-warnings]
```

Parses, resolves and type-checks the file. `--fix` applies the fixes marked `machine`. See [diagnostics.md](diagnostics.md) for what `check` can and cannot see.

## `sloth estimate`

```text
sloth estimate <file> [--set N=V]... [--limit N=V]... [--format text|json] [--lang en|it]
```

Prints the bounding box, cells and triangles of each `field_to_solid` without meshing, and reports fields over `max_cells` (`SLO-E5330`). Run it before building a model with lattices or fine fields.

## `sloth preview`

```text
sloth preview <file> [--part A,B] [--view iso,front,back,left,right,top,bottom] [--cutaway x|y|z=<mm>]
                     [--zoom f] [--size px] [--turntable N] [--smooth deg] [--no-legend]
                     [--set k=v]... [--out dir] [--format text|json] [--lang en|it]
```

Writes `<out>/<Part>.png` for each part, or the plate. Default views are `iso,front,top,right`; `--size` is the side of each view in pixels (default 400, from 16 to 2048); `--cutaway z=5mm` keeps the side at or below the given coordinate; `--turntable N` writes N numbered frames of a full turn instead of the grid; `--smooth` sets the angle for smooth normals (default 40, 0 for flat shading).

## `sloth inspect`

```text
sloth inspect <file> [--part A,B] [--contacts] [--set NAME=VALUE]... [--format text|json] [--lang en|it]
```

Reports volume, bounding box, components and minimum thickness of each part. `--contacts` also estimates the contacts and clearances between parts; `--part` limits the report to the named parts.

`--expand` prints the long form obtained after the `sloth 2.0;` rewrites; `--stats` prints lexical and BPE token counts of the file.

Every command accepts the global `--diag-compat 1`: diagnostics are printed with the 1.x `FRM-` codes instead of `SLO-`.

## `sloth idioms`

```
sloth idioms <dir> [--top N] [--format text|json]
```

Finds calls that are identical except for their literals. A file that does not parse is named and skipped. A missing directory exits with code 4.

## `sloth tokens`

```text
sloth tokens <file|dir>... [--items] [--top N] [--format text|json]
```

Counts lexical tokens (identifiers, numbers, strings and punctuation; comments excluded) with the same rule as `scripts/measure_baseline.py`. Both `lexical` and `bpe_o200k_base` are always reported, per file, per `rows` table and (with `--items`) per item. Folders are read recursively; `--items` gives the cost of each top-level item (`fn`, `part`, `let`, ...) and `--top N` keeps the N most expensive per file.

## `sloth fmt`, `sloth calibrate`, `sloth docs`

```text
sloth fmt <file> [--check] [--migrate] [--compact] [--format text|json] [--lang en|it]
sloth calibrate [--printer <id>] [--out <file.sloth>]
sloth docs [--topic <module>] [--format md|json] [--bundle min|full] [--card] [--grammar gbnf]
```

`fmt --migrate` rewrites a 1.x file as `sloth 2.0;`, removing the `mm` and `deg` suffixes the compiler can infer. Primitives keep their 1.x placement through an explicit `align: "bottom"`, the `ir_hash` of every part is compared before writing, and `--compact` also drops redundant units from files that are already 2.0. `fmt --check` reports whether the file is formatted without rewriting it. `calibrate` writes a printable file to tune hole and peg tolerances, bridges and overhangs on your printer. `docs --bundle min|full` prints the guide as one text, ready to paste into an LLM context. `docs --card` prints the compact Sloth 2.0 Language Card and `docs --grammar gbnf` a GBNF grammar for constrained generation.

## Environment

| Variable | Meaning |
|---|---|
| `SLOTH_FORMAT` | default for `--format` (`text` or `json`) |
| `SLOTH_LANG` | default for `--lang` (`en` or `it`) |
| `SLOTH_KERNEL` | default for `--kernel` (`auto` or `manifold`) |
| `SLOTH_BIN` | path of the `sloth` binary, for `sloth-mcp` |

## Exit codes

`0` success, `1` errors reported, `2` invalid command-line value, `4` source file not readable. Details in [diagnostics.md](diagnostics.md#exit-codes).

## `sloth.toml`

Sloth looks for `sloth.toml` next to the source file, then in the current folder. Command-line flags take precedence.

```toml
[dfam]
max_colors = 4        # P0011: color limit (AMS/MMU)
# P0008 = "warning"   # severity of one DFAM rule: off|info|warning|error

[limits]
max_triangles = 3000000
max_cells = 200000000

[kernel]
backend = "auto"      # auto|manifold

[export]
formats = "stl,3mf"
```

## Slicer verification

The 3MF and GLB exports are checked by hand in the slicers; the checklist and the results table are in [slicer-check.md](slicer-check.md) (the results are still to be filled in).

## Web studio

```
sloth-serve [PATH] [-p PORT] [--no-open]
```

The studio runs the `sloth` binary taken from `SLOTH_BIN`, from its own folder or from the `PATH`. `PATH` is a `.sloth` file or a project folder (default: current folder). The port defaults to the first free one from 7340. There is no `sloth serve` subcommand yet.

## MCP server

`sloth-mcp` lets an LLM client (any client that speaks the Model Context Protocol) check, build and preview Sloth files. Build it with `cargo build --release -p sloth-mcp`; it talks JSON-RPC 2.0 on stdio, one message per line. It finds the compiler through `SLOTH_BIN`, next to its own executable, or on the `PATH`.

A typical client configuration:

```json
{
  "mcpServers": {
    "sloth": {
      "command": "/path/to/target/release/sloth-mcp",
      "env": { "SLOTH_BIN": "/path/to/target/release/sloth" }
    }
  }
}
```

Tools: `check`, `build`, `estimate`, `preview`, `docs`. Resources: `sloth://llms-min.txt` and `sloth://llms-full.txt`. After three consecutive failed `check` or `build` calls, the server asks the model to stop and consult the user.