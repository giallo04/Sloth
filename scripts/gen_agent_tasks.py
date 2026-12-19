#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Gianluca Cinquegrana
"""Genera bench/agent_tasks/*.json e le fixture PNG sintetiche (deterministico, solo stdlib)."""
import json
import struct
import zlib
from pathlib import Path

OUT = Path(__file__).resolve().parent.parent / "bench" / "agent_tasks"
FIX = OUT / "fixtures"


def png(path, w, h, pix):
    raw = b"".join(b"\x00" + bytes(c for x in range(w) for c in pix(x, y)) for y in range(h))

    def chunk(t, d):
        c = struct.pack(">I", len(d)) + t + d
        return c + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)

    path.write_bytes(
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(raw, 9))
        + chunk(b"IEND", b"")
    )


def write(task):
    (OUT / f"{task['id']}.json").write_text(json.dumps(task, indent=2, ensure_ascii=False) + "\n")


H = "sloth 1.2;\n"


def box_part(name, w, d, h):
    return f"{H}part {name}() {{\n    box([{w}mm, {d}mm, {h}mm])\n}}\n"


def bbox(part, size, tol=0.1):
    return {"kind": "bbox_size", "part": part, "size": size, "tol": tol}


tasks = []
# 1) scatole parametriche (8)
for i, (w, d, h) in enumerate([(20, 30, 10), (40, 40, 5), (15, 60, 25), (80, 20, 12),
                               (33, 33, 33), (50, 10, 4), (25, 45, 18), (100, 60, 8)], 1):
    tasks.append({
        "id": f"box_{i:02d}", "category": "primitive",
        "prompt": f"Scrivi un file Sloth con una parte `Block` che sia una scatola piena {w} x {d} x {h} mm.",
        "source": None, "solution": box_part("Block", w, d, h),
        "checks": [bbox("Block", [w, d, h])],
    })
# 2) piastre forate (6)
for i, (w, h, hd) in enumerate([(40, 5, 6), (60, 8, 10), (30, 4, 3), (50, 6, 8), (70, 10, 12), (45, 5, 5)], 1):
    sol = (f"{H}part Plate() {{\n    box([{w}mm, {w}mm, {h}mm]) - cylinder(h: {h}mm, d: {hd}mm)\n}}\n")
    tasks.append({
        "id": f"hole_{i:02d}", "category": "holes",
        "prompt": f"Piastra quadrata {w} x {w} mm, spessa {h} mm, con un foro passante centrale da {hd} mm. Parte `Plate`.",
        "source": None, "solution": sol,
        "checks": [bbox("Plate", [w, w, h]),
                   {"kind": "holes", "part": "Plate", "count": 1, "diameter": hd, "through": True, "tol": 0.3}],
    })
# 3) contatti fra due parti (4)
for rel, dx, text in [("intersect", 5, "si compenetrano"), ("touch", 10, "si toccano"),
                      ("clearance", 11, "hanno un gioco di 1 mm"), ("separate", 30, "sono separati")]:
    sol = (f"{H}part A() {{\n    box([10mm, 10mm, 10mm])\n}}\n\n"
           f"part B() {{\n    box([10mm, 10mm, 10mm]).move(by: [{dx}mm, 0mm, 0mm])\n}}\n")
    tasks.append({
        "id": f"contact_{rel}", "category": "contacts",
        "prompt": f"Due cubi di lato 10 mm, parti `A` e `B`, che {text} (usa `move` su B lungo x).",
        "source": None, "solution": sol,
        "status": "blocked_assembly_pose",  # le mesh esportate perdono la posa d'assieme
        "checks": [{"kind": "contact", "a": "A", "b": "B", "relation": rel}],
    })
# 4) patch chirurgici (6)
for i, (name, old, new) in enumerate([("w", 20, 35), ("d", 30, 12), ("h", 10, 22),
                                      ("w", 40, 55), ("d", 15, 45), ("h", 8, 3)], 1):
    dims = {"w": 20, "d": 30, "h": 10}
    dims[name] = old
    src = (f"{H}const w: Length = {dims['w']}mm;\nconst d: Length = {dims['d']}mm;\n"
           f"const h: Length = {dims['h']}mm;\n\npart Block() {{\n    box([w, d, h])\n}}\n")
    dims2 = dict(dims)
    dims2[name] = new
    tasks.append({
        "id": f"patch_{i:02d}", "category": "patch",
        "prompt": f"Cambia soltanto la costante `{name}` da {old} mm a {new} mm senza toccare altro.",
        "source": src, "patch": {"addr": f"const.{name}", "value": f"{new}mm"},
        "solution": src.replace(f"const {name}: Length = {old}mm;", f"const {name}: Length = {new}mm;"),
        "max_changed_lines": 1,
        "checks": [bbox("Block", [dims2["w"], dims2["d"], dims2["h"]])],
    })
# 5) foto -> modello: silhouette PNG sintetiche (6); scala fissa 2 px = 1 mm
for i, (kind, pw, ph) in enumerate([("rect", 120, 60), ("rect", 80, 80), ("rect", 160, 40),
                                    ("circle", 100, 100), ("circle", 60, 60), ("rect", 50, 140)], 1):
    W, Hh = pw + 40, ph + 40

    def pix(x, y, kind=kind, pw=pw, ph=ph, W=W, Hh=Hh):
        cx, cy = W / 2, Hh / 2
        if kind == "rect":
            inside = abs(x - cx) < pw / 2 and abs(y - cy) < ph / 2
        else:
            inside = (x - cx) ** 2 + (y - cy) ** 2 < (pw / 2) ** 2
        return (0, 0, 0) if inside else (255, 255, 255)

    name = f"photo_{i:02d}.png"
    png(FIX / name, W, Hh, pix)
    wmm, hmm = pw / 2, ph / 2
    if kind == "rect":
        sol = box_part("Shape", wmm, 5, hmm)
        size = [wmm, 5, hmm]
    else:
        sol = f"{H}part Shape() {{\n    cylinder(h: 5mm, d: {wmm}mm)\n}}\n"
        size = [wmm, wmm, 5]
    tasks.append({
        "id": f"photo_{i:02d}", "category": "photo_to_model",
        "prompt": (f"La silhouette frontale nera in `{name}` (2 px = 1 mm) e' un {'rettangolo' if kind == 'rect' else 'cerchio'}. "
                   "Modellalo come parte `Shape` spessa 5 mm{' (cilindro con asse verticale)' if kind != 'rect' else ''}."),
        "fixture": f"fixtures/{name}", "source": None, "solution": sol,
        "checks": [bbox("Shape", size, 0.5)],
    })
# 6) volume e componenti (4)
for i, (w, r) in enumerate([(30, 5), (40, 8), (25, 4), (50, 10)], 1):
    sol = (f"{H}part Pin() {{\n    cylinder(h: {w}mm, d: {2 * r}mm)\n}}\n")
    import math
    tasks.append({
        "id": f"volume_{i:02d}", "category": "volume",
        "prompt": f"Un perno cilindrico `Pin` alto {w} mm e di diametro {2 * r} mm.",
        "source": None, "solution": sol,
        "checks": [{"kind": "volume", "part": "Pin", "value": round(math.pi * r * r * w, 1), "tol_pct": 3.0}],
    })

OUT.mkdir(parents=True, exist_ok=True)
for t in tasks:
    write(t)
print(len(tasks), "task")
