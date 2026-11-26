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
| M-08 | Evaluator + stdlib base | P0 | **WIP** (riaperto 26/11/2026: 14 builtin ancora non implementati dopo gruppo A, fase 2 e sotto-commit C1, vedi M-25) | Gemini (sprint 2) | M-05, M-06, M-07 |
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
| M-21 | Catalogo diagnostici | P2 | TODO | — (pianificato sprint 6/7) | M-05, M-08 |
| M-22 | Docs generati | P2 | TODO | — (pianificato sprint 6/7) | M-21 |
| M-23 | Valutazione LLM, benchmark | P3 | TODO | — | M-19, M-20, M-22 |
| M-24 | Hardening di release | P3 | TODO | — | tutti |
| M-25 | Completamento runtime stdlib (strato Shape2, core, misure, rounded/chamfer, trim/capsule/polyhedron) | P0 | **WIP** (fase 0 quasi chiusa; gruppo A, fase 2 [2a–2f] e sotto-commit C1 [`capsule` + `polyhedron`] completati; restano C2 [`trim`, `project`, `slice(Solid)`], gruppo D e gruppo E) | Claude + Gemini (sprint 6) | M-07, M-08 |

**Milestone:** **M0 = DONE** (backend Manifold/WASM con fallback BSP per singola operazione integrato) · **M1 = DONE** (cubo forato + staffa NEMA-17 con STL binario e report JSON verificati) · **M2 = DONE** (`examples/arduino_enclosure.forma` con `arduino_base.stl` + `arduino_lid.stl` + report JSON DFAM) · M3 = CLI+MCP+docs · M4 = rilascio.

> **Nota (26/11/2026):** M1 e M2 sono verificate sugli esempi esistenti, che non usano lo strato `Shape2`. Un modello complesso con profili personalizzati (`examples/aereo.forma`) richiede anche i residui di M-25 (C2, gruppo D, gruppo E): vedi «Note prova aereo».

**Blocchi:**
- Nessun blocco aperto. **M-00 chiuso in sprint 5**.
- **M-08 riaperto (WIP)** per i 14 builtin non ancora implementati nel runtime (non blocca la CI, ma blocca modelli realistici e gli `assert` di `assembly`).

