# Registro degli idiomi

Dove si concentra il costo in token del corpus (esempi e ricette), misurato con `scripts/mine_idioms.py`. È il punto di partenza del metodo "per idiomi" della M2: si riscrive per primo ciò che costa di più e si ripete spesso.

Rigenerare: `python3 scripts/mine_idioms.py --top 25` (anche su cartelle proprie: `python3 scripts/mine_idioms.py mia_statua/`; i dati restano in locale). Il conteggio dei token segue la stessa regola di `scripts/measure_baseline.py` e di `sloth tokens`.

## Misura di partenza (15 dicembre 2026)

Storica: presa prima di D-17 e con il minatore che contava anche le definizioni `fn nome(...)` come chiamate (corretto in seguito).

```text
72 file, 27946 token; chiamate ripetute (>= 2), per costo totale

funzione                 chiamate  tok.tot tok/ch.  arg  % corpus  note
hull                           74     4327      62    1    15.5%  
sfaccettato                    52     3629      66    1    13.0%  helper locale
move                          108     3233      29    2    11.6%  
paint                         136     3126      22    2    11.2%  
union                          42     2519      41    1     9.0%  
oct                           106     1886      18    7     6.7%  helper locale
field_to_solid                 23     1195      38    2     4.3%  
pnt                           106     1136      10    3     4.1%  helper locale
smooth_union                   32     1115      21    3     4.0%  
trap_oct                       53      956      18    7     3.4%  helper locale
blk                            42      729      17    6     2.6%  helper locale
tf_block                       25      628      25    5     2.2%  helper locale

helper locali ricorrenti (candidati a builtin o a idioma di std):
  sfaccettato: 52 chiamate in 3 file, 3629 token
  oct: 106 chiamate in 1 file, 1886 token
  pnt: 106 chiamate in 1 file, 1136 token
  trap_oct: 53 chiamate in 1 file, 956 token
  blk: 42 chiamate in 1 file, 729 token
  tf_block: 25 chiamate in 1 file, 628 token
  blk_rot: 17 chiamate in 1 file, 450 token
  cfr_fill: 15 chiamate in 1 file, 326 token
  sezione_meta: 16 chiamate in 1 file, 292 token
  u: 57 chiamate in 1 file, 266 token
```

## Letture

- **`hull` è la voce più costosa** e, con `union`, `move` e `paint`, copre il **40,1%** del corpus di partenza contando una sola volta le chiamate annidate (le percentuali della tabella si sovrappongono e non si sommano).
- **`sfaccettato`, `oct`, `trap_oct`, `blk`, `pnt`** sono helper locali ricorrenti per costruire volumi convessi da punti o da nodi.
- **Il costo di `sfaccettato` era negli argomenti, non nell'helper:** `sfaccettato(x)` e `hull(x)` valgono gli stessi token. Toglierlo ha risparmiato solo le tre definizioni (156 token, 0,6% del corpus).

## Stato al 16 dicembre 2026

Fatto:

- `hull([[x, y, z], ...])` da punti, `sloth tokens`, `scripts/mine_idioms.py`, `sfaccettato` sostituito in tre file (D-17).
- Fase 0 (US-01) sul corpus: 92 `move` e 77 `paint` in forma a catena, 17 `union([...])` scritte con `+`. `move` e `paint` con soggetto binario (`a - b`) restano prefisse: le parentesi costerebbero token.
- `scripts/check_equivalence.py`: confronto esatto di `ir_hash` e misure; 72 file identici.
- Esempi delle guide portati alla forma a catena.
- Bozza [RFC A1](rfc-a1-unita-implicite.md).

Misure della fase 0 (corpus di 72 file):

| | Prima | Dopo |
|---|---:|---:|
| Token lessicali | 27.790 | 27.705 |
| BPE (`o200k_base`) | 39.956 | 39.791 |
| Parti chiuse | 72 su 73 | 72 su 73 |
| Triangoli | 1.325.421 | 1.325.421 |

Nessun file peggiora in token lessicali o BPE. Il registro e le schede di audit qui sotto misurano il corpus **prima** della fase 0.

- US-16 AC-03 (`loft` ricampiona sezioni diverse) era già presente: test `different_vertex_counts_are_resampled`.
- US-18 AC-02: `mine_idioms.py` nomina il percorso inesistente ed esce con 1, senza traceback.

