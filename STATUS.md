# Forma — Stato

Stati: TODO · WIP · REVIEW · DONE · BLOCKED. Priorità: P0 > P1 > P2 > P3.

| ID | Modulo | Pri | Stato | Agente | Dipende da |
| --- | --- | --- | --- | --- | --- |
| M-00 | Spike WASM + Manifold | P0 | DONE | Claude (sprint 5) | — |
| M-01 | Workspace, CI, diag, units | P0 | DONE | Claude (sprint 3) | M-00 |
| M-02 | Lexer | P0 | WIP | Claude (sprint 3) | M-01 |
| M-03 | Parser, AST, formatter | P0 | DONE | Gemini (sprint 2) | M-02 |
| M-04 | Resolver | P0 | DONE | Gemini (sprint 2) | M-03 |
| M-05 | Type checker | P0 | DONE (debito: vedi «Note prova aereo»; check `extrude`/`revolve` → `Shape2` fatto; fix `ParamRange` da confermare) | Gemini (sprint 2) | M-04 |
| M-06 | IR, hash-consing | P0 | DONE | Gemini (sprint 2) | M-01 |
| M-07 | Kernel Manifold, tassellazione | P0 | DONE | Gemini (sprint 2) | M-00, M-06 |
| M-08 | Evaluator + stdlib base | P0 | **WIP** (riaperto 26/11/2026: 16 builtin ancora non implementati dopo gruppo A e fase 2, vedi M-25) | Gemini (sprint 2) | M-05, M-06, M-07 |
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
| M-25 | Completamento runtime stdlib (strato Shape2, core, misure, rounded/chamfer, trim/capsule/polyhedron) | P0 | **WIP** (fase 0 quasi chiusa; gruppo A e fase 2 [2a–2f] completati; restano gruppi C, D, E) | Claude + Gemini (sprint 6) | M-07, M-08 |

**Milestone:** **M0 = DONE** (backend Manifold/WASM con fallback BSP per singola operazione integrato) · **M1 = DONE** (cubo forato + staffa NEMA-17 con STL binario e report JSON verificati) · **M2 = DONE** (`examples/arduino_enclosure.forma` con `arduino_base.stl` + `arduino_lid.stl` + report JSON DFAM) · M3 = CLI+MCP+docs · M4 = rilascio.

> **Nota (26/11/2026):** M1 e M2 sono verificate sugli esempi esistenti, che non usano lo strato `Shape2`. Un modello complesso con profili personalizzati (`examples/aereo.forma`) richiede anche i gruppi C/D/E di M-25: vedi «Note prova aereo».

**Blocchi:**
- Nessun blocco aperto. **M-00 chiuso in sprint 5**.
- **M-08 riaperto (WIP)** per i 16 builtin non ancora implementati nel runtime (non blocca la CI, ma blocca modelli realistici e gli `assert` di `assembly`).

