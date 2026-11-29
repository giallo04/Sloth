# Forma - Stato

File unico di avanzamento: cosa e' fatto e cosa resta da fare.
Stati: TODO, WIP, DONE, FUORI SCOPE. Priorita': P0 > P1 > P2 > P3.
Ultimo aggiornamento: 29/11/2026 (M-51c1: `twist`/`taper`/`bend`/`shear`/`wave` smistano per tipo (`Solid` o `Field`), rimossi `f_twist`/`f_taper`/`f_bend`/`f_shear`/`f_wave`, registro a 161 nomi, test `m51c_*`, casi `param_effects` `(field)`; gate non eseguito in questa fase; M-51b: nomi di builtin usabili come variabili, test `m51b_*`; M-51a: `rotate`/`scale` su `Field` (nodi `FRotate`/`FScale`, test `m51_field_*`); docs: `language.md` ridotta, nuovi `language-full.md` e `reference.md`; piano verso il personaggio a colori e decisioni su nomi e famiglie `field_*`/`f_*` (M-51..M-53, M3.7); ripiego BSP di `auto` per `refine`/`smooth`/`simplify`, test M-31b corretti; M-36e, M-36f, M-31a2, M-21 chiuso; selezione vuota di edges/chamfer/faces = errore chiaro; M-32 `twist`/`taper`/`bend`, M-44e `draft`; fix: `refine` mancava nel resolver e nel typeck, la ricetta `refine_01` falliva con `E3002`). Gate verde il 29/11 (fmt, clippy, `cargo test --workspace --no-fail-fast`). Il gate dichiarato verde nei commit M-31a2..M-31b non lo era: con il kernel `auto`, `refine`/`smooth`/`simplify` davano `E6105` (il kernel Manifold non aveva un ramo per questi nodi e l'errore diceva `unknown`) e facevano fallire `cookbook`, `m31a_*`, `m31b_*` e `param_effects`. Ora il kernel Manifold le esegue col BSP e reimporta il risultato (con `--kernel manifold` danno ancora errore, ora col nome dell'operazione). Correzioni ai test: `m31b` usa la modalita' permissiva per il pezzo smussato (perde la faccia sul piano di stampa: `P0002`/`P0006`) e un cubo spostato dentro una cella per l'errore di `simplify` (la griglia e' allineata all'origine); `param_effects` ha l'eccezione `refine.max_edge` (cambia la tassellazione, non volume, bbox ne' baricentro). `language.md` usava `bend` come nome di variabile, ora riservato da M-32: corretto.

Regola di processo: ogni commit che modifica codice modifica anche questo file (stato dei moduli, debito, esperimenti).

## Moduli

