# Forma - Stato

File unico di avanzamento: cosa e' fatto e cosa resta da fare.
Stati: TODO, WIP, DONE, FUORI SCOPE. Priorita': P0 > P1 > P2 > P3.
Ultimo aggiornamento: 01/12/2026 (applicato close_project.py: 3MF multi-oggetto, GLB, report colore, max_colors P0011, font legenda; suite completa da rieseguire)

Regola di processo: ogni commit che modifica codice modifica anche questo file (stato dei moduli, debito, esperimenti).

---

## Moduli Completati (DONE)

| ID | Modulo | Note chiave |
| --- | --- | --- |
| M-00..M-11 | Core Pipeline (WASM, Lexer, Parser, Resolver, Typeck, IR, Manifold, Eval, Profili, Features, STL) | Pipeline base completa, fuzzing CI attivo |
| M-13..M-15 | DFAM, Orienter + Plate, Core + Host + CLI | Completo |
| M-20..M-22 | Limiti/Isolamento, Catalogo Diagnostici (`help` en/it, `every_registered_code_is_emitted_somewhere`), Reference CLI (`forma docs`/`builtins --json`) | Completo (resta integrazione CI per bundle docs) |
| M-25..M-31 | Stdlib runtime, Import STL/OBJ, Unita' fisiche Vec2/3, Curve/Percorsi, `sweep`/`loft`/`pipe`, Layer Field SDF, Mesh ops (`refine`/`smooth`/`simplify`/`remesh`) | Completo (vedi debito BSP per mesh ops) |
| M-33..M-36 | Offset/Shell/Fillet 3D via campi, Limiti BSP documentati, Esempi organici, Registro unico `forma-builtins` (205 nomi al 30/11/2026) | Completo (vedi rifiniture typeck in Debito) |
| M-38..M-40 | Export permissivo (`--lenient`, `--allow-open-mesh`), Spike colore per triangolo (`Mesh.regions`), Tipo `Color` (`rgb`, `hex`, `oklch`, `mix`, `palette`, `paint`, `material`) | Completo |
| M-44 | Selettori (`edges`, `faces`), `chamfer`, `fillet(edges:/faces:)`, `draft` | Completo |
| M-48 | Campi estesi (`field_box/cylinder/torus/capsule/plane`, booleane lisce, TPMS `gyroid`/`schwarz-p`/`diamond`, `field_noise`/`field_worley`, `lattice` graduato) | Completo |
| M-51 | Spazi nomi separati (`fn` vs variabili) e polimorfismo `Field`/`Solid` (`move`, `rotate`, `scale`, `union`, `intersection`, `+`, `-`, `twist`, `taper`, `bend`, `shear`, `wave`, `linear_pattern`, `symmetric`) | Completo (vedi `symmetric` reale su Field in M-56) |
| M-52 | Colore nel dominio del campo: `paint(Field, Color)`, regione per foglia dominante nel meshing, `paint_where(Field, region, color:)` | Completo (rifinitura confini in M-52d) |

---

## Roadmap Attiva (TODO / WIP)

Obiettivo architetturale: esprimere in codice la potenza espressiva e il livello di dettaglio di un ambiente di modellazione 3D completo (scultura organica, modificatori non distruttivi, superfici NURBS/Coons, topologia mesh, shading procedurale, rigging/posa e CAD parametrico), mantenendo determinismo e validita' manifold.

### Fase 1: Qualita' Superficiale, Colore e Shading Procedurale (P0 / P1)