Passo del 16 dicembre (qualità e allineamento, nessuna modifica a builtin né a esempi): corpus, token e geometria invariati; non rimisurati perché nessun `.sloth` è stato toccato. Aggiunti `scripts/check_docs.py` e `architettura-to-be.md`; prossimo passo invariato (RFC A1/A2/A3, poi fase 0 sul resto del corpus).

Non verificato:

- `cargo test --workspace`, `clippy`, `rustfmt`, toolchain 1.100 (provato con la 1.97, build release senza LTO).
- AC-03 di US-01: non controllato capitolo per capitolo; `docs.rs` mostra ancora forme prefisse.
- Stampa o passaggio in uno slicer dei tre modelli modificati da D-17.

### Idioma 4 della guida: stesso solido di prova, due sezioni ottagonali

| Versione | Token (file completo) | Triangoli | Volume (mm³) | Bbox | Chiusa |
|---|---:|---:|---:|---|---|
| Cubetti-nodo (1,6 mm) | 332 | 46 | 85.420 | 135,6 × 103,6 × 6,3 | sì |
| Punti, con `u()` | 209 (−37%) | 28 | 85.039 (−0,45%) | identico | sì |

Senza `u()`, con misure in mm, la versione a punti vale 173 token. Il volume differisce perché i cubetti allargano anche gli smussi.

### Sostituzione di `sfaccettato`: prima e dopo

| File | Token prima | Token dopo | Triangoli prima | Triangoli dopo | Volume prima (mm³) | Volume dopo (mm³) | Chiuse |
|---|---:|---:|---:|---:|---:|---:|---|
| `examples/logo.sloth` | 1.529 | 1.477 | 2.958 | 1.460 | 56.789 | 55.114 (−2,9%) | sì → sì |
| `docs/cookbook/gallery_low_poly_penguin.sloth` | 2.526 | 2.474 | 2.769 | 1.518 | 23.002 | 22.292 (−3,1%) | **no → sì** |
| `docs/cookbook/mascot_sloth.sloth` | 1.528 | 1.476 | 2.958 | 1.460 | 56.789 | 55.114 (−2,9%) | sì → sì |

La perdita di volume corrisponde a uno scostamento medio di 0,11-0,14 mm sulla superficie, coerente con sferette di raggio 0,15 mm a 4 segmenti. Componenti connesse invariate (1, 2, 1). Anteprime PNG di logo e pinguino confrontate a vista: indistinguibili in scala.

Corpus intero: 27.946 → 27.790 token; 71 → 72 parti chiuse su 73; triangoli 1.329.668 → 1.325.421; mediane invariate (55 e 1.035).

Il pinguino si chiude perché cambia la geometria in ingresso, **non perché il difetto del motore sia corretto**. Il caso che lo riproduce è conservato in `tests/regressions/open_mesh/pinguino_nodi.sloth` per M1.

## Registro: idiomi sopra la soglia di D-28

Soglia: almeno 20 chiamate oppure almeno 5 file, con costo mediano di almeno 15 token. Misura del 16 dicembre 2026 (72 file, 27.790 token). Gli esiti sono **approvati come direzione** (16 dicembre 2026, delega del manutentore); ogni leva di sintassi richiede comunque la sua RFC (BR-04).

| Idioma | Chiamate | File | Token totali | Esito proposto |
|---|---:|---:|---:|---|
| `hull` | 120 | 4 | 7.908 | RFC A1 e A8: il costo è nei punti. I volumi da nodi passano poi a `body` (M3) |
| `move` | 105 | 25 | 3.179 | RFC A2: `.at(...)` |
| `paint` | 136 | 18 | 3.126 | RFC A3: `.color(#...)` |
| `union` | 42 | 13 | 2.519 | Nessuna forma nuova: `+` esiste già, va usato nella fase 0 (US-01) |
| `oct` (helper locale) | 105 | 1 | 1.856 | Rifiuto come builtin: un solo file. Da rivalutare con `body` (M3) |
| `field_to_solid` | 23 | 23 | 1.195 | RFC A6: conversione implicita |
| `smooth_union` | 32 | 7 | 1.115 | RFC A5: `soft(k) { ... }` |
| `trap_oct` (helper locale) | 52 | 1 | 926 | Come `oct` |
| `blk` (helper locale) | 41 | 1 | 703 | Come `oct` |
| `rotate` | 26 | 6 | 607 | RFC A9: `.rot(x:, y:, z:)` |
| `tf_block` (helper locale) | 24 | 1 | 603 | Come `oct` |
| `extrude` | 20 | 6 | 512 | Rifiuto: è già un'intenzione; guadagna solo con A1 |
| `intersection` | 6 | 5 | 461 | Nessuna forma nuova senza RFC A5: il costo è negli argomenti |
| `cylinder` | 18 | 9 | 342 | Rifiuto di una forma nuova: cambiano default e unità (RFC A1, A9) |
| `symmetric` | 5 | 5 | 101 | RFC A4: `sym x { ... }` |

