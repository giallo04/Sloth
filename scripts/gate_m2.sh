#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
# Gate M2 (T10). Uso: scripts/gate_m2.sh   (dalla radice del repo)
set -euo pipefail
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --no-fail-fast
cargo build --release -p sloth-cli
python3 scripts/check_docs.py --reference --sloth-blocks target/release/sloth
python3 scripts/measure_baseline.py --json target/baseline_m2.json

# Copia migrata: stessa geometria dei sorgenti 1.x.
ROOT="$PWD"
BIN="$ROOT/target/release/sloth"
python3 scripts/check_equivalence.py --sloth "$BIN" --save "$ROOT/target/equiv_m2.json"
rm -rf target/m2_migrated
mkdir -p target/m2_migrated
git archive HEAD | tar -x -C target/m2_migrated
(
    cd target/m2_migrated
    find examples bench docs/cookbook -name '*.sloth' -print0 | while IFS= read -r -d '' f; do
        "$BIN" fmt "$f" --migrate || echo "NON MIGRATO: $f"
    done
    python3 scripts/check_equivalence.py --sloth "$BIN" --diff "$ROOT/target/equiv_m2.json"
    python3 scripts/measure_baseline.py --sloth "$BIN" --json "$ROOT/target/baseline_m2_migrated.json"
)
echo "Aggiorna docs/specs/baseline.md con lessicale e BPE (D-60)."