| ID | Modulo | Pri | Stato | Dipende da | Descrizione e Criteri di Accettazione |
| --- | --- | --- | --- | --- | --- |
| M-57 | Integrita' del colore e proiezione SDF (test `m57_color_survival.rs`; `field_from_solid` ora conserva le regioni via `Sdf::PaintedMesh`) | P0 | DONE | M-52 | 1. **Audit colore su tutti i nodi Field**: test sistematico che applica `scale`, `rotate`, `symmetric`, `linear_pattern`, `taper`, `twist`, `wave`, `bend`, `shear`, `field_from_solid` a un campo dipinto verificando che le regioni sopravvivano (fix di eventuali perdite nei nodi trasformazione/warp). 2. **Proiezione vertici su superficie (SDF gradient step)**: nel marching tetrahedra, proiettare i vertici sullo zero-set (`p - f(p) * normalize(grad(f, p))`) per ridurre i gradini della griglia e preservare dettagli sottili (denti, spigoli). |
| M-58 | Risoluzione adattiva, curvatura e cache | P1 | DONE | M-57 | 1. **Risoluzione adattiva per regione e curvatura**: `field_to_solid(f, detail: [{ region:, cell: }, ...], adaptive_curvature: bool)` per infittire automaticamente o per zona i triangoli su spigoli, denti, punte e dettagli fini, diradando sulle superfici piatte. 2. **Cache dei sotto-campi**: memoizzazione deterministica per `ir_hash` di sotto-alberi `Field` valutati. |
| M-52d | Confini di colore adattivi e `paint_decal` | P1 | DONE | M-57 | 1. **Profondita' adattiva**: affinare `split_by_region` fino a tolleranza geometrica per ridurre la scaletta sui confini di colore. 2. **`paint_decal(target, shape2, frame, color:, depth:)`**: proiezione di una `Shape2` lungo un `Frame` sulla superficie di un `Field` o `Solid` (iridi, pupille, sopracciglia, loghi, dettagli a filo). |
| M-42 | Colore avanzato e shading procedurale | P1 | DONE | M-52d | 1. **Maschere geometriche**: `paint_where(solid, region, color:)` (box, campo o cono di normali), `gradient(target, from:, to:, axis:|p0:, p1:)`, `paint_by_normal(target, dir:, angle:, color:)`. 2. **Ambient Occlusion / Curvature Mask (`paint_cavity` / `paint_curvature`)**: colorazione automatica delle cavita' (pieghe dei vestiti, denti, fessure) e degli spigoli esposti (edge wear). 3. **Texture procedurali nel colore (`paint_noise` / `paint_worley`)**: mappatura deterministica di rumore/celle su Oklab per pelle, pietra, legno, ruggine e tessuti. |

### Fase 2: Scultura Organica, Curve Avanzate e Modificatori (P1)

| ID | Modulo | Pri | Stato | Dipende da | Descrizione e Criteri di Accettazione |
| --- | --- | --- | --- | --- | --- |
| M-54 | Primitive organiche, tubi a sezione variabile e guide rails | P1 | DONE | M-48 | Fatti: `field_ellipsoid`, `field_cone`, `pipe(r_end:)`, `quality:` e percorsi chiusi su `pipe(r_end:)`, sezione ellittica (`rx`, `ry`, `rx_end`, `ry_end`) su `pipe` e `field_tube`. Fatto anche: `sweep(guide:)` e `loft(guide:)` (test `m54d_guides.rs`). Fatto anche: `variable_fillet(s, r_start, r_end, from:, to:, axis:, edges:)` (test `m54e_variable_fillet.rs`, apertura morfologica a raggio variabile: erosione, rimeshing, dilatazione via `FVarOffset`). |
| M-56 | Scultura su Field, Skin Modifier e Curve Deform | P1 | DONE | M-51 | `field_tube`, `path_pattern`, `scatter`, `symmetric(keep_side:)`, `clip`/`cut_plane`, `grow`/`shrink`/`polar_pattern` su Field, `crease`/`pinch`, `inflate`, `skin_path`, `field_skeleton`, `curve_deform`, `metaball`, `path_length`, `point_at`, `tangent_at`, `reverse`, `resample`, `trim_path`, `split_path`. |
| M-59 | Ancore, Frame e Query su Field | P1 | DONE | M-50, M-56 | `anchor`/`with_anchor`/`attach` su `Field`, `rotate`/`scale` con `pivot:`/`center:` su `Field` e `Solid`, `instances(target, frames, k:)`, `path_pattern` controllabile (`step:`, `up:`, `scale_range:`, `jitter:`, `seed:`). |
| M-49 | Superfici, timbri micro-superficiali, panel lines e filettature | P1 | DONE | M-31, M-48 | `patch` (Coons 4-curve e Bezier su griglia, spessorato manifold), `thread` (filettatura parametrica ISO/custom esterna/interna con `lead_in`), `panel_cut`/`groove_along` (incisione con smusso `bevel:` lungo `Path3`), `emboss`/`engrave` (rilievo/incisione di `Shape2` tramite `Frame`), `heightmap` e `stamp` (da PNG/PGM o matrice 2D con `tiling:` e `invert:`). |