## Schede di audit dei moduli `std::*`

Generate con `python3 scripts/audit_std.py` sul corpus di esempi e ricette; `--check` compila tutte le forme 1.x. Le forme 2.0 sono proposte e **non valide oggi**. Il conteggio dei token è lessicale. "Argomenti espliciti" conta ciò che sta tra le parentesi: nelle chiamate prefisse include il soggetto, nelle catene no.

**Limite per D-21:** il consolidamento della roadmap porta da 244 a 184 builtin visibili; 184 è il limite per la 2.0 e 160 un obiettivo non bloccante.

### `std::core`

Builtin: 46. Usati nel corpus: 6. Chiamate: 22. Argomenti espliciti per chiamata (mediana pesata delle mediane): 2.

Più costosi: `concat` (13×, 581 token), `map` (2×, 87 token), `abs` (2×, 26 token), `len` (2×, 8 token).

| Idioma | 1.x | 2.0 (proposta) | Token | Leva |
|---|---|---|---:|---|
| Ripetizione con `map` | `union(map(range(8), \|i\| sphere(d: 2mm).move(by: [i * 3mm, 0mm, 0mm])))` | `union(for i in 0..8 { sphere(2).at(i * 3) })` | 39 → 22 | A10 |

**Nomi eliminati o ridotti ad alias: 0**.

Matematica e liste: nessun builtin da eliminare. `concat` (13 chiamate, tutte in un file) non ha una forma più breve: rifiuto proposto.

### `std::enclosure`

Builtin: 1. Usati nel corpus: 1. Chiamate: 2. Argomenti espliciti per chiamata (mediana pesata delle mediane): 4.5.

Più costosi: `box_with_lid` (2×, 57 token).

| Idioma | 1.x | 2.0 (proposta) | Token | Leva |
|---|---|---|---:|---|
| Scatola con coperchio | `box_with_lid(inner: [60mm, 40mm, 20mm]).base` | `box_with_lid(inner: [60, 40, 20]).base` | 17 → 14 | A1 |

**Nomi eliminati o ridotti ad alias: 0**.

Un solo builtin, già a livello di intento. Guadagnano solo le unità implicite: rifiuto proposto di una forma nuova.

### `std::fasteners`

Builtin: 4. Usati nel corpus: 2. Chiamate: 2. Argomenti espliciti per chiamata (mediana pesata delle mediane): 3.

Più costosi: `screw_hole` (1×, 15 token), `fastener` (1×, 4 token).

| Idioma | 1.x | 2.0 (proposta) | Token | Leva |
|---|---|---|---:|---|
| Foro per vite | `base - screw_hole("M3", depth: 3mm).move(by: [5mm, 5mm, 4mm])` | `base.hole(M3, at: [5, 5], depth: 3)` | 27 → 18 | O4 |

**Nomi eliminati o ridotti ad alias: 3**: `heat_insert_hole`, `nut_trap`, `screw_hole`.

Il foro diventa `.hole(...)` con opzioni (`head:`, `insert:`); `fastener` resta. La roadmap dice anche che i fissaggi non cambiano: la contraddizione si scioglie nella RFC di O4.

### `std::features`

Builtin: 19. Usati nel corpus: 7. Chiamate: 20. Argomenti espliciti per chiamata (mediana pesata delle mediane): 2.

Più costosi: `rounded_box` (6×, 98 token), `cut_at` (3×, 87 token), `pocket` (3×, 70 token), `standoff` (3×, 57 token).

| Idioma | 1.x | 2.0 (proposta) | Token | Leva |
|---|---|---|---:|---|
| Guscio aperto | `hollow(s, 2mm, open: "top")` | `s.shell(2, open: top)` | 11 → 10 | O2, O4 |
| Foro passante | `base - hole(d: 4mm, depth: 6mm).move(by: [0mm, 0mm, 5mm])` | `base.hole(d: 4)` | 30 → 8 | O4, O8 |

**Nomi eliminati o ridotti ad alias: 7**: `cap`, `counterbore`, `countersink`, `cut_at`, `drill`, `fill_hole`, `repair_mesh`.

