#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Gianluca Cinquegrana
"""Misura lo stato di partenza: chiusura mesh, triangoli e tempi di esempi e ricette,
e la resa dei banchi B-01...B-13 (`bench/banchi.json`) in token lessicali e BPE.

Uso: python3 scripts/measure_baseline.py [--sloth target/release/sloth] [--json out.json]
                                          [--benches-only] [--no-bpe]

I token BPE usano il vocabolario versionato in `scripts/tokenizer/` e richiedono
`pip install tiktoken==0.14.0`. I banchi B-01...B-03 si leggono dalla storia git
(serve il clone completo, in CI `fetch-depth: 0`). Lo script esce con 1 se un file
non compila o un banco manca, e lo nomina.

Compila con `--lenient --allow-open-mesh --export stl` per misurare la chiusura reale
senza che le regole di stampabilita' blocchino l'export. Il campo `is_closed_manifold`
viene letto da `report.json`.
"""
import argparse, base64, glob, gzip, hashlib, json, os, re, statistics, subprocess, sys, tempfile, time, shutil

TOKEN_RE = r'[A-Za-z_][A-Za-z_0-9]*|\d+\.?\d*|"[^"]*"|[^\sA-Za-z_0-9]'
VOCAB = os.path.join(os.path.dirname(os.path.abspath(__file__)), "tokenizer", "o200k_base.tiktoken.gz")
VOCAB_SHA256 = "446a9538cb6c348e3516120d7c08b09f57c36495e2acfffe59a5bf8b0cfb1a2d"
PAT = "|".join([
    r"""[^\r\n\p{L}\p{N}]?[\p{Lu}\p{Lt}\p{Lm}\p{Lo}\p{M}]*[\p{Ll}\p{Lm}\p{Lo}\p{M}]+(?i:'s|'t|'re|'ve|'m|'ll|'d)?""",
    r"""[^\r\n\p{L}\p{N}]?[\p{Lu}\p{Lt}\p{Lm}\p{Lo}\p{M}]+[\p{Ll}\p{Lm}\p{Lo}\p{M}]*(?i:'s|'t|'re|'ve|'m|'ll|'d)?""",
    r"""\p{N}{1,3}""",
    r""" ?[^\s\p{L}\p{N}]+[\r\n/]*""",
    r"""\s*[\r\n]+""",
    r"""\s+(?!\S)""",
    r"""\s+""",
])


def lex_count(source):
    """Token lessicali (identificatori, numeri, stringhe, punteggiatura), commenti // esclusi."""
    return len(re.findall(TOKEN_RE, re.sub(r"//[^\n]*", "", source)))


def tokens(path):
    return lex_count(open(path, encoding="utf-8").read())


def load_bpe():
    try:
        import tiktoken
    except ImportError:
        sys.exit("manca tiktoken: pip install tiktoken==0.14.0 (oppure usa --no-bpe)")
    data = gzip.open(VOCAB).read()
    if hashlib.sha256(data).hexdigest() != VOCAB_SHA256:
        sys.exit(f"vocabolario alterato: {VOCAB}")
    ranks = {base64.b64decode(t): int(r) for t, r in (line.split() for line in data.splitlines() if line)}
    return tiktoken.Encoding("o200k_base", pat_str=PAT, mergeable_ranks=ranks, special_tokens={})


def bpe_count(enc, source):
    """Token BPE del sorgente senza commenti e righe vuote; l'indentazione conta."""
    s = re.sub(r"//[^\n]*", "", re.sub(r"/\*.*?\*/", "", source, flags=re.S))
    s = "\n".join(line.rstrip() for line in s.splitlines() if line.strip())
    return len(enc.encode_ordinary(s))


def item(source, name, origin):
    m = re.search(r"^(?:fn) " + name + r"\b.*?^}\n", source, re.M | re.S)
    if not m:
        sys.exit(f"{origin}: funzione `{name}` non trovata")
    return m.group(0)


