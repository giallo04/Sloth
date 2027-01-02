# Diagnostics

Every problem Sloth finds is a diagnostic: a code, a severity, a source span, a message, a help line and, when the correction is mechanical, a fix. The same record is printed as text for people and as JSON for tools. Both come from one Rust type (`sloth_diag::Diagnostic`); `sloth schema diagnostic` prints its JSON Schema. Messages exist in English and Italian (`--lang en|it`).

## Codes

A code is `SLO-`, a letter and four digits, for example `SLO-E4012`. Before 2.0 the prefix was `FRM-`: the JSON of a renamed code also carries `legacy_code`, `sloth --diag-compat 1` prints the old codes, and `--dfam`, `sloth.toml` accept both. `D0001` (warning) marks a deprecated 1.x name.

| Letter | Meaning |
|---|---|
| `E` | error: the build fails |
| `W` | warning |
| `I` | information recorded in the report: nothing to fix |
| `P` | DFAM finding; its severity depends on the rule and on configuration |

The first digit of an `E` or `W` code tells where it comes from:

| Range | Area | Examples |
|---|---|---|
| 1xxx | lexer | `E1003` unterminated string |
| 2xxx | syntax and file structure | `E2002` expected `;`, `E2040` `print` outside a part body |
| 3xxx | names, imports, recursion | `E3001` undefined name, `E3101` recursion, `E3410` imported file not found |
| 4xxx | types, units, roles | `E4001` incompatible operands, `E4012` number without unit, `E4201` `+` between a body and a cutter |
| 5xxx | evaluation and builtin arguments | `E5310` builtin error, `E5313` missing argument, `E5314` invalid value or combination, `E5330` field grid too large, `W5344` colors lost in STL |
| 6xxx | geometry kernel | `E6104` self-intersecting polygon, `E6105` kernel failure |
| 7xxx | files | `E7001` STL encoding, `E7002` source not readable, `E7003` output not writable |
| 8xxx | command line | `E8001` invalid option or environment value |
| 9xxx | limits and mesh validity | `E9001` step limit, `E9003` triangle limit, `SLO-E9901`…`SLO-E9906` mesh not exportable (open edges, non-manifold, self-intersections, degenerate triangles, orientation, empty), `SLO-W9900` defective mesh exported with `--allow-open-mesh` |

The full catalog, with one line per code, is in [`language-full.md`, section 8](language-full.md) (Italian).

## `check` and `build`

| | `sloth check` | `sloth build` |
|---|---|---|
| Runs | the front end: parsing, names, types, units | the whole pipeline |
| Builds geometry | no | yes |
| Reports | syntax, name, type and unit problems | everything, including builtin errors, kernel errors, mesh validity and DFAM |
| Applies fixes | `--fix` | no |

Builtin errors (a wrong value, an unknown anchor) appear only with `build`, because `check` does not run builtins.

## Text output

```text
bad.sloth:3:16: error[SLO-E4012]: bare number without unit where `Length` is expected
3 |     box(size: [10, 10, 10])
  |                ^^
help: add `mm` after the number
fix: insert `mm`
```

The first line is `file:line:col: severity[code]: message`. Then come the source line with a caret under the span, the `help:` line from the catalog and, when there is one, the `fix:` that `sloth check --fix` would apply.

## JSON output

`--format json` (or `SLOTH_FORMAT=json`) prints one object with all diagnostics and a summary. Shortened example, from the same file:

```json
{
  "diagnostics": [
    {
      "code": "SLO-E4012",
      "severity": "error",
      "message": "bare number without unit where `Length` is expected",
      "span": {
        "file": "bad.sloth",
        "start": { "line": 3, "col": 16, "offset": 37 },
        "end": { "line": 3, "col": 18, "offset": 39 }
      },
      "labels": [],
      "help": "add `mm` after the number",
      "fixes": [
        {
          "description": "insert `mm`",
          "applicability": "machine",
          "edits": [
            { "file": "bad.sloth", "start": { "offset": 39 }, "end": { "offset": 39 }, "replacement": "mm" }
          ]
        }
      ],
      "data": {},
      "stack": []
    }
  ],
  "summary": { "errors": 3, "warnings": 0, "infos": 0 }
}
```

| Field | Content |
|---|---|
| `code`, `severity`, `message`, `help` | as in the text output; `severity` is `error`, `warning` or `info` |
| `span` | file and start/end positions: `offset` in UTF-8 bytes from 0, `line` from 1, `col` from 1 in code points |
| `labels` | extra spans with a short text |
| `fixes` | each with a `description`, an `applicability` and the `edits` to apply |
| `data`, `stack` | measured values and call stack, when relevant |

A fix with `applicability: "machine"` is safe and mechanical: `sloth check --fix` applies it. A fix with `"suggestion"` needs judgment and is never applied automatically. Field order is fixed, so the JSON itself is deterministic.

## Exit codes

| Code | When |
|---|---|
| 0 | no errors (warnings allowed, unless `--deny-warnings`) |
| 1 | at least one error, including DFAM findings at error severity |
| 2 | invalid command-line value, for example `--format xml` |
| 4 | the source file could not be read (`SLO-E7002`) |

## DFAM findings

`sloth build` checks every finished mesh against the printing process declared in `process { printer:, material:, quality: }`. A finding names the part and reports what it measured. Its span points at the start of the file, because it describes geometry rather than one call: rebuild a single part with `--only <Part>` to isolate it.

```text
field_06_tapered_tube.sloth:1:1: warning[SLO-P0002]: `Tail`: overhang of 80° exceeds the 45° limit over 15.7 mm²
1 | sloth 1.2;
  | ^
help: reorient with `print { orient: "auto" }`, add a `chamfer_box` at the base, or allow supports
```

| Code | Finding |
|---|---|
| `P0002` | overhang steeper than the limit (45° in the default process), with the area affected |
| `P0003` | bridge longer than the limit (10 mm in the default process) |
| `P0005` | gap between facing surfaces narrower than the minimum (0.40 mm) |
| `P0006` | first layer: an error when nothing rests on the bed, a warning when the contact area is below 25 mm² |
| `P0007` | the part may tip over: its centre of mass lies outside the contact footprint |
| `P0008` | floating body, not connected to the rest of the part |
| `P0011` | more colors than `max_colors` in `[dfam]` (the AMS/MMU limit) |

<!-- TODO(docs): P0001, P0004, P0009, P0010 (read the messages in crates/sloth-analysis before filling). -->

### Changing severities

- `--dfam P0008=warning` sets one rule (repeatable); levels are `off`, `info`, `warning`, `error`.
- `[dfam]` in `sloth.toml` does the same per project, for example `P0008 = "warning"`, plus `max_colors` for `P0011`.
- `--deny-warnings` turns every warning into an error, which is useful in CI.
- `--lenient` makes the export permissive.

Command-line flags take precedence over `sloth.toml`.

## Diagnostics in tests

- `tests/diag/<CODE>/bad.sloth` with `expected.json` (and optional `opts.txt`) are golden tests: the JSON output must match byte for byte.
- A cookbook recipe can require or forbid a code in its `.expect` file: `warning: SLO-W5344`, `no-warning: SLO-W5344`.