Fori, tasche e asole diventano metodi di intento; `rounded_box`, `standoff`, `rib`, `bridge` restano.

### `std::geom2`

Builtin: 13. Usati nel corpus: 1. Chiamate: 2. Argomenti espliciti per chiamata (mediana pesata delle mediane): 3.5.

Più costosi: `text2d` (2×, 29 token).

| Idioma | 1.x | 2.0 (proposta) | Token | Leva |
|---|---|---|---:|---|
| Testo inciso | `base - extrude(text2d("A1", size: 8mm, align: "center"), h: 1.4mm).move(by: [0mm, 0mm, 3.2mm])` | `base.engrave("A1", on: top, depth: .8)` | 39 → 15 | O4, O8 |

**Nomi eliminati o ridotti ad alias: 0**.

Il guadagno viene da `engrave` sulla faccia (modulo `ops`). `text2d` resta.

### `std::measure`

Builtin: 10. Usati nel corpus: 5. Chiamate: 9. Argomenti espliciti per chiamata (mediana pesata delle mediane): 1.

Più costosi: `check_interferences` (2×, 26 token), `mass` (4×, 18 token), `no_overlap` (1×, 12 token), `component_count` (1×, 4 token).

| Idioma | 1.x | 2.0 (proposta) | Token | Leva |
|---|---|---|---:|---|
| Controllo interferenze | `check_interferences([s, base])` | `check_interferences([s, base])` | 8 → 8 | - |

**Nomi eliminati o ridotti ad alias: 0**.

Le misure non cambiano: rifiuto proposto di una forma breve.

### `std::ops`

Builtin: 111. Usati nel corpus: 70. Chiamate: 788. Argomenti espliciti per chiamata (mediana pesata delle mediane): 2.

Più costosi: `hull` (120×, 7908 token), `move` (105×, 3179 token), `paint` (136×, 3126 token), `union` (42×, 2519 token).

| Idioma | 1.x | 2.0 (proposta) | Token | Leva |
|---|---|---|---:|---|
| Posizione e colore | `sphere(r: 3mm).move(by: [14mm, -2.5mm, 16.5mm]).paint(color: hex("#8a6242"))` | `sphere(3).at(14, -2.5, 16.5).color(#8a6242)` | 34 → 21 | A1, A2, A3 |
| Fusione liscia | `field_to_solid(smooth_union(field_sphere(r: 5mm), field_sphere(r: 4mm).move(by: [6mm, 0mm, 0mm]), k: 3mm), cell: 0.5mm)` | `soft(3) { sphere(5) + sphere(4).at(6) }` | 47 → 20 | A5, A6, A7 |
| Volume da punti | `hull([[0mm, 0mm, 0mm], [9mm, 0mm, 0mm], [0mm, 9mm, 0mm], [0mm, 0mm, 9mm]])` | `hull([[0, 0, 0], [9, 0, 0], [0, 9, 0], [0, 0, 9]])` | 48 → 36 | A1 |

**Nomi eliminati o ridotti ad alias: 57**: `anchor`, `attach`, `blend`, `clip`, `crease`, `cut_plane`, `cutter`, `edges`, `emboss`, `engrave`, `faces`, `field_box`, `field_capsule`, `field_cone`, `field_cylinder`, `field_ellipsoid`, `field_sphere`, `field_torus`, `field_tube`, `frame`, `gradient`, `groove_along`, `hex`, `inflate`, `instances`, `look_at`, `mate_coaxial`, `mate_coplanar`, `material`, `paint`, `paint_by_normal`, `paint_cavity`, `paint_curvature`, `paint_decal`, `paint_noise`, `paint_where`, `paint_worley`, `panel_cut`, `path_pattern`, `pinch`, `pipe`, `place_on`, `rgb`, `rotate`, `rotate_about`, `rotate_to`, `scatter`, `shift`, `skin_path`, `smooth_difference`, `smooth_intersection`, `smooth_union`, `split`, `stamp`, `to_frame`, `trim`, `variable_fillet`.

È il modulo dove si concentra il costo. Qui stanno quasi tutti i nomi eliminati.

### `std::pattern`

Builtin: 7. Usati nel corpus: 3. Chiamate: 7. Argomenti espliciti per chiamata (mediana pesata delle mediane): 3.

Più costosi: `grid_pattern` (2×, 66 token), `linear_pattern` (3×, 65 token), `polar_pattern` (2×, 16 token).

