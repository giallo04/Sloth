import re, subprocess, sys, pathlib

ROOT = pathlib.Path(".")

def run(cmd):
    print(f"\n$ {' '.join(cmd)}")
    p = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8", errors="replace")
    out = p.stdout + p.stderr
    if p.returncode != 0:
        print(out[-6000:])
        sys.exit(f"FALLITO: {' '.join(cmd)} (nessun commit effettuato)")
    return out

def read(p):
    with open(p, encoding="utf-8", newline="") as f:
        return f.read()

def write(p, s):
    with open(p, "w", encoding="utf-8", newline="") as f:
        f.write(s)

# 1) #[ignore] con motivazione ------------------------------------------------
field = ROOT / "crates/forma-kernel/src/field.rs"
src = read(field)
reasons = {
    "canonicalize_fine_cells_report": "report manuale informativo: eseguire con --release -- --ignored --nocapture",
    "timing_200_cubed": "misura dei tempi su griglia 200^3: lento, eseguire in release",
}
for name, why in reasons.items():
    pat = re.compile(r'#\[ignore\](\r?\n\s*fn ' + name + r'\b)')
    src, n = pat.subn(lambda m: f'#[ignore = "{why}"]' + m.group(1), src)
    if n != 1:
        sys.exit(f"#[ignore] di {name} non trovato (n={n})")
write(field, src)
print("OK: #[ignore] motivati")

# 2) .gitignore ---------------------------------------------------------------
gi = ROOT / ".gitignore"
cur = read(gi) if gi.exists() else ""
add = [l for l in ["__pycache__/", "docs/STATUS.md.bak*"] if l not in cur.splitlines()]
if add:
    write(gi, cur.rstrip("\r\n") + "\n" + "\n".join(add) + "\n")
print("OK: .gitignore")

# 3) verifica -----------------------------------------------------------------
run(["cargo", "build", "--workspace"])
run(["cargo", "clippy", "--workspace", "--all-targets", "--", "-D", "warnings"])
out = run(["cargo", "test", "--workspace"])
passed = sum(int(x) for x in re.findall(r"(\d+) passed", out))
ignored = sum(int(x) for x in re.findall(r"(\d+) ignored", out))
print(f"test: {passed} passati / {ignored} ignorati")

# 4) STATUS.md ----------------------------------------------------------------
st = ROOT / "docs/STATUS.md"
s = read(st)
s = re.sub(
    r"Ultimo aggiornamento: .*",
    f"Ultimo aggiornamento: 30/11/2026 (build OK, `clippy --all-targets` senza warning, "
    f"{passed} test passati / {ignored} ignorati, registro builtin a 194 nomi).",
    s, count=1)
# rimuove le voci di debito chiuse (Test ignorati, Processo)
s = re.sub(r"^- \*\*Test ignorati\*\*:.*\r?\n", "", s, flags=re.M)
s = re.sub(r"^- \*\*Processo\*\*:.*\r?\n", "", s, flags=re.M)
write(st, s)
print("OK: STATUS.md")

# 5) commit -------------------------------------------------------------------
run(["git", "add", "-A"])
subprocess.run(["git", "reset", "-q", "--", "step1.py"])
run(["git", "commit", "-m",
     "chore(process): commit M-60 (use) e M-62 (--stats), motivazioni #[ignore], aggiorna STATUS"])
print(run(["git", "log", "--oneline", "-1"]))