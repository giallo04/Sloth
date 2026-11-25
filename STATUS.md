# Forma — Stato

Stati: TODO · WIP · REVIEW · DONE · BLOCKED. Priorità: P0 > P1 > P2 > P3.

| ID | Modulo | Pri | Stato | Agente | Dipende da |
| --- | --- | --- | --- | --- | --- |
| M-00 | Spike WASM + Manifold | P0 | BLOCKED | — | — |
| M-01 | Workspace, CI, diag, units | P0 | DONE | Claude (sprint 3) | M-00 |
| M-02 | Lexer | P0 | WIP | Claude (sprint 3) | M-01 |
| M-03 | Parser, AST, formatter | P0 | DONE | Gemini (sprint 2) | M-02 |
| M-04 | Resolver | P0 | DONE | Gemini (sprint 2) | M-03 |
| M-05 | Type checker | P0 | DONE | Gemini (sprint 2) | M-04 |
| M-06 | IR, hash-consing | P0 | DONE | Gemini (sprint 2) | M-01 |
| M-07 | Kernel Manifold, tassellazione | P0 | DONE | Gemini (sprint 2) | M-00, M-06 |
| M-08 | Evaluator + stdlib base | P0 | DONE | Gemini (sprint 2) | M-05, M-06, M-07 |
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

**Milestone:** M0 = M-00 · **M1 = DONE** (cubo forato + staffa NEMA-17 compilano con STL binario e report JSON verificati via `cargo test --release --workspace`) · **M2 = DONE** (`examples/arduino_enclosure.forma` compila e genera `arduino_base.stl` + `arduino_lid.stl` + report JSON verificato con analisi DFAM) · M3 = CLI+MCP+docs · M4 = rilascio.

**Blocchi:**
- **M-00** — il sandbox dello sprint 1 non aveva Rust né wasi-sdk. Installato `rustc/cargo 1.89` via apt, ma apt offre lo std `wasm32` solo per Rust 1.97 e non `wasm32-wasip1` per 1.89; `static.rust-lang.org` (rustup) non era raggiungibile. Servono: toolchain con target `wasm32-wasip1`, wasi-sdk, sorgenti Manifold, wasmtime. Applicato il fallback nativo §20 in M-07 per sbloccare la pipeline end-to-end. In alternativa, per M3/M4 è valutabile il linking C++ statico di Manifold via `cc`/`cmake` in `build.rs` dietro lo stesso trait `GeometryKernel`.
  - **Nota locale:** la macchina locale dell'autore ha accesso di rete normale, quindi lo spike può essere ritentato fuori dal sandbox (`rustup target add wasm32-wasip1`, wasi-sdk da GitHub releases). Non bloccante per M-21/M-22.

**CI / debito operativo**
- `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` e `cargo deny check`: **verdi** in locale (restano solo 4 warning innocui `license-not-encountered` in `deny.toml` per `BSD-2-Clause`, `BSD-3-Clause`, `OFL-1.1`, `Unicode-DFS-2016`).
- **Chiusura wiring M-13/M-14 (sprint 4):** completati tutti i 6 punti residui di M-13 e M-14 (`print { orient, supports, bodies, material, layer, min_wall, overhang, max_bridge }`, `process { plate_gap, build_volume, … }`, `PartReport` con `orientation` e `dfam`, `plate` shelf packing con `FRM-P0001` (`Severity::Error`) e `data.plate`, override `forma.toml [dfam]` nella CLI, fixture e test end-to-end su `arduino_enclosure.forma`).
- **Hardening CI (residuo S4-0 → Sprint 5):**
  - verificare/consolidare `.gitattributes` (`* text=auto eol=lf`), `rustfmt.toml` (`newline_style = "Unix"`) e `rust-toolchain.toml` (versione fissa, es. `1.89`) per allineare Windows e CI Linux;
  - opzionale: `Swatinem/rust-cache@v2` nel workflow `ci`.

**Note sprint 1**
- **M-01 DONE (chiuso in sprint 3)** — vedi «Note sprint 3».
- **M-02 WIP** — lexer completo §6.3/§8.2: tutti i codici E1001–E1008 con test (20 test in `tests/lexer.rs`), fixture `tests/diag/E100x/`, fix machine verificati, token `VERSION` distinto da `Num`, esponenti, `_` nelle cifre, doc-comment, spans in byte. Fuzz deterministico (3000 input, nessun panic). Cargo-fuzz harness pronto in `crates/forma-syntax/fuzz/`, in attesa del run di 5 minuti per passare a DONE.

**Note sprint 2** — M-03…M-11, M-15 DONE.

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
  - **`forma-eval` (`evaluate_globals` + `evaluate_artifact`):** separazione tra valutazione dello scope globale (`GlobalEvalState` con `base_arena: IrArena` condivisa in sola lettura) ed esecuzione isolata per singolo artefatto (`SingleArtifactOutput` con `IrArena` clonata, `FallbackMeshKernel` dedicato, contatori `steps`, `deadline` per `timeout_ms` → `E9004` e diagnostici locali). Un artefatto che supera i limiti fallisce isolatamente senza abortire gli altri artefatti del modulo.
  - **`forma-cli`:** supporto ai flag `--jobs <N>` (`-j`) e `--limit <k>=<v>` e lettura della sezione `[limits]` da `forma.toml` (`FRM-E8001` su chiavi/valori invalidi).
  - **Test:** verifiche end-to-end verdi in `crates/forma-core/tests/p0_pipeline.rs` (`m20_parallel_jobs_is_deterministic`, `m20_per_artifact_limit_isolation`).

## Sprint 5 — piano

**Obiettivo:** completato **M-20** (ultimo modulo P1 aperto); restano la chiusura del debito residuo di CI/fuzz (**S4-0**, **M-02**) e la strutturazione del catalogo diagnostici con documentazione generata (**M-21**, **M-22**) per preparare la milestone **M3 (CLI + MCP + docs)**.

**Ordine di lavoro**
1. **Chiusura debito CI e fuzz (`S4-0` + `M-02 → DONE`):**
  - Verificare verde il workflow GitHub Actions (`ci`) e finalizzare `.gitattributes` / `rustfmt.toml` / `rust-toolchain.toml` se mancanti.
  - Eseguire il run di 5 minuti di `fuzz_lexer` (locale o via workflow GitHub Actions `fuzz`) e portare `M-02` a `DONE`.
2. **M-20 → DONE (P1 — Limiti, isolamento, `--jobs`):** *Completato.*
3. **M-21 → DONE (P2 — Catalogo diagnostici):**
  - Formalizzare il catalogo strutturato di tutti i codici `E` / `W` / `I` / `FRM-P` con campi `data` tipizzati in `Diagnostic`, completando la localizzazione `en`/`it` anche per i messaggi interpolati e `help:`.
4. **M-22 → DONE (P2 — Docs generati):**
  - Generare automaticamente la documentazione di riferimento (built-in stdlib, profili/materiali, regole DFAM `P0001`–`P0010` e catalogo diagnostici `M-21`) con verifica di sincronia in test/CI.
5. **Opzionale, in parallelo:** ritentare lo spike WASM + Manifold (**M-00**) sulla macchina locale con rete attiva.

**Fuori scope sprint 5:** M-12 (Testo + font), M-16 (Anteprima PNG), M-17 (`calibrate`), M-18 (Host JS), M-19 (Server MCP — pianificato Sprint 6 verso M3), M-23–M-24.

**Definition of done per ogni modulo:** `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` e `cargo deny check` verdi, sia in locale sia in CI; `STATUS.md` aggiornato nello stesso commit.