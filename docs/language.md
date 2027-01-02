# Sloth: guida sintetica (1.2)

## Quick index: "I want to..." -> use

Full list: `sloth docs` or `sloth builtins --json`. Always pass units (`10mm`, `45deg`).

| I want to... | Use | Example |
| --- | --- | --- |
| round edges | `fillet`, select with `edges` / `faces` | `fillet(box([10mm, 10mm, 10mm]), r: 1mm, quality: "draft")` |
| bevel edges | `chamfer` | `chamfer(box([10mm, 10mm, 10mm]), c: 1mm)` |
| round only the vertical edges | `edges(s, dir: "z", r: 1mm)` passed as `edges:` | `fillet(s, r: 1mm, edges: edges(s, dir: "z"))` |
| radius that changes along height | `variable_fillet` | `variable_fillet(s, 0.5mm, 2mm, from: 0mm, to: 10mm)` |
| write text | `text2d`, then `extrude` / `emboss` / `engrave` | `text2d("SLOTH", size: 8mm, align: "center")` |
| engrave a shape into a face | `engrave` (cut) / `emboss` (raise) | `engrave(box(20mm), circle(d: 8mm), frame: frame([0mm, 0mm, 20mm]), depth: 0.8mm, cell: 0.5mm)` |
| carve a seam line | `panel_cut` (alias `groove_along`) | `panel_cut(box(20mm), path([[-10mm, 0mm, 20mm], [10mm, 0mm, 20mm]]), width: 1mm, depth: 0.6mm, cell: 0.5mm)` |
| screw hole, nut, insert | `use std::fasteners;` then `screw_hole("M3", depth: 3mm)` | see `fastener`, `nut_trap`, `heat_insert_hole` |
| make a part hollow | `hollow` (check with `min_wall`) | `min_wall(hollow(box(20mm), 2mm))` |
| repeat in a line / ring / grid | `linear_pattern`, `polar_pattern`, `grid_pattern`, `hex_pattern` | `polar_pattern(cylinder(h: 5mm, d: 3mm).move(by: [10mm, 0mm, 0mm]), 6)` |
| repeat along a path | `path_pattern` (Field), `instances` + frames | `path_pattern(field_sphere(r: 3mm), path([...]), count: 5)` |
| place a part on a face without coordinates | `anchor` + `attach` | `attach(box(5mm), anchor(box(10mm), "top"))` |
| mirror | `mirror(s, [1, 0, 0])`, `symmetric(s, axis: "x")` | `symmetric(box(5mm).move(by: [10mm, 0mm, 0mm]), axis: "x")` |
| rotate around a chosen axis | `rotate_about(s, angle, axis, pivot)` | `rotate_about(box(10mm), 45deg, [0, 0, 1])` |
| tube along a curve | `pipe`, `sweep` | `pipe(spline([...]), r: 3mm, r_end: 0.8mm)` |
| blend between sections | `loft` (along +Z only) | `loft([circle(d: 40mm), circle(d: 24mm)], h: 30mm)` |
| organic blobs, smooth joins | `field_sphere`, `metaball`, `smooth_union`, then `field_to_solid` | `field_to_solid(smooth_union(a, b, k: 3mm), cell: 0.5mm)` |
| smooth two solids together | `blend(a, b, r: 3mm)` | `blend(sphere(d: 10mm), sphere(d: 10mm).move(by: [8mm, 0mm, 0mm]), r: 3mm)` |
| twist, taper, bend a solid | `twist`, `taper`, `bend`, `shear`, `wave` | `twist(box([6mm, 6mm, 20mm]), angle: 90deg, over: 20mm, center: [3mm, 3mm, 0mm])` |
| free-form deformation | `ffd` (control grid), `warp` (your own function) | `warp(s, \|p\| [0mm, 0mm, p.x * 0.1], grid: 4)` |
| pose a figure | `armature` + `pose` | `pose(s, armature([...points...]), [{rotate: [0deg, 30deg, 0deg]}])` |
| gyroid / lattice infill | `lattice` | `lattice(box(20mm), period: 8mm, thickness: 1.5mm)` |
| thread | `thread` | `thread(8mm, pitch: 1.25mm, length: 10mm)` |
| texture from an image or matrix | `heightmap`, `stamp` | `stamp(box(20mm), [[0.0, 1.0], [1.0, 0.0]], frame: frame([0mm, 0mm, 20mm]), width: 8mm)` |
| colour a part | `paint`, `gradient`, `paint_where`, `paint_decal`, `paint_by_normal` | `box(size: 10mm).paint(color: rgb(0, 128, 255))` |
| rough / noisy surface | `displace` (seed required) | `displace(sphere(d: 10mm), amp: 0.5mm, scale: 3mm, seed: 1)` |
| check a design | `min_wall`, `volume`, `mass`, `no_overlap`, `check_interferences`, `balance_check` | `check_interferences([a, b])` |
| tolerances for fits | `fit_gap("slide")`, `tol`, `hole_comp()` | `fit_gap("snug")` |

