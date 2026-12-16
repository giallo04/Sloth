## Summary

<!-- Briefly describe what this PR changes and why. Closes #... -->

## Type of Change

- [ ] Bug fix (non-breaking change fixing an issue)
- [ ] New builtin or language feature (update `REGISTRY`, `DOCS`, and guides)
- [ ] DFAM rule or diagnostic improvement (`FRM-*`)
- [ ] CLI / MCP server / export improvement
- [ ] Documentation / cookbook / gallery assets
- [ ] Refactor / CI / dependency maintenance

## Checklist

- [ ] **Formatting & Lints:** `cargo fmt --all --check` and `cargo clippy --workspace --all-targets -- -D warnings` pass.
- [ ] **Tests:** `cargo test --workspace --no-fail-fast` passes (including determinism and cookbook round-trip checks).
- [ ] **Registry & Docs Sync:** If builtins or diagnostics changed, `docs/reference.md`, `docs/language.md`, `docs/language-full.md`, the copy of the guide embedded in `docs/LLM/prompt.txt`, `CHANGELOG.md`, and `sloth docs` / `sloth builtins --json` remain in sync. `python3 scripts/check_docs.py` passes.
- [ ] **README Assets (if touched):** `scripts/check_readme_assets.ps1` passes.
- [ ] **Licensing & CLA:** I confirm I have read [CONTRIBUTING.md](CONTRIBUTING.md) and have the required written contributor agreement on file for external contributions under `AGPL-3.0-only` + Commercial dual licensing.