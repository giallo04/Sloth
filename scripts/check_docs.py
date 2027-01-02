#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Gianluca Cinquegrana
"""Controlli di coerenza della repository, senza compilare nulla.

Uso: python3 scripts/check_docs.py [--builtins N] [--reference] [--sloth-blocks BIN]

Controlli:
  links       i link relativi dei file .md puntano a file esistenti
  decisions   ogni `D-NN` citato esiste in docs/specs/decisioni.md; l'intervallo
              dichiarato in docs/specs/README.md coincide con l'ultima decisione
  specs       storie e criteri di accettazione di ogni specifica coincidono con
              la tabella di docs/specs/README.md
  prompt      la guida incorporata in docs/LLM/prompt.txt e' identica a
              docs/language-full.md
  version     titoli delle guide e pragma `sloth X.Y;` seguono la versione del workspace
  spdx        ogni .rs e .py ha l'intestazione SPDX
  builtins    le cifre "N builtin" sono le stesse in tutta la documentazione
              (e uguali a --builtins N, se dato)
  placeholders nessun segnaposto `[NOME]`/`[CONTATTO]` rimasto
  crates      ogni membro del workspace in Cargo.toml compare in
              docs/diagrams/crates.puml (M0 US-06)
  diagnostics   ogni codice diagnostico citato in docs/ (salvo specifiche e piano) e' registrato

Controlli che richiedono di compilare (solo se richiesti):
  reference     `docs/reference.md` coincide con l'output di `scripts/gen_language_ref.py`
                (M0 US-05 AC-02); il file non viene lasciato modificato
  sloth-blocks  ogni blocco ```sloth passa `BIN check`; i frammenti senza `sloth X.Y;`
                sono controllati con `sloth 2.0;` implicito; per saltare un blocco si scrive
                ```sloth ignore: <motivo> (M0 US-05 AC-01)

Una decisione citata come `D-NN+` (notazione "da NN in avanti") non e' un riferimento.

Esce con 1 se un controllo fallisce.
"""
import argparse
import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SKIP_DIRS = {"target", ".git", "node_modules"}


def files(*patterns):
    for pat in patterns:
        for p in sorted(ROOT.glob(pat)):
            if not any(part in SKIP_DIRS for part in p.relative_to(ROOT).parts):
                yield p


def read(p):
    return Path(p).read_text(encoding="utf-8")


def rel(p):
    return Path(p).relative_to(ROOT).as_posix()


def check_links():
    errs = []
    link = re.compile(r"\[[^\]]*\]\(([^)\s]+)\)")
    for md in files("*.md", "docs/**/*.md", "bench/**/*.md", "tests/**/*.md"):
        text = read(md)
        for m in link.finditer(text):
            url = m.group(1)
            if re.match(r"^(https?:|mailto:|#)", url):
                continue
            target = url.split("#")[0]
            if target and not (md.parent / target).resolve().exists():
                line = text.count("\n", 0, m.start()) + 1
                errs.append(f"{rel(md)}:{line}: link rotto -> {url}")
    return errs


def check_decisions():
    errs = []
    dec_path = ROOT / "docs/specs/decisioni.md"
    ids = re.findall(r"^\| (D-\d+) \|", read(dec_path), re.M)
    known = set(ids)
    if len(ids) != len(known):
        errs.append("decisioni.md: identificatori duplicati")
    for p in files("*.md", "docs/**/*.md", "docs/**/*.txt", "scripts/*.py", "crates/**/*.rs"):
        for d in sorted(set(re.findall(r"\bD-\d{2}\b(?!\+)", read(p)))):
            if d not in known:
                errs.append(f"{rel(p)}: decisione inesistente {d}")
    last = max(known, key=lambda d: int(d[2:])) if known else "nessuna"
    readme = read(ROOT / "docs/specs/README.md")
    m = re.search(r"`D-01`…`(D-\d+)`", readme)
    if not m:
        errs.append("docs/specs/README.md: intervallo `D-01`…`D-NN` non trovato")
    elif m.group(1) != last:
        errs.append(f"docs/specs/README.md: intervallo fino a {m.group(1)}, ultima decisione {last}")
    return errs


