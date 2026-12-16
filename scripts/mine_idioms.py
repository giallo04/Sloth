#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Gianluca Cinquegrana
"""Minatore di idiomi (M0): dove si concentra il costo in token di un corpus `.sloth`.

Uso:
    python3 scripts/mine_idioms.py [percorsi...] [--top N] [--min-calls K] [--json out.json]

Senza percorsi legge `examples/` e `docs/cookbook/`. Funziona anche su moduli locali
(p.es. i file di una statua): nessun dato lascia la macchina.

Per ogni funzione chiamata (builtin o helper `fn` locale) riporta: numero di chiamate,
token totali spesi nelle chiamate, token mediani per chiamata, argomenti mediani e
argomenti con nome piu' usati. L'ordine e' per token totali: in testa stanno i frammenti
la cui forma piu' corta darebbe il guadagno maggiore. Gli helper `fn` locali vengono
segnalati: ogni helper ricorrente e' un indizio di un builtin che manca.

La regola dei token e' quella di `measure_baseline.py` e di `sloth tokens`.
"""
import argparse, collections, glob, json, os, re, statistics, sys

TOKEN_RE = re.compile(r'[A-Za-z_][A-Za-z_0-9]*|\d+\.?\d*|"[^"]*"|[^\sA-Za-z_0-9]')
CALL_RE = re.compile(r'\b([A-Za-z_][A-Za-z_0-9]*)\s*\(')
NAMED_RE = re.compile(r'^\s*([A-Za-z_][A-Za-z_0-9]*)\s*:')
DEF_RE = re.compile(r'\bfn\s+$')
KEYWORDS = {"if", "for", "while", "match", "fn", "part", "let", "return", "in", "else", "sloth"}


def strip_comments(s):
    return re.sub(r"//[^\n]*", "", s)


def ntokens(s):
    return len(TOKEN_RE.findall(s))


def split_args(inner):
    """Divide gli argomenti a profondita' zero (parentesi, quadre, graffe, stringhe)."""
    args, depth, cur, in_str = [], 0, [], False
    for ch in inner:
        if ch == '"':
            in_str = not in_str
        if not in_str:
            if ch in "([{":
                depth += 1
            elif ch in ")]}":
                depth -= 1
            elif ch == "," and depth == 0:
                args.append("".join(cur))
                cur = []
                continue
        cur.append(ch)
    tail = "".join(cur)
    if tail.strip():
        args.append(tail)
    return args


def calls(src):
    """Tutte le chiamate `nome(...)` con parentesi bilanciate: (nome, testo, argomenti)."""
    out = []
    for m in CALL_RE.finditer(src):
        name = m.group(1)
        # `fn nome(...)` e' una definizione, non una chiamata.
        if name in KEYWORDS or DEF_RE.search(src, max(0, m.start() - 16), m.start()):
            continue
        i, depth, in_str = m.end(), 1, False
        while i < len(src) and depth:
            c = src[i]
            if c == '"':
                in_str = not in_str
            elif not in_str:
                if c == "(":
                    depth += 1
                elif c == ")":
                    depth -= 1
            i += 1
        if depth:
            continue
        text = src[m.start():i]
        out.append((name, text, split_args(src[m.end():i - 1])))
    return out


def gather(paths):
    files = []
    for p in paths:
        if os.path.isdir(p):
            files += sorted(glob.glob(os.path.join(p, "**", "*.sloth"), recursive=True))
        else:
            files.append(p)
    return files


def mine(files):
    stats = collections.defaultdict(lambda: {"calls": 0, "tokens": [], "args": [], "named": collections.Counter(), "files": set()})
    local_fns = set()
    total = 0
    for f in files:
        src = strip_comments(open(f, encoding="utf-8").read())
        total += ntokens(src)
        local_fns |= set(re.findall(r"\bfn\s+([A-Za-z_][A-Za-z_0-9]*)", src))
        for name, text, args in calls(src):
            s = stats[name]
            s["calls"] += 1
            s["tokens"].append(ntokens(text))
            s["args"].append(len(args))
            s["files"].add(f)
            for a in args:
                m = NAMED_RE.match(a)
                if m:
                    s["named"][m.group(1)] += 1
    rows = []
    for name, s in stats.items():
        rows.append({
            "name": name,
            "local_helper": name in local_fns,
            "calls": s["calls"],
            "files": len(s["files"]),
            "tokens_total": sum(s["tokens"]),
            "tokens_median": statistics.median(s["tokens"]),
            "args_median": statistics.median(s["args"]),
            "named_args": [k for k, _ in s["named"].most_common(5)],
        })
    rows.sort(key=lambda r: (-r["tokens_total"], r["name"]))
    return total, rows


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("paths", nargs="*", default=["examples", "docs/cookbook"])
    ap.add_argument("--top", type=int, default=25)
    ap.add_argument("--min-calls", type=int, default=2)
    ap.add_argument("--json", default=None)
    args = ap.parse_args()

    files = gather(args.paths)
    if not files:
        print("nessun file .sloth trovato", file=sys.stderr)
        return 2
    missing = [f for f in files if not os.path.exists(f)]
    if missing:
        print("percorso inesistente: " + ", ".join(missing), file=sys.stderr)
        return 1
    total, rows = mine(files)
    rows = [r for r in rows if r["calls"] >= args.min_calls]
    print(f"{len(files)} file, {total} token; chiamate ripetute (>= {args.min_calls}), per costo totale\n")
    print(f"{'funzione':<24}{'chiamate':>9}{'tok.tot':>9}{'tok/ch.':>8}{'arg':>5}  % corpus  note")
    for r in rows[: args.top]:
        pct = 100.0 * r["tokens_total"] / total if total else 0.0
        note = "helper locale" if r["local_helper"] else ""
        print(f"{r['name']:<24}{r['calls']:>9}{r['tokens_total']:>9}{r['tokens_median']:>8.0f}{r['args_median']:>5.0f}  {pct:>6.1f}%  {note}")
    helpers = [r for r in rows if r["local_helper"]]
    if helpers:
        print("\nhelper locali ricorrenti (candidati a builtin o a idioma di std):")
        for r in helpers[:10]:
            print(f"  {r['name']}: {r['calls']} chiamate in {r['files']} file, {r['tokens_total']} token")
    if args.json:
        json.dump({"files": len(files), "tokens": total, "idioms": rows}, open(args.json, "w"), indent=1)
    return 0


if __name__ == "__main__":
    sys.exit(main())
