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
| M-13 | Analyzer DFAM | P1 | TODO | — | M-07, M-09, M-11 |
| M-14 | Orienter + plate | P1 | TODO | — | M-13 |
| M-15 | Core + host + CLI base | P0 | DONE | Gemini (sprint 2) | M-08, M-11 |
| M-16 | Anteprima PNG | P2 | TODO | — | M-13, M-15 |
| M-17 | calibrate | P2 | TODO | — | M-12, M-15 |
| M-18 | Host JS e distribuzione | P2 | TODO | — | M-15 |
| M-19 | Server MCP | P2 | TODO | — | M-15, M-16 |
| M-20 | Limiti, isolamento, --jobs | P1 | TODO | — | M-15 |
| M-21 | Catalogo diagnostici | P2 | TODO | — | M-05, M-08 |
| M-22 | Docs generati | P2 | TODO | — | M-21 |
| M-23 | Valutazione LLM, benchmark | P3 | TODO | — | M-19, M-20, M-22 |
| M-24 | Hardening di release | P3 | TODO | — | tutti |

**Milestone:** M0 = M-00 · **M1 = DONE** (cubo forato + staffa NEMA-17 compilano con STL binario e report JSON verificati via `cargo test --release --workspace`) · **M2 = DONE** (`examples/arduino_enclosure.forma` compila e genera `arduino_base.stl` + `arduino_lid.stl` + report JSON verificato) · M3 = CLI+MCP+docs · M4 = rilascio.

**Blocchi:**
- **M-00** — il sandbox dello sprint 1 non aveva Rust né wasi-sdk. Installato `rustc/cargo 1.89` via apt, ma apt offre lo std `wasm32` solo per Rust 1.97 (`libstd-rust-1.97-dev-wasm32`) e non `wasm32-wasip1` per 1.89; `static.rust-lang.org` (rustup) non è raggiungibile. Servono: toolchain con target `wasm32-wasip1` (rustup o Rust 1.97 da apt), wasi-sdk (github releases, raggiungibile), sorgenti Manifold, wasmtime. Applicato il fallback nativo §20 in M-07 per sbloccare l'intera pipeline end-to-end. In alternativa, per M3/M4 è valutabile il linking C++ statico diretto di Manifold via `cc`/`cmake` in `build.rs` dietro lo stesso trait `GeometryKernel`.

**Note sprint 1**
- **M-01 DONE (chiuso in sprint 3)** — vedi «Note sprint 3».
- **M-02 WIP (sprint 3)** — lexer completo §6.3/§8.2: tutti i codici E1001–E1008 con test (20 test in `tests/lexer.rs`), fixture `tests/diag/E100x/`, fix machine verificati (applicandoli il codice sparisce), token `VERSION` distinto da `Num`, esponenti, `_` nelle cifre, doc-comment, spans in byte. Fuzz deterministico (3000 input, nessun panic) già presente. **Cargo-fuzz harness pronto** in `crates/forma-syntax/fuzz/` (target `fuzz_lexer`, dizionario `lexer.dict`, workflow `fuzz.yml`), in attesa del run di 5 minuti per passare a DONE.

**Note sprint 2** — come nello stato precedente (M-03…M-15 DONE).

**Note sprint 3 (stato reale)**
- **M-01 DONE** — chiusura del debito tecnico P0:
  - **i18n `it`** in `forma-diag`: `Lang { En, It }`, `localize()`, `severity_str()`, `SourceFile::render_lang()`. 9 codici tradotti (E1001, E1002, E4012, E5001, I5001, W2001, W3001, W5201, W5401). Fallback automatico all'inglese per i codici non ancora coperti.
  - **schema JSON** in `forma-diag`: `schemars` su tutti i tipi pubblici, `schema_json_pretty()`, `report_schema_json_pretty()`. Esposti da `forma schema [diagnostic|report]`.
  - **`forma-cli`**: `--lang en|it` su `build`/`check`/`fmt`, `FORMA_LANG` env, sottocomando `schema`.
  - **Test**: `cargo test --release --workspace` verde: 46 test totali di cui 11 in `forma-diag`.
  - **Debito residuo (operativo)**: `cargo deny check` e CI non sono stati eseguiti. `deny.toml` e `.github/workflows/ci.yml` esistono, vanno verificati al primo run. `clippy -D warnings` e `fmt --check` erano verdi nello sprint 1.
  - **Debito residuo (codice)**: i messaggi interpolati (E2001, E9900, W9900, E6105, E7001, E7002) restano in inglese finché non avranno `data` in `Diagnostic` (M-21). `help:` dei diagnostici resta in inglese per gli stessi codici.
- **M-02 WIP** — fuzz harness `cargo-fuzz` pronto:
  - `crates/forma-syntax/fuzz/Cargo.toml` — workspace separato, `libfuzzer-sys = "0.4"`, dipendenze su `forma-syntax` e `forma-diag`.
  - `crates/forma-syntax/fuzz/fuzz_targets/fuzz_lexer.rs` — target che verifica: no panic, span validi (byte, char boundary, monotoni), `Eof` finale con `start == end == len`, `help` non vuoto per ogni diagnostico (NFR-08), edit dei fix validi, `apply_machine_fixes` + relex senza panic.
  - `crates/forma-syntax/fuzz/lexer.dict` — 26 keyword + 15 unità + 30 operatori + escape + NUL + BOM.
  - `crates/forma-syntax/fuzz/README.md` — istruzioni per run locale (nightly con ASan, oppure `--sanitizer=none` senza nightly).
  - `.github/workflows/fuzz.yml` — `workflow_dispatch` + cron settimanale, non blocca le PR.
  - **Per chiudere DONE**: eseguire `cd crates/forma-syntax/fuzz && cargo +nightly fuzz run fuzz_lexer -- -max_total_time=300 -dict=lexer.dict` e verificare «Done 300 seconds» senza crash.
- **Correzione collaterale** — risolto l'artefatto `[cite: 2]` in `crates/forma-eval/src/lib.rs` (riga 3). Da monitorare con `Get-ChildItem -Recurse -Include *.rs | Select-String '\[cite:'` prima di ogni sessione.

**Prossime iterazioni**
1. **M-02 → DONE**: eseguire il fuzz per 5 minuti. Se verde, `STATUS.md` passa a DONE (rimuovere nota «in attesa di run»).
2. **M-13 → DONE + M-14 → DONE** (accoppiati): nuovo crate `forma-analysis` con BVH, overhang (`> 45°`), thin wall, bridge, fori non compensati, `bodies: single`; orientamento auto e `plate`. Wiring in `forma-core` tra S9 Orienter e S11 Exporter. Regole `P0100`–`P0140`.
3. **M-20 → DONE**: `--jobs N` via `rayon` in `forma-host`, isolamento per-elemento, `--limit nome=valore` coerente con `[limits]`.
4. **M-21 → DONE + M-22 → WIP**: consolidare catalogo `E`/`W`/`I`/`P` in dato strutturato, generare docs. Completa i18n dei codici interpolati.