def check_specs():
    errs = []
    readme = read(ROOT / "docs/specs/README.md")
    row_re = re.compile(r"^\| (M\d) [^|]*\|([^|]*)\|\s*(\d+) \((\d+)\)\s*\|\s*(\d+)\s*\|", re.M)
    rows = row_re.findall(readme)
    if not rows:
        return ["docs/specs/README.md: tabella dei traguardi non riconosciuta"]
    sum_us = sum_ac = 0
    sum_must = 0
    for ms, cell, n_us, n_must, n_ac in rows:
        names = re.findall(r"\[([\w\-]+\.md)\]", cell)  # M3 ha due specifiche
        us = ac = must = 0
        for name in names:
            text = read(ROOT / "docs/specs" / name)
            us += len(re.findall(r"^### US-\d+", text, re.M))
            ac += len(re.findall(r"^\| AC-\d+ \|", text, re.M))
            must += len(re.findall(r"^- \*\*Priority:\*\* Must", text, re.M))
        if must != int(n_must):
            errs.append(f"{ms}: {must} storie Must nei file, la tabella ne dichiara {n_must}")
        if us != int(n_us):
            errs.append(f"{ms}: {us} storie nei file, la tabella ne dichiara {n_us}")
        if ac != int(n_ac):
            errs.append(f"{ms}: {ac} criteri nei file, la tabella ne dichiara {n_ac}")
        sum_us += int(n_us)
        sum_must += int(n_must)
        sum_ac += int(n_ac)
    tot = re.search(r"\*\*Totale:\*\* (\d+) storie \((\d+) Must\), (\d+) criteri", readme)
    if tot:
        if int(tot.group(1)) != sum_us:
            errs.append(f"totale storie {tot.group(1)}, somma della tabella {sum_us}")
        if int(tot.group(2)) != sum_must:
            errs.append(f"totale Must {tot.group(2)}, somma della tabella {sum_must}")
        if int(tot.group(3)) != sum_ac:
            errs.append(f"totale criteri {tot.group(3)}, somma della tabella {sum_ac}")
    return errs


def check_prompt():
    prompt = read(ROOT / "docs/LLM/prompt.txt")
    marker = "# Sloth: guida completa"
    i = prompt.find(marker)
    if i < 0:
        return ["docs/LLM/prompt.txt: guida incorporata non trovata"]
    if prompt[i:].strip() != read(ROOT / "docs/language-full.md").strip():
        return ["docs/LLM/prompt.txt: la guida incorporata differisce da docs/language-full.md "
                "(rigenerare copiando language-full.md dopo la riga `SLOTH DOCUMENTATION ...`)"]
    return []


def check_version():
    errs = []
    cargo = read(ROOT / "Cargo.toml")
    m = re.search(r'^\[workspace\.package\][^\[]*?^version = "(\d+)\.(\d+)\.\d+(?:-[0-9A-Za-z.]+)?"', cargo, re.M | re.S)
    if not m:
        return ["Cargo.toml: versione del workspace non trovata"]
    mm = f"{m.group(1)}.{m.group(2)}"
    allowed = {mm, "1.2"} if mm == "2.0" else {mm}
    for p in files("*.md", "docs/*.md", "docs/LLM/*.txt"):
        if p.name == "Roadmap.md":  # mostra anche la sintassi 2.0 prevista
            continue
        t = read(p)
        for pragma in set(re.findall(r"^sloth (\d+\.\d+);", t, re.M)):
            if pragma not in allowed:
                errs.append(f"{rel(p)}: pragma `sloth {pragma};`, workspace {mm}")
    for p in (ROOT / "docs/language.md", ROOT / "docs/language-full.md"):
        title = read(p).splitlines()[0]
        v = re.search(r"\(v?(\d+\.\d+)\)", title)
        if not v or v.group(1) != mm:
            errs.append(f"{rel(p)}: titolo `{title}` non riporta la versione {mm}")
    return errs


def check_spdx():
    errs = []
    for p in files("crates/**/*.rs", "scripts/*.py"):
        head = "\n".join(read(p).splitlines()[:4])
        if "SPDX-License-Identifier: AGPL-3.0-only" not in head:
            errs.append(f"{rel(p)}: intestazione SPDX mancante")
    return errs