def bench_source(bench, helpers, tmp):
    """Restituisce (testo da contare, file da compilare)."""
    if "file" in bench:
        if not os.path.exists(bench["file"]):
            sys.exit(f"{bench['id']}: manca {bench['file']}")
        return open(bench["file"], encoding="utf-8").read(), bench["file"]
    origin = f"{bench['commit']}:{bench['path']}"
    p = subprocess.run(["git", "show", origin], capture_output=True, encoding="utf-8")
    if p.returncode != 0:
        sys.exit(f"{bench['id']}: {origin} non leggibile (serve la storia completa, fetch-depth: 0)")
    body = "".join(item(p.stdout, n, origin) for n in bench["items"])
    shared = "".join(item(p.stdout, n, origin) for n in helpers)
    name = bench["id"].replace("-", "")
    path = os.path.join(tmp, name + ".sloth")
    with open(path, "w", encoding="utf-8") as f:
        f.write(f"sloth 1.2;\n{shared}{body}part {name}() {{\n    {bench['solid']}\n}}\n")
    return body, path


def build(sloth, f):
    out = tempfile.mkdtemp(prefix="sloth-baseline-")
    t0 = time.time()
    try:
        p = subprocess.run(
            [sloth, "build", f, "--out", out, "--lenient", "--allow-open-mesh", "--export", "stl"],
            capture_output=True, text=True, timeout=240)
        rc = p.returncode
    except subprocess.TimeoutExpired:
        rc = -1
    row = {"file": f, "exit": rc, "seconds": round(time.time() - t0, 2), "parts": [], "diag": []}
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
    shutil.rmtree(out, ignore_errors=True)
    return row


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--sloth", default="target/release/sloth")
    ap.add_argument("--json", default=None)
    ap.add_argument("--benches-only", action="store_true")
    ap.add_argument("--no-bpe", action="store_true")
    args = ap.parse_args()
    enc = None if args.no_bpe else load_bpe()

    manifest = json.load(open("bench/banchi.json", encoding="utf-8"))
    benches = []
    with tempfile.TemporaryDirectory() as tmp:
        for bench in manifest["benches"]:
            text, path = bench_source(bench, manifest["helpers_history"], tmp)
            row = build(args.sloth, path)
            benches.append({
                "id": bench["id"], "domain": bench["domain"], "name": bench["name"],
                "lexical": lex_count(text), "bpe": bpe_count(enc, text) if enc else None,
                "exit": row["exit"], "parts": row["parts"],
                "closed": bool(row["parts"]) and all(p["closed"] for p in row["parts"]),
            })

    print(f'{"banco":<6}{"dominio":<11}{"lessicali":>10}{"BPE":>8}  chiuso')
    for b in benches:
        print(f'{b["id"]:<6}{b["domain"]:<11}{b["lexical"]:>10}{b["bpe"] or "-":>8}  {"si" if b["closed"] else "NO"}')
    failed = [b["id"] for b in benches if b["exit"] != 0]

    files = [] if args.benches_only else sorted(glob.glob("examples/*.sloth")) + sorted(glob.glob("docs/cookbook/*.sloth"))
    rows = [build(args.sloth, f) for f in files]
    failed += [r["file"] for r in rows if r["exit"] != 0]

    parts = [p for r in rows for p in r["parts"]]
    closed = sum(1 for p in parts if p["closed"])
    summary = {}
    if rows:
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
    domains = {}
    for d in sorted({b["domain"] for b in benches}):
        group = [b for b in benches if b["domain"] == d]
        domains[d] = {
            "benches": [b["id"] for b in group],
            "lexical_median": statistics.median(b["lexical"] for b in group),
            "bpe_median": statistics.median(b["bpe"] for b in group) if enc else None,
        }
    print(json.dumps({"corpus": summary, "domains": domains}, indent=2))
    for r in rows:
        flag = "OPEN" if any(not p["closed"] for p in r["parts"]) else "ok"
        if r["exit"] != 0 or flag == "OPEN":
            print(f'{r["file"]}: exit={r["exit"]} {flag} parts={[(p["name"], p["triangles"], p["closed"]) for p in r["parts"]]}')
    if args.json:
        json.dump({"summary": summary, "benches": benches, "domains": domains, "rows": rows}, open(args.json, "w"), indent=1)
    if failed:
        sys.exit("non compilano: " + ", ".join(failed))


if __name__ == "__main__":
    main()
