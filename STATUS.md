# Forma — Stato

Stati: TODO · WIP · REVIEW · DONE · BLOCKED. Priorità: P0 > P1 > P2 > P3.

| ID | Modulo | Pri | Stato | Agente | Dipende da |
| --- | --- | --- | --- | --- | --- |
| M-00 | Spike WASM + Manifold | P0 | DONE | Claude (sprint 5) | — |
| M-01 | Workspace, CI, diag, units | P0 | DONE | Claude (sprint 3) | M-00 |
| M-02 | Lexer | P0 | WIP | Claude (sprint 3) | M-01 |
| M-03 | Parser, AST, formatter | P0 | DONE | Gemini (sprint 2) | M-02 |
| M-04 | Resolver | P0 | DONE | Gemini (sprint 2) | M-03 |
| M-05 | Type checker | P0 | DONE | Gemini (sprint 2) + sprint 7 | M-04 |
| M-06 | IR, hash-consing | P0 | DONE | Gemini (sprint 2) | M-01 |
| M-07 | Kernel Manifold, tassellazione | P0 | DONE | Gemini (sprint 2) | M-00, M-06 |
| M-08 | Evaluator + stdlib base | P0 | **DONE** (riaperto e richiuso il 26/11/2026: nessun builtin 3D residuo, restano solo `mesh`, `text`, `text2d`, `text_cut` → M-12) | Gemini (sprint 2) + Claude (sprint 7) | M-05, M-06, M-07 |
| M-09 | Profili, tolleranze | P1 | DONE | Gemini (sprint 2) | M-08 |
| M-10 | Features, fasteners, enclosure | P1 | DONE | Gemini (sprint 2) | M-08, M-09 |
| M-11 | Exporter STL + report | P0 | DONE | Gemini (sprint 2) | M-07, M-08 |
| M-12 | Testo + font (include `mesh`, `text`, `text2d`, `text_cut`) | P2 | TODO | — | M-08 |
| M-13 | Analyzer DFAM | P1 | DONE | Claude + Gemini (sprint 4) | M-07, M-09, M-11 |
| M-14 | Orienter + plate | P1 | DONE | Claude + Gemini (sprint 4) | M-13 |
| M-15 | Core + host + CLI base | P0 | DONE | Gemini (sprint 2) | M-08, M-11 |
| M-16 | Anteprima PNG | P2 | TODO | — | M-13, M-15 |
| M-17 | calibrate | P2 | TODO | — | M-12, M-15 |
| M-18 | Host JS e distribuzione | P2 | TODO | — | M-15 |
| M-19 | Server MCP | P2 | TODO | — | M-15, M-16 |
| M-20 | Limiti, isolamento, --jobs | P1 | DONE | Gemini (sprint 5) | M-15 |
| M-21 | Catalogo diagnostici | P2 | DONE | Claude (sprint 7) | M-05, M-08 |
| M-22 | Docs generati | P2 | DONE | Claude (sprint 7) | M-21 |
| M-23 | Valutazione LLM, benchmark | P3 | TODO | — | M-19, M-20, M-22 |
| M-24 | Hardening di release | P3 | TODO | — | tutti |
| M-25 | Completamento runtime stdlib (strato Shape2, core, misure, rounded/chamfer, trim/capsule/polyhedron) | P0 | **DONE** (chiuso in sprint 7: C2, gruppo D, gruppo E e fase 0 completati) | Claude + Gemini (sprint 6–7) | M-07, M-08 |

**Milestone:** **M0 = DONE** (backend Manifold/WASM con fallback BSP per singola operazione integrato) · **M1 = DONE** (cubo forato + staffa NEMA-17 con STL binario e report JSON verificati) · **M2 = DONE** (`examples/arduino_enclosure.forma` con `arduino_base.stl` + `arduino_lid.stl` + report JSON DFAM) · M3 = CLI+MCP+docs (catalogo e docs generati chiusi; manca il server MCP, M-19) · M4 = rilascio.