| Idioma | 1.x | 2.0 (proposta) | Token | Leva |
|---|---|---|---:|---|
| Pattern polare | `polar_pattern(cylinder(h: 5mm, d: 3mm).move(by: [10mm, 0mm, 0mm]), 6)` | `cylinder(5, d: 3).at(10).repeat(6, around: z)` | 33 → 22 | O5 |
| Pattern a griglia | `grid_pattern(s, nx: 4, ny: 3, dx: 12mm, dy: 12mm)` | `s.repeat(4, 3, step: [12, 12])` | 22 → 16 | O5 |

**Nomi eliminati o ridotti ad alias: 7**: `grid_pattern`, `hex_pattern`, `linear_pattern`, `polar_pattern`, `scatter_surface`, `spherical_pattern`, `surface_pattern`.

Dieci nomi (in parte in `ops`) diventano `repeat`.

### `std::shapes`

Builtin: 18. Usati nel corpus: 11. Chiamate: 99. Argomenti espliciti per chiamata (mediana pesata delle mediane): 1.

Più costosi: `box` (43×, 603 token), `polygon` (8×, 469 token), `cylinder` (18×, 342 token), `path` (5×, 174 token).

| Idioma | 1.x | 2.0 (proposta) | Token | Leva |
|---|---|---|---:|---|
| Profilo tornito | `revolve(polygon([[0mm, 0mm], [8mm, 0mm], [8mm, 20mm], [0mm, 20mm]]))` | `body(z, cols: [w]) { 0: 16  20: 16 }` | 39 → 18 | M3, B1 |
| Parallelepipedo centrato | `box([10mm, 20mm, 5mm], align: "center")` | `box(10, 20, 5)` | 17 → 8 | A1, A9 |

**Nomi eliminati o ridotti ad alias: 0**.

Le primitive restano; cambiano default (D-25) e unità. I profili torniti passano a `body` (M3). `polygon` resta.

### `std::spatial`

Builtin: 9. Usati nel corpus: 0.

| Idioma | 1.x | 2.0 (proposta) | Token | Leva |
|---|---|---|---:|---|
| Spessore minimo | `expect min_wall(s) >= 1mm, "parete sottile";` | `expect min_wall(s) >= 1, "parete sottile";` | 12 → 11 | A1 |

**Nomi eliminati o ridotti ad alias: 0**.

Nessun uso nel corpus: non c'è base per una forma breve (D-28). Rifiuto proposto finché non compare.

### `std::tolerance`

Builtin: 6. Usati nel corpus: 0.

| Idioma | 1.x | 2.0 (proposta) | Token | Leva |
|---|---|---|---:|---|
| Gioco di accoppiamento | `cylinder(h: 5mm, d: 8mm + 2 * fit_gap("slide"))` | `cylinder(5, d: 8 + 2 * fit_gap("slide"))` | 19 → 15 | A1 |

**Nomi eliminati o ridotti ad alias: 0**.

Nessun uso nel corpus: non c'è base per una forma breve (D-28). Rifiuto proposto finché non compare.

Saldo: 244 builtin − 74 + 14 nuovi = **184**.

## A1, unità implicite (16 dicembre 2026)

Misura con `scripts/measure_baseline.py` su una copia del corpus passata da `sloth fmt --migrate` (i file del repo restano 1.x): mediana cookbook da 55 a 50 token lessicali, mediana esempi da 1035 a 918. Triangoli e chiusura delle mesh invariati.

## A2/A3, posizione e colore in breve (17 dicembre 2026)

Misurato (72 file di `examples/` e `docs/cookbook/`, copia passata da `sloth fmt --migrate`, binario dev della 1.97): token lessicali da 27.705 a 24.584 (−11,3%) con A1 e A2/A3 insieme; mediana esempi da 1.035 a 846, mediana cookbook da 55 a 50; nessun file peggiora. `check_equivalence.py`: 72 file identici (`ir_hash`, triangoli, volume, bbox, chiusura). Nella copia: 92 `.at(`, 130 `.color(`, 53 `#colore`, nessun `.move(by` né `.paint(` rimasto.

Non isolato: il contributo di A2/A3 senza A1 (la stima della RFC era circa −3%, non confermata). BPE e `measure_baseline.py` non eseguiti.

Test: `m2_us03_at_color` (12), `m2_us02_units` (13).

Limiti: `.at(p)` con `p` vettore vale come asse x (si scrive `.at(by: p)`); la migrazione converte solo liste letterali da tre elementi in forma a metodo e, se la verifica fallisce, lascia il testo di A1; i `let` e `param` chiamati `at` o `color` non sono considerati.