**CI / debito operativo**
- **Ultima verifica verde completa (pre-sprint 6):** `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (81 passati, 2 ignorati) e `cargo deny check`.
- **Verifiche sprint 6:**
  - `forma-geom2` + `deny.toml` (`Apache-2.0 WITH LLVM-exception`): `cargo deny check licenses bans` verde.
  - Commit 2e (`forma-kernel` + `forma-kernel-manifold`): fmt, clippy `-D warnings` e test verdi (`forma-kernel`: 22 passati + 1 ignorato; `forma-kernel-manifold`: 8 passati).
  - Commit 2d + 2f (`forma-typeck` + `forma-eval`): fmt, clippy `-D warnings` e test verdi (`forma-eval`: 17 passati).
  - **Sotto-commit C1 (`capsule` + `polyhedron`):** `IrOp::Polyhedron` + hashing in `forma-ir`, `build_polyhedron_mesh` + `bounds.rs` in `forma-kernel`, import diretto senza fallback in `forma-kernel-manifold`, `capsule` + `polyhedron` in `forma-eval/src/stdlib.rs`, `UNIMPLEMENTED` ridotta da **16 a 14 voci** in `forma-eval/src/sync_test.rs`.
  - **Da rieseguire:** `cargo deny check` completo (incl. `advisories` e `sources`) e `cargo test --workspace` completo dopo C1.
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
- **Builtin mancanti (`UNIMPLEMENTED` in `sync_test.rs`):** da 33 funzioni iniziali a **14 voci residue** dopo gruppo A, fase 2 e sotto-commit C1:
  - **Sotto-commit C2 (3):** `trim`, `project`, `slice(Solid)` (overload su `slice(List)`);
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

## Sprint 6 (attivo) — avanzamento M-25

**Obiettivo:** completare **M-25** per riportare **M-08 → DONE** e compilare `examples/aereo.forma` (anteponendolo a M-19 Server MCP).

### Completato finora in Sprint 6
- **Fase 0 (parziale):** convenzione `"Exxxx: messaggio"` (`split_error_code` in `forma-eval/src/lib.rs`), codice `E9910` per builtin non implementati, `forma-eval/src/sync_test.rs` aggiornato a **14 voci**.
- **Gruppo A (core, 15 funzioni):** completato in `forma-eval/src/core_fns.rs` (`sign`, `round_to`, `lerp`, `range`, `linspace`, `sum`, `reverse`, `slice`, `rand`, `dot`, `cross`, `norm`, `normalize`, `distance`, `angle_between`). *Debito noto:* `dot`, `norm`, `distance` restituiscono `Num` perché `Value::Vec2/Vec3` non portano la dimensione (il typeck li tipizza come `Length`).
- **Fase 2 — Strato `Shape2` (2a–2f): completata al 100%** (`forma-geom2` con booleani/offset su griglia intera `1e-6 mm`, `IrOp::*2` + triangolazione in `forma-ir`/`forma-kernel`, `extrude_region`/`revolve_region` in `forma-kernel` e `forma-kernel-manifold` con `fallback_ops == 0`, costruttori e operatori 2D in `forma-eval/src/shape2_fns.rs` e typeck). *Debito residuo fase 2:* allineare `forma-typeck/src/builtins.rs` (modulo non montato) se mantenuto.
- **Sotto-commit C1 (`capsule` + `polyhedron`): completato** (`IrOp::Polyhedron` in `forma-ir`, `build_polyhedron_mesh` + `bounds.rs` in `forma-kernel`, import senza fallback in `forma-kernel-manifold`, `capsule` + `polyhedron` in `forma-eval/src/stdlib.rs`, test dedicati e `UNIMPLEMENTED` ridotta a 14 voci).

---

## Piano operativo — Sprint 7 (chiusura M-25 → M-08 DONE + M-21 + M-22)

**Obiettivo dello sprint:** svuotare i 10 builtin 3D residui di **M-25**, portare **M-08 → DONE**, validare end-to-end `examples/aereo.forma` su entrambi i backend (`fallback` e `manifold`) e chiudere **M-21** (catalogo diagnostici) e **M-22** (docs generati) verso **M3**.

### Blocco 1 — Sotto-commit C2: operazioni di taglio e proiezione 3D → 2D (`UNIMPLEMENTED`: 14 → 12)
*Crate coinvolti:* `forma-kernel`, `forma-eval`.
1. **`trim(s: Solid, plane: Frame, keep: Str = "above") -> Solid`:**
   - Costruire un semispazio di taglio (box grande dimensionato sul bbox di `s` trasformato nel `Frame` del piano, orientato in base a `keep = "above" | "below"` rispetto all'asse `Z` del frame) ed eseguire `IrOp::Difference`.
2. **`project(s: Solid, plane: Frame = WORLD) -> Shape2`:**
   - Valutare la mesh di `s` (trasformata nell'inversa del `Frame`), proiettare ogni triangolo con normale compatibile o qualunque triangolo non degenere sul piano `XY` in un `Region` (`forma-geom2`) ed eseguire l'unione 2D dei triangoli proiettati, internando il risultato come `IrOp::Shape2`.
3. **`slice(s: Solid, z: Length | plane: Frame) -> Shape2`:**
   - Estendere l'overload esistente `"slice"` in `core_fns.rs` / `stdlib.rs` per accettare `Solid`: intersecare i triangoli della mesh valutata con il piano `z = const` (o `plane` trasformato), ricucire i segmenti di intersezione in anelli chiusi orientati CCW/CW (`forma_geom2::Region::from_rings`) e internare `IrOp::Shape2`.
4. **Test:** sezioni di cubo forato e toro (`slice`), proiezione ortografica su `WORLD` e piano inclinato (`project`), taglio a metà con `trim` e verifica `check_manifold()`.

### Blocco 2 — Gruppo D: primitive prismatiche arrotondate e smussate (`UNIMPLEMENTED`: 12 → 10)
*Crate coinvolti:* `forma-eval`.
1. **`rounded_box(size: Vec3 | Length, r: Length, align: Str = "bottom", segments?: Int) -> Solid`:**
   - Implementare tramite `hull` di 8 sfere di raggio `r` posizionate ai vertici del box ridotto `(size - 2r)` (con fallback a `box` se `r == 0` e validazione `2r < min(x, y, z)` → `E5310`). Applicare `align_offset`.
2. **`chamfer_box(size: Vec3 | Length, c: Length, align: Str = "bottom") -> Solid`:**
   - Implementare tramite `hull` di 8 ottaedri (o 3 box intersecati / poliedri angolari smussati a 45° di lato `c`) con validazione `2c < min(x, y, z)` → `E5310` e `align_offset`.
3. **Test:** volume analitico confrontato con la formula chiusa di `rounded_box` (box + 3 cilindri + 8 ottanti di sfera) e `chamfer_box` su entrambi i kernel (`fallback` e `manifold`).

### Blocco 3 — Gruppo E: misure 3D e interrogazioni topologiche (`UNIMPLEMENTED`: 10 → 4)
*Crate coinvolti:* `forma-kernel`, `forma-eval`.
1. **`center_of_mass(s: Solid) -> Vec3<Length>`:**
   - Calcolare il baricentro volumetrico firmato per tetraedri rispetto all'origine ($\frac{1}{4 V} \sum_i V_i (v_0 + v_1 + v_2)$) in `forma-kernel::Mesh`.
2. **`component_count(s: Solid) -> Int`:**
   - Contare le componenti connesse dei triangoli per adiacenza di spigolo/vertice in `forma-kernel::Mesh`.
3. **`contains(outer: Solid, inner: Solid | Vec3<Length>) -> Bool`:**
   - Caso punto: ray-casting / winding number su mesh chiusa. Caso solido: `volume(difference(inner, outer)) <= eps` (dopo pre-filtro AABB).
4. **`overlap_volume(a: Solid, b: Solid) -> Volume` e `no_overlap(a: Solid, b: Solid) -> Bool`:**
   - Pre-filtro rapido con `analytic_bounds` (se disgiunti → `0.0` / `true` senza valutare booleane); altrimenti valutare `intersection([a, b])` e misurare `volume_mm3()`.
5. **`min_distance(a: Solid, b: Solid) -> Length`:**
   - Se `overlap_volume(a, b) > 0` → `0.0`; altrimenti distanza minima esatta triangolo-triangolo (accelerata con AABB / BVH di `forma-analysis` o griglia spaziale).
6. **Test:** verificare tutti gli `assert` di contatto, non-compenetrazione e baricentro su assiemi multi-parte e su `examples/aereo.forma`.

### Blocco 4 — Chiusura Fase 0, verifica `aereo.forma`, M-21 e M-22
*Crate coinvolti:* `forma-core`, `forma-diag`, `forma-typeck`, `forma-cli` / docs.
1. **Chiusura Fase 0 & M-05:**
   - Confermare exit code `70` su `FRM-E9910` in `forma-core/src/lib.rs`, traduzione `it` in `forma-diag/src/i18n.rs`, test `m05_param_range_accepts_quantities` in `forma-typeck` e riproduzione minima inferenza `Vec2` nei loop `for`.
2. **Sonda e modello aereo:**
   - Creare `tests/probe_builtins.forma` + `crates/forma-core/tests/probe_builtins.rs` (zero `FRM-E9910`, tutti gli STL 2-manifold); riverificare `pocket`, `hollow`, `symmetric`, `torus`, `hull` singoletto, `box_with_lid`.
   - Compilare `examples/aereo.forma` verificando identità di volumi/bbox tra `--kernel fallback` e `--kernel manifold` e determinismo bit-per-bit tra `--jobs 1` e `--jobs 4`.
   - Aggiornare lo stato di **M-25 → DONE** e **M-08 → DONE**.
3. **M-21 (Catalogo diagnostici) e M-22 (Docs generati):**
   - Registrare nel catalogo diagnostici tutti i codici introdotti negli sprint 4–6 (`E9910`, `I9901`, `E6106`, `E6104`, `P0001`–`P0009`, `E9004`) con schema `data` e traduzioni `it`/`en`.
   - Generare la reference dei builtin sincronizzata con `forma-eval/src/sync_test.rs` e `forma-typeck`.
4. **Gate finale di sprint:**
   - `cargo fmt --all`
   - `cargo clippy --workspace --all-targets -- -D warnings`
   - `cargo test --workspace` (incluso `--features manifold`)
   - `cargo deny check`