# Forma: guida sintetica (v1.9)

> Guida rapida per iniziare. Approfondimenti, operandi, SDF, colore, assemblaggi e diagnostici in `docs/language-full.md`.
> Reference completa dei 238 builtin in `docs/reference.md` (`forma docs` oppure `forma builtins --json`).

---

## 1. Struttura di un file `.forma`

Un file valido inizia con il pragma di versione `forma 1.2;`, seguito da import, parametri, funzioni e uno o più blocchi esportabili (`part`, `assembly`, `plate`).

```forma
forma 1.2;
use std::fasteners::*;

meta {
    title: "Staffa base",
    author: "Utente",
};

process {
    printer: "bambu-a1",
    material: "pla",
    quality: "standard",
};

param width: Length = 40mm in 20mm..=100mm step 5mm;
const wall: Length = 3mm;

part Bracket() {
    let base = box([width, 25mm, wall]);
    let hole = hole(d: 4mm, depth: wall + 1mm);
    base - move(hole, by: [0mm, 0mm, -0.5mm])
}
```

---

## 2. Tipi e unità di misura

Forma verifica le dimensioni fisiche a tempo di compilazione (`Length`, `Area`, `Volume`, `Angle`, `Mass`). Un numero senza unità su un parametro dimensionale genera `FRM-E4012` (fa eccezione lo `0` letterale).

| Tipo | Esempi | Note |
| --- | --- | --- |
| `Int` / `Num` | `4`, `2.5`, `-1.0` | Scalari adimensionali |
| `Length` | `10mm`, `2.5cm`, `0.1m`, `1in` | Unità interne in millimetri |
| `Angle` | `90deg`, `1.57rad` | Obbligatorie per rotazioni e trigonometria |
| `Bool` / `Str` | `true`, `"pla"` | Stringhe su riga singola |
| `Vec2` / `Vec3` | `[10mm, 20mm]`, `[1mm, 2mm, 3mm]` | Vettori tipizzati per dimensione |
| `Shape2` / `Path2` / `Path3` | `rect(...)`, `spline(...)` | Profili chiusi 2D e percorsi campionate |
| `Solid` / `Field` | `box(...)`, `field_sphere(...)` | Geometria B-Rep/mesh e campi SDF |
| `Frame` / `Color` | `anchor(s, "top")`, `hex("#FF5500")` | Sistemi di riferimento e colori |

---

## 3. Operazioni essenziali

- **Primitive 3D:** `box(size, align:)`, `cylinder(h, d:)`, `sphere(d:)`, `torus(major_r, minor_r)`, `capsule(h, d:)`, `rounded_box(size, r:)`, `chamfer_box(size, c:)`.
- **Profili 2D:** `rect([w, h], r:)`, `circle(d:)`, `ellipse(rx:, ry:)`, `ngon(n, d:)`, `polygon(punti, holes:)`, `slot2d(length, width)`, `text2d(text, size:)`.
- **Da 2D a 3D:** `extrude(profilo, h:, twist:, scale:)`, `revolve(profilo, angle:)`, `sweep(profilo, path)`, `pipe(path, d:)`, `loft(sezioni, h:)`.
- **Booleane:** `a + b` (unione tra solidi dello stesso ruolo), `a - b` (differenza/taglio), `union([...])`, `intersection([...])`, `hull([...])`.
- **Trasformazioni:** `move(s, by:)`, `rotate(s, by: [rx, ry, rz])`, `rotate_about(s, angle, axis, pivot:)`, `scale(s, by:)`, `mirror(s, normal)`.
- **Finiture e fori:** `fillet(s, r:)`, `chamfer(s, c:)`, `hollow(s, wall:, open:)`, `hole(d, depth)`, `screw_hole("M3", depth:)`, `drill(target, at, d, depth:)`.
- **Pattern:** `linear_pattern(s, count, step)`, `polar_pattern(s, count, angle:)`, `grid_pattern(s, nx:, ny:, dx:, dy:)`.

---

## 10. Flusso di lavoro consigliato

1. **Verifica statica:** `forma check file.forma --fix` controlla sintassi, tipi, unità e applica le correzioni automatiche sicure.
2. **Stima e build:** `forma build file.forma --export stl,3mf,png` genera le mesh, il report DFAM (`report.json`) e l'anteprima ortografica.
3. **Ispezione rapida:** `forma preview file.forma --cutaway z=5mm` permette di verificare sezioni interne e spessori.