## A8, tabelle compatte (17 dicembre 2026)

Misurato (stesso metodo di A2/A3, binario dev della 1.97): da 24.584 a 23.536 token lessicali (−1.048, −4,3% rispetto a prima di A8); in totale con A1 e A2/A3 da 27.705 a 23.536 (−15,0%). Mediana esempi 1.035 → 846 (invariata da A8), mediana cookbook 55 → 48. 51 tabelle prodotte, nessun file peggiora, 72 file identici in `ir_hash`, triangoli, volume, bbox e chiusura.

La stima di partenza (circa 2.030 token) era un limite superiore: contava ogni vettore numerico, anche singolo o con nomi. Non misurati: BPE, `measure_baseline.py`.

Test: `m2_us05_tables` (10). Limiti: le celle sono solo numeri; la migrazione converte le liste con almeno due righe letterali di pari larghezza (almeno due valori) e senza commenti.

## Misura per dominio sul corpus e sui banchi migrati (17 dicembre 2026)

Misurato su un clone passato da `sloth fmt --migrate` (84 file: 72 del corpus, 9 banchi in `bench/`, 3 banchi ricostruiti dalla storia; nessuna migrazione fallita), con le funzioni di conteggio di `scripts/measure_baseline.py` e i campi di `check_equivalence.py`. Binario release senza LTO, Rust 1.97. Geometria: 0 differenze (`ir_hash`, triangoli, volume, bbox, chiusura). Parti del corpus chiuse 72 su 73, triangoli 1.325.421; restano aperte `MechStatue` e `GradedCore` (B-12), prima e dopo.

| Mediana | Lessicali 1.x → 2.0 | BPE 1.x → 2.0 | Obiettivo −40% lessicale |
|---|---|---|---|
| organico | 1.818,5 → 909 (−50,0%) | 2.501,5 → 2.081,5 (−16,8%) | raggiunto |
| meccanica | 184 → 122 (−33,7%) | 197 → 150 (−23,9%) | no |
| reticoli | 107 → 86 (−19,6%) | 129 → 108 (−16,3%) | no |
| testo | 350 → 287 (−18,0%) | 359 → 310 (−13,6%) | no |
| assiemi | 265 → 218 (−17,7%) | 279 → 235 (−15,8%) | no |
| pattern | 97 → 83 (−14,4%) | 107 → 95 (−11,2%) | no |
| esempi | 1.035 → 846 (−18,3%) | 1.140 → 982 (−13,9%) | no |
| cookbook | 55 → 48 (−12,7%) | 71 → 64 (−9,9%) | no |

Somma del corpus: 27.705 → 23.536 lessicali (−15,0%), 39.791 → 36.381 BPE (−8,6%). Nessun file o banco peggiora, in nessuna delle due metriche.

**La metrica lessicale sovrastima il guadagno sulle tabelle.** B-01: −56,8% lessicale ma −13,7% BPE; B-03: −60,3% e −15,4%. `rows` toglie punteggiatura, che il BPE già raggruppa. Il criterio di uscita usa i lessicali (BR-05), quindi l'organico risulta raggiunto anche se il costo per un modello scende molto meno.

## Stato al 18 dicembre 2026 (revisione, nessun codice toccato)

Verificato leggendo il repository (commit `9df09fa`): `docs/reference.md` elenca **245 builtin** (core 46, enclosure 1, fasteners 4, features 20, geom2 13, measure 10, ops 111, pattern 7, shapes 18, spatial 9, tolerance 6). Le schede di audit qui sopra e il saldo `244 − 74 + 14 = 184` sono del 16 dicembre e contano 244 (features 19): il builtin in più è `hole_at` (D-46). Se `hole_at` è tra i 14 nuovi il saldo resta 184, altrimenti sale a 185 e supera il limite di D-21: la regola di conteggio è in D-59 (proposta). Le tabelle non sono state rigenerate (`scripts/audit_std.py` non eseguito).