**Not supported (do not try):** STEP / IGES / NURBS import (convert to STL/OBJ first, then `mesh("part.stl")`), recursion (`E3101`; use `for`, `map`, `fold`), mutable variables, physics simulation, multiplying a solid by a number (use `scale`).

## Common traps

| Trap | What happens | Do this |
| --- | --- | --- |
| `box`, `cylinder`, `sphere` default `align` is `"bottom"`: centred in X/Y, resting on z = 0; `rect` is centred | a box is not centred in Z | pass `align: "center"` to centre it on the origin in Z too |
| `cylinder`, `sphere`, `capsule`: `d` is positional, `r` only by name | `cylinder(10mm, 5mm)` means h = 10, **d** = 5 | write `r: 5mm` explicitly; give `d` or `r`, never both |
| `ellipse([a, b])` takes total sizes, `ellipse(rx, ry)` takes radii | ellipse twice the intended size | use one form consistently |
| numbers without units | `E4012` | always `mm`, `deg`, etc. |
| `quality:` and `cell:` together | error | pass one of them, never both |
| `smooth_union` / `smooth_*` take **Fields** | passing solids fails | wrap with `field_from_solid`, or use `blend` for solids |
| `field_noise` and `field_worley` are unbounded | `field_to_solid` cannot mesh them | intersect with a bounded field (`field_box`) or subtract from one |
| `k` too large in `smooth_*` | shapes melt into one blob | keep `k` well below the smallest feature size |
| grid-limited ops (`fillet`, `twist`, `thicken`, `lattice`, `pose`, `ffd`, `warp`, ...) | details smaller than one cell vanish | set a smaller `cell:` or `quality: "fine"` |
| `loft` goes along +Z only | sections cannot follow a tilted axis | rotate the result, or use `sweep` |
| `sweep` on a closed path | `twist` must be a multiple of 360deg and `scale` 1 | pick a valid twist |
| `offset_path` corners are sharp by default | a path that doubles back can give `E5310` | pass `join: "round"` or `"bevel"`, as with `offset(shape2, d, join:)` |
| `paint` does not change geometry | STL has no colour (`W5344`) | export `3mf` for colour |
| `print { ... }` is only allowed directly in a `part` body | `E2040` inside a `fn` or nested block | put it at the top level of the part body |
| `screw_hole`, `nut_trap`, `heat_insert_hole` are cutters (void) | `E4202` if a `part` returns one | subtract them from a body: `body - screw_hole("M3", depth: 3mm)` |
| `+` joins solids with the same role | `E4201` when adding a cutter to a body | use `cutter(...)` and `-` for holes |
| `+`, `union`, `hull` may drop custom anchors added with `with_anchor` (token anchors like `"top"` are recomputed from the bbox and work) | `anchor(a + b, "tip")` may fail | read the custom anchor from the part before joining |
| `rotate` takes three angles `[x, y, z]`, applied as Rz*Ry*Rx | unexpected orientation | for one axis use `rotate_about` |
| bridges over 10 mm and floating bodies | `P0003`, `P0008` | reorient with `print { orient: "auto" }`, lower to z = 0, add support |

### Default alignment in `sloth 2.0;` vs `sloth 1.2;`

