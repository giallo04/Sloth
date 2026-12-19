#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Gianluca Cinquegrana
"""Benchmark agenti su compiti verificabili (M4 T7, D-41).

  --lint       controlla i task (campi, id unici, fixture, tipi di check, minimo task)
  --dry-run    lint + piano di esecuzione, senza lanciare nulla
  --mock       agente finto deterministico: restituisce `solution`; verifica con `sloth inspect`
  --live       esecuzione reale con claude-sonnet-5-5 x5: [MANUALE], rifiutata qui (D-41)

Uso: python3 scripts/bench_agents.py --mock [--sloth target/debug/sloth] [--runs 5]
"""
import argparse
import json
import math
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TASKS = ROOT / "bench" / "agent_tasks"
KINDS = {"bbox_size", "holes", "contact", "volume"}
REQUIRED = ("id", "category", "prompt", "solution", "checks")
MODEL = "claude-sonnet-5-5"


def load():
    return [json.loads(p.read_text()) for p in sorted(TASKS.glob("*.json"))]


def lint(tasks, min_tasks=30):
    errs, ids = [], set()
    for t in tasks:
        tid = t.get("id", "?")
        for k in REQUIRED:
            if k not in t:
                errs.append(f"{tid}: manca `{k}`")
        if tid in ids:
            errs.append(f"{tid}: id duplicato")
        ids.add(tid)
        if "sloth 1.2;" not in t.get("solution", ""):
            errs.append(f"{tid}: la soluzione non ha il pragma `sloth 1.2;`")
        if not t.get("checks"):
            errs.append(f"{tid}: nessun check")
        for c in t.get("checks", []):
            if c.get("kind") not in KINDS:
                errs.append(f"{tid}: check sconosciuto {c.get('kind')}")
        if t.get("fixture") and not (TASKS / t["fixture"]).is_file():
            errs.append(f"{tid}: fixture mancante {t['fixture']}")
        if t.get("category") == "patch" and not t.get("patch"):
            errs.append(f"{tid}: task patch senza `patch`")
    live = [t for t in tasks if t.get("status") != "blocked_assembly_pose"]
    if len(live) < min_tasks:
        errs.append(f"servono almeno {min_tasks} task verificabili, trovati {len(live)}")
    return errs


def wilson(k, n, z=1.96):
    """Intervallo di confidenza di Wilson al 95%."""
    if n == 0:
        return (0.0, 0.0)
    p = k / n
    d = 1 + z * z / n
    c = p + z * z / (2 * n)
    m = z * math.sqrt(p * (1 - p) / n + z * z / (4 * n * n))
    return ((c - m) / d, (c + m) / d)


def inspect(sloth, source, tmp, contacts=True):
    f = Path(tmp) / "model.sloth"
    f.write_text(source)
    cmd = [sloth, "inspect", str(f), "--format", "json"] + (["--contacts"] if contacts else [])
    r = subprocess.run(cmd, capture_output=True, text=True)
    if r.returncode != 0:
        return None, r.stdout + r.stderr
    return json.loads(r.stdout), ""


def verify(task, source, sloth):
    with tempfile.TemporaryDirectory() as tmp:
        data, err = inspect(sloth, source, tmp)
    if data is None:
        return False, "non compila: " + err[:200]
    parts = {p["name"]: p for p in data["parts"]}
    changed = task.get("max_changed_lines")
    if changed is not None and task.get("source"):
        a, b = task["source"].splitlines(), source.splitlines()
        diff = sum(1 for x, y in zip(a, b) if x != y) + abs(len(a) - len(b))
        if diff > changed:
            return False, f"{diff} righe cambiate (max {changed})"
    for c in task["checks"]:
        k = c["kind"]
        if k == "contact":
            rows = [r for r in data["contacts"] if {r["a"], r["b"]} == {c["a"], c["b"]}]
            if not rows or rows[0]["relation"] != c["relation"]:
                return False, f"contatto {c['a']}-{c['b']}: atteso {c['relation']}, trovato {rows[0]['relation'] if rows else None}"
            continue
        p = parts.get(c["part"])
        if p is None:
            return False, f"parte `{c['part']}` assente"
        if k == "bbox_size":
            got = sorted(p["bbox"]["size"])
            want = sorted(c["size"])
            if any(abs(g - w) > c["tol"] for g, w in zip(got, want)):
                return False, f"ingombro {p['bbox']['size']} != {c['size']}"
        elif k == "holes":
            hs = p["holes"]
            if len(hs) != c["count"] or any(
                abs(h["diameter_mm"] - c["diameter"]) > c["tol"] or h["through"] != c["through"] for h in hs
            ):
                return False, f"fori {hs}"
        elif k == "volume":
            if abs(p["volume_mm3"] - c["value"]) > c["value"] * c["tol_pct"] / 100:
                return False, f"volume {p['volume_mm3']} != {c['value']}"
    return True, "ok"


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--lint", action="store_true")
    ap.add_argument("--dry-run", action="store_true")
    ap.add_argument("--mock", action="store_true")
    ap.add_argument("--live", action="store_true")
    ap.add_argument("--sloth", default=str(ROOT / "target" / "debug" / "sloth"))
    ap.add_argument("--runs", type=int, default=5)
    ap.add_argument("--min-tasks", type=int, default=30)
    a = ap.parse_args()
    tasks = load()
    errs = lint(tasks, a.min_tasks)
    if errs:
        print("\n".join("LINT: " + e for e in errs), file=sys.stderr)
        return 1
    cats = {}
    for t in tasks:
        cats[t["category"]] = cats.get(t["category"], 0) + 1
    blocked = sum(1 for t in tasks if t.get("status") == "blocked_assembly_pose")
    print(f"lint ok: {len(tasks)} task ({len(tasks) - blocked} verificabili, {blocked} bloccati dalla posa d'assieme) {cats}")
    if a.live:
        print(f"[MANUALE] esecuzione live {MODEL} x{a.runs}: non eseguita qui (D-41, chiamate a pagamento vietate).")
        return 3
    if a.dry_run or a.lint or not a.mock:
        if a.dry_run:
            print(f"piano: {len(tasks)} task x {a.runs} run con {MODEL}; nessuna chiamata eseguita")
        return 0
    if not Path(a.sloth).exists():
        print(f"binario `{a.sloth}` assente: compila con `cargo build -p sloth-cli`", file=sys.stderr)
        return 2
    passed = 0
    fails = []
    tasks = [t for t in tasks if t.get("status") != "blocked_assembly_pose"]
    for t in tasks:  # l'agente finto e' deterministico: stesso esito a ogni run
        answer = t["solution"]
        if t.get("patch"):  # l'agente finto usa `sloth patch` invece del testo di riferimento
            with tempfile.TemporaryDirectory() as tmp:
                f = Path(tmp) / "src.sloth"
                f.write_text(t["source"])
                r = subprocess.run([a.sloth, "patch", str(f), t["patch"]["addr"], t["patch"]["value"], "--stdout"],
                                   capture_output=True, text=True)
                answer = r.stdout if r.returncode == 0 else ""
        ok, why = verify(t, answer, a.sloth)
        passed += ok
        if not ok:
            fails.append(f"{t['id']}: {why}")
    n = len(tasks)
    lo, hi = wilson(passed, n)
    print(f"mock: {passed}/{n} ok, IC95% Wilson [{lo:.2f}, {hi:.2f}]")
    for f in fails:
        print("FAIL", f)
    return 0 if not fails else 1


if __name__ == "__main__":
    sys.exit(main())
