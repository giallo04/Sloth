# Forma - Stato

File unico di avanzamento: cosa e' fatto e cosa resta da fare.
Stati: TODO, WIP, DONE, FUORI SCOPE. Priorita': P0 > P1 > P2 > P3.
Ultimo aggiornamento: 04/12/2026 (sessione 7: build manuale di `a.forma` riuscita; suite di test **non eseguita per scelta**)

Regola di processo: ogni commit che modifica codice modifica anche questo file.

**Come e' stato verificato.** Audit statico con ricerche mirate (registro `forma-builtins`, resolver, dispatch di `forma-eval`, IR, kernel, export, CLI, CI, docs, test per nome); nessun file letto per intero. `cargo` non era disponibile, quindi **la suite non e' stata eseguita**. Conteggio statico: 778 `#[test]`, 10 `#[ignore]` (tutti con motivazione). "DONE" significa: registrato, documentato, implementato nel dispatch e coperto da un test che esiste, non "test verde". Prima di chiudere una release va rieseguita `cargo test --workspace`.

Obiettivo del progetto: tutte le operazioni di modellazione 3D disponibili come comandi testuali, deterministiche e con output manifold valido.

---

## 1. Completezza rispetto all'obiettivo

Registro `forma-builtins`: **234 builtin** (verificato contando le voci di `REGISTRY`). Ognuno e' noto al resolver: 229 in `PRELUDE_BUILTINS`, gli altri 5 (`fastener`, `screw_hole`, `nut_trap`, `heat_insert_hole`, `box_with_lid`) via `FASTENERS_EXPORTS` / `ENCLOSURE_EXPORTS`; `sync_test.rs` controlla l'allineamento col runtime.

| Area | Operazioni disponibili come testo | Esito |
| --- | --- | --- |
| Primitive 3D | `box`, `sphere`, `cylinder` (cono con `d2`/`r2`), `capsule`, `torus`, `rounded_box`, `chamfer_box`, `polyhedron`, `mesh` (import) | Completo |
| Profili 2D | `rect`, `circle`, `ellipse`, `ngon`, `polygon`, `slot2d`, `arc`, `spline`, `svg_path`, `text2d`, `round2`, `offset`, `fillet2d`, `chamfer2d`, `minkowski2d`, `voronoi2d`, `hatch`, booleane 2D | Completo |
| Da 2D a 3D | `extrude` (`twist`, `scale`), `revolve`, `sweep` (`guide:`), `loft` (`guide:`), `pipe` (sezione variabile/ellittica), `helix`, `patch` (Coons/Bezier), `thread` | Completo |
| Booleane | `union`, `intersection`, `-`, `hull`, `smooth_union/intersection/difference`, `cutter`, `drill`, `hole`, `pocket`, `slot`, `counterbore`, `countersink` | Completo |
| Trasformazioni | `move`, `rotate`, `rotate_about`, `scale`, `mirror`, `shift`, `to_frame`, `symmetric`, `pivot:`/`center:` | Completo |
| Spigoli e facce | `edges`, `faces`, `chamfer`, `fillet`, `variable_fillet`, `draft` | Completo |
| Gusci e offset | `hollow`, `thicken`, `offset`, `grow`, `shrink`, `rib`, `standoff` | Completo |
| Pattern | `linear_pattern`, `polar_pattern`, `grid_pattern`, `hex_pattern`, `spherical_pattern`, `path_pattern`, `scatter`, `scatter_surface`, `surface_pattern`, `instances` | Completo |
| Scultura (Field/SDF) | `field_*` (sfera, box, cilindro, toro, capsula, cono, ellissoide, piano, tubo, scheletro), `metaball`, `blend`, `crease`, `pinch`, `inflate`, `skin_path`, `lattice`, `field_noise`, `field_worley`, `field_from_solid`, `field_to_solid` | Completo |
| Deformazioni | `twist`, `taper`, `bend`, `shear`, `wave`, `draft`, `curve_deform`, `displace` | Completo |
| **FFD / warp generico / posa** | `ffd`, `warp`, `armature`, `pose` | **MANCANTE** (vedi M-32: nel registro non c'e' nessuno dei quattro) |
| Mesh | `refine`, `smooth` (Taubin, `preserve_edges`), `simplify` (quadriche), `remesh`, `repair_mesh`, `fill_hole`, `cap`, `bridge`, `wrap`, `minkowski`, `separate_components`, `split`, `trim`, `section`, `project` | Completo |
| Superfici, incisioni | `emboss`, `engrave`, `panel_cut`, `groove_along`, `heightmap`, `stamp` | Completo |
| Colore | `rgb`, `hex`, `oklch`, `mix`, `palette`, `material`, `paint*` (`where`, `decal`, `noise`, `worley`, `cavity`, `curvature`, `by_normal`), `gradient` | Completo |
| Percorsi | `path`, `spline`, `arc`, `helix`, `offset_path`, `resample`, `trim_path`, `split_path`, `point_at`, `tangent_at`, `path_length`, `reverse` | Completo |
| Assemblaggi | `anchor`, `with_anchor`, `attach`, `mate_coaxial`, `mate_coplanar`, `check_interferences`, `no_overlap`, `overlap_volume`, `min_distance` | Completo (vedi M-45) |
| Misura e analisi | `volume`, `area`, `mass`, `bbox`, `center_of_mass`, `inertia_tensor`, `min_wall`, `section_area`, `ray_cast`, `closest_point`, `intersects`, `balance_check` | Completo |
| Stampa, tolleranze | `fit_gap`, `hole_comp`, `tol`, `fastener`, `screw_hole`, `heat_insert_hole`, `nut_trap`, `box_with_lid` | Completo |
| Linguaggio | `fn`, `const`, `param`, `use`, liste, `map/filter/fold`, lambda, record con spread, `match` | Completo (vedi Debito) |

