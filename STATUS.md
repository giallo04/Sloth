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
| M-13 | Analyzer DFAM | P1 | WIP | Claude (sprint 4) | M-07, M-09, M-11 |
| M-14 | Orienter + plate | P1 | WIP | Claude (sprint 4) | M-13 |
| M-15 | Core + host + CLI base | P0 | DONE | Gemini (sprint 2) | M-08, M-11 |
| M-16 | Anteprima PNG | P2 | TODO | — | M-13, M-15 |
| M-17 | calibrate | P2 | TODO | — | M-12, M-15 |
| M-18 | Host JS e distribuzione | P2 | TODO | — | M-15 |
| M-19 | Server MCP | P2 | TODO | — | M-15, M-16 |
| M-20 | Limiti, isolamento, --jobs | P1 | TODO | — (pianificato sprint 4) | M-15 |
| M-21 | Catalogo diagnostici | P2 | TODO | — (stretch sprint 4) | M-05, M-08 |
| M-22 | Docs generati | P2 | TODO | — | M-21 |
| M-23 | Valutazione LLM, benchmark | P3 | TODO | — | M-19, M-20, M-22 |
| M-24 | Hardening di release | P3 | TODO | — | tutti |

**Milestone:** M0 = M-00 · **M1 = DONE** (cubo forato + staffa NEMA-17 compilano con STL binario e report JSON verificati via `cargo test --release --workspace`) · **M2 = DONE** (`examples/arduino_enclosure.forma` compila e genera `arduino_base.stl` + `arduino_lid.stl` + report JSON verificato) · M3 = CLI+MCP+docs · M4 = rilascio.

**Blocchi:**
- **M-00** — il sandbox dello sprint 1 non aveva Rust né wasi-sdk. Installato `rustc/cargo 1.89` via apt, ma apt offre lo std `wasm32` solo per Rust 1.97 e non `wasm32-wasip1` per 1.89; `static.rust-lang.org` (rustup) non era raggiungibile. Servono: toolchain con target `wasm32-wasip1`, wasi-sdk, sorgenti Manifold, wasmtime. Applicato il fallback nativo §20 in M-07 per sbloccare la pipeline end-to-end. In alternativa, per M3/M4 è valutabile il linking C++ statico di Manifold via `cc`/`cmake` in `build.rs` dietro lo stesso trait `GeometryKernel`.
  - **Nuovo (sprint 4):** la macchina locale dell'autore ha accesso di rete normale, quindi lo spike può essere ritentato fuori dal sandbox (`rustup target add wasm32-wasip1`, wasi-sdk da GitHub releases). Non bloccante per M-13/M-14/M-20.

**CI / debito operativo (aggiornato)** ↻
- `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings` e `cargo test --workspace` (debug): verdi in locale.
- `cargo deny check`: **verde** in locale (advisories, bans, licenses, sources ok). Restano 4 warning `license-not-encountered` in `deny.toml` (`BSD-2-Clause`, `BSD-3-Clause`, `OFL-1.1`, `Unicode-DFS-2016` non usate): innocui, pulizia opzionale.
- Primo run GitHub Actions: lo step `cargo fmt --check` era fallito per una riga vuota a fine di `crates/forma-eval/src/stdlib.rs` (formattazione non committata). Corretto; **run di verifica in corso**. Da confermare verde prima di chiudere il debito.
- **↻ Fix (sprint 4, wiring M-13/M-14):** risolto il warning `cargo::unused_workspace_dependencies` (`forma-analysis` dichiarato in `[workspace.dependencies]` ma non consumato da nessun crate) aggiungendo `forma-analysis = { workspace = true }` in `crates/forma-core/Cargo.toml`. A cascata `BuildOptions` acquisisce `dfam: dfam::DfamConfig` (con `Default`) e i due call-site `BuildOptions { … }` in `crates/forma-cli/src/main.rs` e `crates/forma-core/tests/p0_pipeline.rs` usano `..Default::default()` per non rompersi ai prossimi campi.
- **↻ Da confermare:** `cargo test --workspace` verde nel repo reale dopo il wiring. Se `DfamConfig::default()` produce findings `Error` sui due esempi M1 (`cubo_forato`, `nema17_bracket`), i test `milestone_m1_*` vanno adeguati — disabilitare Dfam esplicitamente in quei due test, oppure rivedere le asserzioni (solo se il comportamento è desiderato).
- **Hardening CI (sprint 4, task S4-0):**
  - aggiungere `.gitattributes` (`* text=auto eol=lf`) e `rustfmt.toml` (`newline_style = "Unix"`) per evitare differenze CRLF/LF tra Windows e Linux;
  - aggiungere `rust-toolchain.toml` con versione fissa (es. `1.89`) per allineare locale e CI;
  - opzionale: `Swatinem/rust-cache@v2` nel workflow `ci`;
  - verificare che `.github/workflows/` sia nella root del repo git e che i path corrispondano alla root del workspace Cargo.

