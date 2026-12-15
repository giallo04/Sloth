#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Gianluca Cinquegrana
"""Misura lo stato di partenza: chiusura mesh, triangoli e tempi di ogni esempio e ricetta.

Uso: python3 scripts/measure_baseline.py [--sloth target/release/sloth] [--json out.json]

Compila con `--lenient --allow-open-mesh --export stl` per misurare la chiusura reale
senza che le regole di stampabilita' blocchino l'export. Il campo `is_closed_manifold`
viene letto da `report.json`.
"""
import argparse, glob, json, os, re, statistics, subprocess, tempfile, time, shutil


def tokens(path):
    """Token lessicali (identificatori, numeri, stringhe, punteggiatura), commenti esclusi."""
    s = re.sub(r"//[^\n]*", "", open(path, encoding="utf-8").read())
    return len(re.findall(r'[A-Za-z_][A-Za-z_0-9]*|\d+\.?\d*|"[^"]*"|[^\sA-Za-z_0-9]', s))

ap = argparse.ArgumentParser()
ap.add_argument("--sloth", default="target/release/sloth")
ap.add_argument("--json", default=None)
args = ap.parse_args()

files = sorted(glob.glob("examples/*.sloth")) + sorted(glob.glob("docs/cookbook/*.sloth"))
rows = []
for f in files:
    out = tempfile.mkdtemp(prefix="sloth-baseline-")
    t0 = time.time()
    try:
        p = subprocess.run(
            [args.sloth, "build", f, "--out", out, "--lenient", "--allow-open-mesh", "--export", "stl"],
            capture_output=True, text=True, timeout=240)
        rc = p.returncode
    except subprocess.TimeoutExpired:
        rc = -1
    dt = time.time() - t0
    row = {"file": f, "exit": rc, "seconds": round(dt, 2), "parts": [], "diag": []}
    rp = os.path.join(out, "report.json")
    if os.path.exists(rp):
        r = json.load(open(rp))
        for part in r.get("parts", []):
            row["parts"].append({
                "name": part["name"],
                "triangles": part.get("triangles"),
                "closed": part.get("is_closed_manifold"),
            })
        row["diag"] = sorted({d.get("code") for d in r.get("diagnostics", []) if d.get("code")})
    rows.append(row)
    shutil.rmtree(out, ignore_errors=True)

parts = [p for r in rows for p in r["parts"]]
closed = sum(1 for p in parts if p["closed"])
summary = {
    "files": len(rows),
    "files_build_ok": sum(1 for r in rows if r["exit"] == 0),
    "parts": len(parts),
    "parts_closed": closed,
    "parts_open": len(parts) - closed,
    "files_with_open_part": sum(1 for r in rows if any(not p["closed"] for p in r["parts"])),
    "triangles_total": sum(p["triangles"] or 0 for p in parts),
    "tokens_median_cookbook": statistics.median(tokens(f) for f in glob.glob("docs/cookbook/*.sloth")),
    "tokens_median_examples": statistics.median(tokens(f) for f in glob.glob("examples/*.sloth")),
}
print(json.dumps(summary, indent=2))
for r in rows:
    flag = "OPEN" if any(not p["closed"] for p in r["parts"]) else "ok"
    if r["exit"] != 0 or flag == "OPEN":
        print(f'{r["file"]}: exit={r["exit"]} {flag} parts={[(p["name"], p["triangles"], p["closed"]) for p in r["parts"]]}')
if args.json:
    json.dump({"summary": summary, "rows": rows}, open(args.json, "w"), indent=1)
