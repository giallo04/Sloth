# Forma - Stato

File unico di avanzamento: cosa e' fatto e cosa resta da fare.
Stati: TODO, WIP, DONE, FUORI SCOPE. Priorita': P0 > P1 > P2 > P3.
Ultimo aggiornamento: 28/11/2026 (M-33 chiuso: rimossi i nodi IR morti Offset/Shell/Fillet; esempio vase_handle (pipe + blend); M-02 chiuso (fuzz in CI); M-29: sweep e pipe su percorsi chiusi (toro, olonomia distribuita); M-33: `thicken` (outer|inner) e `offset` smistato per tipo (Solid = grow/shrink, Path2 = offset_path); avviso W9903 sugli scarti di `field_to_solid`; scarto delle componenti sotto cell^3 in `field_to_solid`, bone_bracket a corpo unico; bone_bracket: indagine lattice+taglio, M-38 chiuso, profilo dev per il gate; M-30, M-33: lattice, displace, grow/shrink, hollow offset). Gate verde: fmt, clippy, test, check/build degli esempi.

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
| M-16 | Anteprima PNG | P2 | TODO | M-13, M-15 |
| M-17 | calibrate | P2 | TODO (da riesaminare: dipendeva dal testo) | M-15 |
| M-18 | Host JS e distribuzione | P2 | TODO | M-15 |
| M-19 | Server MCP | P2 | TODO | M-15, M-16 |
| M-20 | Limiti, isolamento, `--jobs` | P1 | DONE | M-15 |
| M-21 | Catalogo diagnostici | P2 | WIP: registro codici completo, `help` en/it. Restano severita' nel catalogo, fixture in `tests/diag` (solo E1001-E1008), completezza che scansioni anche `i18n.rs` | M-05, M-08 |
| M-22 | Reference dei builtin generata dal registro | P2 | WIP: `forma docs [--topic] [--format md/json]` e `forma builtins --json` fatti. Mancano indice per scopo (tag), bundle, reference in CI | M-21, M-36 |
| M-23 | Valutazione LLM (compile rate, pass@1, con/senza docs) | P3 | TODO | M-19, M-20, M-22, M-35, M-37 |
| M-24 | Hardening di release | P3 | TODO | tutti |
| M-25 | Completamento runtime stdlib | P0 | DONE | M-07, M-08 |
| M-26 | `mesh`: import STL/OBJ come `Solid` | P2 | DONE | M-08, M-07 |
| M-27 | Dimensione fisica nei `Vec2/Vec3` | P1 | DONE: `Vec + Vec` e `Vec - Vec` controllati anche a runtime (`E4001`) | M-05 |
| M-28 | Curve e percorsi (`path`, `spline`, `arc`, `helix`, `offset_path`) | P1 | DONE | M-27, M-25, M-36 |
| M-29 | `sweep`, `loft`, `pipe` | P1 | DONE: fatti tutti e tre; `sweep`/`pipe` accettano percorsi chiusi (toro senza tappi; `twist` multiplo di 360deg, `scale` 1, altrimenti `E5310`; olonomia del frame distribuita sulla lunghezza d'arco; test `m29_closed_sweep`) | M-28 |
| M-30 | Layer Field (SDF): nodi IR `F*`, `field_from_solid`, `field_to_solid`, `blend`, `lattice`, `displace`. Si parte dallo spike M-30a | P1 | DONE: `max_cells`, nodi IR `FSphere`/`FTranslate`/`FSmoothUnion`/`FToSolid`/`FFromSolid`/`FOffset`/`FShell`/`FLattice`/`FDisplace`, `Value::Field`, `Ty::Field` e `field_to_solid` nel kernel (`field.rs`), builtin `field_sphere`, `smooth_union`, `field_to_solid(quality|cell)`, `move` su `Field`, `max_cells` propagato (`E5330`, `E5332`); `forma-spatial` fatto (BVH, distanza con segno, primo colpo, usato dal kernel); `field_from_solid`, `blend`, `lattice` (gyroide), `displace` (rumore, `seed` obbligatorio) | M-06, M-07, M-20, M-21, M-36, `forma-spatial` |
| M-31 | `refine`/`subdivide`, `smooth`, `simplify`, `remesh` (spike M-31a) | P2 | TODO | M-26, M-07 |
| M-32 | Deformazioni `twist`, `taper`, `bend`, FFD, `warp` | P2 | TODO | M-30, M-31 |
| M-33 | Offset, shell e fillet 3D via campi (nodi IR `Offset`/`Shell`/`Fillet` rimossi); `fillet`, `thicken`, `grow/shrink`; `offset` per tipo; `hollow(method: "offset")` | P1 | DONE: fatti `grow`/`shrink` e `hollow(method: "offset")` (via campo, nodi `FOffset`/`FShell`; `open` non supportato); fatto `fillet` globale (`kind` convex|concave|both, passi di campo con mesh intermedia, `m30_derived_fields`); fatti `thicken` (`side: "outer"|"inner"`, via `FShell`/`FOffset`, test `m33_thicken`) e `offset` per tipo (`Shape2` come prima, `Solid` come `grow`/`shrink`, `Path2` come `offset_path`); fatto anche `thicken(side: "both")` (fascia centrata, `FShell(FOffset(t/2))`); rimossi i nodi IR morti `Offset`/`Shell`/`Fillet` (mai costruiti: offset, svuotamento e raccordo 3D passano da `FOffset`/`FShell` e dalle mesh intermedie); resta `Chamfer` come `UnsupportedOp` | M-30 |
| M-34 | DFAM per forme organiche: `max_cells`, soglia triangoli per BSP, diagnostici con `help` | P2 | TODO | M-13, M-21, M-30 |
| M-35 | Esempi organici + test di determinismo (hash IR e STL identici su piu' run/OS, fallback vs manifold) | P2 | WIP: fatti lob_field e determinismo (piu' run, fallback vs manifold); fatto `bone_bracket` (smooth_union + lattice, con `--lenient`); fatti i test lenti `m35_bone_bracket` (validita' e determinismo, `#[ignore]`); fatto `vase_handle` (pipe + blend); resta altri OS; fatti lo scarto delle componenti sotto `cell^3` (`drop_small_components`, senza avviso) e `bone_bracket` a corpo unico (`k_join` 14 mm) | M-29, M-30, M-33 |
| M-36 | Registro unico dei builtin (`forma-builtins`) | P1 | WIP, vedi sotto | M-21 |
| M-37 | Documentazione per LLM | P1 | WIP, vedi sotto | M-36, M-21, M-22 |
| M-38 | Esportazione permissiva (`--lenient`): i diagnostici DFAM `P*` non bloccano l'STL; opzione per esportare mesh non chiuse con avviso `W9902` (uso Blender/render) | P1 | DONE: `--dfam CODICE=severita` e `--lenient` (`DfamConfig::set_lenient`: gli errori diventano warning, gli override espliciti vincono) fatti e testati (`forma-cli/tests/m38_lenient.rs`); `forma.toml [dfam]` gia' funzionante. `--allow-open-mesh` porta `E9900` a `W9902` (`open_mesh_code`, test `m38_open_mesh`); una mesh vuota resta `E9900` | M-13, M-15 |

## Milestone

- M0, M1 (cubo forato, staffa NEMA-17), M2 (`arduino_enclosure.forma`): DONE.
- M3 (CLI + MCP + docs): CLI fatta; mancano server MCP, reference e docs generati in CI.
- M3.5 (modellazione organica + documentazione per LLM, M-27..M-37): in corso. Esempi target: manopola con `loft` (fatta, `examples/knob_loft.forma`), vaso con maniglia a `pipe` (fatto, `examples/vase_handle.forma`), staffa "ossea" con campi e `lattice` (fatta, `examples/bone_bracket.forma`; stampabilita' da risolvere, `P0008`).
- M4 (rilascio): dopo M3.5.

Blocchi: nessuno.

## Esempi

- `examples/knob_loft.forma`: manopola con `loft`.
- `examples/vase_handle.forma`: vaso cavo (`revolve` di un profilo con parete) con maniglia a `pipe` lungo una `spline`, raccordata con `blend`; test `m35_vase_handle` (rapidi, nel gate).
- `examples/blob_field.forma`: maniglia a semi-ciottolo con campi SDF (`smooth_union`, `field_to_solid`) e base piana (`intersection`).
- `examples/bone_bracket.forma`: staffa "ossea" a doppio condilo: campi SDF (`smooth_union`, `field_to_solid`), riempimento gyroide (`lattice`) e POI taglio a z = 0 (`intersection`). Geometria valida, corpo unico (`k_join` 14 mm + scarto degli sliver); test lenti `m35_bone_bracket` (`#[ignore]`, in release); richiede `--lenient` per `P0002`/`P0004`/`P0005`.
- `examples/arduino_enclosure.forma`: milestone M2.
- `examples/control_box_kit.forma`: builda con kernel `auto` (Manifold) e `manifold`; con `--kernel fallback` da' `E9900` (limite del BSP su mesh dense, M-34). Restano avvisi DFAM `P0002` (Base) e `P0004` (Lid): non dimostrato che i `P0004` dipendano da altro.

## M-36: registro dei builtin

Fatto:
- Crate `forma-builtins`: 115 nomi con firma completa (modulo, parametri, tipo, default, ritorno) e tabella `DOCS` con `doc()` ed `example()`.
- `bind_positions` e `bind_any`: nome sconosciuto con "did you mean", duplicato, posizionali in eccesso, obbligatorio mancante, gruppi `ONE_OF`. Overload con `ALT_SIGS` e `find_all` (`slice`, `move`, `rotate`, `ellipse`, `area`).
- `enforce_bind` in `call_builtin` rifiuta la chiamata prima dell'esecuzione (opt-out `FORMA_BIND_ENFORCE=0`). Controlla nomi, numero, tipo (`kind_accepts`), dimensione (`dim_error`) ed enumerati (`check_value`). Le funzioni `fn` dell'utente seguono le stesse regole (`bind_user_args`).
- Codici: `E5311` nome sconosciuto, `E5312` duplicato, `E5313` obbligatorio mancante o `ONE_OF` violato, `E5315` posizionali in eccesso, `E4010` tipo o dimensione, `E4012` numero nudo senza unita', `E4013` enumerato non valido.
- Regola dei posizionali: contati in ordine fra i soli posizionali.
- Kind: `Length` e `Angle` con dimensione; `LengthList` e `ShapeList` (`loft.at`, `union`, `intersection`); ritorni tipizzati `BBox`, `Volume`, `Area`, `Mass` per `bbox`, `volume`, `area`, `mass`. `kind_accepts` controlla `Value::BBox` e `Qty` con la dimensione giusta.
- `range` con default; `min`/`max`/`clamp` verificano la dimensione; `sin/cos/tan` richiedono un angolo.
- Typeck guidato dal registro (via `bound_arg`) per `box`, `extrude`, `revolve`, trasformazioni, pattern e `slice`.
- Test di coerenza: `names_read.rs` (ogni nome dichiarato e' letto dall'evaluator), `param_effects.rs` (ogni parametro opzionale cambia il risultato; un nuovo parametro va aggiunto a `CASES`), `m36_registry_examples_compile` (ogni esempio del registro compila), `sync_test.rs` (registro = resolver). Test `m36_*` in `p0_pipeline.rs` e `m36_kinds.rs`.

Da fare:
2. Typeck guidato dal registro per il resto del `match fn_name`: `norm`, `distance`, `dot`, `abs/min/max/clamp/lerp/round_to`, `range/linspace`, `union/hull/intersection`, `vec2/vec3`, `offset`. `Sig.ret` non basta (`Kind::Solid` non distingue body da void, molti ritorni `Any`). Il typeck non usa ancora `check_value` per gli enumerati.
3. Usare `BBox/Volume/Area/Mass` anche come parametri; `hull` come `ShapeList` se accetta solo solidi; `sign` e' `Int` nel typeck; `polar_pattern.axis` e' `Any`.
4. Potare i `unwrap_or`/`opt_f64` ridondanti per i parametri non `Any`.
5. Estendere `sync_test` al typeck; rigenerare sonda ed esempi dal registro; poi vietare dichiarazioni fuori dal registro.
6. Definizione di "fatto" per un builtin nuovo: voce nel registro + esempio che compila + diagnostico con `help` + riga nel cookbook se introduce un concetto + caso in `param_effects` per ogni parametro opzionale.

Incoerenze di firma note (da risolvere o documentare):
- `ellipse([a, b])` usa dimensioni totali, `ellipse(rx, ry)` usa raggi.
- Diametro posizionale e raggio solo col nome in `cylinder`, `capsule`, `ngon`, `sphere`; in `cylinder` `d2`/`r2` non numerici sono ignorati.
- `ngon` con `circumscribed: true`: il raggio dato e' quello inscritto.
- `floor/ceil/round` perdono la dimensione; `pow(2, 0.5)` da' "missing `n`"; `cross` da' sempre `Vec3<Length>`; `lerp/abs/min/max/clamp/round_to` restituiscono il tipo del primo argomento.
- `revolve`: `angle` non numerico vale 360deg; senza `segments` il numero e' calcolato su un raggio fisso di 20 mm. `polyhedron`: facce con piu' di 3 indici triangolate a ventaglio.
- `union/hull` con ruoli misti: errore `(E4203)` in parentesi ma esce `E5310`. `union`, `intersection`, `hull` perdono ancore e `print`; `symmetric` non specchia le ancore e azzera `print`; `axis` non testuale vale `"x"`.
- `volume`/`mass` usano il volume assoluto; `center_of_mass` da' sempre `Vec3<Length>`; ogni misura costa una valutazione.
- `frame` sostituisce in silenzio i valori non vettoriali; `standoff`/`tol` trattano come 0 `hole_d`, `plus`, `minus` non numerici.
- `==` fra tipi diversi e' falso senza errore; `5mm == 5` e' vero a runtime ma `E4001` nel typeck; `drill` senza `depth` fora passante senza avviso; `a + b` sui solidi perde le ancore.
- `fit` e' l'unico che da' errore (`resolve_fit_gap`).
- `E4010` su `Record` stampa solo "expected Record, found Record" (`Display` deve elencare i campi).
- `E2001` "incompatible pragma version" senza `help`; le versioni 1.0, 1.1, 1.2 hanno la stessa semantica.
- Stampante sconosciuta in `process`: ricade su 256^3 senza avviso (valutare `W5301`). `meta` (`title`, `intent`, `author`) non e' mai letto.
- `bind_user_args` duplica `bind_positions`; i default delle `fn` sono valutati nell'ambito del chiamante.

## M-37: documentazione per LLM

Obiettivo: un LLM che non conosce Forma produce codice che compila al primo colpo e, se sbaglia, si corregge dai diagnostici. Fonte unica: codice e test.

Fatto:
- `docs/language.md` v1.7, con test che compila i blocchi `forma`.
- `forma docs` e `forma builtins --json` generati dal registro.
- Formato di correzione: `check --json` e `check --fix`.

Da fare:
1. `docs/language.md`: verificare con test le avvertenze matematiche (`floor/round`, `pow`, `sin/cos`); rileggere gli errori di `call_user_fn`; ridurre a 3-4k token con l'indice delle firme generato dal registro.
2. Reference generata per modulo e per "cosa vuoi fare" (tag).
3. Cookbook `docs/cookbook/*.forma`: 30-50 ricette compilate in CI con asserzioni sul report, inclusi i tre esempi target M3.5.
4. Errori comuni e anti-pattern (parole chiave come identificatori, unita' mancanti, `vec3(10, 20, 30)`, nomi di argomento sbagliati).
5. Bundle `llms-min.txt` e `llms-full.txt` generati in CI, con dimensione in token nel log.
6. Risorse e prompt nel server MCP (M-19).
7. Contenuto per il ciclo di correzione: `help` per ogni codice, `fixes` meccanici (unita' mancante, parola chiave come identificatore), sezione della guida su come leggere il JSON dei diagnostici.
8. README riscritto dal codice (installazione, CLI reale, esempio verificato in CI, link a guida e cookbook; oggi ha segnaposto `OWNER` e licenza `DA_DEFINIRE`).
9. Misura (M-23): compiti campione con e senza bundle, compile rate e pass@1.

## Modellazione organica (M3.5): decisioni

1. API a due livelli. Livello 1 (per LLM): funzioni Solid->Solid o Shape2/Path->Solid con parametri nominati e default (`blend`, `fillet`, `thicken`, `grow/shrink`, `lattice`, `displace`, `taper/twist/bend`, `loft`, `sweep`, `pipe`, `spline`, `helix`), senza campi ne' griglie. Livello 2: tipo `Field` (`field_sphere`, `smooth_union`, `field_from_solid`, `field_to_solid`). Nessuna sintassi nuova.
2. Risoluzione automatica ma deterministica: `quality: "draft"|"normal"|"fine"` determina `cell_size` dal bbox analitico; il valore risolto entra nell'hash e nel report; `cell` esplicito possibile.
3. `Field` e `Path` sono nodi IR (`IrOp::F*`, `IrOp::Path`) con `Value` e `Ty` dedicati; ogni nuovo `IrOp` va in `for_each_child`, hash, kernel, `analytic_bounds`, analisi. I costruttori rifiutano NaN e infiniti.
4. Ogni generatore torna un `Solid` 2-manifold con normali uscenti (`is_valid_solid()`), con test sul volume con segno.
5. `smooth`/`smooth_by_normals` di Manifold non sono usati per default (mesh diverse fra backend). Un'operazione passa a Manifold solo con test di equivalenza dopo `canonicalize` (candidati: `simplify`, `refine` lineare).
6. Nuovo crate `forma-spatial`: BVH con punto piu' vicino, distanza con segno, primo colpo; usato da `forma-kernel` e `forma-analysis`.
7. Determinismo numerico nei campi: solo operazioni IEEE esatte, `sin/cos/exp` dal crate `libm`, nessuna riduzione parallela non ordinata, tabelle di meshing fisse, PRNG in un crate di basso livello, `seed` obbligatorio in `displace`/`noise`.
8. Booleane fra mesh dense: non via BSP; comporre nel dominio del campo o usare Manifold. In `fallback` sopra una soglia di triangoli, diagnostico (M-34).
9. `max_cells` in `LimitsConfig` (struct, `Default`, `set`, messaggio, `apply_to_eval`, `EvalOptions`, `[limits]` di `forma.toml`, `--limit`); `field_to_solid` rispetta `max_triangles` e `timeout_ms`; nuovi diagnostici con `help` e nel catalogo.
10. Nomi: `offset` smista per tipo; un solo nome per "svuota": `hollow` con `method: "bbox"` (default) o `"offset"` (via `IrOp::Shell`), nessun `shell` pubblico. Parametro dimensione = `size`, raggio = `r`, diametro = `d`.
11. Spike M-30a: `field_sphere` + `smooth_union` + `field_to_solid` end-to-end (IR, hash, STL), determinismo, volume con segno, tempi su griglia 200^3 incluso `canonicalize` su ~1M triangoli. Si procede con M-30/M-32/M-33 solo se passa.
12. Sweep: frame a minima rotazione deterministici (fatto); per curve strette, `pipe` come SDF di capsule lungo la polilinea.

Rischi: determinismo cross-platform dei campi; esplosione di triangoli/celle; prestazioni di `canonicalize` e BSP su mesh dense; raccordi via SDF che arrotondano dettagli voluti; circa 60 builtin nuovi ingestibili senza M-36.

## Spike M-30a (superato, 27/11)

Modulo isolato `crates/forma-kernel/src/field.rs`: albero SDF (`Sphere`, `Translate`, `SmoothUnion`) e marching tetrahedra su griglia Kuhn, solo operazioni IEEE esatte. Nessun nodo IR, nessun evaluator.

Criteri di superamento:
1. Mesh chiusa 2-manifold con volume con segno positivo (sfera entro 2% del valore analitico). Test: `sphere_has_signed_volume_and_is_valid_solid`, `smooth_union_is_valid_and_bigger_than_one_blob`.
2. Determinismo: due esecuzioni identiche, anche dopo `canonicalize`. Test: `meshing_is_deterministic`.
3. Tempi su 200^3 incluso `canonicalize`: `cargo test -p forma-kernel --release field:: -- --ignored --nocapture`. Risultato: meshing 0.81 s, canonicalize 0.98 s, 743076 triangoli, volume 275540.6, mesh valida. Senza il clamp di `t` in [0.001, 0.999] la mesh risultava non valida dopo `canonicalize` (18 s). `stitch_t_junctions(5e-4)` da solo la rende non valida; `canonicalize` la ripristina (soglia 2e-4 + `repair_after_quantization`): fragile, da verificare con celle fini (test `canonicalize_keeps_field_mesh_valid_across_cells`, `canonicalize_fine_cells_report`). Per celle < 1 mm `t` e' limitato a 1e-3/cell (distanza minima assoluta 1e-3 mm, sopra la soglia di weld); test `canonicalize_keeps_fine_lattice_valid`.
4. `max_cells` rispettato (`max_cells_is_enforced`).

Passato: integrazione (nodi `IrOp::F*`, `Value::Field`, `Ty::Field`, `field_to_solid`, `max_cells` in `LimitsConfig`) e poi M-30, M-32, M-33, M-35.
## Debito aperto
- Sweep chiuso: nessun controllo di auto-intersezione globale (solo curvatura locale); la correzione dell'olonomia e' lineare sulla lunghezza d'arco, quindi la sezione puo' ruotare in modo non uniforme su percorsi molto non planari.
- Overload `offset` con `join` su un solido: `bind_any` riporta l'errore della prima firma (`E5311` su `quality`) invece di `join`; da far scegliere la firma in base al tipo del primo argomento.
- `offset` su `Path`: l'argomento con nome `shape:` non e' accettato (il ramo `Path2` legge `path`); da unificare in `eval_offset_path`. La firma `Path` dell'overload nel registro usa `Any` (da stringere se esiste un `Kind` per i percorsi).
- Gate (28/11, debug): 158 s con profilo `dev` ottimizzato (prima 479 s). Restano lenti `m30_derived_fields` (60 s) e `param_effects` (31 s); in release 40 s e 24 s. Se il gate torna a pesare: `lattice`/`displace` e `param_effects` in `#[ignore]` e job `ci-full` in release con `--include-ignored`.
- Test lenti (`#[ignore]`), da eseguire in release: `cargo test --release -p forma-core --test m35_bone_bracket -- --ignored bone_bracket_is_closed bone_bracket_is_deterministic` (il terzo, `bone_bracket_is_a_single_connected_body`, ora e' attivo (corpo unico)). Valutare un profilo `ci-full` che li includa e un gate rapido senza.
- `lattice` + `intersection`: la mesh puo' avere pochi bordi aperti (`W9900`, es. taglio a 0.3 mm). `lattice` su corpi chiusi interi e' valido. `lattice` su un corpo con faccia piana a z minimo da' `E6105` (varia cella, periodo e spessore).
- `bone_bracket`: i `P0008`/`P0009` venivano da un collo non connesso (`smooth_union` con `k_join` 9 mm lasciava ~2.8 mm di vuoto fra lobo e fusto) e da sliver da 24 triangoli del meshing; risolti con `k_join` 14 mm e `drop_small_components`. Restano `P0002` (sporgenze), `P0004` (pareti < 0.8 mm, fino a 0.1 mm) e `P0005` (gap 0.12 mm, nuovo col collo largo): proprieta' della lamina gyroide (`GYROID_GRAD`, `thickness`). Idea scartata: `lattice(skin:)` non collegava nulla e aumentava gli sliver.
- `drop_small_components` (soglia `cell^3` sul volume assoluto) segnala con `W9903` (`KernelStats::dropped_components`, `note_kernel`, entrambi i backend). Il contatore e' cumulativo per kernel: con piu' parti nello stesso kernel l'avviso si ripete con lo stesso numero (come `I9901`); da rendere per parte. Il `help` e' solo nella voce i18n.
- DFAM: tutti i diagnostici puntano a `1:1`; serve la posizione sorgente della parte.
- Guida: `use std::fasteners::screw_hole;` senza `*` non verificato.
- Diagnostici: `E9901` (mesh capovolta) irraggiungibile da sorgente, coperto solo dai test del kernel; parole chiave usate come identificatori danno `E2001` senza `help`.
- M-05: `.origin` su `Frame` da' `E4040`; regressione `m27_for_body_vec2_literal_keeps_vec2` per un caso `for` con `[a, b]`.
- `mesh`: non ripara mesh aperte; i triangoli degeneri scartati non danno avviso.
- Kernel: il BSP `fallback` lascia boundary edge su mesh dense (M-34); `KERNEL.md` e' datato (precede il volume con segno).
- Kernel: `field_from_solid` con `--kernel manifold` valuta il solido sorgente col BSP, non con Manifold.
- Pulizia: commenti con caratteri corrotti (mojibake) in `sync_test.rs`, `probe_builtins.rs`, `value.rs`, `KERNEL.md`, `mesh.rs`, `forma-units/src/lib.rs`, `core_fns.rs`, `wasm.rs` e altri; riferimenti `Â§x` alla spec obsoleta in `ast.rs`, `dfam.rs`, `core_fns.rs`, `stdlib.rs`.
- Sonda `probe_builtins.forma`: chiamate scritte a mano, da rigenerare dal registro; `min`/`max` con lista non esistono (da decidere).
- `examples/aereo.forma` rimosso; `test.forma` in root e' un file personale non tracciato.

## CI e hardening

Fatto: `.gitattributes` (LF), `rustfmt.toml`, `rust-cache`, toolchain `1.100.0`, `deny.toml` (advisories e sources), wasmtime 51, job `check`, `manifold` e `deny`.

Da fare: eseguire il job `manifold` su GitHub; rivedere `rust-version = "1.85"`; job per la sonda (nessun `E9910`, STL 2-manifold); test comparativo fallback vs manifold su `arduino_enclosure`; test end-to-end CLI/env/TOML per `--kernel` e `I9901`; verificare la sezione `[limits]` di `forma.toml`.

## Prossimi sprint

- Sprint 8 (in corso): `control_box_kit` (`P0004` sul Lid); M-27 residuo; hardening CI e M-02; M-16 -> M-19 (MCP); M-21 (severita', fixture).
- Sprint 9: M-36 (typeck da registro), bozza M-37 con guida breve e primo cookbook; spike M-30a anticipato (decide M-30/M-32/M-33/M-35).
- Sprint 10: M-29 (vaso con maniglia, percorsi chiusi), `forma-spatial`, spike M-30a.
- Sprint 11: M-30 completo (se lo spike passa) con `blend`, `lattice`, `displace`; M-31.
- Sprint 12: M-33, M-32, M-34.
- Sprint 13: M-35, M-22 sulla stdlib completa, M-37 finale (bundle, `forma docs`, MCP), baseline M-23.