def check_builtins(expected):
    errs = []
    counts = {}
    for p in files("README.md", "docs/*.md", "docs/LLM/prompt.txt"):
        for n in re.findall(r"\*{0,2}(\d{3}) builtins?\*{0,2}", read(p)):
            counts.setdefault(int(n), []).append(rel(p))
    if len(counts) > 1:
        errs.append("cifre diverse per i builtin: " + ", ".join(f"{k} in {sorted(set(v))}" for k, v in counts.items()))
    if expected is not None:
        for n, where in counts.items():
            if n != expected:
                errs.append(f"{n} builtin dichiarati in {sorted(set(where))}, il registro ne ha {expected}")
    return errs


def check_placeholders():
    errs = []
    for p in files("*.md", "docs/**/*.md", ".github/**/*.md", ".github/**/*.yml"):
        if re.search(r"\[(NOME|CONTATTO)\]", read(p)):
            errs.append(f"{rel(p)}: segnaposto non compilato")
    return errs


def check_crates():
    """M0 US-06: ogni crate del workspace e' nel diagramma docs/diagrams/crates.puml."""
    manifest = read(ROOT / "Cargo.toml")
    block = re.search(r"members\s*=\s*\[(.*?)\]", manifest, re.S)
    if not block:
        return ["Cargo.toml: elenco `members` non trovato"]
    members = [Path(m).name for m in re.findall(r'"([^"]+)"', block.group(1))]
    puml_path = ROOT / "docs" / "diagrams" / "crates.puml"
    if not puml_path.exists():
        return ["docs/diagrams/crates.puml: file mancante"]
    puml = read(puml_path)
    missing = [
        m for m in members
        if not re.search(rf"(?<![\w-]){re.escape(m)}(?![\w-])", puml)
    ]
    return [f"docs/diagrams/crates.puml: manca il crate `{m}` (workspace: {len(members)} crate)" for m in missing]


SLOTH_FENCE = re.compile(
    r"^(?P<ind>[ \t]*)(?P<tick>`{3,})sloth(?P<info>[^\n]*)\n(?P<body>.*?)^(?P=ind)(?P=tick)[ \t]*$",
    re.S | re.M,
)
SLOTH_HEADER = re.compile(r"^\s*sloth\s+\d+\.\d+\s*;", re.M)


def check_reference():
    """M0 US-05 AC-02 (MSG-02): docs/reference.md deve essere quello generato."""
    path = ROOT / "docs" / "reference.md"
    before = path.read_bytes()
    run = subprocess.run(
        [sys.executable, str(ROOT / "scripts" / "gen_language_ref.py")],
        cwd=ROOT, capture_output=True, text=True,
    )
    after = path.read_bytes()
    path.write_bytes(before)  # il controllo non modifica il working tree
    if run.returncode != 0:
        return ["scripts/gen_language_ref.py fallito: " + (run.stderr.strip().splitlines() or ["?"])[-1]]
    if after != before:
        return ["docs/reference.md non e' aggiornato: esegui `python3 scripts/gen_language_ref.py`."]
    return []


def check_sloth_blocks(binary):
    """M0 US-05 AC-01: i blocchi ```sloth compilano con `sloth check`, o sono `ignore: motivo`."""
    errs = []
    with tempfile.TemporaryDirectory() as tmp:
        src = Path(tmp) / "block.sloth"
        sources = [(rel(md), read(md)) for md in files("*.md", "docs/**/*.md", "bench/**/*.md", "tests/**/*.md")]
        # D-24: anche gli esempi della Language Card devono compilare.
        card = subprocess.run([binary, "docs", "--card"], capture_output=True, text=True)
        if card.returncode != 0:
            errs.append("`docs --card` fallisce")
        sources.append(("docs --card", card.stdout))
        for name, text in sources:
            for m in SLOTH_FENCE.finditer(text):
                line = text.count("\n", 0, m.start()) + 1
                where = f"{name}:{line}"
                info = m.group("info").strip()
                if info.startswith("ignore"):
                    if not re.match(r"ignore:\s*\S", info):
                        errs.append(f"{where}: `ignore` senza motivo (scrivi ```sloth ignore: <motivo>)")
                    continue
                body = m.group("body")
                if not SLOTH_HEADER.search(body):
                    body = "sloth 2.0;\n" + body
                src.write_text(body, encoding="utf-8")
                run = subprocess.run(
                    [binary, "check", str(src), "--format", "json"],
                    capture_output=True, text=True,
                )
                if run.returncode == 0:
                    continue
                detail = "exit " + str(run.returncode)
                try:
                    first = next(d for d in json.loads(run.stdout)["diagnostics"] if d["severity"] == "error")
                    detail = f"{first['code']}: {first['message']}"
                except (ValueError, KeyError, StopIteration):
                    pass
                errs.append(f"{where}: il blocco sloth non passa `sloth check` ({detail}); correggilo o marcalo `ignore: <motivo>`")
    return errs