| Primitive | `sloth 1.2;` default | `sloth 2.0;` default | Notes |
| --- | --- | --- | --- |
| `box`, `rounded_box`, `chamfer_box` | `"bottom"` (z >= 0) | `"center"` | pass `align: "bottom"` to rest on z = 0 |
| `cylinder`, `sphere`, `capsule`, `torus` | `"bottom"` (z >= 0) | `"center"` | pass `align: "bottom"` to rest on z = 0 |
| `extrude`, `thread` | starts at z = 0 | starts at z = 0 | unchanged in 2.0 |

> Guida rapida per iniziare. Approfondimenti, operandi, SDF, colore, assemblaggi e diagnostici in `docs/language-full.md`.
> Reference completa dei 245 builtin in `docs/reference.md` (`sloth docs` oppure `sloth builtins --json`).

---

## 1. Struttura di un file `.sloth`

Un file valido inizia con il pragma di versione `sloth 1.2;`, seguito da import, parametri, funzioni e uno o più blocchi esportabili (`part`, `assembly`, `plate`).

```sloth
sloth 1.2;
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
    base - hole.move(by: [0mm, 0mm, -0.5mm])
}
```

---

## 2. Tipi e unità di misura

Sloth verifica le dimensioni fisiche a tempo di compilazione (`Length`, `Area`, `Volume`, `Angle`, `Mass`). Un numero senza unità su un parametro dimensionale genera `SLO-E4012` (fa eccezione lo `0` letterale).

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
- **Booleane:** `a + b` (unione tra solidi dello stesso ruolo), `a - b` (differenza/taglio), `union([...])`, `intersection([...])`, `hull([...])` (lista di solidi, di `Shape2` o di punti `[x, y, z]`: con i punti restituisce il solido convesso, almeno 4 non complanari).
- **Trasformazioni:** `move(s, by:)`, `rotate(s, by: [rx, ry, rz])`, `rotate_about(s, angle, axis, pivot:)`, `scale(s, by:)`, `mirror(s, normal)`.
- **Finiture e fori:** `fillet(s, r:)`, `chamfer(s, c:)`, `hollow(s, wall:, open:)`, `hole(d, depth)`, `screw_hole("M3", depth:)`, `drill(target, at, d, depth:)`.
- **Pattern:** `linear_pattern(s, count, step)`, `polar_pattern(s, count, angle:)`, `grid_pattern(s, nx:, ny:, dx:, dy:)`.

---

## 10. Flusso di lavoro consigliato

1. **Verifica statica:** `sloth check file.sloth --fix` controlla sintassi, tipi, unità e applica le correzioni automatiche sicure.
2. **Stima e build:** `sloth build file.sloth --export stl,3mf,png` genera le mesh, il report DFAM (`report.json`) e l'anteprima ortografica.
3. **Ispezione rapida:** `sloth preview file.sloth --cutaway z=5mm` permette di verificare sezioni interne e spessori.

## Sintassi a intento di `sloth 2.0;` e relativi codici

```text
box(10)                              // centrata; .ground() la appoggia su z = 0
tube(path, r: [3, 1.5@.4, .8])       // rampa con nodi (tube/pipe)
s.lattice(8, wall: [1.5, .5], along: z)
s.fillet(1, edges: vertical & outer) // `&`, `|`, `-`
b.beside(a, gap: 2)   b.flush(a.left)   b.centered(on: a)
s.hole(d: 4)                         // passante, al centro
s.hole(M3, at: corners(6), head: counter)
s.hole(d: 3, at: grid(4, 3))   ring(6, r: 10)   along(path, 5)
s.pocket([20, 10], depth: 3)   s.slot(4, 12, depth: 2, at: [5, 0])
```

| codice | significato |
|---|---|
| `SLO-I0002` | nested prefix transforms have an equivalent chain with the same tree |
| `SLO-I0003` | this table weighs 500 lexical tokens or more |
| `SLO-E2017` | 1.x trap: `cylinder` takes `d:`/`r:` by name and `ellipse` takes radii |
| `SLO-E2018` | invalid or empty selector: use top, bottom, left, right, front, back, vertical, horizontal, outer, inner, convex, concave |
| `SLO-E2019` | invalid ramp: nodes are numbers in (0, 1), increasing, on a parameter that can vary |
| `SLO-E2021` | this primitive is ambiguous here: say whether you need a solid or a field |
| `SLO-E2022` | invalid intent operation: check the argument named in the message |