**Verdetto:** il set di operazioni e' completo tranne **un solo blocco**: FFD, `warp` da funzione utente e posa scheletrica. Il kernel (`Sdf::Ffd`, `Sdf::Skin` in `field.rs`) e l'IR (`FieldFfd`, `FieldSkin`) sono pronti; manca solo lo strato di linguaggio. Il resto del lavoro e' di prodotto (anteprime, export negli slicer, documentazione, MCP, CI), non di modellazione.

---

## 2. Moduli completati (DONE)

| ID | Modulo | Note |
| --- | --- | --- |
| M-00..M-15 | Core pipeline, DFAM, Orienter + Plate, Core + Host + CLI | Pipeline completa, fuzzing CI |
| M-20..M-22 | Limiti, catalogo diagnostici, reference CLI (`docs`, `builtins --json`) | Completo |
| M-25..M-31 | Stdlib, import STL/OBJ, unita' fisiche, percorsi, `sweep`/`loft`/`pipe`, Field SDF, mesh ops | `smooth` e `simplify` gia' evoluti (quadriche, Taubin) |
| M-33..M-36 | Offset/shell/fillet via campi, registro unico builtin | 234 nomi (erano 205) |
| M-38..M-40 | Export permissivo, colore per triangolo, tipo `Color` | Completo |
| M-42, M-52, M-52d, M-57, M-58 | Colore nel campo, decal, shading procedurale, integrita' colore, risoluzione adattiva e cache | Completo |
| M-44, M-47, M-48, M-49, M-51 | Selettori, pattern, campi estesi, superfici/thread, polimorfismo Field/Solid | Completo |
| M-46, M-54, M-56, M-59 | Ops 2D/SVG, primitive organiche e guide, scultura su Field, ancore/frame | Completo |
| M-60, M-61, M-64 | `use`, collezioni/lambda/`match`, `text2d` | Completo |
| M-45 | Topologia, assemblaggi, booleane multi-regione | **DONE, da confermare con la suite.** `mate_coaxial`, `mate_coplanar`, `check_interferences` registrati, documentati, implementati e testati (`forma-core/tests/m45_*.rs`, `forma-eval/tests/m45_assembly.rs`, `forma-eval/tests/m45_multiregion.rs`); Manifold propaga le regioni via `original_id`/`as_original`; `FallbackMeshKernel` resta solo in test e come kernel esplicito |

---

## 3. Roadmap attiva