Da D-46 a D-56 sono implementate riscritture che non figurano nelle misure sopra: **le misure di token, triangoli, volume e chiusura sono ferme al 17 dicembre** (somma del corpus migrato 27.705 → 23.536 lessicali, −15,0%; BPE 39.791 → 36.381, −8,6%) e non sono state rieseguite. Il traguardo −40% per dominio non è raggiunto (solo l'organico, a −50,0% lessicale ma −16,8% BPE: vedi D-60).

Aggiornamento dello stesso giorno (codice): D-57 (crate `sloth-lower`, `frontend()` unico, modulo `gate`) e D-61 (correzione della conversione `Field` → `Solid`) sono eseguiti. Misurato con `sloth build` su tutti i 72 file di `examples/` e `docs/cookbook/`, prima e dopo: 60 identici per `ir_hash`, triangoli, volume e chiusura; 12 corretti (non compilavano su `9df09fa`); 0 peggiorati; parti chiuse 72 su 73; 1.325.421 triangoli. Questo è il corpus 1.x del commit; i banchi e il corpus migrato a 2.0 non sono stati rimisurati (token invariati: nessun idioma è cambiato).

Non verificato: `scripts/check_equivalence.py`, `scripts/measure_baseline.py`, Rust 1.100 (provato solo con 1.97). `clippy` 1.97 segnala 3 errori in `sloth-kernel/src/field.rs` (file non toccato).

## Prossimo passo

- Implementati nella sessione del 17 dicembre 2026: M0 US-03 (`sloth serve`), M1 US-02/BR-05 (`defect_center` in `ManifoldCheck` e scrittura atomica), M2 A9 (`.rot(x:, y:, z:)`), M2 O4 (`.hole(...)` / `hole_at`, D-46), M2 A5 (`soft(k) { }` / `hard { }`, D-48), M2 A6 (`Field -> Solid` implicito, D-49), M2 O6 (`center`/`over` impliciti nelle deformazioni, D-50), M2 A4 (`sym x { }`, D-51), M2 O2/O4 (selettori semantici `edges:`/`faces:` e `.shell(...)`, D-52), M2 O3 (`.on(a.top)`, D-53), M2 US-14 (`sloth docs --card`), M4 US-01/US-03 (`sloth inspect`), M4 US-05 (`sloth docs --grammar gbnf`), M2 A9/O1 (`box(x, y, z)` e rampe `taper`/`twist`, D-54), M2 O1/O4 (gradiente `.color([c1, c2])` e `.engrave`/`.emboss` con `on:`, D-55), M2 O1 (`.fillet([r0, r1], along: z)`, D-56), M6 US-07 (`GOVERNANCE.md` e template RFC). Le misure di token e geometria non sono state rieseguite dopo D-54…D-56: non verificato / da rimisurare.
- Da eseguire: suite completa (`cargo test --workspace`, `cargo clippy --workspace --all-targets`, `cargo fmt --check`, `scripts/measure_baseline.py`) e progettazione/implementazione di M3 (`body`, `sil`, `along`) e meshing adattivo.
- Ordine proposto dopo la suite: (1) rieseguire `measure_baseline.py` e `check_equivalence.py` su corpus e banchi migrati per fissare il nuovo punto di partenza; (2) decidere D-57…D-60; (3) M3 passo 1 (meshing adattivo) e `body`/`sil`/`along`, che è dove il resto del −40% può venire (gli esempi organici contano 1.818 token mediani, la meccanica 184).

## Schede di audit per modulo (run 2, dal registro)

Generate dai nomi di `sloth-builtins` il 2 gennaio 2027. La colonna «forma 2.0» indica la scrittura che il modulo ha già; le voci senza forma restano invariate.

### `std::core`

- Visibili (46): `abs`, `acos`, `angle_between`, `asin`, `atan`, `atan2`, `ceil`, `clamp`, `concat`, `cos`, `cross`, `cylindrical`, `distance`, `dot`, `enumerate`, `filter`, `flatten`, `floor`, `fold`, `len`, `lerp`, `linspace`, `map`, `max`, `min`, `norm`, `normalize`, `polar`, `pow`, `rand`, `range`, `reverse`, `round`, `round_to`, `section`, `sign`, `sin`, `slice`, `sort`, `sqrt`, `str`, `sum`, `tan`, `vec2`, `vec3`, `zip`
- Interni (0): nessuno
- Deprecati (0): nessuno
- Forma 2.0: `for` (D-47)

### `std::enclosure`

- Visibili (1): `box_with_lid`
- Interni (0): nessuno
- Deprecati (0): nessuno
- Forma 2.0: nessuna nuova forma in M2

### `std::fasteners`

- Visibili (1): `fastener`
- Interni (0): nessuno
- Deprecati (3): `heat_insert_hole`, `nut_trap`, `screw_hole`
- Forma 2.0: nessuna nuova forma in M2

### `std::features`

- Visibili (19): `bridge`, `cap`, `chamfer_box`, `counterbore`, `countersink`, `cut_at`, `drill`, `fill_hole`, `hole`, `hollow`, `minkowski`, `pocket`, `repair_mesh`, `rib`, `rounded_box`, `separate_components`, `slot`, `standoff`, `wrap`
- Interni (1): `hole_at`
- Deprecati (0): nessuno
- Forma 2.0: `.hole` (default, `corners`/`grid`/`ring`/`along`), `.pocket`, `.slot`

### `std::geom2`

- Visibili (13): `chamfer2d`, `fillet2d`, `hatch`, `minkowski2d`, `path_length`, `point_at`, `resample`, `split_path`, `svg_path`, `tangent_at`, `text2d`, `trim_path`, `voronoi2d`
- Interni (0): nessuno
- Deprecati (0): nessuno
- Forma 2.0: nessuna nuova forma in M2

### `std::measure`

- Visibili (10): `area`, `center_of_mass`, `check_interferences`, `component_count`, `contains`, `mass`, `min_distance`, `no_overlap`, `overlap_volume`, `volume`
- Interni (0): nessuno
- Deprecati (0): nessuno
- Forma 2.0: nessuna nuova forma in M2

### `std::ops`

- Visibili (105): `anchor`, `anchors`, `armature`, `attach`, `bbox`, `bend`, `blend`, `chamfer`, `clip`, `crease`, `curve_deform`, `cut_plane`, `cutter`, `displace`, `draft`, `edges`, `emboss`, `engrave`, `extrude`, `faces`, `ffd`, `field_box`, `field_capsule`, `field_cone`, `field_cylinder`, `field_ellipsoid`, `field_from_solid`, `field_noise`, `field_plane`, `field_skeleton`, `field_sphere`, `field_to_solid`, `field_torus`, `field_tube`, `field_worley`, `fillet`, `frame`, `groove_along`, `ground`, `grow`, `has_anchor`, `heightmap`, `hex`, `hull`, `inflate`, `intersection`, `lattice`, `loft`, `look_at`, `mate_coaxial`, `mate_coplanar`, `material`, `metaball`, `mirror`, `mix`, `move`, `offset`, `oklch`, `paint`, `paint_by_normal`, `paint_cavity`, `paint_curvature`, `paint_decal`, `paint_noise`, `paint_where`, `paint_worley`, `palette`, `panel_cut`, `patch`, `pinch`, `pipe`, `pose`, `project`, `refine`, `remesh`, `revolve`, `rgb`, `rotate`, `rotate_about`, `rotate_to`, `round2`, `scale`, `shear`, `shift`, `shrink`, `simplify`, `skin_path`, `smooth`, `smooth_difference`, `smooth_intersection`, `smooth_union`, `split`, `stamp`, `sweep`, `symmetric`, `taper`, `thicken`, `thread`, `to_frame`, `trim`, `twist`, `union`, `warp`, `wave`, `with_anchor`
- Interni (3): `gradient`, `place_on`, `variable_fillet`
- Deprecati (3): `instances`, `path_pattern`, `scatter`
- Forma 2.0: rampe (`tube`, `lattice(wall:)`), selettori, `.beside`/`.flush`/`.centered`, `.on`, `repeat`

### `std::pattern`

- Visibili (0): nessuno
- Interni (0): nessuno
- Deprecati (7): `grid_pattern`, `hex_pattern`, `linear_pattern`, `polar_pattern`, `scatter_surface`, `spherical_pattern`, `surface_pattern`
- Forma 2.0: nessuna nuova forma in M2

### `std::shapes`

- Visibili (18): `arc`, `box`, `capsule`, `circle`, `cylinder`, `ellipse`, `helix`, `mesh`, `ngon`, `offset_path`, `path`, `polygon`, `polyhedron`, `rect`, `slot2d`, `sphere`, `spline`, `torus`
- Interni (0): nessuno
- Deprecati (0): nessuno
- Forma 2.0: nessuna nuova forma in M2

### `std::spatial`

- Visibili (9): `balance_check`, `closest_point`, `distance_between`, `inertia_tensor`, `intersects`, `min_wall`, `project_path`, `ray_cast`, `section_area`
- Interni (0): nessuno
- Deprecati (0): nessuno
- Forma 2.0: nessuna nuova forma in M2

### `std::tolerance`

- Visibili (6): `fit_gap`, `hole_comp`, `in_tol`, `process_capability`, `target`, `tol`
- Interni (0): nessuno
- Deprecati (0): nessuno
- Forma 2.0: nessuna nuova forma in M2
