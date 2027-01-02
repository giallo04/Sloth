#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Gianluca Cinquegrana
"""Schede di audit degli 11 moduli `std::*` (M2, US-13).

Uso: python3 scripts/audit_std.py [--sloth target/release/sloth] [--check]

Stampa in Markdown le schede che stanno in `docs/specs/idiomi.md`. L'uso reale viene dal
corpus (esempi e ricette) con le regole di `mine_idioms.py`; i builtin dal registro
(`sloth builtins --json`). Le forme 2.0 sono proposte e non valide oggi. Con `--check`
compila invece tutte le forme 1.x, per accertare che il "prima" sia codice vero.
"""
import argparse, json, os, subprocess, sys, tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import mine_idioms as m

# Forme (etichetta, 1.x, 2.0 proposta, leva). Le dichiarazioni in SETUP non si contano.
SETUP = """    let s = box(10mm);
    let base = box([40mm, 30mm, 4mm]);
"""

FORMS = {
    "core": [("Ripetizione con `map`", "union(map(range(8), |i| sphere(d: 2mm).move(by: [i * 3mm, 0mm, 0mm])))",
              "union(for i in 0..8 { sphere(2).at(i * 3) })", "A10")],
    "enclosure": [("Scatola con coperchio", "box_with_lid(inner: [60mm, 40mm, 20mm]).base",
                   "box_with_lid(inner: [60, 40, 20]).base", "A1")],
    "fasteners": [("Foro per vite", "base - screw_hole(\"M3\", depth: 3mm).move(by: [5mm, 5mm, 4mm])",
                   "base.hole(M3, at: [5, 5], depth: 3)", "O4")],
    "features": [("Guscio aperto", "hollow(s, 2mm, open: \"top\")", "s.shell(2, open: top)", "O2, O4"),
                 ("Foro passante", "base - hole(d: 4mm, depth: 6mm).move(by: [0mm, 0mm, 5mm])", "base.hole(d: 4)", "O4, O8")],
    "geom2": [("Testo inciso", "base - extrude(text2d(\"A1\", size: 8mm, align: \"center\"), h: 1.4mm).move(by: [0mm, 0mm, 3.2mm])",
               "base.engrave(\"A1\", on: top, depth: .8)", "O4, O8")],
    "measure": [("Controllo interferenze", "check_interferences([s, base])", "check_interferences([s, base])", "-")],
    "ops": [("Posizione e colore", "sphere(r: 3mm).move(by: [14mm, -2.5mm, 16.5mm]).paint(color: hex(\"#8a6242\"))",
             "sphere(3).at(14, -2.5, 16.5).color(#8a6242)", "A1, A2, A3"),
            ("Fusione liscia", "field_to_solid(smooth_union(field_sphere(r: 5mm), field_sphere(r: 4mm).move(by: [6mm, 0mm, 0mm]), k: 3mm), cell: 0.5mm)",
             "soft(3) { sphere(5) + sphere(4).at(6) }", "A5, A6, A7"),
            ("Volume da punti", "hull([[0mm, 0mm, 0mm], [9mm, 0mm, 0mm], [0mm, 9mm, 0mm], [0mm, 0mm, 9mm]])",
             "hull([[0, 0, 0], [9, 0, 0], [0, 9, 0], [0, 0, 9]])", "A1")],
    "pattern": [("Pattern polare", "polar_pattern(cylinder(h: 5mm, d: 3mm).move(by: [10mm, 0mm, 0mm]), 6)",
                 "cylinder(5, d: 3).at(10).repeat(6, around: z)", "O5"),
                ("Pattern a griglia", "grid_pattern(s, nx: 4, ny: 3, dx: 12mm, dy: 12mm)",
                 "s.repeat(4, 3, step: [12, 12])", "O5")],
    "shapes": [("Profilo tornito", "revolve(polygon([[0mm, 0mm], [8mm, 0mm], [8mm, 20mm], [0mm, 20mm]]))",
                "body(z, cols: [w]) { 0: 16  20: 16 }", "M3, B1"),
               ("Parallelepipedo centrato", "box([10mm, 20mm, 5mm], align: \"center\")", "box(10, 20, 5)", "A1, A9")],
    "spatial": [("Spessore minimo", "expect min_wall(s) >= 1mm, \"parete sottile\";", "expect min_wall(s) >= 1, \"parete sottile\";", "A1")],
    "tolerance": [("Gioco di accoppiamento", "cylinder(h: 5mm, d: 8mm + 2 * fit_gap(\"slide\"))",
                   "cylinder(5, d: 8 + 2 * fit_gap(\"slide\"))", "A1")],
}

# Consolidamento della roadmap: nomi che spariscono (o restano alias) e nomi che li sostituiscono.
GROUPS = [
    ("field_sphere field_box field_cylinder field_capsule field_torus field_ellipsoid field_cone", ""),
    ("smooth_union smooth_difference smooth_intersection blend", ""),
    ("pipe field_tube skin_path", "tube"),
    ("clip cut_plane trim split", "cut"),
    ("crease pinch inflate panel_cut groove_along emboss engrave stamp", "fold bump dent groove relief"),
    ("paint material paint_where paint_decal paint_by_normal paint_cavity paint_curvature paint_noise paint_worley gradient hex rgb", "color"),
    ("cap fill_hole repair_mesh", "repair"),
    ("rotate rotate_about rotate_to look_at", "rot aim"),
    ("linear_pattern polar_pattern grid_pattern hex_pattern path_pattern spherical_pattern surface_pattern scatter scatter_surface instances", "repeat"),
    ("edges faces anchor place_on attach mate_coaxial mate_coplanar frame shift to_frame", "on beside flush"),
    ("variable_fillet", ""),
    ("drill cut_at screw_hole heat_insert_hole nut_trap counterbore countersink cutter", ""),
]

