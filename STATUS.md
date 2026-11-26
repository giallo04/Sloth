# Forma — Stato

Stati: TODO · WIP · REVIEW · DONE · BLOCKED. Priorità: P0 > P1 > P2 > P3.

| ID | Modulo | Pri | Stato | Agente | Dipende da |
| --- | --- | --- | --- | --- | --- |
| M-00 | Spike WASM + Manifold | P0 | DONE | Claude (sprint 5) | — |
| M-01 | Workspace, CI, diag, units | P0 | DONE | Claude (sprint 3) | M-00 |
| M-02 | Lexer | P0 | WIP | Claude (sprint 3) | M-01 |
| M-03 | Parser, AST, formatter | P0 | DONE | Gemini (sprint 2) | M-02 |
| M-04 | Resolver | P0 | DONE | Gemini (sprint 2) | M-03 |
| M-05 | Type checker | P0 | DONE (debito: vedi «Note prova aereo»; fix `ParamRange` in sprint 6) | Gemini (sprint 2) | M-04 |
| M-06 | IR, hash-consing | P0 | DONE | Gemini (sprint 2) | M-01 |
| M-07 | Kernel Manifold, tassellazione | P0 | DONE | Gemini (sprint 2) | M-00, M-06 |
| M-08 | Evaluator + stdlib base | P0 | **WIP** (riaperto 26/11/2026: 26 builtin ancora non implementati dopo il gruppo A, vedi M-25) | Gemini (sprint 2) | M-05, M-06, M-07 |
| M-09 | Profili, tolleranze | P1 | DONE | Gemini (sprint 2) | M-08 |
| M-10 | Features, fasteners, enclosure | P1 | DONE | Gemini (sprint 2) | M-08, M-09 |
| M-11 | Exporter STL + report | P0 | DONE | Gemini (sprint 2) | M-07, M-08 |
| M-12 | Testo + font | P2 | TODO | — | M-08 |
| M-13 | Analyzer DFAM | P1 | DONE | Claude + Gemini (sprint 4) | M-07, M-09, M-11 |
| M-14 | Orienter + plate | P1 | DONE | Claude + Gemini (sprint 4) | M-13 |
| M-15 | Core + host + CLI base | P0 | DONE | Gemini (sprint 2) | M-08, M-11 |
| M-16 | Anteprima PNG | P2 | TODO | — | M-13, M-15 |
| M-17 | calibrate | P2 | TODO | — | M-12, M-15 |
| M-18 | Host JS e distribuzione | P2 | TODO | — | M-15 |
| M-19 | Server MCP | P2 | TODO | — | M-15, M-16 |
| M-20 | Limiti, isolamento, --jobs | P1 | DONE | Gemini (sprint 5) | M-15 |
| M-21 | Catalogo diagnostici | P2 | TODO | — (pianificato sprint 5) | M-05, M-08 |
| M-22 | Docs generati | P2 | TODO | — (pianificato sprint 5) | M-21 |
| M-23 | Valutazione LLM, benchmark | P3 | TODO | — | M-19, M-20, M-22 |
| M-24 | Hardening di release | P3 | TODO | — | tutti |
| M-25 | Completamento runtime stdlib (strato Shape2, core, misure, rounded/chamfer, trim/capsule/polyhedron) | P0 | **WIP** (fase 0 quasi chiusa, gruppo A fatto; fase 2: 2a scritto, da integrare) | Claude (sprint 6) | M-07, M-08 |

**Milestone:** **M0 = DONE** (backend Manifold/WASM con fallback BSP per singola operazione integrato; fmt, clippy, test e deny verdi) · **M1 = DONE** (cubo forato + staffa NEMA-17 compilano con STL binario e report JSON verificati via `cargo test --release --workspace`) · **M2 = DONE** (`examples/arduino_enclosure.forma` compila e genera `arduino_base.stl` + `arduino_lid.stl` + report JSON verificato con analisi DFAM) · M3 = CLI+MCP+docs · M4 = rilascio.

> **Nota (26/11/2026):** M1 e M2 sono verificate sugli esempi esistenti, che non usano lo strato Shape2 (`rect`, `circle`, `polygon`, …). Un modello con profili personalizzati (`examples/aereo.forma`) non compila ancora: vedi M-25 e «Note prova aereo».

