# Contributing to Sloth

Thank you for your interest in Sloth.

## Prior Agreement Required

Sloth is distributed under a dual-licensing model (`AGPL-3.0-only` and commercial licensing). **External contributions require a prior written agreement with the author** before submission or acceptance, so that the copyright holder can maintain dual-licensing compatibility.

Please contact **[NOME]** at **[CONTATTO]** before opening a pull request with code or documentation changes.

## Development Checks

When authorized to contribute, ensure all local checks pass before submitting:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --no-fail-fast
```