### Fase 3: Topologia, Proiezione Geodetica, Deformazioni e Assemblaggi (P1 / P2)

| ID | Modulo | Pri | Stato | Dipende da | Descrizione e Criteri di Accettazione |
| --- | --- | --- | --- | --- | --- |
| M-47 | Pattern superficiali, tassellazioni e scatter | P2 | DONE | M-50, M-59 | `grid_pattern`, `hex_pattern` (Solid/Field), `spherical_pattern` (Fibonacci sphere su Solid/Field), `scatter_surface(target, count, seed:, align_normal:, min_dist:) -> List<Frame>` (Poisson-disk su superficie), `surface_pattern(target, item, count, ...)`. |
| M-45 | Topologia Mesh, Booleane Multi-Regione e Assemblaggi | P2 | WIP | M-39, M-44 | Fatti: `split`, `section`, `hollow(open:)`, `mirror(offset:)`, `separate_components`, `fill_hole`/`cap`, `repair_mesh`, `bridge`, `wrap`, `minkowski`. Restano: 1. **Booleane multi-regione in Manifold**: importare `Mesh.regions` nei run/originalID di Manifold per evitare la caduta nel BSP (`E9900`). 2. **Ancore in `split`** e **vincoli di assemblaggio (`assembly`)**: `mate_coaxial`, `mate_coplanar`, `check_interferences(assembly, tolerance:)`. |
| M-46 | Operazioni 2D avanzate e SVG | P2 | DONE | M-03, M-36 | `fillet2d`, `chamfer2d`, `minkowski2d`, `voronoi2d`, `hatch`, `svg_path("M ...")` (piu' `polygon(path2)`). |
| M-32 | Deformazioni volumetriche (FFD) e Rigging / Posa Scheletrica | P2 | WIP | M-30, M-59 | Fatti: `twist`, `taper`, `bend`, `shear`, `wave`, `draft` (con `center:`). Restano: 1. **FFD (Free-Form Deformation)** su griglia di punti di controllo 3D (stile Lattice Modifier di Blender) e **`warp` generico** tramite funzione/campo vettoriale utente. 2. **Armature / Bone Deform (`skin_deform` / `pose`)**: gerarchia di `Frame`/ossa con pesi automatici (heat/distance weights) per mettere in posa personaggi modellati in T-pose/A-pose senza ricostruire gli arti. |

### Fase 4: Ergonomia del Linguaggio ed Espressivita' (P1 / P2)

| ID | Modulo | Pri | Stato | Dipende da | Descrizione e Criteri di Accettazione |
| --- | --- | --- | --- | --- | --- |
| M-60 | Modularita' e import utente (`use`) | P1 | DONE | M-04, M-08 | Supporto a `use "percorso/file.forma"` (con risoluzione relativa, rilevamento cicli e caching) per condividere palette, rig/ancore, helper anatomici e librerie di parti tra file. Fatto come include piatto: librerie con soli `fn`/`const`/`use`, percorsi relativi al file importante, cicli (`E3411`), file mancanti (`E3410`), elementi non ammessi (`E3412`); un file e' incluso una sola volta. Non supportati sui file: `as`, lista, `::*` (`E3413`). |
| M-61 | Collezioni, record, pattern matching e trigonometria | P2 | DONE | M-05, M-08 | **Fatti (M-61a, test `m61a_lists.rs`)**: `concat`, `flatten`, `zip`, `enumerate`, `sort(desc:)`, `min(list)`, `max(list)`, `polar`, `cylindrical`; `sin`/`cos`/`tan`/`atan2` con unita' angolari erano gia' a posto. **Nota**: i letterali `[a, b]` / `[a, b, c]` numerici sono `Vec2`/`Vec3`; le funzioni su liste li accettano come sequenze, e `flatten` li espande. **Fatti (M-61b, test `m61b_hof.rs`)**: `map`, `filter`, `fold`; la funzione si passa per nome stringa (`map(xs, "f")`), come builtin o (se il resolver lo consente) come identificatore nudo; nessuna lambda, `filter` richiede un predicato `Bool`; gestiti nell'evaluator (`eval_hof`), stub in `stdlib.rs`. **Fatti (M-61c, test `m61c_lambda.rs`)**: lambda anonime `|x| expr`, `|x: T, y| { ... }`, `|| expr` (`ExprKind::Lambda`, token `Pipe`; ritorno inferito, tipo opaco `Ty::Error` nel typeck, snapshot dello stato locale in `UserFn.captured`); il `|` singolo non e' piu' un errore lessicale (resta errore come operatore binario); il resolver accetta come callee una variabile che contiene una funzione (`let f = |x| x * 2; f(3)`). **Fatti (M-61d, test `m61d_record_spread.rs`)**: spread dei record `{ ..base }` e `{ ..base, k: v }` (`ExprKind::RecordUpdate`, spread solo come primo elemento, i campi espliciti vincono, la base non viene modificata; base non-record: `E4014` nel typeck e a runtime). **Fatti (M-61e, test `m61e_match.rs`)**: `match scrut { pat => expr, ... }` (`Kw::Match`, token `FatArrow`, `ExprKind::Match`, `MatchArm`, `PatternKind::{Wild, Bind, Lit}`). Pattern: letterali (Int, Num, quantita', Str, Bool, anche negativi), `_`, nome che lega il valore, alternative `p1 | p2` (senza binding), guardia `if`. Un corpo che inizia con `{` e' un blocco (un record richiede le parentesi). `match` non e' piu' parola riservata. Match non esaustivo: `E4015` nel typeck (serve un braccio `_`/nome senza guardia, oppure `true` e `false`); `E4010` a runtime resta come rete. Non esistono enum nel linguaggio, quindi niente pattern su enum. Descrizione originale: 1. **Funzioni su liste**: `map`, `filter`, `fold`, `zip`, `enumerate`, `sort`, `concat`, `flatten`, `min(list)`, `max(list)`. 2. **Record**: sintassi di aggiornamento/spread (`{ ..base, r: 5mm }`) e costrutto `match` su valori/stringhe/enum. 3. **Trigonometria e helper polari**: allineare `sin`/`cos`/`tan` (unita' angolari esplicite), aggiungere `atan2`, `polar(r, angle)` e `cylindrical(r, angle, z)`. |
| M-64 | Testo vettoriale e incisioni (ex M-12) | P2 | DONE | M-46, M-49 | Rendering deterministico di font vettoriale stroke in `Shape2` (`text2d(text, size:, stroke:, spacing:, align:)`) per `extrude`, `emboss` ed `engrave`. |

