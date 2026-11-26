#!/usr/bin/env python3
"""Corregge i 4 errori clippy di forma-kernel-manifold.

Uso:   python fix_clippy_manifold.py [radice_repo] [--dry-run]

- wasm.rs:  from_mesh -> import_mesh, to_mesh -> export_mesh (clippy::wrong_self_convention)
- lib.rs:   aggiorna le chiamate e toglie le closure ridondanti (clippy::redundant_closure)

Tutto o niente: se un conteggio non coincide, non scrive nulla.
"""
import sys
from pathlib import Path

W = "crates/forma-kernel-manifold/src/wasm.rs"
L = "crates/forma-kernel-manifold/src/lib.rs"

EDITS = [
    (W, [
        ("def from_mesh", "fn from_mesh(", "fn import_mesh(", 1),
        ("def to_mesh", "fn to_mesh(", "fn export_mesh(", 1),
    ]),
    (L, [
        ("chiamate from_mesh", ".from_mesh(", ".import_mesh(", 2),
        ("chiamata to_mesh", "self.wasm.to_mesh(", "self.wasm.export_mesh(", 1),
        ("closure union", "|ms| csg_union_many(ms)", "csg_union_many", 1),
        ("closure hull", "|ms| csg_hull(ms)", "csg_hull", 1),
    ]),
]


def main() -> int:
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    dry = "--dry-run" in sys.argv
    root = Path(args[0]) if args else Path(".")
    results, errors = {}, []

    for rel, edits in EDITS:
        path = root / rel
        if not path.is_file():
            errors.append(f"{rel}: file non trovato")
            continue
        text = path.read_bytes().decode("utf-8")
        for desc, old, new, expected in edits:
            n = text.count(old)
            if n != expected:
                errors.append(f"{rel} [{desc}]: trovate {n} occorrenze, attese {expected}")
                continue
            text = text.replace(old, new)
        results[path] = text

    if errors:
        print("NESSUN file modificato. Problemi:")
        for e in errors:
            print("  -", e)
        return 1

    for path, text in results.items():
        if dry:
            print("ok (dry-run):", path)
        else:
            path.write_bytes(text.encode("utf-8"))
            print("modificato:", path)
    return 0


if __name__ == "__main__":
    sys.exit(main())