NOTES = {
    "core": "Matematica e liste: nessun builtin da eliminare. `concat` (13 chiamate, tutte in un file) non ha una forma più breve: rifiuto proposto.",
    "enclosure": "Un solo builtin, già a livello di intento. Guadagnano solo le unità implicite: rifiuto proposto di una forma nuova.",
    "fasteners": "Il foro diventa `.hole(...)` con opzioni (`head:`, `insert:`); `fastener` resta. La roadmap dice anche che i fissaggi non cambiano: la contraddizione si scioglie nella RFC di O4.",
    "features": "Fori, tasche e asole diventano metodi di intento; `rounded_box`, `standoff`, `rib`, `bridge` restano.",
    "geom2": "Il guadagno viene da `engrave` sulla faccia (modulo `ops`). `text2d` resta.",
    "measure": "Le misure non cambiano: rifiuto proposto di una forma breve.",
    "ops": "È il modulo dove si concentra il costo. Qui stanno quasi tutti i nomi eliminati.",
    "pattern": "Dieci nomi (in parte in `ops`) diventano `repeat`.",
    "shapes": "Le primitive restano; cambiano default (D-25) e unità. I profili torniti passano a `body` (M3). `polygon` resta.",
    "spatial": "Nessun uso nel corpus: non c'è base per una forma breve (D-28). Rifiuto proposto finché non compare.",
    "tolerance": "Nessun uso nel corpus: non c'è base per una forma breve (D-28). Rifiuto proposto finché non compare.",
}


def check(sloth):
    bad = []
    with tempfile.TemporaryDirectory() as tmp:
        for mod, forms in FORMS.items():
            for i, (label, before, _, _) in enumerate(forms):
                if before.startswith("expect "):
                    body = f"    {before}\n    s"
                elif before.startswith("check_interferences"):
                    body = f"    let hits = {before};\n    s"
                else:
                    body = f"    {before}"
                path = os.path.join(tmp, f"{mod}{i}.sloth")
                with open(path, "w", encoding="utf-8") as f:
                    f.write(f"sloth 1.2;\nuse std::fasteners::*;\npart P() {{\n{SETUP}{body}\n}}\n")
                p = subprocess.run([sloth, "check", path], capture_output=True, text=True)
                if p.returncode != 0:
                    bad.append(f"{mod} / {label}\n{p.stdout}{p.stderr}")
    print("\n".join(bad) if bad else "tutte le forme 1.x compilano")
    return 1 if bad else 0


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--sloth", default="target/release/sloth")
    ap.add_argument("--check", action="store_true")
    args = ap.parse_args()
    if args.check:
        return check(args.sloth)

    out = subprocess.run([args.sloth, "builtins", "--json"], capture_output=True, text=True, check=True).stdout
    reg = json.loads(out)
    reg = reg if isinstance(reg, list) else reg["builtins"]
    # D-59: tre sezioni separate; il limite di D-21 riguarda i soli visibili.
    sections = {v: sorted(b["name"] for b in reg if b.get("visibility", "visible") == v)
                for v in ("visible", "internal", "deprecated")}
    for title, members in sections.items():
        print(f"## {title}: {len(members)} builtin\n")
        if title != "visible":
            print(", ".join(f"`{n}`" for n in members) + ".\n")

    mods = {}
    for b in reg:
        mods.setdefault(b["module"].split("::")[-1], set()).add(b["name"])
    names = set().union(*mods.values())

    removed, added = set(), set()
    for old, new in GROUPS:
        unknown = set(old.split()) - names
        if unknown:
            sys.exit(f"nomi non presenti nel registro: {sorted(unknown)}")
        removed |= set(old.split())
        added |= set(new.split())
    added -= names - removed

    total, rows = m.mine(m.gather(["examples", "docs/cookbook"]))
    use = {r["name"]: r for r in rows if not r["local_helper"]}

    for mod in sorted(mods):
        used = sorted((use[n] for n in mods[mod] if n in use), key=lambda r: (-r["tokens_total"], r["name"]))
        print(f"### `std::{mod}`\n")
        line = f"Builtin: {len(mods[mod])}. Usati nel corpus: {len(used)}."
        if used:
            args_all = sorted(a for r in used for a in [r["args_median"]] * r["calls"])
            line += (f" Chiamate: {sum(r['calls'] for r in used)}. Argomenti espliciti per chiamata"
                     f" (mediana pesata delle mediane): {args_all[len(args_all) // 2]:g}.")
        print(line + "\n")
        if used:
            print("Più costosi: " + ", ".join(f"`{r['name']}` ({r['calls']}×, {r['tokens_total']} token)" for r in used[:4]) + ".\n")
        print("| Idioma | 1.x | 2.0 (proposta) | Token | Leva |\n|---|---|---|---:|---|")
        for label, before, after, lever in FORMS[mod]:
            code = lambda s: "`" + s.replace("|", "\\|") + "`"
            print(f"| {label} | {code(before)} | {code(after)} | {m.ntokens(before)} → {m.ntokens(after)} | {lever} |")
        gone = sorted(removed & mods[mod])
        print(f"\n**Nomi eliminati o ridotti ad alias: {len(gone)}**" + (": " + ", ".join(f"`{g}`" for g in gone) if gone else "") + ".\n")
        print(NOTES[mod] + "\n")

    print(f"Saldo: {len(names)} builtin − {len(removed)} + {len(added)} nuovi = **{len(names) - len(removed) + len(added)}**.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