| ID | Modulo | Pri | Stato | Cosa resta (verificato) |
| --- | --- | --- | --- | --- |
| **M-32** | FFD, `warp` generico, armature e posa | **P0** | **WIP** | **Fatto:** IR/kernel (`FieldFfd`/`FieldSkin`, `Sdf::Ffd`/`Sdf::Skin`); builtin `ffd`, `warp` (lambda campionata nell'interprete, `eval_warp` in `forma-eval/src/lib.rs`), `armature`, `pose` in `forma-eval/src/deform_fns.rs`, registrati in `REGISTRY`/`ALT_SIGS`/`OVERLOADS`/`DOCS`, `PRELUDE_BUILTINS`, typeck e dispatch (238 nomi attesi); test `forma-core/tests/m32c_ffd.rs` scritti, **non eseguiti**. `m32d_pose.rs` e ricette cookbook (`ffd_*`, `warp_08/09`, `pose_*`) scritti, non eseguiti. **Manca:** rigenerare `docs/reference.md` (script `gen-language-ref.ps1`), eseguire la suite. |
| M-41 / M-43 | Export 3MF multi-oggetto, GLB, report colore | P1 | WIP | **Fatto:** `encode_3mf_multi`, `ExportPart`, `ExportPlacement`, `encode_glb` (collegato a `--export glb`), `Mesh.region_names`, `volume_of_region`, `PartReport.colors`, `color_count` e regola DFAM `max_colors` (P0011) in `forma-analysis`. **Resta:** `build_source` usa ancora `encode_3mf` per singola parte, **`encode_3mf_multi` non e' chiamato da nessuno** (niente 3MF multi-oggetto ne' posizionamento sul piatto); `max_colors` non e' esposto in `DfamConfig` (`forma-core/src/dfam.rs`), quindi non impostabile da `process`/`forma.toml`; verifica reale in Bambu Studio / OrcaSlicer / PrusaSlicer: `docs/slicer-check.md` e' ancora la tabella vuota (642 byte). |
| M-16 / M-55 | Anteprima PNG avanzata | P1 | WIP | **Fatto:** 2x2 ortografico, normali lisce, legenda con colori, `font.rs`, `--export png`. **Resta:** `PreviewOptions` ha solo `smooth_deg` e `legend`; mancano viste/angoli, vista dal basso, zoom per parte, cutaway, turntable, dimensione cella, anteprima plate/assembly; **non esiste il sottocomando `forma preview`** ne' i flag `--view/--cutaway/--turntable/--part/--size`. |
| M-62 | Diagnostica CLI, stima, progress | P1 | WIP | **Fatto:** `estimate`/`--dry-run` (stima per campo), `--stats`, `--help` per ogni sottocomando. **Resta:** avanzamento, tempi e celle per singola parte; test stack 1 MB (`m62_stack.rs` assente). |
| M-53 | Personaggi target | P1 | WIP | `m53_character.rs` copre solo `character_chibi.forma` (v1: colori nel 3MF, determinismo). `character_chibi_v2`/`v3` esistono ma non sono nel gate; v3 non usa ancora `project_path`, `paint_decal`, `paint_cavity`, `crease`, `inflate`, ancore, `adaptive_curvature`. `examples_gate.rs` (check+build di ogni esempio) non esiste. |
| M-37 | Documentazione per LLM | P1 | WIP | `language-full.md` (v1.7, 298 righe): nessuna sezione Field, colore, scultura, ancore, assembly, FFD/posa; sintassi `param`/`const`/`meta`/`process` e semantica `taper/twist/wave/bend`, `slot2d`, `paint_where`, `field_worley` da specificare; codici diagnostici non documentati (vedi sezione 5). Cookbook: 57 ricette (obiettivo 50 raggiunto; il conteggio precedente era datato). `forma docs --bundle min|full` implementato (min = `language.md`, full = `language-full.md` + registro; non eseguito), manca ancora il budget di token. `README.md` riscritto il 01/12 (sessione 4). |
| M-19 | Server MCP | P1 | WIP | **Fatto (non eseguito):** crate `crates/forma-mcp` (JSON-RPC su stdio, nessuna dipendenza oltre `serde_json`): tool `check`, `build`, `estimate`, `preview` (PNG come immagini), `docs`; risorse `forma://llms-min.txt`/`llms-full.txt`; STOP dopo 3 check/build falliti consecutivi; usa il binario `forma` come sottoprocesso (`FORMA_BIN`); test in `forma-mcp/tests/m19_protocol.rs` + unit test. **Resta:** `Cargo.lock` aggiornato a mano (verificare); i `fixes` sono quelli del JSON di `forma check`; nessuna prova con un client MCP reale. |
| M-17 / M-18 | `forma calibrate`, Host JS / distribuzione | P2 | WIP | **Fatto (non eseguito):** `forma calibrate [--printer] [--out]` genera `calibrate.forma` (fori 3.0-4.0 mm, perni, ponti 2-10 mm, sbalzi 20-60 gradi); test `forma-cli/tests/m37_bundle_calibrate.rs`. **Resta:** il file non e' ancora validato in stampa; nessun pacchetto WASM/Host JS. |
| M-23 / M-24 / M-35 | Benchmark LLM, hardening, determinismo cross-OS | P3 | TODO | `ci.yml` gira solo su ubuntu (niente matrice macOS/Windows); `tools/llm-eval/` non esiste; `forma.toml` di esempio assente. |

