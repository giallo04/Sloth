#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Gianluca Cinquegrana
"""Verifica che una riscrittura di esempi e ricette non cambi la geometria (M2, US-01).

Uso: python3 scripts/check_equivalence.py --save prima.json
     python3 scripts/check_equivalence.py --diff prima.json

Confronta per ogni file codice di uscita, `ir_hash`, triangoli, volume, bbox e chiusura
letti da `report.json`. Esce con 1 e nomina file e campo se qualcosa differisce.
Il confronto e' esatto: non calcola la distanza di Chamfer per alberi diversi.
"""
import argparse, glob, json, os, subprocess, sys, tempfile

SKIP = ("seconds", "time", "duration", "path", "out", "elapsed")


def clean(v):
    if isinstance(v, dict):
        return {k: clean(x) for k, x in v.items() if not any(s in k.lower().split("_") for s in SKIP)}
    if isinstance(v, list):
        return [clean(x) for x in v]
    return v


def snapshot(sloth, f):
    with tempfile.TemporaryDirectory() as out:
        p = subprocess.run([sloth, "build", f, "--out", out, "--lenient", "--allow-open-mesh",
                            "--export", "stl"], capture_output=True, timeout=600)
        row = {"exit": p.returncode}
        report = os.path.join(out, "report.json")
        if os.path.exists(report):
            r = json.load(open(report, encoding="utf-8"))
            row["parts"] = clean(r.get("parts", []))
        return row


ap = argparse.ArgumentParser()
ap.add_argument("--sloth", default="target/release/sloth")
mode = ap.add_mutually_exclusive_group(required=True)
mode.add_argument("--save")
mode.add_argument("--diff")
args = ap.parse_args()

files = sorted(glob.glob("examples/*.sloth")) + sorted(glob.glob("docs/cookbook/*.sloth"))
now = {f.replace("\\", "/"): snapshot(args.sloth, f) for f in files}
if args.save:
    with open(args.save, "w", encoding="utf-8") as fh:
        json.dump(now, fh, indent=1, sort_keys=True)
    print(f"salvati {len(now)} file")
    sys.exit(0)

before = json.load(open(args.diff, encoding="utf-8"))
bad = []
for f in sorted(set(before) | set(now)):
    a, b = before.get(f), now.get(f)
    if a != b:
        keys = sorted(k for k in set(a or {}) | set(b or {}) if (a or {}).get(k) != (b or {}).get(k))
        bad.append(f"{f}: differiscono {', '.join(keys)}")
print("\n".join(bad) if bad else f"{len(now)} file identici")
sys.exit(1 if bad else 0)