> **Nota (26/11/2026):** `examples/aereo.forma` (modello complesso con profili `Shape2`, misure e `assembly` con `assert`) ora compila su entrambi i backend senza `FRM-E9910`. La prova ha fatto emergere un bug reale nel kernel (`revolve` con normali rivolte verso l'interno), corretto in sprint 7: vedi «Note prova aereo».

**Blocchi:**
- Nessun blocco aperto.

**CI / debito operativo**
- **Verifiche sprint 7 (eseguite):**
  - `cargo test -p forma-kernel`: 24 passati + 1 ignorato (unit), più 2 test di regressione `revolve_sign` (volume con segno > 0, disco a z=0 con normale −Z).
  - `cargo test -p forma-kernel-manifold`: 9 passati.
  - `forma build examples/aereo.forma` su `--kernel manifold` e `--kernel fallback`: nessun `E9900`/`FRM-E9910`; `Fuselage` produce solo `W9900` (20 boundary edge, sotto la soglia di 32).
- **Da rieseguire a gate finale:** `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (incl. `--features manifold`) e `cargo deny check` completo (incl. `advisories` e `sources`).
- **Hardening CI & Manifold (residui):**
  - consolidare `.gitattributes` (`* text=auto eol=lf`), `rustfmt.toml` (`newline_style = "Unix"`) e `rust-toolchain.toml` (versione fissa, es. `1.89`, per stabilizzare i lint clippy); opzionale `Swatinem/rust-cache@v2` in `ci`;
  - valutare job CI dedicato con `--features manifold` e aggiornamento `wasmtime` (17.0.3 → 51.0.0);
  - aggiungere job CI per la sonda `probe_builtins.forma` (criterio: nessun `FRM-E9910` e tutti gli STL 2-manifold);
  - estendere `forma-eval/src/sync_test.rs` al confronto con `forma-typeck`;
  - test comparativo `arduino_enclosure.forma` (`fallback` vs `manifold`) e test end-to-end CLI/env/TOML per `--kernel` e `I9901` in `p0_pipeline.rs` (residui di M-00, non bloccanti);
  - M-02: resta solo il run di 5 minuti di `cargo +nightly fuzz run fuzz_lexer` per passare a `DONE`.

## Riepilogo sprint chiusi (1–7)

- **Sprint 1–3 (`M-01` DONE, `M-02` WIP, `M-03`–`M-11`, `M-15` DONE):** pipeline completa AST → resolver → typeck → IR BLAKE3 → kernel BSP → exporter STL/report → CLI. `M-01` chiuso con i18n `it`/`en` in `forma-diag`, schemi JSON (`forma schema [diagnostic|report]`) e `--lang`. `M-02` completato (20 test + fuzz deterministico 3000 input).
- **Sprint 4 (`M-13` DONE, `M-14` DONE):** crate `forma-analysis` (`geom`, `bvh`, `overhang` P0002/P0003, `thin` P0004/P0005, `base` P0006–P0009, `orient` §13.4, `plate` shelf packing §13.5 con `FRM-P0001`), cablaggio `print { … }`, `process { … }`, `PartReport` (`orientation`, `dfam`) e sezione `[dfam]` in `forma.toml`.
- **Sprint 5 (`M-20` DONE, `M-00` DONE):**
  - `M-20`: `LimitsConfig` (`max_steps`, `max_loop_iterations`, `max_triangles`, `timeout_ms` → `E9004`), esecuzione parallela `--jobs <N>` con raccolta ordinata bit-per-bit deterministica e isolamento per-artefatto.
  - `M-00`: crate `forma-kernel-manifold` (`ManifoldKernel` via `wasmtime` `wasm32-wasi` con `weld_vertices`, fallback BSP per singola operazione e modalità stretta `with_fallback(false)`), flag `--kernel auto|manifold|fallback`, `FORMA_KERNEL`, `[kernel]` in `forma.toml`, diagnostici `I9901` / `E6106`.
- **Sprint 6 (M-25 fasi 0–2 + C1):**
  - Convenzione `"Exxxx: messaggio"` (`split_error_code`) e codice `E9910` per builtin non implementati.
  - Gruppo A (core, 15 funzioni): `sign`, `round_to`, `lerp`, `range`, `linspace`, `sum`, `reverse`, `slice`, `rand`, `dot`, `cross`, `norm`, `normalize`, `distance`, `angle_between`.
  - Strato `Shape2` (2a–2f): `forma-geom2` con booleani/offset su griglia intera `1e-6 mm`, `IrOp::*2` + triangolazione, `extrude_region`/`revolve_region` su entrambi i kernel con `fallback_ops == 0`, costruttori e operatori 2D in `shape2_fns.rs`.
  - C1: `capsule` + `polyhedron` (`IrOp::Polyhedron`, `build_polyhedron_mesh`, import diretto in Manifold).
- **Sprint 7 (chiusura M-25 → M-08 DONE, M-21, M-22):**
  - **C2:** `trim`, `project`, `slice(Solid)`.
  - **Gruppo D:** `rounded_box`, `chamfer_box`.
  - **Gruppo E:** `center_of_mass`, `component_count`, `contains`, `overlap_volume`, `no_overlap`, `min_distance`.
  - **Fase 0 / M-05:** `FRM-E9910` con exit code `70` e traduzione `it`; fix `ParamRange` (`param Length … in a..=b`) confermato; sonda `probe_builtins.forma`.
  - **M-21:** codici introdotti negli sprint 4–7 registrati nel catalogo con traduzioni `it`/`en`.
  - **M-22:** reference dei builtin generata e sincronizzata con `sync_test.rs`.
  - **Fix kernel (emerso dalla prova aereo):** `revolve_region` generava triangoli con winding invertito (solido capovolto: normali verso l'interno, disco di base con normale +Z). Corretto in `forma-kernel/src/sweep.rs` (superficie di rivoluzione e tappi della rivoluzione parziale); aggiunti test di regressione `crates/forma-kernel/tests/revolve_sign.rs`. Il difetto causava `FRM-P0006` su `hull_body` e `FRM-E9900` sulle booleane; `extrude_region` era corretto.

## Note prova aereo & debito emerso (26/11/2026)

- **Prova:** `examples/aereo.forma` (7 parti: fusoliera `revolve`, ala/coda `extrude` con `offset`/`scale`, elica con `twist` e `polar_pattern`, carrello, ruote, `assembly`, `plate`). `forma check` e `forma build` passano su entrambi i kernel; nessun builtin mancante tra quelli usati.
- **Builtin ancora `UNIMPLEMENTED` (4, tutti M-12):** `mesh` (import STL/OBJ), `text`, `text2d`, `text_cut`.
- **Debito kernel / analisi (nuovo):**
  - **`check_manifold` cieco al segno del volume:** controlla solo gli spigoli e `volume_mm3` termina con `.abs()`, quindi una mesh capovolta risulta «chiusa». Aggiungere il volume con segno a `ManifoldCheck` e trattare `volume <= 0` come non chiuso (avrebbe intercettato il bug del `revolve`).
  - **`W9900` residuo su `Fuselage`** (20 boundary edge dopo le booleane con gli slot): non bloccante, da riesaminare dopo la correzione di `Wing`.
- **Debito `examples/aereo.forma` (script, non compilatore):**
  - `Wheel`: `FRM-P0006` (il toro non ha facce piane); serve una base piana (es. `trim` della metà inferiore o cilindro raccordato).
  - `Wing` / `Tail`: `FRM-P0004` (bordo d'uscita a spessore ~0 per costruzione, probabile falso positivo) e `FRM-P0009` su `Wing` (2 corpi disconnessi, causa da indagare con bisect su `airfoil`/`extrude` con `scale`).
  - `Fuselage`: `FRM-P0007` (H/√A = 13.5 con appoggio su disco di raggio 5 mm); valutare orientamento sdraiato con base piana.
  - `Propeller`: `FRM-P0005` gap 0.00 mm (contatto pala/mozzo, da verificare visivamente).
- **Debito non-funzioni (aperto):**
  - **M-05 / spec §6.5:** accesso a `.origin` su `Frame` dà `FRM-E4040` (decidere se rendere `Frame` opaco nella spec o esporne i campi).
  - **M-05:** `[a, b]` nel corpo di un `for` inferito come `List<Length>` invece di `Vec2<Length>` senza annotazioni (serve caso minimo di riproduzione).
  - **M-03:** parole chiave usate come identificatori (es. `plate`) danno `E2001 expected identifier` senza `help`.
  - **Gruppo A:** `dot`, `norm`, `distance` restituiscono `Num` perché `Value::Vec2/Vec3` non portano la dimensione (il typeck li tipizza come `Length`).
  - **`forma-typeck/src/builtins.rs`** (modulo non montato): allineare o rimuovere.

## Prossimo sprint (8) — proposta

1. Gate finale sprint 7 (fmt, clippy `-D warnings`, `test --workspace` con `--features manifold`, `cargo deny check`).
2. Debito kernel: volume con segno in `check_manifold`; indagine `W9900` sulla fusoliera.
3. Sistemare `examples/aereo.forma` (`Wheel`, `Wing` P0009, orientamento `Fuselage`) fino a zero errori e warning solo attesi.
4. Hardening CI (vedi sopra) e chiusura M-02 (fuzz 5 min).
5. **M-19 Server MCP** (dopo M-16 Anteprima PNG) → M3; in parallelo valutare M-12 (testo/font, `mesh`).