**Note sprint 1**
- **M-01 DONE (chiuso in sprint 3)** — vedi «Note sprint 3».
- **M-02 WIP** — lexer completo §6.3/§8.2: tutti i codici E1001–E1008 con test (20 test in `tests/lexer.rs`), fixture `tests/diag/E100x/`, fix machine verificati, token `VERSION` distinto da `Num`, esponenti, `_` nelle cifre, doc-comment, spans in byte. Fuzz deterministico (3000 input, nessun panic). Cargo-fuzz harness pronto in `crates/forma-syntax/fuzz/`, in attesa del run di 5 minuti per passare a DONE.

**Note sprint 2** — come nello stato precedente (M-03…M-15 DONE).

**Note sprint 3 (stato reale)**
- **M-01 DONE** — chiusura del debito tecnico P0:
  - **i18n `it`** in `forma-diag`: `Lang { En, It }`, `localize()`, `severity_str()`, `SourceFile::render_lang()`. 9 codici tradotti (E1001, E1002, E4012, E5001, I5001, W2001, W3001, W5201, W5401), fallback inglese per gli altri.
  - **schema JSON** via `schemars`: `schema_json_pretty()`, `report_schema_json_pretty()`, esposti da `forma schema [diagnostic|report]`.
  - **`forma-cli`**: `--lang en|it` su `build`/`check`/`fmt`, `FORMA_LANG`, sottocomando `schema`.
  - **Test**: 46 test totali, 11 in `forma-diag`.
  - **Debito residuo (codice)**: messaggi interpolati (E2001, E9900, W9900, E6105, E7001, E7002) ancora in inglese finché `Diagnostic` non avrà `data` (M-21); idem `help:`.
- **M-02 WIP** — fuzz harness `cargo-fuzz` pronto (`fuzz_lexer`, `lexer.dict`, `README.md`, workflow `fuzz.yml` con `workflow_dispatch` + cron settimanale, non blocca le PR).
  - **Per chiudere DONE**: `cd crates/forma-syntax/fuzz && cargo +nightly fuzz run fuzz_lexer -- -max_total_time=300 -dict=lexer.dict`, verificare «Done 300 seconds» senza crash. In alternativa, lanciare il workflow `fuzz` da GitHub (Actions → fuzz → Run workflow), che è l'opzione più comoda su Windows.