def check_diagnostics():
    """D-14: ogni codice diagnostico citato in docs/ esiste nel registro.

    Esclusi docs/specs/ e docs/LLM/agent.md: citano codici rimossi o solo pianificati."""
    src = read(ROOT / "crates/sloth-diag/src/i18n.rs")
    known = set(re.findall(r'"(?:SLO-)?([EWIPD]\d{4})"', src))
    errs = []
    for p in files("docs/**/*.md", "docs/**/*.txt"):
        if p.relative_to(ROOT).parts[:2] == ("docs", "specs") or rel(p) == "docs/LLM/agent.md":
            continue
        cited = set(re.findall(r"\b(?:SLO|FRM)-([EWIPD]\d{4})\b", read(p)))
        for code in sorted(cited - known):
            errs.append(f"{rel(p)}: codice diagnostico non registrato SLO-{code}")
    return errs


def check_gbnf(sloth=None):
    """docs/LLM/sloth.gbnf: regole usate e definite; con --sloth, identico a `sloth docs --grammar gbnf`."""
    path = ROOT / "docs" / "LLM" / "sloth.gbnf"
    if not path.is_file():
        return ["docs/LLM/sloth.gbnf mancante"]
    text = read(path)
    defined = set(re.findall(r"^([a-z0-9-]+) ::=", text, re.M))
    errs = []
    if "root" not in defined:
        errs.append("regola `root` mancante")
    for line in text.splitlines():
        _, _, body = line.partition(" ::= ")
        body = re.sub(r'"(?:\\.|[^"\\])*"|\[(?:\\.|[^\]\\])*\]', " ", body)
        for ref in re.findall(r"[a-z][a-z0-9-]*", body):
            if ref not in defined:
                errs.append(f"regola `{ref}` usata ma non definita")
    if sloth:
        import subprocess

        out = subprocess.run([sloth, "docs", "--grammar", "gbnf"], capture_output=True, text=True).stdout
        if out.rstrip() != text.rstrip():
            errs.append("docs/LLM/sloth.gbnf disallineato da `sloth docs --grammar gbnf`")
    return sorted(set(errs))


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--builtins", type=int, help="numero di builtin del registro (sloth builtins --json)")
    ap.add_argument("--reference", action="store_true", help="verifica docs/reference.md rigenerandolo (richiede cargo)")
    ap.add_argument("--sloth-blocks", metavar="BIN", help="compila i blocchi ```sloth con BIN check")
    ap.add_argument("--sloth", help="binario sloth per il controllo di allineamento GBNF")
    args = ap.parse_args()
    checks = [
        ("links", check_links),
        ("decisions", check_decisions),
        ("specs", check_specs),
        ("prompt", check_prompt),
        ("version", check_version),
        ("spdx", check_spdx),
        ("builtins", lambda: check_builtins(args.builtins)),
        ("placeholders", check_placeholders),
        ("crates", check_crates),
        ("diagnostics", check_diagnostics),
        ("gbnf", lambda: check_gbnf(args.sloth)),
    ]
    if args.reference:
        checks.append(("reference", check_reference))
    if args.sloth_blocks:
        checks.append(("sloth-blocks", lambda: check_sloth_blocks(args.sloth_blocks)))
    failed = 0
    for name, fn in checks:
        errs = fn()
        print(f"[{'ok' if not errs else 'KO'}] {name}")
        for e in errs:
            print(f"    - {e}")
        failed += bool(errs)
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
