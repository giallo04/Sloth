# Contributing to Sloth

Thank you for your interest in Sloth.

## Prior Agreement Required

Sloth is distributed under a dual-licensing model (`AGPL-3.0-only` and commercial licensing). **External contributions require a prior written agreement with the author** before submission or acceptance, so that the copyright holder can maintain dual-licensing compatibility.

Please contact the author, **Gianluca Cinquegrana** (GitHub: [giallo04](https://github.com/giallo04)), before opening a pull request with code or documentation changes.

## Development Checks

When authorized to contribute, ensure all local checks pass before submitting:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --no-fail-fast
python3 scripts/check_docs.py
```

`scripts/check_docs.py` checks links, decision identifiers, specification totals, the guide embedded in `docs/LLM/prompt.txt`, versions and SPDX headers without compiling anything.

Development sessions driven by an LLM agent can start from [`docs/LLM/prompt_for_dev.txt`](docs/LLM/prompt_for_dev.txt), which lists the files to read first and the rules to follow (Italian).