- **Correzione collaterale** — risolto l'artefatto `[cite: 2]` in `crates/forma-eval/src/lib.rs`. Controllare con `Get-ChildItem -Recurse -Include *.rs | Select-String '\[cite:'` prima di ogni sessione.

## Note sprint 4 (stato reale) ↻

- **M-13/M-14 WIP — crate `forma-analysis` consegnato + wiring parziale in `forma-core`**.
  - **Crate `forma-analysis`** (dipende solo da `forma-kernel::Mesh`): `geom` (regioni per spigolo, inviluppo convesso, rettangolo minimo, baricentro), `bvh` (mediana, tie-break per indice, ordine fisso), `overhang` (P0002/P0003), `thin` (P0004/P0005), `base` (P0006–P0009), `P0001` e `P0010` in `analyze()`, `orient` (`as-modeled`/vettore/`auto`, punteggio §13.4), `plate` (shelf packing §13.5). 11 test di integrazione su mesh sintetiche verdi in isolamento; da rieseguire nel repo reale.
  - **↻ Wiring in `forma-core` (S9/S10) — fatto:**
    - `forma-analysis = { workspace = true }` in `crates/forma-core/Cargo.toml` (elimina il warning «unused workspace dependency»);
    - `BuildOptions` esteso con `pub dfam: dfam::DfamConfig` (crate `forma-core::dfam`, `Default`);
    - `build_source` in `crates/forma-core/src/lib.rs` chiama `dfam::params_for(...)` → `orient(&mesh, &OrientMode::AsModeled, &dfam_params)` → `mesh.place_on_bed_centered()` → `mesh.canonicalize()` → `analyze(&mesh, &dfam_params)` → `dfam::findings_to_diagnostics(...)` sui diagnostici di build (S10 dopo `canonicalize`, come da commento);
    - `crates/forma-cli/src/main.rs` e `crates/forma-core/tests/p0_pipeline.rs` aggiornati con `..Default::default()` nei due call-site di `BuildOptions`.
  - **↻ Da fare per DONE:**
    1. `print { orient }` configurabile: oggi `OrientMode` è cablato a `AsModeled`, e l'`orientation` restituita da `orient` è scartata (`_orientation`) — non è ancora propagata al `PartReport`;
    2. estendere `ProcessParams` / `print {}` con `build_volume`, `overhang`, `max_bridge`, `min_wall`, `supports`, `bodies`, `orient`;
    3. override severità da `forma.toml [dfam]`;
    4. campi `orientation` e `dfam` in `PartReport`;
    5. assemblaggio `plate` in `forma-core` con `P0001` + `data.plate` (oggi `plate` non è chiamato);
    6. test sull'esempio Arduino che verifichino i diagnostici `P` attesi, non solo il build (oggi `milestone_m2_arduino_enclosure_builds_base_and_lid` verifica solo manifold/massa/STL).
  - Interpretazioni da confermare: A_sbalzo = area delle regioni che producono diagnostico; i candidati d'asse senza cluster hanno area 0 nell'ordinamento; P0003 non ha soglia di area minima (la specifica non la indica).

## Sprint 4 — piano

**Obiettivo:** chiudere il debito di CI/lexer e consegnare l'analisi DFAM (M-13/M-14) più il controllo dei limiti di esecuzione (M-20). Questo porta il progetto verso M3.

**Ordine di lavoro**
1. **S4-0 — CI verde e hardening** (vedi sezione sopra). Criterio: run `ci` verde su push e PR, con toolchain fissata.
2. **M-02 → DONE.** Lanciare il fuzz (5 min). Criterio: nessun crash; rimuovere la nota «in attesa di run». Se emergono crash, aggiungere il caso come test di regressione in `tests/lexer.rs`.
3. **M-13 → DONE + M-14 → DONE** (accoppiati, P1). Crate `forma-analysis`: **wiring in `forma-core` avviato** (vedi «Note sprint 4»); restano `print { orient }`, `plate` + `P0001`, `PartReport` esteso e fixture Arduino.
   - Criterio: ogni regola ha una fixture positiva e una negativa; `examples/arduino_enclosure.forma` produce un report con i diagnostici `P` attesi; il formato del report resta valido rispetto allo schema JSON.
   - Rischio: costo prestazionale su mesh grandi; misurare il BVH sull'esempio Arduino prima di fissare le soglie.
4. **M-20 → DONE** (P1). `--jobs N` via `rayon` in `forma-host`, isolamento per-elemento, `--limit nome=valore` coerente con `[limits]`.
   - Criterio: un elemento che supera il limite fallisce da solo senza abortire gli altri; l'output è deterministico a parità di input al variare di `--jobs`.
5. **M-21 → DONE (stretch).** Catalogo `E`/`W`/`I`/`P` come dato strutturato, con `data` in `Diagnostic` per completare l'i18n dei codici interpolati. Se M-13/M-14 sfora, slitta allo sprint 5 insieme a M-22.
6. **Opzionale, in parallelo:** ritentare lo spike M-00 sulla macchina locale (non blocca nulla).

**Fuori scope sprint 4:** M-12, M-16–M-19, M-22–M-24.

**Definition of done per ogni modulo:** `cargo fmt --check`, `clippy -D warnings`, `cargo test --workspace` e `cargo deny check` verdi, sia in locale sia in CI; STATUS.md aggiornato nello stesso commit.