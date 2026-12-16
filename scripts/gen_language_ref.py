#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Gianluca Cinquegrana
"""Rigenera docs/reference.md dal registro dei builtin .

Uso: python3 scripts/gen_language_ref.py   (richiede `cargo`)
"""
import json
import re
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

root = Path(__file__).resolve().parent.parent
raw = subprocess.run(
    ["cargo", "run", "-q", "-p", "sloth-cli", "--", "builtins", "--json"],
    cwd=root, check=True, capture_output=True, text=True,
).stdout
j = json.loads(raw)
items = j["builtins"] if isinstance(j, dict) and "builtins" in j else j
if len(items) < 100:
    sys.exit(f"registro vuoto o troppo corto: {len(items)}")

groups = defaultdict(list)
for b in items:
    groups[b["module"]].append(b)

out = [
    "# Sloth: reference dei builtin (generata)",
    "",
    f"Generata da `sloth builtins --json` con `scripts/gen_language_ref.py`: **non modificare a mano**. "
    f"Il registro ha {len(items)} builtin. Per esempi e per modulo: `sloth docs [--topic ...]`.",
    "",
]
for mod in sorted(groups):
    out += [f"## {mod}", "", "```text"]
    for b in sorted(groups[mod], key=lambda x: x["name"]):
        out.append(b["signature"])
        if b.get("doc"):
            out.append("    " + re.sub(r"\s+", " ", b["doc"]).strip())
    out += ["```", ""]

text = "\n".join(out).rstrip() + "\n"
(root / "docs" / "reference.md").write_text(text, encoding="utf-8", newline="\n")
print(f"reference.md rigenerata ({len(items)} builtin, ~{len(text)//4} token)")
