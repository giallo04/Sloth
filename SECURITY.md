# Security Policy

## Supported versions

| Version | Status |
|---|---|
| `main` (1.2.x, unreleased) | Security and defect fixes |
| 2.0 (planned) | `sloth 1.x` keeps receiving security and defect fixes for 12 months after the 2.0 release, with no new features (decision D-08 in [`docs/specs/decisioni.md`](docs/specs/decisioni.md)) |

## Reporting a vulnerability

Please **do not open a public issue** for a security problem.

Use GitHub's private reporting: open the **Security** tab of the repository and choose **Report a vulnerability**
(<https://github.com/giallo04/Sloth/security/advisories/new>). Include:

- the affected command or crate (`sloth`, `sloth-serve`, `sloth-mcp`, ...) and version or commit;
- a minimal `.sloth` file or request that reproduces the problem;
- the impact you observed (crash, hang, memory use, file access, command execution).

Fixes are released together with a note in [`CHANGELOG.md`](CHANGELOG.md).

## What is in scope

- **Compiler and kernel** (`sloth`, `sloth-core`, `sloth-eval`, `sloth-kernel*`): a source file that makes the
  compiler read or write outside the paths it is given, run code, or exhaust memory beyond the documented
  `max_cells` and `max_triangles` limits.
- **`sloth-serve`** (local web studio on `127.0.0.1`): path traversal, access from other origins or hosts,
  or any way to reach files outside the opened project folder.
- **`sloth-mcp`** (Model Context Protocol server on stdio): any way for a tool call to act outside the
  `check`, `build`, `estimate`, `preview` and `docs` tools.
- **Supply chain**: a dependency with a known advisory (`cargo deny check` runs in CI).

Out of scope: meshes that are not watertight (tracked as a quality goal in the [Roadmap](Roadmap.md), milestone M1)
and denial of service from deliberately huge models when the default limits have been raised by the user.