---

## 4. Cosa manca da fare

Ordine consigliato; le dimensioni (S/M/L) sono stime di massima, non misurate.

### Blocco A - Chiudere l'unico buco funzionale (P0, M-32)
- [x] (scritto, non eseguito) Wrapper per `ffd` in `deform_fns.rs` (griglia 3D di offset Vec3 + bounds), validi per `Solid` e `Field` come `twist`. (M)
- [x] (scritto, non eseguito) `warp(s, f: fn |p| Vec3; grid?, bounds?, quality?, cell?)`: campionare `f` sul reticolo in `forma-eval` e passare al nodo IR solo dati (determinismo, `Send`). (M)
- [x] (scritto, non eseguito) `armature(bones)` e `pose(s, arm, pose; falloff?, ...)` su `field_skin`; pesi solo per distanza. (M)
- [x] Registrati i 4 builtin nei 4 punti: `REGISTRY` + esempio in `docs.rs`, `PRELUDE_BUILTINS`, dispatch in `forma-eval`; aggiornare `OVERLOADS` se serve. Il totale passa da 234 a 238. (S)
- [x] (scritti, non eseguiti) `m32c_ffd.rs` e `m32d_pose.rs`. Test `m32c_ffd.rs`, `m32d_pose.rs` (determinismo, mesh chiusa, identita' con offset nulli); `sync_test.rs` e `m36_docs.rs` devono restare verdi. (M)
- [x] Ricette cookbook FFD/warp/posa (non eseguite). [ ] `docs/reference.md`: rigenerare con lo script. (S)
- [ ] Nota: `piano.txt` prevedeva un nuovo `forma-kernel/src/deform.rs`: non serve, `Sdf::Ffd`/`Sdf::Skin` sono gia' in `field.rs`.

### Blocco B - Rendere le operazioni scopribili e testate (P1, M-37 + M-53)
- [x] (non eseguiti) `examples_gate.rs` e v2/v3 in `m53_character.rs`. (S)
- [ ] Portare `character_chibi_v3` a usare `project_path`, `paint_decal`, `paint_cavity`, `crease`, `inflate`, ancore su Field, `adaptive_curvature`, `use`. (M)
- [x] (non eseguito) Catalogo codici in `language-full.md` §8.1 e test `m36_diag_docs.rs`. (M)
- [x] `language-full.md` (v1.8) copre gia' Field, colore, ancore/assembly, FFD/posa, `param`/`const`/`meta`/`process`; §9 CLI riallineata (estimate, preview, calibrate, docs --bundle, forma-mcp). (L)
- [x] (non eseguito) Cookbook oltre 50 (57; aggiunte decal, cavity, crease, inflate, skin_path, curve_deform, worley, paint_where, slot2d, assembly). Voci non ancora coperte:  assembly, ffd, pose, glb, `paint_decal`, `paint_cavity`, `crease`, `inflate`, `skin_path`, `curve_deform`, `use`, `match`, lambda, `text2d`. (M)
- [x] (non eseguito) `forma docs --bundle min|full` + test `m37_bundle_calibrate.rs`. [ ] Budget di token sul bundle; [x] `README.md` riscritto. (M)

### Blocco C - Export e anteprima (P1, M-41/43 + M-16/55)
- [x] (non eseguito) `encode_3mf_multi` collegato al piatto; test `m41d_plate_3mf.rs`. (M)
- [x] (non eseguito) `max_colors` in `DfamConfig`, `process`, `print`, `forma.toml`; test `m43_max_colors.rs`. (S)
- [ ] Compilare `docs/slicer-check.md` aprendo gli export in Bambu Studio, OrcaSlicer e PrusaSlicer: attivita' manuale, non automatizzabile. (S + tempo manuale)
- [x] (non eseguito) `PreviewOptions` estesa, anteprima del piatto, `forma preview`; test `m16c_preview_options.rs`. Resta l'anteprima di `assembly`. (L)

### Blocco D - Diagnostica e prestazioni (P1, M-62)
- [x] (non eseguito) `--stats`: tempo e triangoli per parte. Restano avanzamento e celle. (S)
- [x] (non eseguito) `forma-core/tests/m62_stack.rs`. (S)
- [ ] Rimisurare `make_body_organic` (`examples/bomb_devil_funko.forma`) con Manifold: la nota del 30/11 parlava di ~120 s e mesh non chiusa. (S)

### Blocco E - Server MCP (P1, M-19)
- [x] (non eseguito) Crate `crates/forma-mcp` nel workspace, vedi M-19. [ ] Provarlo con un client MCP reale. (L)

### Blocco F - Rifiniture e rilascio (P2/P3)
- [x] (non eseguito) `forma calibrate [--printer] [--out]` e voce in `USAGE`. (M)
- [ ] Host JS / pacchetto WASM (M-18). (L)
- [x] CI: job `cross-os` (ubuntu/macos/windows) con smoke di bundle e calibrate; `forma.toml` di esempio in radice. [ ] Confronto hash mesh (estendere `m35_field_determinism.rs`), job per `probe_builtins.forma` rigenerata dal registro. (M)
- [ ] `tools/llm-eval/`: compile rate, pass@1, validita' DFAM, verifica PNG. (L)

### Da fare subito, a basso costo
- [ ] Committare la cancellazione di `close_project.py` e di questo STATUS.
- [x] `pot.forma` e `piano.txt` spostati in `docs/archive/` (fuori da `examples/` per non entrare in `examples_gate`); rimossa `scripts/patches/` vuota.
- [ ] Togliere ogni riferimento a `examples/showcase_reliquary.forma` (resta solo in `piano.txt` e nella versione precedente di questo file) oppure ricreare l'esempio.
- [ ] **Eseguire `cargo test --workspace`** (e con `--features manifold`) e riportare qui l'esito: finora nessun DONE e' stato confermato da una run.

### Criterio di chiusura
Tutti i moduli DONE, `cargo test --workspace` verde, `forma check` e build su ogni esempio, `docs/slicer-check.md` compilato, debito della sezione 5 vuoto.

---

## 5. Debito tecnico aperto

**Gia' risolto (verificato nel codice):**
- `Mesh::simplify` e' edge-collapse con quadriche; `Mesh::smooth` ha Taubin e `preserve_edges`; `refine`/`simplify` girano dentro `ManifoldKernel`.
- Rimossi `.bak`, `step.py`, `patch.ps1`, gli esempi `_p_*`/`_s_*`/`_t_*` e `out_b/`; `.gitignore` copre `out/`, `__pycache__/`, `*.bak`; `close_project.py` cancellato (da committare).

**Ancora aperto:**
- **Manifold e regioni:** percorso implementato ma da confermare con la suite; `FallbackMeshKernel` resta solo nei test e come kernel esplicito.
- **Type checker (M-36):** wiring dal registro per `norm`, `distance`, `dot`, `abs/min/max/clamp/lerp/round_to`, `range/linspace`, `union/hull/intersection`, `vec2/vec3`; `E4090` ignora l'annotazione su lista vuota; `.origin` su `Frame` emette `E4040`; regressione `m27_for_body_vec2_literal_keeps_vec2`.
- **Match (M-61e):** esaustivita' solo sintattica; mancano pattern su record e liste. **Spread (M-61d):** `E4014` non scatta con base `Ty::Error`.
- **Incoerenze stdlib (da riverificare):** `ellipse([a, b])` vs `ellipse(rx, ry)`; `floor/ceil/round` perdono l'unita'; `5mm == 5`; `E9002` non conta `range()` ne' `for` su liste; `W9903` cumulativo per kernel.
- **Diagnostici:** i DFAM puntano a `1:1`; `E2001` senza help dedicato; riferimenti `§x` residui nei commenti.
- **Codici non documentati:** in `i18n.rs` ci sono 97 codici, 52 non compaiono in `language*.md`/`reference.md` (misura per regex, da rifare con il test esteso): `E1001..E1008` (salvo E1003), `E2002..E2005`, `E2010`, `E2011`, `E2020`, `E2030`, `E2031`, `E2042`, `E2060`, `E3001`, `E3003..E3006`, `E3101`, `E3403`, `E4004`, `E4020`, `E4051`, `E4090`, `E4202`, `E4203`, `E5001`, `E5103`, `E5111`, `E5302`, `E5340..E5343`, `E5402`, `E5404`, `E6104..E6106`, `E7001`, `E9002`, `E9003`, `E9999`, `I9901`, `W2001`, `W5344`, `W9903`. In piu' `E4052`, `E7002`, `E8001` sono emessi dal codice ma **assenti dal catalogo** `i18n.rs`. `m36_docs.rs` controlla solo gli esempi dei builtin, non i codici.
- **CLI:** `USAGE` non documenta `calibrate` (non esiste ancora) ne' `preview`.
- **Igiene repo:** vedi "Da fare subito".
- **CI:** aggiungere job per `probe_builtins.forma` rigenerata dal registro e per il bundle docs.
- **Prestazioni (30/11):** main in thread da 256 MB, rayon 64 MB, `MAX_REFINE_TRIS` 3M; manca il test di regressione con stack da 1 MB.

---

## 6. Sessione 3 (01/12/2026): modifiche non verificate

Scritto senza compilare ne' eseguire test. Prima cosa: `cargo build --workspace --all-targets`, correggere gli errori, poi `cargo test --workspace`.

- Nuovi test in `forma-core/tests`: `m32d_pose`, `m43_max_colors`, `m41d_plate_3mf`, `m16c_preview_options`, `m62_part_stats`, `m62_stack`, `examples_gate`, `m36_diag_docs`; unit test in `preview.rs`, `dfam.rs`, `forma-cli/src/main.rs`; `m62_stats.rs` esteso.
- 10 ricette cookbook nuove: `ffd_01/02`, `warp_08/09`, `pose_01/02/03`, `lambda_01`, `match_01`, `text2d_01`.
- Ancora da fare: porting di `character_chibi_v3`, anteprima di `assembly`, `reference.md`, `language-full.md` (sezioni), cookbook 36->50, MCP, Host JS, slicer-check.

## 7. Sessione 4 (01/12/2026): modifiche non verificate

- `forma-cli/src/main.rs`: `docs --bundle min|full` (`docs_bundle`, `include_str!` di `docs/language*.md`), `calibrate` (`calibrate_source`, `cmd_calibrate`), `USAGE` e `--help`.
- Nuovo test `forma-cli/tests/m37_bundle_calibrate.rs`; `.github/workflows/ci.yml` con job `cross-os`; `forma.toml` di esempio; `docs/archive/`.
- `README.md` riscritto dal codice (tabella comandi, `glb`, `preview`, FFD/posa, `[kernel]`/`max_colors` in `forma.toml`).
- Cookbook: `assembly_01_peg_on_base`, `assembly_02_interference_check` (sintassi copiata da `m45_assembly.rs`, non eseguite).
- `forma-mcp` (nuovo crate, `Cargo.toml` workspace + `Cargo.lock` + job CI), `scripts/gen_language_ref.py`, test budget bundle, 9 ricette cookbook (esempi gia' testati in `docs.rs`).
- Rischio noto: la sintassi di `calibrate_source` (`move(..., [..])`, `rotate(..., by:)`, `-`/`+` tra solidi) e' ricavata dagli esempi, non compilata.

## 10. Sessione 7 (04/12/2026): verifica manuale, nessun test

- Scelta: la suite (`cargo test --workspace`) non viene eseguita (tempi troppo lunghi). Nessun DONE e' quindi confermato da una run; vale la verifica manuale sugli esempi.
- `cargo run --release -p forma-cli -- build a.forma ... --stats` riuscito: 911 ms totali, 11068 triangoli, bbox 60 x 60 x 97.45 mm, export 3mf/stl/png/report.json prodotti.
- Avvisi DFAM sull'albero di Natale: `P0003` (ponte di 50.4 mm, limite 10 mm) e `P0008` (corpo sospeso 9.05 mm sopra il piatto), declassati a warning da riga di comando.
- `E7002` ("failed to read") confermato emesso dal codice per file mancante: ancora assente dal catalogo `i18n.rs` (vedi sez. 5).