| ID | Modulo | Pri | Stato | Dipende da |
| --- | --- | --- | --- | --- |
| M-00 | Spike WASM + Manifold | P0 | DONE | - |
| M-01 | Workspace, CI, diag, units | P0 | DONE | M-00 |
| M-02 | Lexer | P0 | DONE: fuzz di 5 min (`fuzz_lexer`) eseguito in CI a ogni push | M-01 |
| M-03 | Parser, AST, formatter | P0 | DONE | M-02 |
| M-04 | Resolver | P0 | DONE | M-03 |
| M-05 | Type checker | P0 | DONE | M-04 |
| M-06 | IR, hash-consing | P0 | DONE | M-01 |
| M-07 | Kernel Manifold, tassellazione | P0 | DONE | M-00, M-06 |
| M-08 | Evaluator + stdlib base | P0 | DONE | M-05, M-06, M-07 |
| M-09 | Profili, tolleranze | P1 | DONE | M-08 |
| M-10 | Features, fasteners, enclosure | P1 | DONE | M-08, M-09 |
| M-11 | Exporter STL + report | P0 | DONE | M-07, M-08 |
| M-12 | Testo | P2 | FUORI SCOPE (rimosso) | - |
| M-13 | Analyzer DFAM | P1 | DONE | M-07, M-09, M-11 |
| M-14 | Orienter + plate | P1 | DONE | M-13 |
| M-15 | Core + host + CLI base | P0 | DONE | M-08, M-11 |
| M-16 | Anteprima PNG | P1 | TODO | M-13, M-15 |
| M-17 | calibrate | P2 | TODO (da riesaminare: dipendeva dal testo) | M-15 |
| M-18 | Host JS e distribuzione | P2 | TODO | M-15 |
| M-19 | Server MCP | P1 | TODO | M-15, M-16 |
| M-20 | Limiti, isolamento, `--jobs` | P1 | DONE | M-15 |
| M-21 | Catalogo diagnostici | P2 | WIP: registro codici completo, `help` en/it. Severita' nel catalogo fatta (`Severity::for_code`, `Entry::severity`, test `catalog_severity_matches_code_letter`). Fixture `W5301` (stampante sconosciuta) ed `E2001` (versione, con `help`) aggiunte il 29/11. Fixture in `tests/diag` (runner `crates/forma-core/tests/diag_fixtures.rs`, usa `build_source`, rigenera con `UPDATE_EXPECT=1`, `opts.txt` opzionale per i limiti): presenti E1001-E1008 (test del lexer), E2001, E2040, E2041, E3001, E3003, E4001, E4010, E4012, E4013, E4040, E4201, E4203, E5102, E5110, E5111, E5120, E5201, W5201, I5001, E5302, E5311, E5312, E5313, E5315, E5320, E5330, E5332, E5340-E5343, E9001, E9002, E9003, W5301, W5344 (l'elenco dei mancanti era datato: la maggior parte esisteva gia'). Senza fixture per scelta o in attesa: `E9004` (timeout, dipende dal tempo), `E5402` (da verificare), `E4030` (rete di sicurezza dietro `E5313`, raggiungibile solo con `FORMA_BIND_ENFORCE=0`), `E9910` (nessun builtin non implementato, coperto da `sync_test.rs`). `E5330` ha la fixture: non era morto. Voci di catalogo con `help` aggiunte per `W5201` e `I5001` (la fixture `W5201` falliva con help vuoto).  Senza fixture: `E4030`, `W9903` (gia' in `w9903_dropped.rs`). Codici morti `W3001` e `W5401` rimossi (erano solo nelle traduzioni it; `meta` non e' mai letto); test inverso `every_registered_code_is_emitted_somewhere`. `help` di `E9003` corretto il 29/11 (M-36f) e fixture `E4203` aggiunta; completezza: `NOT_YET_REGISTERED` svuotata (lo scanner ignora i moduli `#[cfg(test)]`; `E9999` e `P0011` erano solo in test, `P0011` non e' un codice reale perche' `DfamConfig::set` lo rifiuta). Controllo inverso: lo scanner di `i18n.rs` troncava il sorgente al primo `#[cfg(test)]` (in `forma-eval/src/lib.rs` alla riga 4, quindi quasi tutto il crate era ignorato) e il test `every_registered_code_is_emitted_somewhere` era rosso: ora `production_source` toglie solo l'elemento di test; il test inverso e' verde con lo scanner corretto) | M-05, M-08 |
| M-22 | Reference dei builtin generata dal registro | P2 | WIP: `forma docs [--topic] [--format md/json]` e `forma builtins --json` fatti. Mancano indice per scopo (tag), bundle, reference in CI | M-21, M-36 |
| M-23 | Valutazione LLM (compile rate, pass@1, con/senza docs) | P3 | TODO | M-19, M-20, M-22, M-35, M-37 |
| M-24 | Hardening di release | P3 | TODO | tutti |
| M-25 | Completamento runtime stdlib | P0 | DONE | M-07, M-08 |
| M-26 | `mesh`: import STL/OBJ come `Solid` | P2 | DONE | M-08, M-07 |
| M-27 | Dimensione fisica nei `Vec2/Vec3` | P1 | DONE: `Vec + Vec` e `Vec - Vec` controllati anche a runtime (`E4001`) | M-05 |
| M-28 | Curve e percorsi (`path`, `spline`, `arc`, `helix`, `offset_path`) | P1 | DONE | M-27, M-25, M-36 |
| M-29 | `sweep`, `loft`, `pipe` | P1 | DONE: `sweep`/`pipe` accettano anche percorsi chiusi (toro senza tappi; `twist` multiplo di 360deg e `scale` 1, altrimenti `E5310`; olonomia del frame distribuita sulla lunghezza d'arco); test `m29_closed_sweep` | M-28 |
| M-30 | Layer Field (SDF): `field_sphere`, `smooth_union`, `field_from_solid`, `field_to_solid`, `blend`, `lattice`, `displace` | P1 | DONE: nodi IR `FSphere`/`FTranslate`/`FSmoothUnion`/`FFromSolid`/`FOffset`/`FShell`/`FLattice`/`FDisplace`, `Value::Field`, `Ty::Field`, meshing in `forma-kernel/src/field.rs`, `move` su `Field`, `max_cells` (`E5330`, `E5332`); `forma-spatial` (BVH, distanza con segno, primo colpo); `lattice` gyroide; `displace` con `seed` obbligatorio | M-06, M-07, M-20, M-21, M-36 |
| M-31 | `refine`/`subdivide`, `smooth`, `simplify`, `remesh` (parte da uno spike M-31a) | P2 | DONE: M-31a1 fatto: `Mesh::refine(max_edge, max_triangles)` in `forma-kernel/src/mesh.rs` (suddivisione conforme per passate, punto medio esatto, regioni ereditate; test `refine_*`). M-31a2 fatto: `refine(s, max_edge)` cablato (`IrOp::Refine`, `arena.refine`, kernel BSP con tetto di 2M triangoli, `bounds`, builtin, registro, docs, `param_effects`, ricetta `refine_01`, test `m31a_*` in `crates/forma-core/tests/m31a_refine.rs`). Il backend Manifold non gestisce `Refine` (ripiego BSP per singola operazione con `--kernel auto`; con `--kernel manifold` errore). M-31b fatto: `smooth(s, iterations:, lambda:, method:)` (nodo `IrOp::Smooth`, `Mesh::smooth`: Laplaciano o Taubin con `mu = 1/(0.1 - 1/lambda)`, vertici coincidenti mossi insieme, vicini ordinati, regioni e topologia invariate), `simplify(s, tolerance)` (nodo `IrOp::Simplify`, `Mesh::simplify`: clustering su griglia, media dei cluster in ordine di indice, `E5332` se il risultato non e' un solido valido con volume positivo) e `remesh(s, quality:|cell:)` (nessun nodo: `field_from_solid` -> `field_to_solid`); resolver, typeck, registro, docs, `ENUMS`, `param_effects`, test `m31b_*` in `crates/forma-core/tests/m31b_mesh.rs`, ricette `mesh_01..03`. Come `refine`, niente backend Manifold (ripiego BSP con `--kernel auto`) | M-26, M-07 |
| M-32 | Deformazioni `twist`, `taper`, `bend`, FFD, `warp` | P2 | WIP: M-32a fatto: nodo IR `FWarp { child, kind, axis, axis2, k, c }` (kind 0 twist, 1 taper, 2 bend, 3 draft), `Sdf::Warp` in `forma-kernel/src/field.rs` (sin/cos/atan2 da `libm`, bound conservativi in `warp_extent`), builtin `twist(s, angle, over, axis:)`, `taper(s, scale_end, over, axis:)`, `bend(s, angle, over, axis:, toward:)` (Solid -> campo -> Solid con `quality`/`cell`) e `f_twist`/`f_taper`/`f_bend` su `Field`; parametro nullo (angle 0, scale_end 1) = identita' (stesso nodo); test `m32_*` in `crates/forma-core/tests/m32_warp.rs`, casi `param_effects`, ricette `warp_01..03`. M-32b fatto: `center:` (Vec3 o `"auto"` = centro del bbox) per `twist`/`taper`/`bend`/`shear`/`wave` e le versioni `f_*` (`FTranslate(-c)`, warp, `FTranslate(+c)` nell'evaluator: hash dei nodi esistenti invariati; `draft` non lo ha perche' e' un offset isotropo e basta `pivot`), `shear(s, angle, axis:, along:)` (kind 4, `k = tan(angle)`, limite 79deg, volume conservato) e `wave(s, amp, period, axis:, along:)` (kind 5, `k` = ampiezza, `c` = periodo, bound allargato di `amp`) con `f_shear`/`f_wave`; test `m32b_*` in `crates/forma-core/tests/m32b_warp.rs`, casi `param_effects`, ricette `warp_05..07`. Restano FFD e `warp` generico | M-30, M-31 |
| M-33 | Offset, shell e fillet 3D via campi | P1 | DONE: `grow`/`shrink`, `hollow(method: "offset")` (`open` non supportato), `fillet` globale (`kind` convex/concave/both, passi di campo con mesh intermedia), `thicken(side: "outer"/"inner"/"both")`, `offset` per tipo (`Shape2` come prima, `Solid` come `grow`/`shrink`, `Path2` come `offset_path`). Rimossi i nodi IR mai costruiti `Offset`/`Shell`/`Fillet`; `Chamfer` resta nodo IR non supportato (`UnsupportedOp`) | M-30 |
| M-34 | DFAM per forme organiche: soglia triangoli per BSP, diagnostici con `help` | P2 | DONE (limite del BSP documentato): strumentazione del BSP fatta (`coplanar_hits`, `stats()` esposto dal trait, contatori nel messaggio `E9900`/`W9900`). Soglia sui triangoli scartata: non predice il guasto (misure in Debito aperto). Avviso preventivo `W9904` scartato (non aggiungerebbe nulla oltre a `E9900`). Robustezza del BSP su facce quasi coplanari: debito aperto, vedi Debito aperto. Il percorso supportato e' Manifold (`--kernel auto`) | M-13, M-21, M-30 |
| M-35 | Esempi organici + test di determinismo | P2 | WIP: fatti `blob_field`, `bone_bracket` (corpo unico), `vase_handle`, determinismo su piu' run e fallback vs manifold. Resta il controllo su altri OS | M-29, M-30, M-33 |
| M-36 | Registro unico dei builtin (`forma-builtins`) | P1 | WIP, vedi sotto | M-21 |
| M-37 | Documentazione per LLM | P1 | WIP, vedi sotto | M-36, M-21, M-22 |
| M-38 | Esportazione permissiva | P1 | DONE: `--dfam CODICE=severita` e `--lenient` (gli errori DFAM diventano warning, gli override espliciti vincono); `forma.toml [dfam]`; `--allow-open-mesh` porta `E9900` a `W9902` (una mesh vuota resta `E9900`); test `m38_lenient`, `m38_open_mesh` | M-13, M-15 |
| M-39 | Spike colore: attributo per triangolo (id regione) che sopravvive alle booleane in Manifold e nel fallback BSP | P1 | DONE (spike): `Mesh.regions` per triangolo su BSP (M-39a) e Manifold (M-39b, `originalID` + `run_index`/`run_original_id`); test `m39_*` in `forma-kernel` e `forma-kernel-manifold` (colori corretti dopo union/difference/intersection, area per regione uguale fra i backend, `inject_failure`, STL invariato senza colore). Limiti in "Spike M-39" | M-06, M-07 |
| M-40 | Tipo `Color` (`Ty`/`Value`/`Kind`), stdlib colore (`rgb`, `hex`, `oklch`, `mix`, `palette`), `paint`/`material` su `Solid` | P1 | DONE: M-40a fatto (`IrOp::Paint { child, rgba }`, `arena.paint`, kernel BSP e Manifold, test `m40_*`). M-40b1 fatto (`Value::Color(u32)`, `Ty::Color`, `Kind::Color`, `rgb`, `hex`, `paint`, `material` come alias di `paint`, registro, docs, `E5340`/`E5341`, fixture `tests/diag/E5340` e `E5341`, test `m40b_*` in `forma-eval/src/color_test.rs`). M-40b2 fatto (`mix` per canale in sRGB, arrotondamento half-up a 8 bit con sole operazioni IEEE; `palette`; `E5342`; fixture `tests/diag/E5342`). M-40b3 fatto (`oklch` con riduzione del croma a bisezione fissa di 24 passi, `mix(space: "oklab")`, `libm` in `forma-eval`, modulo `color_space.rs`, `E5343`, fixture `tests/diag/E5343`); M-40b4 fatto: caso `param_effects` per `material(name:)` fatto, come eccezione motivata (il nome non ha effetto finche' M-41c non definisce l'export; poi togliere l'eccezione). M-40b5 fatto: cookbook del colore (`docs/cookbook/color_*.forma`, 6 ricette, harness `crates/forma-core/tests/cookbook.rs`) | M-39, M-36 |
| M-41 | Export a colori: 3MF (colorgroup/basematerials, multi-materiale), OBJ+MTL, PLY; STL con avviso di colore perso | P1 | WIP: M-41a fatto (`forma-export`: `zip.rs` scrittore ZIP stored deterministico con CRC32 e data DOS fissa, `threemf.rs` `encode_3mf` con `basematerials` ordinata per regione, test unitari). M-41b fatto (`BuildOptions.export_3mf`, `BuildOutput.extra_files`, CLI `--export stl,3mf`, avviso `W5344` se un solido colorato esce solo in STL, fixture `tests/diag/W5344`, test `m41b_*` in `forma-core/tests/m41b_export.rs`). Limite: le plate perdono le regioni nell'unione, quindi niente 3MF a colori per le plate. M-41c1 fatto: encoder `obj.rs` (`encode_obj`, OBJ+MTL, materiali `color_i` come nel 3MF) e `ply.rs` (`encode_ply`, ASCII, colore per faccia) in `forma-export`, solo unit test. M-41c2 fatto: `BuildOptions.export_obj`/`export_ply`, CLI `--export stl,3mf,obj,ply` (ordine dei file extra: 3mf, obj, mtl solo se colorato, ply), `W5344` solo se nessun formato a colori e' richiesto, test `m41c2_*` in `crates/forma-core/tests/m41c_export.rs`. M-41c3 fatto: `forma.toml [export] formats = "3mf,obj"` (il flag `--export` lo sostituisce; formato sconosciuto = `E8001`), `PartReport.extra_files` in `report.json` (omesso se vuoto), test `m41c3_*` in `crates/forma-core/tests/m41c3_report.rs` e nel modulo `m41c3_tests` di `forma-cli`. Resta solo la verifica a mano del 3MF in uno slicer reale | M-40, M-11 |
| M-42 | Colore da regioni e campi: `paint_where`, `gradient`, `paint_by_normal`, `paint_field` | P2 | TODO | M-40, M-30 |
| M-43 | DFAM e report del colore: `max_colors`, area/volume per colore, anteprima PNG a colori | P2 | TODO | M-41, M-13, M-16 |
| M-44 | Selettori (`edges`, `faces`), `chamfer` (oggi `UnsupportedOp`), `fillet(edges:)` selettivo, `draft` | P1 | DONE: fatti `edges(s, angle, dir, kind, r)` (ritorna un `Field` di capsule, nodo `FEdges`; spigolo = angolo fra le normali >= `angle`, coseno via `libm`), `fillet(edges:)` (`fs - ((fs - Fm) ∩ R)` per convex, unione duale per concave, regione di raggio `2r`), `chamfer(s, c, edges:)` (nodo `FChamfer`, piano a distanza `c` sulle due facce, solo spigoli convessi; `IrOp::Chamfer` resta `UnsupportedOp`), nodo `FBool` (intersezione/sottrazione/unione), max 20000 segmenti; test `m44_*` in `crates/forma-core/tests/m44_edges.rs`, casi `param_effects`, 2 ricette cookbook `edges_*`. M-44b fatto: `edges(above:, below:, pos_axis:)` tiene solo gli spigoli interamente compresi fra le due quote lungo `pos_axis` (default z, tolleranza 1e-6 mm); il filtro `pos` e' un campo opzionale di `FEdges`/`FChamfer` (nell'hash solo se presente: gli hash esistenti non cambiano) e vale anche per `fillet(edges:)` e `chamfer(edges:)`; `pos_axis` senza `above`/`below` = `E5313`, `above > below` = `E5332`, asse sconosciuto = `E4013`; test `m44b_*` in `crates/forma-core/tests/m44b_filters.rs`, casi `param_effects`, ricetta `edges_03_chamfer_top`. M-44c fatto: `edges(within_min:, within_max:)` (box allineato agli assi, entrambi gli estremi dello spigolo dentro; un lato mancante e aperto; campo opzionale `within` di `FEdges`/`FChamfer`, nell hash solo se presente; ereditato da `chamfer(edges:)` e `fillet(edges:)`) e `faces(s, dir:, angle:, r:)` (nodo `FFaces`, `Sdf::Faces`: triangoli con normale entro `angle` da `dir`, dilatati di `r`; max 20000 triangoli; si combina con `field_intersect`/`field_subtract`); test `m44c_*` in `crates/forma-core/tests/m44c_within_faces.rs`, casi `param_effects`, ricette `edges_04_within` e `faces_01_top_layer`. M-44d fatto: `fillet(faces:)` e `chamfer(faces:)` (campo opzionale `on` di `FEdges`/`FChamfer`, nell hash solo se presente; uno spigolo e scelto se entrambi gli estremi stanno nella regione; `edges:` e `faces:` insieme = `E5313`, `faces:` non campo = `E4010`); test `m44d_*` in `crates/forma-core/tests/m44d_faces_select.rs`, casi `param_effects` `fillet.faces` e `chamfer.faces`, ricetta `edges_05_faces`. M-44e fatto: `draft(s, angle:, axis:, pivot:)` (nodo `FWarp` kind 3: campo `d - tan(angle) * (t - pivot)`, pareti inclinate di `angle`, `pivot` di default = quota minima del solido lungo `axis`, limite 79deg, `tan` via `libm` nell'evaluator); test `m32_draft_*` e `m32_bad_arguments_have_codes`, casi `param_effects`, ricetta `warp_04_draft` | M-33, M-36 |
| M-45 | Utility 3D: `split`, `section`, `minkowski`, `mirror` completo (con ancore), `align`/`attach`, `wrap`; `hollow(open)` | P1 | WIP: gia' esistevano `mirror` (con rotazione del winding nel kernel), `attach`, `anchor`, `with_anchor`, `slice(s, z/plane)`. M-45a fatto: `mirror(offset:)` e `symmetric(offset:)` (piano non per l'origine; su `Shape2` `E5310`), `split(s, offset, axis:, side:)` (una meta' del solido via intersezione con un parallelepipedo, nessun nodo IR nuovo), `section(s, offset, axis:)` (`Shape2`, stesso codice di `slice` via `slice_with_frame`), `hollow(method: "offset", open: "top"/"bottom")` (semispazio a `zmax - wall` / `zmin + wall`, `E5314` se `wall` e' troppo grande); `ENUMS` per `split`/`section`; test `m45_*` in `crates/forma-core/tests/m45_utils.rs`, casi `param_effects`, ricette `utility_01_split`, `utility_02_open_vessel`. `align` non e' una funzione (e' il parametro dei solidi): fuori scope. Restano `minkowski`, `wrap` (M-32), selettore `faces` (M-44) | M-07, M-44 |
| M-46 | Operazioni 2D: `fillet2d`/`chamfer2d`, `minkowski2d`, `voronoi2d`, `hatch`, poligoni da punti/path SVG (testo: vedi M-12/M-17) | P2 | TODO | M-03, M-36 |
| M-47 | Pattern e distribuzioni: `grid_pattern`, `path_pattern`, `scatter` (Poisson, `seed` obbligatorio), `surface_pattern` | P2 | TODO | M-28, M-30 |
| M-48 | Campi estesi: primitive (`field_box/cylinder/torus/capsule/plane`), booleane lisce, TPMS (schwarz-p, diamond), `noise`/`worley` con seed, lattice graduato, `f_repeat`/`f_mirror` | P1 | DONE: M-48a fatto: `field_box(size, round:)`, `field_cylinder(h, r/d, axis:)`, `field_torus(major, minor, axis:)`, `field_capsule(a, b, r/d)`, `field_plane(normal, offset:)` come nodo IR unico `FPrim { kind, axis, p }` (SDF con sole operazioni IEEE esatte; il piano e' illimitato, `field_extent` lo ignora solo dentro un `FBool` di intersezione); test `m48a_*` in `crates/forma-core/tests/m48a_prims.rs`, casi `param_effects`. M-48b fatto: `field_union`, `field_intersect`, `field_subtract` (nodo `FBool`) e `smooth_intersection`, `smooth_difference` (nodo `FSmoothBool`, bound della booleana esatta; un piano dentro un'intersezione e' ignorato nei bound); `field_plane` ora usabile; test `m48b_*` in `crates/forma-core/tests/m48b_bools.rs`, caso `param_effects` per `field_plane.offset`. M-48c fatto: `lattice(kind: "gyroid"|"schwarz-p"|"diamond")` (campo `kind` in `FLattice`, nell'hash solo se diverso da 0: gli hash esistenti non cambiano; `E4013` per un kind sconosciuto; test `m48c_*` e `tpms_*`). M-48d fatto: `field_noise(scale, seed:, amp:, bias:)` (rumore di valore, `FNoise` kind 0) e `field_worley(scale, seed:, r:)` (kind 1), campi illimitati (da intersecare o sottrarre con un campo limitato, altrimenti errore in `field_extent`); PRNG a interi (splitmix64), `seed` obbligatorio (`E5313`); test `m48d_*` in `crates/forma-core/tests/m48d_noise.rs`, casi `param_effects`. M-48e fatto: `f_repeat(field, period, count, axis:)` (nodo `FRepeat`, `count` copie dall'origine su un asse, si concatena per piu' assi), `f_mirror(field, axis:, offset:)` (nodo `FMirror`, tiene il semispazio `>= offset`, errore se il campo sta tutto sotto), `lattice(thickness_end:, grade_axis:, grade_from:, grade_to:)` (nodo `FLatticeGrad`, spessore lineare, costante fuori intervallo; con `thickness_end == thickness` stesso hash del `lattice` normale; `grade_*` senza `thickness_end` = `E5313`); `lattice.kind` e `grade_axis` in `ENUMS`; test `m48e_*` in `crates/forma-core/tests/m48e_fields.rs` e `m48e_tests` in `field.rs`, casi `param_effects` | M-30, M-32 |
| M-49 | Superfici e rilievi: `patch` (Coons/Bezier), `heightmap` da PNG, `emboss`/`engrave`, `thread` (filettature) | P2 | TODO | M-31, M-48 |
| M-50 | Interrogazione nel linguaggio: `closest_point`, `distance_between`, `ray_cast`, `section_area`, `min_wall` (da `forma-spatial`) | P2 | TODO | M-30, M-36 |
| M-51 | Nomi e famiglie: funzioni e valori in spazi dei nomi separati (E3005 solo per `fn`/`part`); `move`/`rotate`/`scale`/`union`/`intersection`/`symmetric`/`linear_pattern`/`twist`/`taper`/`bend`/`shear`/`wave` per tipo anche su `Field`; rimozione di `f_*` e `field_union/intersect/subtract` | P1 | WIP: M-51a fatto (`rotate`/`scale` su `Field`: nodi IR `FRotate { angles }` e `FScale { factors }`, `Sdf::Rotate`/`Sdf::Scale`, bound dagli otto angoli, overload nel registro, test `m51_*` in `crates/forma-core/tests/m51_field_xf.rs`). M-51b fatto (`let`/`param`/`const`/parametri/variabili di `for` possono avere il nome di un builtin; `E3005` solo per `fn`/`part`/`assembly`/`plate`; `SymbolTable::lookup_callable` e `define_shadow`, `lookup_callee` nell'evaluator: in posizione di chiamata `f(...)` e `x.f(...)` e' sempre la funzione; test `m51b_*` in `crates/forma-core/tests/m51b_names.rs`). M-51c1 fatto (warp per tipo, rimossi 5 nomi `f_*`; registro 166 -> 161; test `m51c_*` in `crates/forma-core/tests/m51c_warp_field.rs`; i casi `f_*` di `param_effects` e i test `m32*` ora usano i nomi per tipo). Restano M-51c2 (`union`/`intersection` su liste di `Field`, `a + b`, `a - b`, via `field_union/intersect/subtract`), M-51c3 (`linear_pattern`/`symmetric` su `Field`, via `f_repeat`/`f_mirror`) e M-51c4 (pulizia finale, registro a 156) | M-30, M-32, M-36 |
| M-52 | Colore nel dominio del campo: `paint(Field, Color)`, regione per foglia dominante nel meshing | P1 | TODO | M-40, M-30, M-39 |
| M-53 | Personaggio target: `examples/character_*.forma` come criterio di accettazione | P1 | TODO | M-51, M-52, M-16 |

## Milestone

- M0, M1 (cubo forato, staffa NEMA-17), M2 (`arduino_enclosure.forma`): DONE.
- M3 (CLI + MCP + docs): CLI fatta; mancano server MCP (M-19), reference e docs generati in CI.
- M3.5 (modellazione organica + documentazione per LLM, M-27..M-37): esempi target tutti presenti (manopola `knob_loft`, vaso `vase_handle`, staffa `bone_bracket`). Mancano il resto di M-32 (FFD e `warp` generico) e il completamento di M-36/M-37; M-31 e M-34 sono fatti.
- M3.6 (colore e operazioni estese, M-39..M-50): TODO, vedi sezioni "Colore e materiali" e "Operazioni aggiuntive".
- M3.7 (personaggio a colori, M-51..M-53): TODO, vedi sezione "Verso il personaggio a colori".
- M4 (rilascio): dopo M3.5, M3.6 e M3.7.

Blocchi: nessuno.

## Esempi

- `examples/knob_loft.forma`: manopola con `loft`.
- `examples/vase_handle.forma`: vaso cavo (`revolve` di un profilo con parete) con maniglia a `pipe` lungo una `spline`, raccordata con `blend`; test `m35_vase_handle` (rapidi, nel gate).
- `examples/blob_field.forma`: maniglia a semi-ciottolo con campi SDF (`smooth_union`, `field_to_solid`) e base piana (`intersection`).
- `examples/bone_bracket.forma`: staffa "ossea" a doppio condilo: campi SDF, riempimento gyroide (`lattice`) e poi taglio a z = 0 (`intersection`). Geometria valida e corpo unico (`k_join` 14 mm + scarto degli sliver); test lenti `m35_bone_bracket` (`#[ignore]`, in release); richiede `--lenient` per `P0002`/`P0004`/`P0005`.
- `examples/Doppia_Spirale.forma`: scultura organica intrecciata su piedistallo tornito (`revolve`, nervature che salgono avvitandosi); parametri `total_h`, `base_r`, `twist_total`. Non ancora coperto da test ne' dalla CI.
- `examples/arduino_enclosure.forma`: milestone M2.
- `examples/control_box_kit.forma`: builda con kernel `auto` (Manifold) e `manifold`; con `--kernel fallback` da' `E9900` (limite del BSP su mesh dense, M-34). Restano avvisi DFAM `P0002` (Base) e `P0004` (Lid): non dimostrato che i `P0004` dipendano da altro.

## M-36: registro dei builtin

Fatto:
- Crate `forma-builtins`: 161 nomi (misurati il 29/11 dopo M-51c1; `docs/reference.md` rigenerata) con firma completa (modulo, parametri, tipo, default, ritorno) e tabella `DOCS` con `doc()` ed `example()`.
- `bind_positions` e `bind_any`: nome sconosciuto con "did you mean", duplicato, posizionali in eccesso, obbligatorio mancante, gruppi `ONE_OF`. Overload con `ALT_SIGS` e `find_all` (`slice`, `move`, `rotate`, `ellipse`, `area`, `offset`).
- `enforce_bind` in `call_builtin` rifiuta la chiamata prima dell'esecuzione (opt-out `FORMA_BIND_ENFORCE=0`). Controlla nomi, numero, tipo (`kind_accepts`), dimensione (`dim_error`) ed enumerati (`check_value`). Le funzioni `fn` dell'utente seguono le stesse regole (`bind_user_args`).
- Codici: `E5311` nome sconosciuto, `E5312` duplicato, `E5313` obbligatorio mancante o `ONE_OF` violato, `E5315` posizionali in eccesso, `E4010` tipo o dimensione, `E4012` numero nudo senza unita', `E4013` enumerato non valido.
- Regola dei posizionali: contati in ordine fra i soli posizionali.
- Kind: `Length` e `Angle` con dimensione; `LengthList` e `ShapeList`; ritorni tipizzati `BBox`, `Volume`, `Area`, `Mass`. `range` con default; `min`/`max`/`clamp` verificano la dimensione; `sin/cos/tan` richiedono un angolo.
- Typeck guidato dal registro (via `bound_arg`) per `box`, `extrude`, `revolve`, trasformazioni, pattern e `slice`.
- Test di coerenza: `names_read.rs` (ogni nome dichiarato e' letto dall'evaluator), `param_effects.rs` (ogni parametro opzionale cambia il risultato; un nuovo parametro va aggiunto a `CASES`), `m36_registry_examples_compile`, `sync_test.rs` (registro = resolver), `m36_*` in `p0_pipeline.rs` e `m36_kinds.rs`.

Da fare:
1. Typeck guidato dal registro per il resto del `match fn_name`: `norm`, `distance`, `dot`, `abs/min/max/clamp/lerp/round_to`, `range/linspace`, `union/hull/intersection`, `vec2/vec3`. `Sig.ret` non basta (`Kind::Solid` non distingue body da void, molti ritorni `Any`). Il typeck non usa ancora `check_value` per gli enumerati.
2. Usare `BBox/Volume/Area/Mass` anche come parametri; `hull` come `ShapeList`; `sign` e' `Int` nel typeck; `polar_pattern.axis` e' `Any`.
3. Potare i `unwrap_or`/`opt_f64` ridondanti per i parametri non `Any`.
4. Estendere `sync_test` al typeck; rigenerare sonda ed esempi dal registro; poi vietare dichiarazioni fuori dal registro.
5. Definizione di "fatto" per un builtin nuovo: voce nel registro + esempio che compila + diagnostico con `help` + riga nel cookbook se introduce un concetto + caso in `param_effects` per ogni parametro opzionale.

Incoerenze di firma note (da risolvere o documentare):
- `ellipse([a, b])` usa dimensioni totali, `ellipse(rx, ry)` usa raggi.
- Diametro posizionale e raggio solo col nome in `cylinder`, `capsule`, `ngon`, `sphere`; in `cylinder` `d2`/`r2` non numerici sono ignorati.
- `ngon` con `circumscribed: true`: il raggio dato e' quello inscritto.
- `floor/ceil/round` perdono la dimensione; `pow(2, 0.5)` da' "missing `n`"; `cross` da' sempre `Vec3<Length>`; `lerp/abs/min/max/clamp/round_to` restituiscono il tipo del primo argomento.
- `revolve`: `angle` non numerico vale 360deg; senza `segments` il numero e' calcolato su un raggio fisso di 20 mm. `polyhedron`: facce con piu' di 3 indici triangolate a ventaglio.
- `union/hull` con ruoli misti: ora emette `E4203` (fatto, M-36f). `union`, `intersection`, `hull` perdono ancore e `print`; `symmetric` non specchia le ancore e azzera `print`; `axis` non testuale vale `"x"`.
- `volume`/`mass` usano il volume assoluto; `center_of_mass` da' sempre `Vec3<Length>`; ogni misura costa una valutazione.
- `frame` sostituisce in silenzio i valori non vettoriali; `standoff`/`tol` trattano come 0 `hole_d`, `plus`, `minus` non numerici.
- `==` fra tipi diversi e' falso senza errore; `5mm == 5` e' vero a runtime ma `E4001` nel typeck; `drill` senza `depth` fora passante senza avviso; `a + b` sui solidi perde le ancore.
- `fit` e' l'unico che da' errore (`resolve_fit_gap`).
- `E2001` "incompatible pragma version" ora ha un `help` (fatto, M-36e); le versioni 1.0, 1.1, 1.2 hanno la stessa semantica.
- Stampante sconosciuta in `process`: ricade su 256^3 con avviso `W5301` (fatto, M-36e; elenco `KNOWN_PRINTERS` in `forma-eval`, da tenere allineato a `build_volume` in `dfam.rs`, test `every_known_printer_has_a_build_volume`). `meta` (`title`, `intent`, `author`) non e' mai letto.
- `bind_user_args` duplica `bind_positions`; i default delle `fn` sono valutati nell'ambito del chiamante.
- `offset`: la firma si sceglie dal tipo del primo argomento in `enforce_bind` (fatto, M-36f); `join` su un solido da `E5314`; `shape:` accettato anche su `Path2`. La firma `Path` dell'overload usa ancora `Any`; `bind_any` (typeck) non sceglie ancora per tipo.

## M-37: documentazione per LLM

Obiettivo: un LLM che non conosce Forma produce codice che compila al primo colpo e, se sbaglia, si corregge dai diagnostici. Fonte unica: codice e test.

Fatto:
- `docs/language.md`, con test che compila i blocchi `forma`.
- `forma docs` e `forma builtins --json` generati dal registro.
- Formato di correzione: `check --json` e `check --fix`.

Da fare:
1. `docs/language.md`: verificare con test le avvertenze matematiche (`floor/round`, `pow`, `sin/cos`); rileggere gli errori di `call_user_fn`; fatto il 29/11: `language.md` (~2k token), `language-full.md` e `reference.md` (generata); resta un indice delle firme per `language.md` se serve.
2. Reference generata per modulo e per "cosa vuoi fare" (tag).
3. Cookbook `docs/cookbook/*.forma` (harness fatto: file `.expect` gemello per ricetta, vedi `cookbook.rs`; 6 ricette colore presenti, mancano le altre): 30-50 ricette compilate in CI con asserzioni sul report, inclusi i tre esempi target M3.5 (ora tutti presenti).
4. Errori comuni e anti-pattern (parole chiave come identificatori, unita' mancanti, `vec3(10, 20, 30)`, nomi di argomento sbagliati).
5. Bundle `llms-min.txt` e `llms-full.txt` generati in CI, con dimensione in token nel log.
6. Risorse e prompt nel server MCP (M-19).
7. Contenuto per il ciclo di correzione: `help` per ogni codice, `fixes` meccanici (unita' mancante, parola chiave come identificatore), sezione della guida su come leggere il JSON dei diagnostici.
8. README riscritto dal codice (installazione, CLI reale, esempio verificato in CI, link a guida e cookbook; oggi ha segnaposto `OWNER` e licenza `DA_DEFINIRE`).
9. Misura (M-23): compiti campione con e senza bundle, compile rate e pass@1.

## Modellazione organica (M3.5): decisioni

1. API a due livelli. Livello 1 (per LLM): funzioni Solid->Solid o Shape2/Path->Solid con parametri nominati e default (`blend`, `fillet`, `thicken`, `grow/shrink`, `lattice`, `displace`, `loft`, `sweep`, `pipe`, `spline`, `helix`; in futuro `taper/twist/bend`), senza campi ne' griglie. Livello 2: tipo `Field` (`field_sphere`, `smooth_union`, `field_from_solid`, `field_to_solid`). Nessuna sintassi nuova.
2. Risoluzione automatica ma deterministica: `quality: "draft"|"normal"|"fine"` determina `cell_size` dal bbox analitico; il valore risolto entra nell'hash e nel report; `cell` esplicito possibile, mai insieme a `quality`.
3. `Field` e `Path` sono nodi IR (`IrOp::F*`, `IrOp::Path`) con `Value` e `Ty` dedicati; ogni nuovo `IrOp` va in `for_each_child`, hash, kernel, `analytic_bounds`, analisi. I costruttori rifiutano NaN e infiniti. Non si aggiungono nodi IR che nessun builtin costruisce.
4. Ogni generatore torna un `Solid` 2-manifold con normali uscenti (`is_valid_solid()`), con test sul volume con segno.
5. `smooth`/`smooth_by_normals` di Manifold non sono usati per default (mesh diverse fra backend). Un'operazione passa a Manifold solo con test di equivalenza dopo `canonicalize` (candidati: `simplify`, `refine` lineare).
6. Crate `forma-spatial`: BVH con punto piu' vicino, distanza con segno, primo colpo; usato da `forma-kernel` e `forma-analysis`.
7. Determinismo numerico nei campi: solo operazioni IEEE esatte, `sin/cos/exp` dal crate `libm`, nessuna riduzione parallela non ordinata, tabelle di meshing fisse, PRNG in un crate di basso livello, `seed` obbligatorio in `displace`/`noise`.
8. Booleane fra mesh dense: non via BSP; comporre nel dominio del campo o usare Manifold. In `fallback` sopra una soglia di triangoli, diagnostico (M-34).
9. `max_cells` in `LimitsConfig` (`Default`, `set`, `apply_to_eval`, `EvalOptions`, `[limits]` di `forma.toml`, `--limit`); `field_to_solid` rispetta `max_triangles` e `timeout_ms`.
10. Nomi: `offset` smista per tipo; un solo nome per "svuota": `hollow` con `method: "bbox"` (default) o `"offset"` (via `FShell`), nessun `shell` pubblico. Parametro dimensione = `size`, raggio = `r`, diametro = `d`.
11. Sweep: frame a minima rotazione deterministici; per curve strette, `pipe` come SDF di capsule lungo la polilinea (non fatto).

Rischi: determinismo cross-platform dei campi; esplosione di triangoli/celle; prestazioni di `canonicalize` e BSP su mesh dense; raccordi via SDF che arrotondano dettagli voluti.

## Spike M-30a (superato, 27/11)

Modulo `crates/forma-kernel/src/field.rs`: albero SDF e marching tetrahedra su griglia Kuhn, solo operazioni IEEE esatte. Poi integrato (nodi `IrOp::F*`, `Value::Field`, `Ty::Field`, `max_cells`).

Esito sui criteri:
1. Mesh chiusa 2-manifold con volume con segno positivo (sfera entro 2% del valore analitico): `sphere_has_signed_volume_and_is_valid_solid`, `smooth_union_is_valid_and_bigger_than_one_blob`.
2. Determinismo anche dopo `canonicalize`: `meshing_is_deterministic`.
3. Tempi su 200^3 incluso `canonicalize` (`cargo test -p forma-kernel --release field:: -- --ignored --nocapture`): meshing 0.81 s, canonicalize 0.98 s, 743076 triangoli, mesh valida. Il clamp di `t` in [0.001, 0.999] e' necessario (senza, la mesh risultava non valida dopo `canonicalize`); per celle < 1 mm `t` e' limitato a 1e-3/cell. `canonicalize` ripristina la validita' con soglia 2e-4 + `repair_after_quantization`: fragile, coperto da `canonicalize_keeps_field_mesh_valid_across_cells`, `canonicalize_fine_cells_report`, `canonicalize_keeps_fine_lattice_valid`.
4. `max_cells` rispettato: `max_cells_is_enforced`.

## Colore e materiali (M3.6): pianificazione

Obiettivo: esprimere colore e materiali nel linguaggio e portarli fino all'export, senza toccare la geometria (l'STL resta identico con o senza colore).

Decisioni proposte:
1. Modello: ogni triangolo ha un id di regione (u32) che indicizza una tabella di materiali del `Solid` (colore RGBA, nome, `material` opzionale). Niente colore per vertice nel modello; il colore per vertice si deriva solo all'export (PLY) o da campi.
2. Spazi colore: input sRGB (`hex("#RRGGBB")`, `rgb(r, g, b)` con interi 0-255) e `oklch(l, c, h)` per le miscele percettive (`mix`, `gradient`). Conversioni solo con operazioni IEEE esatte e `libm`; valore memorizzato quantizzato a 8 bit per canale dopo ogni `mix`, per il determinismo.
3. Propagazione: `union` e `intersection` mantengono i colori delle parti; in `difference` le facce di taglio ereditano il colore dell'utensile (default) o del corpo (`cut_color: "tool" | "body"`). `hull` e `field_to_solid` danno colore unico, o da campo (M-42). Manifold: `originalID`/`runIndex` e canali di proprieta' (da verificare in M-39); fallback BSP: attributo per poligono portato negli split.
4. Hash: hash geometrico separato da hash di aspetto, cosi' STL, cache e test di determinismo esistenti non cambiano. Il colore entra nell'hash di aspetto e nel report.
5. Export: 3MF come formato colore di default (per triangolo; opzione un oggetto per materiale per AMS/MMU), poi OBJ+MTL e PLY. STL: nessun colore; se il `Solid` ne ha, avviso con codice da assegnare in M-21.
6. API livello 1 (nessuna sintassi nuova, `Color` e' un `Ty`): `paint(solid, color)`, `material(solid, color:, name:)`, `paint_where(solid, color:, region:)` (box, campo, cono di normali), `gradient(solid, from:, to:, axis:)`, `palette([...])`. Hex invalido e canali fuori range: diagnostici con `help`.
7. DFAM: `max_colors` in `forma.toml [dfam]`; il report elenca area e volume per colore; diagnostico se si supera il numero di materiali della stampante.
8. Rischi: `canonicalize` puo' fondere vertici fra regioni diverse (va fatto per regione); costi del BSP su mesh dense; compatibilita' dei 3MF con gli slicer (Bambu, Prusa, Orca) da verificare con file reali; interazione con `drop_small_components`.

Sequenza: M-39 (spike, criterio: colori corretti dopo `union`/`difference`/`intersection` su entrambi i backend e stesso STL) -> M-40 -> M-41 -> M-42 -> M-43.

## Operazioni aggiuntive (M3.6): pianificazione

Lacune oggi note: `chamfer` non supportato; `fillet` solo globale; nessun selettore di bordi/facce; `hollow(open)` non supportato; M-31/M-32 non iniziati; `min`/`max` su liste assenti; `pipe` per curve strette non fatto; testo fuori scope.

Principi: restano validi quelli di M3.5 (livello 1 per LLM con parametri nominati e default, livello 2 con `Field`, nessuna sintassi nuova, `Solid` 2-manifold, determinismo). Ogni operazione nuova segue la "definizione di fatto" di M-36 punto 5.

Ordine di priorita' (P1 prima):
1. M-44 selettori, `chamfer`, `fillet` selettivo, `draft` (modellazione meccanica accurata).
2. M-48 campi estesi (primitive, TPMS, rumore, graduati) e M-32 deformazioni.
3. M-31 (`refine`, `simplify`, `smooth`, `remesh`), poi M-45 (`split`, `section`, `minkowski`, `align`/`attach`).
4. M-47 pattern, M-46 operazioni 2D, M-49 superfici e filettature, M-50 interrogazione.

Da decidere: rivalutare M-12 (testo) con M-17, perche' molta creativita' pratica (etichette, incisioni) lo richiede; `min`/`max` su liste.

## Spike M-39 (colore per triangolo)

M-39a (fallback BSP): `Mesh.regions` e' parallelo a `triangles`; vuoto = nessun colore, quindi le mesh senza colore restano identiche (test `m39_geometry_is_identical_with_and_without_regions`). Le facce di taglio di `difference` ereditano la regione dell'utensile. In `canonicalize` triangolo e regione si ordinano come coppia; la riparazione finale ripristina le regioni per triangolo e assegna 0 ai triangoli che crea o rimappa (debito: da misurare su mesh dense).
M-39b (Manifold): ogni foglia importata ha un `originalID` unico; ogni altro nodo dipinto passa da `manifold_as_original` (un `Transform` condivide l'id col figlio). `export_mesh` legge `run_index`/`run_original_id` solo se la tabella `originalID -> regione` non e' vuota (percorso senza colore invariato). L'aspetto e' una tabella laterale del kernel (`GeometryKernel::set_region(hash, regione)`, da chiamare prima di valutare): nessun `IrOp::Paint`, la rappresentazione nell'IR si decide in M-40.
Limiti noti: una mesh multi-regione resta nel mondo BSP (il C API non imposta i run in import, `reimport` la lascia `Slot::Mesh`); `as_original` condensa le facce coplanari dei nodi non-foglia dipinti (triangolazione diversa dal BSP); `hull` perde le regioni; nodi che restituiscono lo slot del figlio senza calcolo (es. `difference` senza tagli utili) non ricevono la regione propria in BSP; l'handle precedente a `as_original` non viene liberato fino al drop del kernel; la tabella e' per kernel.
## M-40: colore nell'IR (M-40a)

`IrOp::Paint { child, rgba }` con `rgba = 0xRRGGBBAA` e alpha > 0: geometricamente un'identita', con hash proprio (cambia solo `ir_hash` dei pezzi dipinti; STL dei pezzi non colorati invariato). L'`rgba` e' direttamente l'id di regione per triangolo (0 = nessun colore): nessuna tabella laterale ne' chiamate del core. `paint(paint(x, c1), c2)` si riduce a `paint(x, c2)` (l'ultimo vince). BSP: valuta il figlio e applica `set_all_regions`. Manifold: sempre `as_original` (anche su foglie, per non condividere l'`originalID` fra due colori sullo stesso figlio) e `paint_slot` di M-39b. `set_region` resta come strumento dei test.
Decisione: il nome del materiale (`material(name:)`) non entra nell'IR; `material` e' un alias di `paint` finche' M-41 non definisce l'export (nodo o attributo dedicato).
Limiti noti: quelli di M-39b (mesh multi-regione resta nel mondo BSP; `as_original` condensa le facce coplanari; `hull` perde le regioni); `Paint` esposto al linguaggio con `paint`/`material` (M-40b1).
Facce complanari sovrapposte con colori diversi: BSP e Manifold possono assegnare la regione a operandi diversi (stessa geometria, area per colore diversa nella striscia comune); i test usano operandi senza facce complanari. Regola da definire in M-41 se serve (es. priorita' al colore dell'ultimo operando).
## Verso il personaggio a colori (M3.7): pianificazione

Obiettivo: un LLM genera da una descrizione un personaggio (videogioco/anime) a colori, valido per la stampa, con un dizionario piccolo.
Gia' presente: geometria organica (campi, loft, sweep, pipe, deformazioni, fillet/chamfer selettivi), `paint`/`material` per solido, export 3MF/OBJ/PLY.
Mancano: colore che attraversa il meshing da campo, anteprima visibile all'LLM, server MCP, documentazione per LLM, strumenti di forma per le figure.

Nodo centrale (decisione proposta, M-52): un personaggio si costruisce con `blend`/`smooth_union`/`field_to_solid`, ma `field_to_solid` e `remesh` oggi danno colore unico (limiti M-39b/M-40). Il colore va portato nel dominio del campo: `paint(field, color)` assegna una regione alla foglia; nel meshing ogni triangolo prende la regione della foglia dominante (distanza minima, a parita' indice minore: deterministico). Con `smooth_union` il confine fra colori cade dove le distanze si uguagliano. Poi M-42 (`paint_where`, `gradient`, `paint_by_normal`, `paint_field`) lavora su qualunque `Solid` con regioni. Rischio noto: `canonicalize` puo' fondere vertici fra regioni (da fare per regione, vedi Spike M-39).

Ordine proposto:
1. M-51 nomi e famiglie (sotto): per primo, perche' cambia i nomi che docs e cookbook useranno.
2. M-16 anteprima PNG (P1): rasterizzatore software deterministico, piu' angoli in una sola immagine, colore per regione (assorbe la parte PNG di M-43). Senza vista del risultato l'LLM non puo' correggersi.
3. M-52, poi M-42.
4. M-43 (`max_colors`, area/volume per colore) e verifica a mano del 3MF in uno slicer reale (resto di M-41).
5. M-19 server MCP (P1): strumenti `check`, `build`, `preview`, `docs`; risorse = bundle; ciclo errore -> `fixes`.
6. M-22/M-37: `docs/reference.md` generato, bundle `llms-min.txt` (= `language.md`) e `llms-full.txt` (= `language.md` + `language-full.md` + `reference.md`) in CI con dimensione in token; cookbook 30-50 ricette comprese figure.
7. Forma delle figure: resto di M-32 (FFD, `warp`), M-47 `scatter` (ciuffi, spine), M-49 `patch` (capelli, vestiti), M-45 `minkowski`. Ordine da confermare con gli esempi di M-53.
8. M-53: scrivere a mano `examples/character_chibi.forma` (testa, occhi, capelli, corpo, accessorio, 4-6 colori, simmetria). Serve a scoprire quali primitive mancano prima di implementarle.
9. M-23 benchmark: 10-20 prompt, con e senza bundle; metriche: compile rate, pass@1, validita' DFAM, colori corretti, giudizio umano sul PNG.
10. M-24 hardening, M-35 altri OS, README.

### M-51: decisioni proposte su nomi e famiglie

1. FATTO (M-51b, 29/11). Spazi dei nomi separati. Non esistono valori funzione: un nome in posizione di chiamata (`bend(...)`, `s.bend(...)`) e' sempre la funzione, un nome in posizione di valore e' sempre una variabile. Quindi `let bend = ...`, `param mix`, `const edges` e parametri di `fn` con nome di builtin diventano leciti (oggi `E3005`). `E3005` resta solo per `fn` e `part` che ridefiniscono un builtin (cambierebbe il significato delle chiamate). Parole chiave e riservate restano errori; `E2001` per una parola chiave usata come nome deve avere un `help`. Costo: resolver, typeck, evaluator; test del tipo `let scale = 2; scale(box(..), by: scale)`; togliere la regola dalla sezione 2 di `language.md`.
2. Famiglie dei campi. `field_*` resta solo per costruttori e conversioni (`field_sphere/box/cylinder/torus/capsule/plane/noise/worley`, `field_from_solid`, `field_to_solid`). Le operazioni sui campi diventano overload per tipo come `offset` (M-36f): `union`/`intersection` su liste di `Field`, `a + b` e `a - b` fra `Field`, `twist/taper/bend/shear/wave` su `Solid` o `Field`, `move/rotate/scale` su `Field`, `linear_pattern` al posto di `f_repeat`, `symmetric` al posto di `f_mirror`. `smooth_union/intersection/difference` restano su `Field`, `blend` su `Solid`.
3. (In corso: tolti i 5 nomi dei warp in M-51c1, restano `f_repeat`, `f_mirror`, `field_union`, `field_intersect`, `field_subtract`.) Si tolgono 10 nomi: `f_twist`, `f_taper`, `f_bend`, `f_shear`, `f_wave`, `f_repeat`, `f_mirror`, `field_union`, `field_intersect`, `field_subtract` (registro da 166 a 156). Nessun alias: non ci sono utenti esterni. Da aggiornare: cookbook, `param_effects`, test `m32*`/`m48*`, `ENUMS`, docs.
4. Attenzione: `f_mirror` oggi tiene il semispazio e lo riflette; `symmetric` su `Solid` fa l'unione con lo specchio. Per i campi la semantica va scelta e provata (la ricetta `field_02_mirror` deve dare lo stesso risultato). Prerequisito: `bind_any` del typeck non sceglie ancora per tipo (debito M-36).
5. `rotate`/`scale` su `Field`: FATTO (M-51a, 29/11). Prima davano `E4010`; ora `rotate(f, by: [ax, ay, az])` (Rz*Ry*Rx come per i solidi, seno e coseno da `libm`) e `scale(f, by: Num | Vec3)` (fattori > 0, altrimenti `E5332`) creano i nodi `FRotate`/`FScale`. La rotazione e la scala uniforme conservano la distanza esatta; la scala non uniforme moltiplica per il fattore minimo (vale per segno e meshing). Verificati bbox sui tre assi con un campo asimmetrico, volume, composizione con `move`, determinismo (STL identici fra due run), rifiuti (`E5332`, `E5313`).
## Debito aperto

- Gate (debug, profilo `dev` ottimizzato): circa 158 s. Restano lenti `m30_derived_fields` (60 s) e `param_effects` (31 s). Se il gate torna a pesare: `lattice`/`displace` e `param_effects` in `#[ignore]` e job `ci-full` in release con `--include-ignored`.
- Test lenti (`#[ignore]`), da eseguire in release: `cargo test --release -p forma-core --test m35_bone_bracket -- --ignored bone_bracket_is_closed bone_bracket_is_deterministic` (`bone_bracket_is_a_single_connected_body` e' attivo). Valutare un profilo `ci-full`.
- Sweep chiuso: nessun controllo di auto-intersezione globale (solo curvatura locale); la correzione dell'olonomia e' lineare sulla lunghezza d'arco, quindi la sezione puo' ruotare in modo non uniforme su percorsi molto non planari.
- `lattice` + `intersection`: la mesh puo' avere pochi bordi aperti (`W9900`, es. taglio a 0.3 mm). `lattice` su corpi chiusi interi e' valido. `lattice` su un corpo con faccia piana a z minimo da' `E6105`.
- `bone_bracket`: restano `P0002` (sporgenze), `P0004` (pareti < 0.8 mm, fino a 0.1 mm) e `P0005` (gap 0.12 mm): proprieta' della lamina gyroide (`GYROID_GRAD`, `thickness`). `P0008`/`P0009` risolti con `k_join` 14 mm e `drop_small_components`. Idea scartata: `lattice(skin:)`.
- `drop_small_components` (soglia `cell^3` sul volume assoluto) segnala con `W9903` (`KernelStats::dropped_components`, `note_kernel`, entrambi i backend). Il contatore e' cumulativo per kernel: con piu' parti nello stesso kernel l'avviso si ripete con lo stesso numero (come `I9901`); da rendere per parte. Il `help` e' solo nella voce i18n.
- DFAM: tutti i diagnostici puntano a `1:1`; serve la posizione sorgente della parte.
- Guida: `use std::fasteners::screw_hole;` senza `*` non verificato.
- Diagnostici: `E9901` (mesh capovolta) irraggiungibile da sorgente, coperto solo dai test del kernel; parole chiave usate come identificatori danno `E2001` senza `help`.
- M-05: `.origin` su `Frame` da' `E4040`; regressione `m27_for_body_vec2_literal_keeps_vec2`.
- `mesh`: non ripara mesh aperte; i triangoli degeneri scartati non danno avviso.
- Kernel: il BSP `fallback` lascia boundary edge su mesh dense (M-34); `KERNEL.md` e' datato (precede il volume con segno); `field_from_solid` con `--kernel manifold` valuta il solido sorgente col BSP, non con Manifold.
- M-34, misure del BSP `fallback` (28/11/2026), triangoli / bordi aperti: `arduino_base` 6435/3 e `Lid` 7869/3 (`W9900`); `Pinion` 7770/128, `Base` 20157/67, `Pull` 51398/826, `OrganicSculpture` 303189/8691, `BoneBracket` 589942/6068 (`E9900`); `knob_loft` e `vase_handle` chiusi. I triangoli totali non separano i casi (`Pinion` < `Lid`): il guasto dipende dalla composizione (`polar_pattern` + `+`/`-` con facce quasi coplanari; booleane su mesh da campo). Ipotesi `Pinion`: tolleranza `EPS` 1e-5 in `split_polygon`; da confermare con `coplanar_hits`.
- M-34, esperimenti sul BSP `fallback` (28/11/2026), tutti senza esito risolutivo, da non ripetere: stitch anche in `csg_intersection` (-4% bordi aperti su `Pull`/`BoneBracket`); stitch con 16 passate invece di 4 (nessun effetto, converge gia'); weld globale a 1e-4 (da -5% a -28% ma scarta triangoli veri); `heal_open_edges` con fusione dei vertici gemelli a scalini 1e-4..1e-1 (peggiora `arduino_base`, `BoneBracket`, `Pinion`, `OrganicSculpture`); punto di split indipendente dal verso dello spigolo (output identico bit per bit). Classificazione dei bordi aperti (`control_box_kit`): nessun `hole`; `Pinion` 128 = 57 gemelli entro 1e-4, 36 entro 1e-3, 28 entro 1e-2, 7 entro 1e-1; `Base` 67 = 18/14/13/18 + 4 T-junction; `Lid` 3 gemelli entro 1e-3. Quindi la geometria c'e', ma i vertici sui due lati di una giunzione divergono fino a 0.1 mm: causa probabile i predicati con `EPS` fisso su facce quasi coplanari (denti elicoidali, mesh da campo). Soluzione vera = predicati robusti o BSP riscritto: fuori proporzione finche' Manifold e' il percorso di default.
- `FallbackMeshKernel` non implementava `GeometryKernel::stats`: via `dyn` i contatori erano a zero (`W9903` col fallback e i contatori del messaggio non potevano scattare). Corretto con test `trait_stats_exposes_fallback_counters`; verificare che `W9903` compaia ora anche col fallback.
- M-44: `edges` assume `angle` in radianti da `Value::as_f64` (verificare con un angolo > 90deg); la valutazione di `FEdges`/`FChamfer` e' lineare nei segmenti (niente BVH); agli estremi degli spigoli il cuneo del `chamfer` e' approssimato (angoli del solido); `fillet(edges:)` con `kind: "both"` usa la regione degli spigoli del solido originale anche nel secondo passo; `draft` e' fatto (M-44e) come offset lineare del campo.
- M-48c: la normalizzazione dello spessore usa il gradiente medio sulla superficie (`TPMS_GRAD`: gyroide 1.2, schwarz-p 1.34 con range 1.00-1.73, diamond 1.50 con range 1.41-1.73): lo spessore e' esatto in media, localmente varia (schwarz-p da 0.75x a 1.34x). `lattice.kind` e' ora nella tabella `ENUMS` (M-48e).
- M-48a/b: `size`, `normal`, `a`, `b` sono `Kind::Any` nel registro (nessun kind vettoriale). Il test del toro confronta con Pappo scritto a mano (631.65 mm3, +-5%). Un `field_plane` dentro un `move` non ha bound: errore esplicito (il piano e' ignorato nei bound solo come operando diretto di `field_intersect`/`smooth_intersection`).
- M-48e: `f_repeat` ripete su un asse per volta, con passo dall'origine; il campo ripetuto e il campo specchiato non sono distanze esatte (valgono per segno e meshing); un `field_plane` dentro `f_repeat`/`f_mirror` non ha bound (errore). `lattice` graduato: lo spessore e' lineare fra `grade_from` e `grade_to`, quindi vale la stessa normalizzazione approssimata di `TPMS_GRAD`. Ricette cookbook `field_01_repeat`, `field_02_mirror`, `field_03_graded_lattice`.
- M-44b: il filtro di posizione guarda gli estremi del segmento, quindi uno spigolo che attraversa l'intervallo non e' scelto; `edges(...)` in un `fillet(edges:)` con `kind: "both"` usa lo stesso filtro in entrambi i passi.
- M-44c: `faces` e una regione (campo) con distanza lineare nei triangoli, non esatta sulle facce curve (dipende dalla tassellazione); `within` guarda gli estremi del segmento come `above`/`below`; `within_min`/`within_max` sono `Vec3` (nessuna lista `[min, max]`).
- M-44d: `faces:` filtra sugli estremi degli spigoli (uno spigolo che attraversa la regione non e scelto); la regione e valutata in modo lineare nei triangoli; `edges:` e `faces:` non si combinano (`E5313`); con `faces:` e senza `edges:`, `fillet` parte dagli spigoli del solido con `angle` 30deg e `kind` qualsiasi.
- M-45a: `hollow(method: "offset", open:)` accorcia i lati di `wall` rispetto a method "bbox". `split` non aggiorna le ancore. `mirror`/`symmetric` con `offset` e `section` su x/y non verificano a mano le ancore specchiate (`FrameVal::transform` con determinante negativo).
- M-32: `twist`, `taper` e `bend` agiscono attorno all'asse per l'origine (per un altro centro usare `center:`; di default e' l'origine); il campo risultante vale per segno e meshing, non e' una distanza esatta (taper la riscala, twist/bend no); `bend` da' `E5332` se il solido raggiunge il centro di curvatura (raggio `over/angle` minore dell'estensione verso `toward`); il bound di `twist` e' il cilindro circoscritto (celle in piu' su pezzi decentrati); `taper` richiede `scale_end` > 0 e tronca dove la scala si annulla; `draft` e' un offset, non inclina le facce orizzontali ed estende il bound di `tan(angle)` per la distanza massima dal pivot. Un test di volume del taper/bend assume `field_box` centrato nell'origine (verificato con `move` nei test).
- M-31b: `smooth` non rispetta gli spigoli vivi (li arrotonda) e non preserva il bbox (i `bounds` analitici usano quelli del figlio, Taubin puo'' sforare di poco); `simplify` per clustering non e'' un edge collapse con quadriche: non preserva le feature, la griglia e'' allineata all''origine (una traslazione cambia il risultato) e con tolleranze grandi o mesh sottili il risultato non e'' valido (`E5332`); entrambe lavorano solo sul BSP (`--kernel manifold` da' errore, come `refine`); `remesh` perde i dettagli sotto la cella e le regioni di colore (passa dal campo).- Limiti: `E9002` (`max_loop_iterations`) conta solo l'espressione `a..b`; `range()` e `for` su liste non sono soggetti al limite.
- Type checker: `E4090` (lista vuota) ignora l'annotazione di tipo: `let e: List<Length> = [];` da' comunque errore, quindi `E5111` e' raggiungibile solo con una lista vuota prodotta a runtime (es. `for ... where` che filtra tutto).
- M-31a: `Refine` non e' implementato nel backend Manifold (serve esportare lo slot in mesh, rifinire e reimportare: la mesh multi-regione resta nel mondo BSP, vedi limiti M-39b); `refine` ha un tetto duro di 2M triangoli nel kernel e il controllo `max_triangles` dell'utente solo sul risultato finale.
- Pulizia: commenti con caratteri corrotti (mojibake) in `sync_test.rs`, `probe_builtins.rs`, `value.rs`, `KERNEL.md`, `mesh.rs`, `forma-units/src/lib.rs`, `core_fns.rs`, `wasm.rs`, `features.rs` e altri; riferimenti `Ãƒâ€šÃ‚Â§x` alla spec obsoleta in `ast.rs`, `dfam.rs`, `core_fns.rs`, `stdlib.rs`.
- Sonda `probe_builtins.forma`: chiamate scritte a mano, da rigenerare dal registro; `min`/`max` con lista non esistono (da decidere).
- `test.forma` in root e' un file personale non tracciato.

- M-51a: il bound di `FRotate` e' il box che contiene gli otto angoli del figlio ruotato (largo per rotazioni oblique, quindi piu' celle); `FScale` non uniforme da' una distanza solo per segno. Il comportamento di un `field_plane` dentro `rotate`/`scale` (bound) non e' stato verificato. Restano `f_repeat`, `f_mirror` e `field_union/intersect/subtract` fino a M-51c2/c3.

- M-51b: il `help` di `E3005` (voce i18n) non e' stato riletto dopo il cambio di regola: ora vale solo per `fn`/`part`/`assembly`/`plate`. Il typeck non e' stato modificato (sceglie gia' per nome in `check_call`). Un nome di builtin usato come valore senza essere definito (es. `let x = scale;`) non e' stato verificato.

## CI e hardening

Fatto: `.gitattributes` (LF), `rustfmt.toml`, `rust-cache`, toolchain `1.100.0`, `deny.toml` (advisories e sources), wasmtime 51, job `check`, `manifold` e `deny`, fuzz del lexer (5 min).

Da fare: eseguire il job `manifold` su GitHub; rivedere `rust-version = "1.85"`; job per la sonda (nessun `E9910`, STL 2-manifold); test comparativo fallback vs manifold su `arduino_enclosure`; test end-to-end CLI/env/TOML per `--kernel` e `I9901`; verificare la sezione `[limits]` di `forma.toml`.

## Verso il rilascio

Ordine proposto:
1. Operazioni: resto di M-32 (FFD, `warp` generico); M-31 e' fatto.
2. M-34: fatto (limite del BSP documentato).
3. M-36/M-37/M-21/M-22: registro, guida e cookbook, catalogo diagnostici, reference e bundle `llms-*.txt`.
4. M-16..M-19: anteprima PNG, `calibrate`, host JS, server MCP.
5. M-35 (altri OS), M-23 (valutazione LLM), M-24 (hardening di release) e README.
6. M3.6: M-39..M-43 (colore) e M-44/M-48 (operazioni P1) prima del rilascio; il resto (M-45..M-47, M-49, M-50) se serve, altrimenti FUORI SCOPE.