**Blocchi:**
- Nessun blocco aperto. **M-00 chiuso in sprint 5** (era BLOCKED): vedi «Note sprint 5 — M-00».
- **M-08 riaperto (WIP)** per i builtin non implementati nel runtime: non blocca la CI (i test esistenti non li usano), ma blocca modelli realistici, gli `assert` di `assembly` (`no_overlap`, `min_distance`, …) e la verificabilità (P7). Piano in «Forma — Piano di sprint: completamento runtime della stdlib».

**CI / debito operativo**
- Ultima verifica verde completa (dopo l'integrazione M-00): `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (81 test passati, 0 falliti; 2 ignorati: `boolean_work_report` e un doctest di `trace.rs`) e `cargo deny check`. L'aggiunta di `wasmtime` 17.0.3 porta molte dipendenze transitive (disponibile la 51.0.0: valutare l'aggiornamento).
- **Verifica dopo le modifiche di sprint 6 (gruppo A, `E9910`, sync test):** `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings` e `cargo test --workspace` verdi (forma-eval: 12 test). **Non ancora rieseguito `cargo deny check`.** Da rieseguire tutto dopo l'integrazione di exit code 70, `ParamRange` e `shape2`.
- **Chiusura wiring M-13/M-14 (sprint 4):** completati tutti i 6 punti residui di M-13 e M-14 (`print { orient, supports, bodies, material, layer, min_wall, overhang, max_bridge }`, `process { plate_gap, build_volume, … }`, `PartReport` con `orientation` e `dfam`, `plate` shelf packing con `FRM-P0001` (`Severity::Error`) e `data.plate`, override `forma.toml [dfam]` nella CLI, fixture e test end-to-end su `arduino_enclosure.forma`).
- **Hardening CI (residuo S4-0 → Sprint 5):**
  - verificare/consolidare `.gitattributes` (`* text=auto eol=lf`), `rustfmt.toml` (`newline_style = "Unix"`) e `rust-toolchain.toml` (versione fissa, es. `1.89`) per allineare Windows e CI Linux;
  - opzionale: `Swatinem/rust-cache@v2` nel workflow `ci`.
- **CI e Manifold (residuo):** decidere se il workflow `ci` compila anche con `--features manifold` (richiede `manifold.wasm` disponibile in CI) o solo in un job dedicato.
- **Lint con toolchain recente:** clippy (rust 1.100) ha segnalato `collapsible_match` in `forma-kernel/src/bounds.rs`, corretto con guardie sul `match`. Fissare la versione in `rust-toolchain.toml` per evitare nuovi lint a ogni aggiornamento.
- **Test di sincronia resolver/typeck/runtime:** **scritto** (`forma-eval/src/sync_test.rs`, lista `UNIMPLEMENTED` con 26 nomi da svuotare). Resta da collegarlo ai docs generati (M-22). Il typeck non è ancora confrontato con il resolver: solo resolver ↔ runtime.
- **Sonda dei builtin in CI (da fare):** aggiungere `probe_builtins.forma` (121 `part`, una per funzione) a `tests/` e farla girare in CI; criterio: nessun `FRM-E9910` e tutti gli STL 2-manifold.

**Note sprint 1**
- **M-01 DONE (chiuso in sprint 3)** — vedi «Note sprint 3».
- **M-02 WIP** — lexer completo §6.3/§8.2: tutti i codici E1001–E1008 con test (20 test in `tests/lexer.rs`), fixture `tests/diag/E100x/`, fix machine verificati, token `VERSION` distinto da `Num`, esponenti, `_` nelle cifre, doc-comment, spans in byte. Fuzz deterministico (3000 input, nessun panic). Cargo-fuzz harness pronto in `crates/forma-syntax/fuzz/`, in attesa del run di 5 minuti per passare a DONE.

**Note sprint 2** — M-03…M-11, M-15 DONE. *(M-08 riaperto il 26/11/2026, vedi «Note prova aereo».)*

**Note sprint 3**
- **M-01 DONE** — chiusura del debito tecnico P0:
  - **i18n `it`** in `forma-diag`: `Lang { En, It }`, `localize()`, `severity_str()`, `SourceFile::render_lang()`. 9 codici tradotti (E1001, E1002, E4012, E5001, I5001, W2001, W3001, W5201, W5401), fallback inglese per gli altri.
  - **schema JSON** via `schemars`: `schema_json_pretty()`, `report_schema_json_pretty()`, esposti da `forma schema [diagnostic|report]`.
  - **`forma-cli`**: `--lang en|it` su `build`/`check`/`fmt`, `FORMA_LANG`, sottocomando `schema`.
  - **Test**: 46 test totali, 11 in `forma-diag`.
  - **Debito residuo (codice)**: messaggi interpolati (E2001, E9900, W9900, E6105, E7001, E7002) ancora in inglese finché `Diagnostic` non avrà `data` completo (M-21); idem `help:`.
- **M-02 WIP** — fuzz harness `cargo-fuzz` pronto (`fuzz_lexer`, `lexer.dict`, `README.md`, workflow `fuzz.yml` con `workflow_dispatch` + cron settimanale, non blocca le PR).
  - **Per chiudere DONE**: `cd crates/forma-syntax/fuzz && cargo +nightly fuzz run fuzz_lexer -- -max_total_time=300 -dict=lexer.dict` oppure lanciare il workflow `fuzz` da GitHub Actions.

**Note sprint 4**
- **M-13 DONE + M-14 DONE — `forma-analysis` e cablaggio completo in `forma-eval`, `forma-export`, `forma-core` e `forma-cli`**.
  - **Crate `forma-analysis`**: `geom` (regioni per spigolo, inviluppo convesso, rettangolo minimo, baricentro), `bvh` (mediana, tie-break per indice, ordine fisso), `overhang` (P0002/P0003), `thin` (P0004/P0005), `base` (P0006–P0009), `P0001` e `P0010` in `analyze()`, `orient` (`as-modeled`/vettore/`auto`, punteggio §13.4), `plate` (shelf packing §13.5).
  - **Cablaggio completo (`forma-eval`, `forma-export`, `forma-core`, `forma-cli`):**
    - `PrintSettings` estratte da `print { orient, supports, bodies, material, layer, min_wall, overhang, max_bridge }` e propagate sui `SolidVal` (preservate dalle trasformazioni, scartate dai booleani §10.1);
    - `ProcessInfo` esteso con `plate_gap`, `build_volume`, `overhang`, `max_bridge`, `min_wall`, `supports`, `bodies`;
    - `PartReport` esteso con `center_of_mass`, `orientation: { mode, rotation }` e `dfam: { contact_area_mm2, components, min_wall_mm, overhang_area_mm2 }`;
    - `plate` risolto in `build_source` con orientamento per elemento, replicazione `copies`, shelf-packing `forma_analysis::plate::pack`, generazione STL composito ed emissione di `FRM-P0001` (`Severity::Error`) con `data.plate` in caso di overflow del piano;
    - lettura sezione `[dfam]` da `forma.toml` in `forma-cli` (`FRM-E8001` su valori invalidi);
    - suite end-to-end verde in `crates/forma-core/tests/p0_pipeline.rs` (`m13_dfam_rules_positive_and_negative_fixtures`, `m14_print_orient_auto_and_forbid_supports`, `m14_plate_packing_and_overflow_p0001`, più verifiche DFAM in `milestone_m2_arduino_enclosure_builds_base_and_lid`).
  - Interpretazioni confermate: A_sbalzo = area delle regioni che producono diagnostico; i candidati d'asse senza cluster hanno area 0 nell'ordinamento; P0003 non ha soglia di area minima.

**Note sprint 5**
- **M-20 DONE — Limiti di esecuzione, isolamento per-artefatto ed esecuzione parallela `--jobs`**:
  - **`forma-core` (`limits.rs` + `build_source`):** aggiunta configurazione `LimitsConfig` (`max_steps`, `max_loop_iterations`, `max_triangles`, `timeout_ms`) con validazione CLI/TOML; parallelizzazione per-artefatto tramite `rayon` con thread pool configurabile via `--jobs <N>` e raccolta ordinata per indice di dichiarazione (output STL, `report.json` e diagnostici bit-per-bit deterministici al variare di `--jobs`).
  - **`forma-eval` (`evaluate_globals` + `evaluate_artifact`):** separazione tra valutazione dello scope globale (`GlobalEvalState` con `base_arena: IrArena` condivisa in sola lettura) ed esecuzione isolata per singolo artefatto (`SingleArtifactOutput` con `IrArena` clonata, kernel dedicato creato da `KernelFactory`, contatori `steps`, `deadline` per `timeout_ms` → `E9004` e diagnostici locali). Un artefatto che supera i limiti fallisce isolatamente senza abortire gli altri artefatti del modulo.
  - **`forma-cli`:** supporto ai flag `--jobs <N>` (`-j`) e `--limit <k>=<v>` e lettura della sezione `[limits]` da `forma.toml` (`FRM-E8001` su chiavi/valori invalidi).
  - **Test:** verifiche end-to-end verdi in `crates/forma-core/tests/p0_pipeline.rs` (`m20_parallel_jobs_is_deterministic`, `m20_per_artifact_limit_isolation`).
- **M-00 DONE — Backend Manifold (WASM) integrato e verificato**:
  - **Nuovo crate `forma-kernel-manifold`:** `ManifoldKernel` esegue Manifold come modulo WASM (`wasm32-wasi`, API C, single-thread) dentro `wasmtime`. Le primitive sono tassellate da `forma-kernel` (bbox analitico invariato) e importate con saldatura dei vertici coincidenti (`weld_vertices`, necessaria per l'apice dei coni); trasformazioni, unione, differenza, intersezione e hull girano in Manifold. `probe()` verifica all'avvio che il modulo si compili e si istanzi.
  - **Fallback BSP per singola operazione:** se un'operazione fallisce in Manifold (mesh non importabile, `ManifoldError`, trap WASM), solo quel nodo IR viene rieseguito con il BSP partendo dalle mesh dei figli e il risultato è reimportato in Manifold. Gli errori di validazione (`InvalidDimensions`, `UnsupportedOp`) non vanno mai in fallback e coincidono con quelli del kernel BSP. Modalità stretta con `with_fallback(false)` → `KernelError::Backend(..)`.
  - **`forma-kernel`:** aggiunti `KernelError::Backend(String)`, i contatori `KernelStats { manifold_ops, fallback_ops, conversions }` e il metodo `GeometryKernel::stats()` (default a zero).
  - **`forma-eval`:** nuovo modulo `kernel_factory` (`KernelFactory`: `Clone + Send + Sync`, un kernel nuovo per artefatto, quindi compatibile con `--jobs`); `EvalOptions.kernel`; `EvalContext.kernel` ora è `&mut dyn GeometryKernel`.
  - **`forma-core`:** nuovo modulo `kernel` con `KernelChoice { Auto, Manifold, Fallback }`, `default_kernel_name()` e `note_kernel()`; `BuildOptions.kernel`; feature Cargo `manifold` (senza feature la build usa solo il BSP). Nuovi diagnostici: `I9901` (operazioni ricadute da Manifold su BSP, per parte e per plate) e `E6106` (backend richiesto non disponibile).
  - **`forma-cli`:** flag `--kernel auto|manifold|fallback`, variabile `FORMA_KERNEL`, sezione `[kernel] backend = ...` in `forma.toml` (precedenza: flag > env > `forma.toml` > default `auto`); `forma version` riporta il backend effettivo della build; valori invalidi → `FRM-E8001` (exit code 3 per `FORMA_KERNEL`, 2 per il flag).
  - **Applicazione delle modifiche:** tramite `apply_manifold_patches.py` (tutto o niente, LF/CRLF).
  - **Esito test (`cargo test` workspace):** tutto verde, inclusi i 7 test di `forma-kernel-manifold` e le 11 prove di `p0_pipeline.rs`. `m20_parallel_jobs_is_deterministic` era fallito solo perché i due build usavano nomi file diversi (`arduino_1.forma`/`arduino_4.forma`), che finiscono negli span dei diagnostici; corretto usando lo stesso nome file. STL, volumi e ordine dei diagnostici erano già identici tra `--jobs 1` e `--jobs 4`.
  - **Correzioni clippy:** `wasm.rs` — `from_mesh`/`to_mesh` rinominati `import_mesh`/`export_mesh` (`wrong_self_convention`); `lib.rs` — closure ridondanti rimosse (`csg_union_many`, `csg_hull`); `forma-kernel/src/bounds.rs` — `validate_primitive` riscritto con guardie sul `match` (`collapsible_match`, comportamento invariato); import `GeometryKernel` inutilizzato rimosso da `forma-core`.
  - **Test nel crate** (`forma-kernel-manifold`): volume e chiusura della piastra forata identici al BSP, unione con rialzi (volume esatto 9412.198 mm³), determinismo e cache, errori identici al BSP, fallback per singola operazione con guasto iniettato, modalità stretta, cono senza fallback.
  - **Chiusura:** `cargo test` workspace verde, `wasm.rs` e `manifold.wasm` nel crate, `Cargo.toml` collegati, fmt/clippy/deny verdi.
  - **Residui non bloccanti (da fare):**
    1. verificare l'equivalenza dei risultati su `examples/arduino_enclosure.forma` tra `--kernel fallback` e `--kernel manifold` (volumi, report, determinismo al variare di `--jobs`);
    2. aggiungere test end-to-end in `p0_pipeline.rs` per `--kernel`, `FORMA_KERNEL`, `[kernel]` e `I9901`;
    3. valutare l'aggiornamento di `wasmtime` (17.0.3 → 51.0.0) e un job CI con `--features manifold`.
  - **Debito:** `I9901` ed `E6106` vanno inseriti nel catalogo diagnostici (M-21) con traduzione `it`.

**Note prova aereo (26/11/2026) — M-08 riaperto, nuovo M-25**
- **Prova:** `examples/aereo.forma` (aereo ad elica, 7 parti: fusoliera `revolve`, ala/coda `extrude` con `offset`/`scale`, elica con `twist` e `polar_pattern`, carrello, ruote, `assembly` con asserzioni di interferenza, `plate`). `forma check` passa; `forma build` fallisce con `FRM-E5310: builtin … not yet implemented in runtime`.
- **Sonda:** `probe_builtins.forma` (121 `part`, una per funzione o variante) elencava **33 funzioni (34 overload) non implementate nel runtime**, benché note a resolver e typeck:
  - **core (15):** `sign`, `round_to`, `lerp`, `range`, `linspace`, `sum`, `reverse`, `slice` (lista), `rand`, `dot`, `cross`, `norm`, `normalize`, `distance`, `angle_between` — **implementate in sprint 6 (gruppo A)**;
  - **Shape2 (6):** `rect`, `circle`, `ellipse`, `ngon`, `polygon`, `slot2d`;
  - **solidi e operazioni 3D (5):** `capsule`, `polyhedron`, `trim`, `project`, `slice` (solido);
  - **arrotondati (2):** `rounded_box`, `chamfer_box`;
  - **misure (6):** `center_of_mass`, `min_distance`, `overlap_volume`, `no_overlap`, `contains`, `component_count`.
- **Corretto dal test di sincronia (26/11/2026):** `extrude`, `revolve`, `offset`, `round2` **non sono «da riverificare»: nel runtime non esistono**. Il test `sync_test::declared_builtins_match_runtime` mostra 26 builtin dichiarati e non implementati (non 33 né 18): Shape2 (`rect`, `circle`, `ellipse`, `ngon`, `polygon`, `slot2d`), operazioni 2D (`extrude`, `revolve`, `offset`, `round2`), solidi (`capsule`, `polyhedron`, `trim`, `project`, `mesh`), arrotondati (`rounded_box`, `chamfer_box`), misure (6), testo (`text`, `text2d`, `text_cut`, fuori sprint, M-12). `slice(Solid)` non è rilevabile dal test (risponde `E9910` solo con un argomento `Solid`).
- **Ancora da riverificare dopo lo sblocco:** `pocket`, `area(Shape2)`, trasformazioni/booleani su `Shape2`, `hollow`, `symmetric`, `torus`, `hull` con un elemento, `box_with_lid`. Rilanciare la sonda leggendo **tutti** i diagnostici.
- **Debito emerso (non funzioni):**
  - **M-05:** `param Length … in a..=b [step s]` produceva `FRM-E4010` («expected Int»). **Causa localizzata nel typeck** (`ExprKind::Range` impone `Int` agli estremi); l'evaluator (`forma-eval/src/lib.rs`, ramo `ItemKind::Param`) valuta già `start` ed `end` direttamente e controlla il valore nel range con `E5402`, quindi non richiede modifiche. Patch typeck pronta, vedi «Sprint 6 — avanzamento».
  - **M-05 / spec §6.5:** `.origin` (e gli altri campi) su `Frame` dà `FRM-E4040`. Decidere: `Frame` opaco (scriverlo nella spec) oppure campi leggibili (per `assert` sulle ancore).
  - **M-05:** l'array `[a, b]` nel corpo di un `for` è risultato inferito come `List<Length>` invece di `Vec2<Length>` (E4001 sulla concatenazione con `List<Vec2<Length>>`). Non confermato: sparito dopo annotazioni di tipo; serve un caso minimo di riproduzione.
  - **M-03 / M-21:** `plate` (e le altre parole chiave/riservate) usate come identificatore danno `E2001 expected identifier` senza `help`; aggiungere «`plate` è una parola chiave».
  - **M-21:** `FRM-E5310` (dimensione ≤ 0) era usato anche per «builtin non implementato»; ora i non implementati escono come `E9910` (vedi sprint 6). Restano da fare traduzione `it`, exit code 70 e inserimento nel catalogo.
- **Piano:** vedi il documento «Forma — Piano di sprint: completamento runtime della stdlib» (fasi 0–7, definizione di «fatto»).

## Sprint 5 — piano

**Obiettivo:** completato **M-20** (ultimo modulo P1 aperto); completato il backend **M-00** (milestone **M0** chiusa); restano la chiusura del debito residuo di CI/fuzz (**S4-0**, **M-02**) e la strutturazione del catalogo diagnostici con documentazione generata (**M-21**, **M-22**) per preparare la milestone **M3 (CLI + MCP + docs)**.

**Ordine di lavoro**
1. **Chiusura debito CI e fuzz (`S4-0` + `M-02 → DONE`):**
  - Verificare verde il workflow GitHub Actions (`ci`) e finalizzare `.gitattributes` / `rustfmt.toml` / `rust-toolchain.toml` se mancanti.
  - Eseguire il run di 5 minuti di `fuzz_lexer` (locale o via workflow GitHub Actions `fuzz`) e portare `M-02` a `DONE`.
2. **M-20 → DONE (P1 — Limiti, isolamento, `--jobs`):** *Completato.*
3. **M-00 → DONE (P0 — Spike WASM + Manifold):** *Completato* (residui non bloccanti in «Note sprint 5 — M-00»).
4. **M-21 → DONE (P2 — Catalogo diagnostici):**
  - Formalizzare il catalogo strutturato di tutti i codici `E` / `W` / `I` / `FRM-P` (inclusi `I9901`, `E6106` e `E9910`) con campi `data` tipizzati in `Diagnostic`, completando la localizzazione `en`/`it` anche per i messaggi interpolati e `help:` (incluso l'`help` sulle parole chiave).
5. **M-22 → DONE (P2 — Docs generati):**
  - Generare automaticamente la documentazione di riferimento (built-in stdlib, profili/materiali, regole DFAM `P0001`–`P0010`, catalogo diagnostici `M-21`, opzioni `--kernel` / `[kernel]`) con verifica di sincronia in test/CI, **incluso il test di sincronia tra builtin dichiarati e implementati** (vedi M-25).

**Fuori scope sprint 5:** M-12 (Testo + font), M-16 (Anteprima PNG), M-17 (`calibrate`), M-18 (Host JS), M-19 (Server MCP — pianificato Sprint 6 verso M3), M-23–M-24.

**Definition of done per ogni modulo:** `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` e `cargo deny check` verdi, sia in locale sia in CI; `STATUS.md` aggiornato nello stesso commit.

## Sprint 6 — piano (proposta)

**Obiettivo:** chiudere **M-25** (completamento runtime della stdlib) e riportare **M-08 → DONE**, in modo che `examples/aereo.forma` compili. Proposta di anteporlo a M-19 (Server MCP): un agente che genera modelli con profili personalizzati fallirebbe sulle stesse funzioni mancanti.

**Ordine di lavoro (fasi, vedi il piano dettagliato)**
0. **M-25 fase 0:** codice `FRM-E9910` (builtin non implementato), test di sincronia con lista `UNIMPLEMENTED`, sonda in `tests/` e in CI.
1. **Gruppo A (core, 15 funzioni) + fix `ParamRange` (M-05).**
2. **Gruppo B.2 punti 1–3 (strato Shape2):** nodi IR 2D, realizzazione 2D in `forma-kernel` condivisa dai due backend, forma canonica delle regioni.
3. **Gruppo B.2 punti 4–8 + costruttori B.1:** `prism` con fori, `extrude`/`revolve` da `Shape2`, trasformazioni e booleani 2D, `offset`/`round2`, `rect`, `circle`, `ellipse`, `ngon`, `polygon`, `slot2d`.
4. **Gruppo C:** `capsule`, `polyhedron`, `trim`; poi `project` e `slice` (solido).
5. **Gruppo D:** `rounded_box`, `chamfer_box`.
6. **Gruppo E (misure):** `center_of_mass`, `min_distance`, `overlap_volume`, `no_overlap`, `contains`, `component_count`.
7. **Riverifica** dei builtin nascosti, `aereo.forma` end-to-end, golden, aggiornamento di `STATUS.md`.

Le fasi 1, 2 e 6 sono indipendenti. Rischio principale: la scelta della libreria per i booleani 2D (deterministica, compatibile con `wasm32-wasip1` e `cargo deny`).

**Definition of done:** quella di sprint 5, più: sonda senza `FRM-E9910` né altri errori inattesi; risultati identici tra `--kernel fallback` e `--kernel manifold` e tra `--jobs 1` e `--jobs 4`; `examples/aereo.forma` compila con STL 2-manifold e `assert` di `Aereo` verdi.

### Sprint 6 — avanzamento (26/11/2026)

**Fase 0 (parziale)**
- **Fatto e verificato (workspace verde):** convenzione `"Exxxx: messaggio"` negli `Err(String)` di `call_builtin` (`split_error_code` in `forma-eval/src/lib.rs`); i builtin non implementati escono come `E9910`; `forma-eval/src/sync_test.rs` con lista `UNIMPLEMENTED` (26 nomi, da svuotare) e 3 controlli di coerenza con il resolver.
- **Patch consegnate, da applicare e verificare:**
  - exit code 70 in `build_source` (`forma-core/src/lib.rs`): calcolato prima di `BuildOutput`, `70` se compare `FRM-E9910`, altrimenti `1`/`0`; test `m25_unimplemented_builtin_exits_70`. Il ramo `check_source` non cambia (`E9910` nasce solo nell'evaluator);
  - `sqrt`/`clamp` con prefisso `E5103:` e traduzione `it` di `FRM-E9910` in `i18n.rs` (non verificabile dall'output incollato: confermare con `g 'E5103:' crates` e `g 'E9910' crates/forma-diag`);
  - vettori di `rand` nel test (valori generati da uno script Python indipendente scritto dallo stesso autore: non sostituiscono i vettori di §9.1, se esistono);
  - sonda `tests/probe_builtins.forma` + `crates/forma-core/tests/probe_builtins.rs` (un test `#[ignore]` che stampa tutti i diagnostici per codice e uno `#[ignore]` da abilitare a fine M-25: nessun `FRM-E9910`).
- **Da fare:** job CI per la sonda; inserimento di `E9910` nel catalogo M-21.

**Gruppo A (core, 15 funzioni): fatto** in `forma-eval/src/core_fns.rs`, 8 test verdi (10 con quelli di sincronia), clippy `-D warnings` verde sul crate. Assunzioni da confermare con la spec §9.1:
- costanti di splitmix32 in `rand` (`0x9E3779B9`, `0x21F0AAAD`, `0x735A2D97`): gli hash dipendono da esse; i vettori di test **non** sono ancora fissati da un riferimento indipendente (script Python pronto, valori da incollare nel test al posto del `TODO`);
- `slice` semi-aperto `[from, to)` base 0, errore `E5110`;
- `sum([])` → `E5111` (proposta del piano); limite lista 1 000 000 (provvisorio, §5.5);
- `range` con tutti gli argomenti `Int` restituisce `Int`.

**Debito noto del gruppo A:** `dot`, `norm`, `distance` restituiscono `Num` perché `Value::Vec2/Vec3` non portano la dimensione, mentre il typeck le tipizza come `Length`. Da risolvere se `norm(v) < 5mm` fallisce.

**`ParamRange` (M-05)**
- Causa: `ExprKind::Range` nel typeck (righe 510-516) impone `Int` a entrambi gli estremi; `ItemKind::Param` passa da lì.
- Evaluator: **nessuna modifica necessaria.** Il ramo `ItemKind::Param` valuta `start`/`end` direttamente, salva `range: Option<[f64; 2]>` e segnala `E5402` se il valore è fuori range.
- **Stato: non applicata.** Il test `m05_param_range_accepts_quantities` non compare nella suite `p0_pipeline` incollata il 26/11/2026 (11 test) e `forma-typeck` ha 0 test.
- Patch typeck (da applicare): nel ramo `ItemKind::Param`, se `r.expr` è `ExprKind::Range` tipizzare `start` ed `end` contro il tipo dichiarato del param; se è una lista, tipizzare gli elementi; `step` contro il tipo del param (già così).
- Test: `m05_param_range_accepts_quantities` in `p0_pipeline.rs` (da confrontare il formato `in a..=b step s` con §7.1).
- Limite noto: `ParamRecord.range` salva solo `[lo, hi]`; una lista di valori ammessi non è rappresentata (si salva min/max, o nulla).

**Fase 2 (strato Shape2)**

| Commit | Contenuto | Dipende da | Stato |
| --- | --- | --- | --- |
| 2a | `forma-kernel/src/shape2.rs` in Rust puro: `Ring`, `Region`, forma canonica, area, bbox, `validate` (E6104) | — | **scritto**, 11 test verdi in un crate di prova (rustc 1.75, edition 2021); da integrare nel workspace |
| 2b | Booleani 2D (unione, differenza, intersezione) dietro `shape2::boolean`, più `offset` | scelta libreria | non iniziato |
| 2c | Nodi IR 2D e hash-consing in `forma-ir` | 2a | bloccato: serve `forma-ir/src/node.rs` |
| 2d | `Value::Shape2`, costruttori `rect`/`circle`/`ellipse`/`ngon`/`polygon`/`slot2d` | 2a, 2c | non iniziato |
| 2e | `prism` con fori (triangolazione dei coperchi), poi `extrude`/`revolve` da `Shape2` | 2a, 2d | non iniziato |
| 2f | Trasformazioni 2D, `+`/`-` tra `Shape2`, `round2`, `area(Shape2)` | 2b, 2d | non iniziato |

**Commit 2a — cosa contiene e cosa no**
- Coordinate quantizzate su griglia intera di 1e-6 mm (`GRID`), `i64`; prodotti incrociati e aree in `i128`; coordinate oltre 1e6 mm rifiutate (`OutOfRange`).
- Forma canonica: esterni antiorari, fori orari, vertice iniziale minimo lessicografico, anelli ordinati; vertici consecutivi coincidenti e chiusura esplicita eliminati. `Region` è `Eq + Hash`, quindi usabile per l'hash-consing.
- `Region::validate()`: anelli semplici e anelli distinti senza contatti né incroci, in aritmetica esatta, O(n²) (accettabile per i profili attuali; da rivedere sopra qualche migliaio di vertici). Errore `SelfIntersecting` → `E6104`.
- Un papillon con aree opposte uguali ha area netta 0: il costruttore lo classifica `SelfIntersecting` e non `ZeroArea` (difetto trovato dai test e corretto).
- **Non incluso:** booleani, offset, triangolazione, nodi IR, integrazione con `Value`. Gli anelli che si sovrappongono come esterni distinti non sono validati qui (compito dei booleani).
- **Codici d'errore provvisori:** `TooFewVertices`/`ZeroArea`/`NonFinite`/`OutOfRange` mappano su `E5310`, da confermare con la specifica (§9.2, Appendice A).
- **Integrazione (da fare):** copiare in `crates/forma-kernel/src/shape2.rs`, aggiungere `pub mod shape2;` in `forma-kernel/src/lib.rs`, poi `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings` e `cargo test -p forma-kernel`. Il file non è stato compilato con la toolchain del progetto né controllato da clippy con i lint del workspace.

- **Decisione da confermare, forma canonica su griglia intera da 1e-6 mm.** Perdita di precisione sotto 1e-6 mm, trascurabile per la stampa 3D; rende il determinismo tra `--kernel` e `--jobs` una proprietà strutturale.
- **Il 2D vive in `forma-kernel` (Rust puro), non in Manifold:** serve al fallback BSP e deve dare risultati identici sui due backend. Se `manifold.wasm` esporta `manifold_cross_section*` può servire solo come riferimento nei test (verifica non ancora fatta: ricerca delle stringhe nel `.wasm`).
- **Libreria booleana 2D non ancora scelta.** Candidata `i_overlay`; da verificare licenza (`deny.toml`), build `wasm32-wasip1`, determinismo e dipendenze transitive, e se lavora in coordinate intere. Resta nascosta dietro `shape2::boolean`. Alternativa: booleani poligonali scritti in casa, sfruttando che le coordinate sono già intere ed esatte.
- **Debito aggiunto:** `extrude`/`revolve` nel typeck (`forma-typeck/src/builtins.rs`, righe 71 e 76) accettano `Solid` come `profile`; da cambiare in `Shape2` insieme al commit 2d.
- **Dati ancora necessari per 2c:** `forma-ir/src/node.rs`, funzioni pubbliche di `forma-ir`, trait `GeometryKernel`, `forma-kernel/Cargo.toml`, `deny.toml`.

**Prossimi passi, in ordine**
1. Applicare exit code 70 + test, patch typeck `ParamRange` + test, `E5103:`, traduzione `it` di `E9910`, vettori di `rand`, sonda; `cargo fmt/clippy/test --workspace`.
2. Integrare `shape2.rs` (commit 2a) e verificarlo con clippy del workspace.
3. Verifica libreria 2D (o decisione di scrivere i booleani in casa) e dati per il commit 2c.
4. Rieseguire `cargo deny check` e aggiornare questo file nello stesso commit.