### Fase 5: Strumenti, Diagnostica, Export Multi-Formato e Chiusura Release (P1 / P2 / P3)

| ID | Modulo | Pri | Stato | Dipende da | Descrizione e Criteri di Accettazione |
| --- | --- | --- | --- | --- | --- |
| M-62 | CLI Diagnostics, Stima e Progress | P1 | WIP | M-15, M-58 | 1. **`forma estimate` / `build --dry-run`**: FATTO (test `m62_estimate.rs`; bbox, celle e triangoli stimati per ogni `field_to_solid` senza meshing, sovrastima ~1.3x, segnala i campi oltre `max_cells` che darebbero `E5330`). 2. **Output di progresso e `--stats`**: FATTO `--stats` (tempi per fase, passi, picco triangoli e bbox per parte su stderr). Restano: avanzamento per parte, tempi per singola parte, celle per parte. |
| M-16 / M-55 | Anteprima PNG avanzata | P1 | WIP | M-43 | Fatti: render ortografico 2x2, normali lisce (`M-55a`), legenda colori base (`M-55b`). Restano: **testo nella legenda** (font bitmap con nome/hex/id), **viste configurabili** (angoli arbitrari, vista dal basso, zoom per singola parte, **sezione cutaway**, **turntable** multi-frame), **anteprima di plate e assembly**, dimensione cella/risoluzione configurabile. |
| M-41 / M-43 | Export 3MF Multi-Oggetto, GLTF/GLB, Slicer check e Report Colore | P1 | WIP | M-45 | Fatti: encoder 3MF/OBJ/PLY (`M-41a..c3`). Restano: 1. **3MF multi-regione e multi-oggetto** (preservare i materiali nell'assemblaggio plate ed esportare parti separabili sullo stesso piatto slicer). 2. **Export GLTF/GLB** con colori per regione e materiali PBR per visualizzatori 3D/web. 3. Esportazione esplicita del **nome del materiale** (`material(name:)`). 4. **Verifica reale in slicer** (Bambu Studio / OrcaSlicer / PrusaSlicer). 5. **M-43**: regola DFAM `max_colors` e report `area`/`volume` per colore in `report.json`. |
| M-53 | Personaggi target (`examples/character_*.forma`) | P1 | WIP | M-54..M-60 | Fatti: `character_chibi.forma` (v1) e `character_chibi_v2.forma`. `character_chibi_v3.forma` (M-53d) e' presente in `examples/`; resta da verificarne ed estenderne l'uso di proiezione SDF, cella adattiva, `paint_decal`, `paint_cavity`, `crease`/`inflate`, ancore su Field, tubo ellittico, `project_path` e `use` per raggiungere qualita' da produzione; test automatico nel gate. |
| M-37 | Documentazione completa per LLM | P1 | WIP | M-60, M-61 | 1. Allineare `language-full.md`: aggiungere `E5103` in tabella diagnostici; documentare sintassi di `param`, `const`, `meta`, `process`; specificare semantica esatta di `taper`/`twist`/`wave`/`bend` (`axis`/`along`/`over`), `slot2d` (orientamento), `paint_where` (segno regione) e `field_worley`. 2. Completare cookbook (30-50 ricette testate in CI). 3. Generare bundle `llms-min.txt` e `llms-full.txt` in CI con budget token. 4. Riscrivere `README.md` dal codice. |
| M-19 | Server MCP | P1 | TODO | M-16, M-37, M-62 | Strumenti `check`, `build`, `estimate`, `preview`, `docs`; risorse = bundle `llms-*.txt`; ciclo automatico errore -> `fixes`. |
| M-17 / M-18 | Calibrate e Host JS / Distribuzione | P2 | TODO | M-15, M-64 | `forma calibrate` (test tolleranze stampante) e pacchettizzazione WASM/Host JS. |
| M-23 / M-24 / M-35 | Valutazione LLM, Hardening e Cross-OS | P3 | TODO | Tutti | Benchmark LLM (compile rate, pass@1, validita' DFAM, verifica visiva PNG), test Determinismo cross-OS (Linux/macOS/Windows), hardening release. |

---

## Debito Tecnico Aperto
- **BSP Fallback vs Manifold**: il kernel BSP di fallback lascia boundary edge su mesh dense con facce quasi coplanari (`E9900` su `Pinion`, `Base`, `Pull`, `control_box_kit` con `--kernel fallback`). Il percorso supportato e' `--kernel auto` (Manifold); va risolto il passaggio multi-regione in Manifold (vedi M-45) per non ricadere nel BSP quando si combinano solidi e campi colorati.
- **Mesh ops su Manifold (`M-31`)**: `refine`, `smooth` e `simplify` ripiegano sul BSP con `--kernel auto` (danno errore con `--kernel manifold`); inoltre `simplify` usa clustering su griglia allineata all'origine anziche' edge-collapse con quadriche e `smooth` non preserva gli spigoli vivi.
- **Type checker (`M-36`)**: completare il wiring guidato dal registro per `norm`, `distance`, `dot`, `abs/min/max/clamp/lerp/round_to`, `range/linspace`, `union/hull/intersection`, `vec2/vec3`; `E4090` su lista vuota ignora l'annotazione di tipo (`let e: List<Length> = [];`); `.origin` su `Frame` emette `E4040`; regressione `m27_for_body_vec2_literal_keeps_vec2`.
- **Match (`M-61e`)**: l'esaustivita' e' solo sintattica (nessuna analisi sui letterali, es. due `Bool` con guardia). Mancano pattern su record/liste.
- **Spread record (`M-61d`)**: `E4014` non scatta se il tipo della base e' opaco (`Ty::Error`); resta il controllo a runtime.
- **Incoerenze minori stdlib**: `ellipse([a, b])` usa dimensioni totali mentre `ellipse(rx, ry)` usa raggi; `floor/ceil/round` perdono l'unita' fisica; `5mm == 5` e' vero a runtime ma `E4001` nel typeck; `E9002` (`max_loop_iterations`) conta solo `a..b` e non `range()` o `for` su liste; `W9903` (`dropped_components`) e' cumulativo per kernel invece che per singola parte.
- **Diagnostici e pulizia sorgente**: i diagnostici DFAM puntano tutti a `1:1` invece che alla riga della `part`; `E2001` su parola chiave usata come identificatore necessita di `help` dedicato; riferimenti `§x` alla specifica ancora presenti nei commenti di `forma-analysis`, `forma-cli`, `forma-core`, `forma-diag` (mojibake risolto).
- **Allineamento codici diagnostici**: 49 codici emessi dai sorgenti (`forma-diag/src/i18n.rs`) non compaiono in nessun file di `docs/`; da documentare in `language-full.md` (M-37). Ogni codice citato nei docs risulta emesso dal codice (`E5330` incluso: lo emette `forma-eval/src/stdlib.rs`).
- **CLI**: `USAGE` non documenta `calibrate` (non ancora implementato).
- **Documentazione `language-full.md`**: nessuna sezione dedicata a Field (`field_*`, booleane lisce, TPMS), colore (`paint*`, `gradient`), scultura (`crease`, `inflate`, `skin_path`, `curve_deform`) e ancore su Field; i bundle `llms-min.txt` / `llms-full.txt` non esistono ancora (M-37).
- **M-53**: `character_chibi_v2/v3.forma` passano `forma check`, ma solo v1 e' coperto da un test (`m53_character.rs`); v3 non usa ancora `project_path`, `paint_decal`, `paint_cavity`, `crease`, `inflate`, ancore, `adaptive_curvature` / `detail`.
- **Esempio vetrina**: `examples/showcase_reliquary.forma` ricorretto con le firme reali di `builtins --json` (TPMS via `lattice`); da verificare con `forma check`/build e aggiungere al gate di test.
- **CI**: il job `manifold` e' gia' attivo in `ci.yml`; restano da verificare i `[limits]` di `forma.toml` (file di progetto opzionale, non presente nel repo) e da aggiungere il job per `probe_builtins.forma` rigenerata dal registro.

- **Stack, perf meshing e UI (30/11/2026)**: main esegue in un thread da 256 MB e il pool rayon ha 64 MB; rom_ir_cached ha limite di profondita' 4096 e stacker; griglia SDF e efine_mesh_adaptive sono parallele (normali per vertice, punti medi in parallelo, risultato identico); tetto MAX_REFINE_TRIS = 3M; orma build mostra avanzamento animato in un processo figlio (--no-ui, --timeout SEC, FORMA_UI_CHILD). Aperto: make_body_organic impiega 120 s con 1 fallback BSP e mesh non chiusa (M-45); test di regressione con stack da 1 MB da scrivere.

## Registro close_project.py

- M-41/M-43: `encode_3mf_multi`, `encode_glb`, `--export glb`, `PartReport.colors`, DFAM `max_colors` (P0011), `docs/slicer-check.md` da compilare. Pesi heat per `pose`: FUORI SCOPE.