**CI / debito operativo**
- **Ultima verifica verde completa (pre-sprint 6):** `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (81 passati, 2 ignorati) e `cargo deny check`.
- **Verifiche sprint 6:**
  - `forma-geom2` + `deny.toml` (`Apache-2.0 WITH LLVM-exception`): `cargo deny check licenses bans` verde.
  - Commit 2e (`forma-kernel` + `forma-kernel-manifold`): fmt, clippy `-D warnings` e test verdi (`forma-kernel`: 22 passati + 1 ignorato; `forma-kernel-manifold`: 8 passati).
  - Commit 2d + 2f (`forma-typeck` + `forma-eval`): fmt, clippy `-D warnings` e test verdi (`forma-eval`: 17 passati, `UNIMPLEMENTED` ridotta da 26 a 16 voci).
  - **Da rieseguire:** `cargo deny check` completo (incl. `advisories` e `sources`) e `cargo test --workspace` completo.
- **Hardening CI & Manifold (residui):**
  - consolidare `.gitattributes` (`* text=auto eol=lf`), `rustfmt.toml` (`newline_style = "Unix"`) e `rust-toolchain.toml` (versione fissa, es. `1.89`, per stabilizzare i lint clippy); opzionale `Swatinem/rust-cache@v2` in `ci`;
  - valutare job CI dedicato con `--features manifold` e aggiornamento `wasmtime` (17.0.3 → 51.0.0);
  - aggiungere job CI per la sonda `probe_builtins.forma` (criterio: nessun `FRM-E9910` e tutti gli STL 2-manifold);
  - collegare `forma-eval/src/sync_test.rs` ai docs generati (M-22) ed estendere il confronto a `forma-typeck`.

## Riepilogo sprint chiusi (1–5)

- **Sprint 1–3 (`M-01` DONE, `M-02` WIP, `M-03`–`M-11`, `M-15` DONE):** pipeline completa AST → resolver → typeck → IR BLAKE3 → kernel BSP → exporter STL/report → CLI. `M-01` chiuso con i18n `it`/`en` in `forma-diag`, schemi JSON (`forma schema [diagnostic|report]`) e `--lang`. `M-02` completato (20 test + fuzz deterministico 3000 input); resta solo il run di 5 minuti di `cargo +nightly fuzz run fuzz_lexer` per passare a `DONE`.
- **Sprint 4 (`M-13` DONE, `M-14` DONE):** crate `forma-analysis` (`geom`, `bvh`, `overhang` P0002/P0003, `thin` P0004/P0005, `base` P0006–P0009, `orient` §13.4, `plate` shelf packing §13.5 con `FRM-P0001`), cablaggio `print { … }`, `process { … }`, `PartReport` (`orientation`, `dfam`) e sezione `[dfam]` in `forma.toml`.
- **Sprint 5 (`M-20` DONE, `M-00` DONE):**
  - `M-20`: `LimitsConfig` (`max_steps`, `max_loop_iterations`, `max_triangles`, `timeout_ms` → `E9004`), esecuzione parallela `--jobs <N>` con raccolta ordinata bit-per-bit deterministica e isolamento per-artefatto (`evaluate_globals` + `evaluate_artifact` su `IrArena` clonata).
  - `M-00`: nuovo crate `forma-kernel-manifold` (`ManifoldKernel` via `wasmtime` `wasm32-wasi` con `weld_vertices`, fallback BSP per singola operazione su guasto/trap e modalità stretta `with_fallback(false)`), flag `--kernel auto|manifold|fallback`, `FORMA_KERNEL`, `[kernel]` in `forma.toml` e diagnostici `I9901` / `E6106`. *Residui non bloccanti:* test comparativo `arduino_enclosure.forma` (`fallback` vs `manifold`) e test end-to-end CLI/env/TOML per `--kernel` e `I9901` in `p0_pipeline.rs`.

## Note prova aereo & debito emerso (26/11/2026)

- **Prova:** `examples/aereo.forma` (7 parti: fusoliera `revolve`, ala/coda `extrude` con `offset`/`scale`, elica con `twist` e `polar_pattern`, carrello, ruote, `assembly`, `plate`). `forma check` passa; `forma build` falliva su funzioni non implementate nel runtime (ora isolate sotto `FRM-E9910`).
- **Builtin mancanti (`UNIMPLEMENTED` in `sync_test.rs`):** da 33 funzioni iniziali a **16 voci residue** dopo gruppo A e fase 2:
  - **Gruppo C (5):** `capsule`, `polyhedron`, `trim`, `project`, `slice(Solid)` (non rilevato dal sync test perché overloads `slice(List)`);
  - **Gruppo D (2):** `rounded_box`, `chamfer_box`;
  - **Gruppo E — misure (6):** `center_of_mass`, `min_distance`, `overlap_volume`, `no_overlap`, `contains`, `component_count`;
  - **Altri / fuori sprint (4):** `mesh` (import STL/OBJ), `text`, `text2d`, `text_cut` (M-12).
- **Da riverificare dopo lo sblocco:** `pocket`, `hollow`, `symmetric`, `torus`, `hull` con un elemento, `box_with_lid` (rilanciare la sonda leggendo tutti i diagnostici).
- **Debito non-funzioni:**
  - **M-05:** `param Length … in a..=b [step s]` produceva `FRM-E4010` («expected Int») per `ExprKind::Range` nel typeck (patch applicata in `forma-typeck/src/lib.rs`, test `m05_param_range_accepts_quantities` da confermare; `ParamRecord.range` salva solo `[lo, hi]`).
  - **M-05 / spec §6.5:** accesso a `.origin` su `Frame` dà `FRM-E4040` (decidere se rendere `Frame` opaco nella spec o esporne i campi).
  - **M-05:** `[a, b]` nel corpo di un `for` era stato inferito come `List<Length>` invece di `Vec2<Length>` senza annotazioni di tipo (serve caso minimo di riproduzione).
  - **M-03 / M-21:** parole chiave usate come identificatori (es. `plate`) danno `E2001 expected identifier` senza `help`.
  - **M-21:** inserire `E9910`, `I9901` ed `E6106` nel catalogo diagnostici con traduzione `it` e `data` tipizzati.

## Sprint 5–6 — piano e avanzamento (26/11/2026)

**Obiettivo:** completare **M-25** per riportare **M-08 → DONE** e compilare `examples/aereo.forma` (anteponendolo a M-19 Server MCP), oltre a chiudere **M-21** e **M-22** verso **M3**.

### Avanzamento M-25
- **Fase 0 (parziale):** convenzione `"Exxxx: messaggio"` (`split_error_code` in `forma-eval/src/lib.rs`), codice `E9910` per builtin non implementati, `forma-eval/src/sync_test.rs` con lista `UNIMPLEMENTED` aggiornata a **16 voci**. *Restano da confermare/applicare:* exit code `70` in `build_source` (`forma-core/src/lib.rs`), traduzione `it` di `FRM-E9910` in `i18n.rs`, vettori di test indipendenti per `rand` e sonda `tests/probe_builtins.forma` + `crates/forma-core/tests/probe_builtins.rs`.
- **Gruppo A (core, 15 funzioni): fatto** in `forma-eval/src/core_fns.rs` (`sign`, `round_to`, `lerp`, `range`, `linspace`, `sum`, `reverse`, `slice`, `rand`, `dot`, `cross`, `norm`, `normalize`, `distance`, `angle_between`). *Debito noto:* `dot`, `norm`, `distance` restituiscono `Num` perché `Value::Vec2/Vec3` non portano la dimensione (il typeck li tipizza come `Length`).

**Fase 2 — Strato `Shape2` (completata al 100%)**

| Commit | Contenuto | Stato |
| --- | --- | --- |
| 2a | `forma-kernel/src/shape2.rs`: `Ring`, `Region`, forma canonica, area, bbox, `validate` (E6104) | **fatto** |
| 2b | Booleani 2D (`union`, `difference`, `intersection`) e `offset` su griglia fissa (`GRID = 1e-6 mm`, limite `±2147 mm` in `i32`, aree in `i128`) nel crate `forma-geom2` | **fatto** |
| 2c | Nodi IR 2D e hash-consing in `forma-ir` + triangolazione in casa con auto-verifica + `forma-kernel/src/region.rs` (`realize_region`) | **fatto** |
| 2d | `Value::Shape2`, costruttori `rect`/`circle`/`ellipse`/`ngon`/`polygon`/`slot2d`, `extrude`/`revolve` in `forma-eval/src/shape2_fns.rs` + check statico `Shape2` in `forma-typeck/src/lib.rs` | **fatto** |
| 2e | `forma-kernel/src/sweep.rs` (`extrude_region` con fori/twist/scale + `revolve_region` totale/parziale con saldatura poli, `check_manifold()`), cablato in `forma-kernel`, `forma-kernel-manifold` (`fallback_ops == 0`) e `bounds.rs` | **fatto** |
| 2f | Operazioni 2D in `forma-eval` (`+`/`-` tra `Shape2`, `union`/`intersection` su `List<Shape2>`, `move`/`rotate`/`scale`/`mirror` su `Shape2`, `offset`, `round2`, `area(Shape2)`) | **fatto** |

*Debito residuo fase 2:* allineare `forma-typeck/src/builtins.rs` (modulo non montato, righe 71 e 76 riportano ancora `Solid` per `extrude`/`revolve`) se mantenuto.

### Prossimi passi, in ordine
1. **Gruppo C (solidi e operazioni 3D):** `capsule`, `polyhedron`, `trim`, `project`, `slice(Solid)` (rimuovendo `capsule`, `polyhedron`, `trim`, `project` da `UNIMPLEMENTED`, da 16 a 12 voci).
2. **Gruppo D (arrotondati):** `rounded_box`, `chamfer_box` (`UNIMPLEMENTED` → 10 voci).
3. **Gruppo E (misure 3D):** `center_of_mass`, `min_distance`, `overlap_volume`, `no_overlap`, `contains`, `component_count` (`UNIMPLEMENTED` → 4 voci: `mesh` + 3 `text*`).
4. **Chiusura M-25 e sprint 5/6:** riverifica sonda `probe_builtins.forma` + job CI, compilazione end-to-end di `examples/aereo.forma` (identica tra `--kernel fallback` e `--kernel manifold` e tra `--jobs 1` e `--jobs 4`), conferma `m05_param_range_accepts_quantities`, completamento `M-21` (catalogo diagnostici) e `M-22` (docs generati), `cargo deny check` e `cargo test --workspace` completi.