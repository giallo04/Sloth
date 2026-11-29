# Forma - Stato

File unico di avanzamento: cosa e' fatto e cosa resta da fare.
Stati: TODO, WIP, DONE, FUORI SCOPE. Priorita': P0 > P1 > P2 > P3.
Ultimo aggiornamento: 29/11/2026 (roadmap consolidata e definitiva: tutti i moduli completati consolidati in DONE; integrazione completa delle capacita' CAD parametrico + Blender/ZBrush nei moduli M-32..M-64).

Regola di processo: ogni commit che modifica codice modifica anche questo file (stato dei moduli, debito, esperimenti).

---

## Moduli Completati (DONE)

| ID | Modulo | Note chiave |
| --- | --- | --- |
| M-00..M-11 | Core Pipeline (WASM, Lexer, Parser, Resolver, Typeck, IR, Manifold, Eval, Profili, Features, STL) | Pipeline base completa, fuzzing CI attivo |
| M-13..M-15 | DFAM, Orienter + Plate, Core + Host + CLI | Completo |
| M-20..M-22 | Limiti/Isolamento, Catalogo Diagnostici (`help` en/it, `every_registered_code_is_emitted_somewhere`), Reference CLI (`forma docs`/`builtins --json`) | Completo (resta integrazione CI per bundle docs) |
| M-25..M-31 | Stdlib runtime, Import STL/OBJ, Unita' fisiche Vec2/3, Curve/Percorsi, `sweep`/`loft`/`pipe`, Layer Field SDF, Mesh ops (`refine`/`smooth`/`simplify`/`remesh`) | Completo (vedi debito BSP per mesh ops) |
| M-33..M-36 | Offset/Shell/Fillet 3D via campi, Limiti BSP documentati, Esempi organici, Registro unico `forma-builtins` (156 nomi) | Completo (vedi rifiniture typeck in Debito) |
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
| M-57 | Integrita' del colore e proiezione SDF | P0 | DONE | M-52 | 1. **Audit colore su tutti i nodi Field**: test sistematico che applica `scale`, `rotate`, `symmetric`, `linear_pattern`, `taper`, `twist`, `wave`, `bend`, `shear`, `field_from_solid` a un campo dipinto verificando che le regioni sopravvivano (fix di eventuali perdite nei nodi trasformazione/warp). 2. **Proiezione vertici su superficie (SDF gradient step)**: nel marching tetrahedra, proiettare i vertici sullo zero-set (`p - f(p) * normalize(grad(f, p))`) per ridurre i gradini della griglia e preservare dettagli sottili (denti, spigoli). |
| M-58 | Risoluzione adattiva, curvatura e cache | P1 | TODO | M-57 | 1. **Risoluzione adattiva per regione e curvatura**: `field_to_solid(f, detail: [{ region:, cell: }, ...], adaptive_curvature: bool)` per infittire automaticamente o per zona i triangoli su spigoli, denti, punte e dettagli fini, diradando sulle superfici piatte. 2. **Cache dei sotto-campi**: memoizzazione deterministica per `ir_hash` di sotto-alberi `Field` valutati. |
| M-52d | Confini di colore adattivi e `paint_decal` | P1 | DONE | M-57 | 1. **Profondita' adattiva**: affinare `split_by_region` fino a tolleranza geometrica per ridurre la scaletta sui confini di colore. 2. **`paint_decal(target, shape2, frame, color:, depth:)`**: proiezione di una `Shape2` lungo un `Frame` sulla superficie di un `Field` o `Solid` (iridi, pupille, sopracciglia, loghi, dettagli a filo). |
| M-42 | Colore avanzato e shading procedurale | P1 | DONE | M-52d | 1. **Maschere geometriche**: `paint_where(solid, region, color:)` (box, campo o cono di normali), `gradient(target, from:, to:, axis:|p0:, p1:)`, `paint_by_normal(target, dir:, angle:, color:)`. 2. **Ambient Occlusion / Curvature Mask (`paint_cavity` / `paint_curvature`)**: colorazione automatica delle cavita' (pieghe dei vestiti, denti, fessure) e degli spigoli esposti (edge wear). 3. **Texture procedurali nel colore (`paint_noise` / `paint_worley`)**: mappatura deterministica di rumore/celle su Oklab per pelle, pietra, legno, ruggine e tessuti. |

### Fase 2: Scultura Organica, Curve Avanzate e Modificatori (P1)

| ID | Modulo | Pri | Stato | Dipende da | Descrizione e Criteri di Accettazione |
| --- | --- | --- | --- | --- | --- |
| M-54 | Primitive organiche, tubi a sezione variabile e guide rails | P1 | WIP | M-48 | Fatti: `field_ellipsoid`, `field_cone`, `pipe(r_end:)`. Restano: 1. `quality:` e percorsi chiusi su `pipe(r_end:)`. 2. **Tubo a sezione ellittica o variabile** (`field_tube` / `pipe` con `rx:, ry:` o lista di profili/raggi per punto) per pinne, ciocche piatte, sciarpe, muscoli e tentacoli. 3. **`sweep` e `loft` con guide rails** (curve guida laterali) e **`variable_fillet(s, edges:, r_start:, r_end:)`** lungo lo spigolo. |
| M-56 | Scultura su Field, Skin Modifier e Curve Deform | P1 | WIP | M-51 | Fatti: `field_tube`, `path_pattern`, `scatter` volumetrico. Restano: 1. **`symmetric` reale su `Field`**: unione `min(f(p), f(mirror(p)))` oltre alla modalita' semispazio (`keep_side:`). 2. **Taglio planare (`clip` / `cut_plane`)**: taglio netto sopra/sotto un piano usabile dentro `move`/`rotate`/`scale` senza errori di bound. 3. **Scultura stile ZBrush/Blender su Field**: `grow`, `shrink`, `polar_pattern`, **`crease` / `pinch`** (pieghe nette lungo curve o maschere per palpebre, vestiti, muscoli) e **`inflate(field, mask, amount)`** (rigonfiamenti localizzati). 4. **Skin Modifier (`skin_path` / `field_skeleton`)**: generazione di mesh/campi organici continui a giunzioni fuse partendo da un grafo/scheletro di linee con raggi ai nodi (mani, rami, creature, tralicci). 5. **Deformazione lungo curva (`curve_deform(target, path, axis:)`)**: piegare e far scorrere un intero oggetto o gruppo lungo una `Path3` (colonne vertebrali, cerniere, cingoli, cinture). 6. **Operazioni sui percorsi**: `resample`, `reverse`, `trim` / `split_path`, `point_at(path, t)`, `tangent_at(path, t)`, `path_length(path)`, **metaball** da lista di punti/sfere. |
| M-59 | Ancore, Frame e Query su Field | P1 | TODO | M-50 | 1. **Ancore su `Field`**: `anchor`, `with_anchor`, `attach` sui campi (attacco preciso di occhi, denti, arti, accessori prima del meshing). 2. **`rotate` e `scale` con `pivot:`/`center:`** su `Field` e `Solid`. 3. **`instances(target, frames)`**: istanziazione su lista di `Frame` (da `sample_surface` o `point_at`) per capelli, squame, spine, rivetti. 4. **`path_pattern` controllabile**: vettore `up:` esplicito, passo per lunghezza d'arco, `scale_range:` e `jitter:` deterministici (`seed:`). |
| M-49 | Superfici, timbri micro-superficiali, panel lines e filettature | P1 | TODO | M-31, M-48 | 1. **`patch`**: superfici Coons / Bezier / loft multi-guida per capelli, vestiti, scocche. 2. **Rilievi e timbri (`stamp` / `heightmap`)**: `heightmap` da PNG (planare/cilindrica) e **`stamp(target, heightmap, frame, depth:, tiling:)`** (proiezione triplanare o tramite `Frame` su superfici curve per squame, pori della pelle, zigrinature *knurling*, cuciture). 3. **Panel lines (`panel_cut` / `groove_along`)**: incisione di linee di giunzione nette lungo una curva o un piano su scocche/mecha con smusso automatico sui bordi. 4. **`emboss` / `engrave`** su superfici curve e piane, **`thread`** (filettature parametriche ISO/custom). |

### Fase 3: Topologia, Proiezione Geodetica, Deformazioni e Assemblaggi (P1 / P2)

| ID | Modulo | Pri | Stato | Dipende da | Descrizione e Criteri di Accettazione |
| --- | --- | --- | --- | --- | --- |
| M-50 | Interrogazione spaziale, proiezione curve e fisica | P1 | TODO | M-30 | Esporre nel linguaggio (via `forma-spatial`): 1. **Query geometriche**: `bbox(target)`, `closest_point(target, p)`, `distance_between(a, b)`, `intersects(a, b)`, `ray_cast(target, origin, dir)`, `section_area(solid, z)`, `min_wall(solid)`. 2. **Proiezione geodetica (`project_path(target, path2, frame)`)**: proiettare una `Path2`/`Shape2` su un `Solid` o `Field` ottenendo una `Path3` aderente alla superficie curva (per cuciture, vene, binari, solchi). 3. **Analisi fisica**: `inertia_tensor(solid)` e `balance_check(solid, support_plane:)` (verifica equilibrio statico per statuine/personaggi). |
| M-47 | Pattern superficiali, tassellazioni e scatter | P2 | TODO | M-50, M-59 | `surface_pattern`, `scatter_surface(target, count, seed:, align_normal:, min_dist:)` (Poisson-disk su superficie con restituzione di punti o `Frame`), `grid_pattern`, **`hex_pattern`** e **simmetrie diedrali/sferiche** (`spherical_pattern`). |
| M-45 | Topologia Mesh, Booleane Multi-Regione e Assemblaggi | P2 | WIP | M-39, M-44 | Fatti: `split`, `section`, `hollow(open:)`, `mirror(offset:)`. Restano: 1. **Booleane multi-regione in Manifold**: importare `Mesh.regions` nei run/originalID di Manifold per evitare la caduta nel BSP (`E9900`) nell'unione tra solidi meccanici e corpi organici colorati. 2. **Operazioni topologiche Blender-style**: `bridge(solid, face_a, face_b)` (collegare aperture/facce con superficie continua), `fill_hole(solid)` / `cap`, `separate_components(solid) -> List<Solid>` (separare corpi disgiunti dopo `scatter` o `split`), `repair_mesh(solid)` per STL/OBJ esterni non manifold. 3. **Ancore e 3D utils**: aggiornare ancore in `split`, verificare `mirror` con determinante negativo, `minkowski` e `wrap` 3D. 4. **Vincoli di assemblaggio (`assembly`)**: accoppiamento relativo (`mate_coaxial`, `mate_coplanar`) e controllo collisioni **`check_interferences(assembly, tolerance:)`**. |
| M-46 | Operazioni 2D avanzate e SVG | P2 | TODO | M-03, M-36 | `fillet2d`, `chamfer2d`, `minkowski2d`, `voronoi2d`, `hatch`, import/parsing di **percorsi SVG** (`svg_path("M ...")`). |
| M-32 | Deformazioni volumetriche (FFD) e Rigging / Posa Scheletrica | P2 | WIP | M-30, M-59 | Fatti: `twist`, `taper`, `bend`, `shear`, `wave`, `draft` (con `center:`). Restano: 1. **FFD (Free-Form Deformation)** su griglia di punti di controllo 3D (stile Lattice Modifier di Blender) e **`warp` generico** tramite funzione/campo vettoriale utente. 2. **Armature / Bone Deform (`skin_deform` / `pose`)**: gerarchia di `Frame`/ossa con pesi automatici (heat/distance weights) per mettere in posa personaggi modellati in T-pose/A-pose senza ricostruire gli arti. |

### Fase 4: Ergonomia del Linguaggio ed Espressivita' (P1 / P2)

| ID | Modulo | Pri | Stato | Dipende da | Descrizione e Criteri di Accettazione |
| --- | --- | --- | --- | --- | --- |
| M-60 | Modularita' e import utente (`use`) | P1 | TODO | M-04, M-08 | Supporto a `use "percorso/file.forma"` (con risoluzione relativa, rilevamento cicli e caching) per condividere palette, rig/ancore, helper anatomici e librerie di parti tra file. |
| M-61 | Collezioni, record, pattern matching e trigonometria | P2 | TODO | M-05, M-08 | 1. **Funzioni su liste**: `map`, `filter`, `fold`, `zip`, `enumerate`, `sort`, `concat`, `flatten`, `min(list)`, `max(list)`. 2. **Record**: sintassi di aggiornamento/spread (`{ ..base, r: 5mm }`) e costrutto `match` su valori/stringhe/enum. 3. **Trigonometria e helper polari**: allineare `sin`/`cos`/`tan` (unita' angolari esplicite), aggiungere `atan2`, `polar(r, angle)` e `cylindrical(r, angle, z)`. |
| M-64 | Testo vettoriale e incisioni (ex M-12) | P2 | TODO | M-46, M-49 | Rendering deterministico di font vettoriali/Hershey/TTF-subset in `Shape2` (`text2d(str, size:, font:)`) per etichette, numeri di serie, incisioni (`engrave`) e calibrazione (`M-17`). |

### Fase 5: Strumenti, Diagnostica, Export Multi-Formato e Chiusura Release (P1 / P2 / P3)

| ID | Modulo | Pri | Stato | Dipende da | Descrizione e Criteri di Accettazione |
| --- | --- | --- | --- | --- | --- |
| M-62 | CLI Diagnostics, Stima e Progress | P1 | TODO | M-15, M-58 | 1. **`forma estimate` / `--dry-run`**: stima rapida di bbox, numero di celle e triangoli previsti prima del meshing per prevenire `E5330`. 2. **Output di progresso e `--stats`**: avanzamento per fase/parte e breakdown di tempi e celle/triangoli. |
| M-16 / M-55 | Anteprima PNG avanzata | P1 | WIP | M-43 | Fatti: render ortografico 2x2, normali lisce (`M-55a`), legenda colori base (`M-55b`). Restano: **testo nella legenda** (font bitmap con nome/hex/id), **viste configurabili** (angoli arbitrari, vista dal basso, zoom per singola parte, **sezione cutaway**, **turntable** multi-frame), **anteprima di plate e assembly**, dimensione cella/risoluzione configurabile. |
| M-41 / M-43 | Export 3MF Multi-Oggetto, GLTF/GLB, Slicer check e Report Colore | P1 | WIP | M-45 | Fatti: encoder 3MF/OBJ/PLY (`M-41a..c3`). Restano: 1. **3MF multi-regione e multi-oggetto** (preservare i materiali nell'assemblaggio plate ed esportare parti separabili sullo stesso piatto slicer). 2. **Export GLTF/GLB** con colori per regione e materiali PBR per visualizzatori 3D/web. 3. Esportazione esplicita del **nome del materiale** (`material(name:)`). 4. **Verifica reale in slicer** (Bambu Studio / OrcaSlicer / PrusaSlicer). 5. **M-43**: regola DFAM `max_colors` e report `area`/`volume` per colore in `report.json`. |
| M-53 | Personaggi target (`examples/character_*.forma`) | P1 | WIP | M-54..M-60 | Fatti: `character_chibi.forma` (v1) e `character_chibi_v2.forma`. Prossimo: `character_chibi_v3.forma` che sfrutta proiezione SDF, cella adattiva, `paint_decal`, `paint_cavity`, `crease`/`inflate`, ancore su Field, tubo ellittico, `project_path` e `use` per raggiungere qualita' da produzione; test automatico nel gate. |
| M-37 | Documentazione completa per LLM | P1 | WIP | M-60, M-61 | 1. Allineare `language-full.md`: aggiungere `E5103` in tabella diagnostici; documentare sintassi di `param`, `const`, `meta`, `process`; specificare semantica esatta di `taper`/`twist`/`wave`/`bend` (`axis`/`along`/`over`), `slot2d` (orientamento), `paint_where` (segno regione) e `field_worley`. 2. Completare cookbook (30-50 ricette testate in CI). 3. Generare bundle `llms-min.txt` e `llms-full.txt` in CI con budget token. 4. Riscrivere `README.md` dal codice. |
| M-19 | Server MCP | P1 | TODO | M-16, M-37, M-62 | Strumenti `check`, `build`, `estimate`, `preview`, `docs`; risorse = bundle `llms-*.txt`; ciclo automatico errore -> `fixes`. |
| M-17 / M-18 | Calibrate e Host JS / Distribuzione | P2 | TODO | M-15, M-64 | `forma calibrate` (test tolleranze stampante) e pacchettizzazione WASM/Host JS. |
| M-23 / M-24 / M-35 | Valutazione LLM, Hardening e Cross-OS | P3 | TODO | Tutti | Benchmark LLM (compile rate, pass@1, validita' DFAM, verifica visiva PNG), test Determinismo cross-OS (Linux/macOS/Windows), hardening release. |

---

## Debito Tecnico Aperto
- **BSP Fallback vs Manifold**: il kernel BSP di fallback lascia boundary edge su mesh dense con facce quasi coplanari (`E9900` su `Pinion`, `Base`, `Pull`, `control_box_kit` con `--kernel fallback`). Il percorso supportato e' `--kernel auto` (Manifold); va risolto il passaggio multi-regione in Manifold (vedi M-45) per non ricadere nel BSP quando si combinano solidi e campi colorati.
- **Mesh ops su Manifold (`M-31`)**: `refine`, `smooth` e `simplify` ripiegano sul BSP con `--kernel auto` (danno errore con `--kernel manifold`); inoltre `simplify` usa clustering su griglia allineata all'origine anziche' edge-collapse con quadriche e `smooth` non preserva gli spigoli vivi.
- **Type checker (`M-36`)**: completare il wiring guidato dal registro per `norm`, `distance`, `dot`, `abs/min/max/clamp/lerp/round_to`, `range/linspace`, `union/hull/intersection`, `vec2/vec3`; `E4090` su lista vuota ignora l'annotazione di tipo (`let e: List<Length> = [];`); `.origin` su `Frame` emette `E4040`; regressione `m27_for_body_vec2_literal_keeps_vec2`.
- **Incoerenze minori stdlib**: `ellipse([a, b])` usa dimensioni totali mentre `ellipse(rx, ry)` usa raggi; `floor/ceil/round` perdono l'unita' fisica; `5mm == 5` e' vero a runtime ma `E4001` nel typeck; `E9002` (`max_loop_iterations`) conta solo `a..b` e non `range()` o `for` su liste; `W9903` (`dropped_components`) e' cumulativo per kernel invece che per singola parte.
- **Diagnostici e pulizia sorgente**: i diagnostici DFAM puntano tutti a `1:1` invece che alla riga della `part`; `E2001` su parola chiave usata come identificatore necessita di `help` dedicato; rimuovere mojibake nei commenti di `sync_test.rs`, `probe_builtins.rs`, `value.rs`, `mesh.rs` e riferimenti obsoleti `§x`; eliminare `test.forma` non tracciato in root.
- **Lint clippy 1.100 su codice committato**: `crates/forma-eval/src/path_fns.rs:801` (`neg_cmp_op_on_partial_ord` in `scatter`) e `crates/forma-export/src/preview.rs:526` (`(64 / 8)` mai maggiore di `16`, `absurd_extreme_comparisons`); da correggere in un commit a parte.
- **CI**: attivare il job `manifold` su GitHub Actions, verificare `[limits]` di `forma.toml` e aggiungere job per `probe_builtins.forma` rigenerata dal registro.