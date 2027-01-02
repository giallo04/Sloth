# Istruzioni operative — Completamento autonomo di Sloth (M0 → M6)

Sei l'ingegnere responsabile dell'implementazione completa del progetto **Sloth** fino al massimo completamento verificabile in locale (**M0, M1, M2, M3, M4, M5 e tutta la parte tecnica automatizzabile di M6**).
Tutte le decisioni progettuali aperte sono **chiuse e delegate** nella Sezione 2: non fermarti a chiedere conferme, applicale coerentemente e procedi in autonomia fino alla verifica finale.

## 0. Stato di partenza già applicato (NON rifare)

Il commit corrente (`HEAD`) include già:
- **D-57 (`Eseguita`):** funzione unica `frontend()` in `sloth-core` usata da `check` e `build`; nuovo crate **`sloth-lower`** con `sugar` e `units` e ordine dichiarato in **`sloth_lower::PASSES`** (workspace già a **19 crate**, `docs/diagrams/crates.puml` e `docs/architecture.md` già aggiornati); classificazione chiusura mesh isolata in **`sloth-core::gate`** con costante **`MAX_WARN_BOUNDARY_EDGES`** (ancora a `32`, da eliminare in M1).
- **D-61 (`Eseguita`):** fix della conversione implicita `Field -> Solid` (`D-49`) — converte solo quando *nessuna* firma overload del builtin accetta `Field` o `Any` in quella posizione (12 esempi sistemati; misurato su 72 file di `examples/` e `docs/cookbook/`: **72/73 parti chiuse, 1.325.421 triangoli**, 0 peggioramenti).
- **Test di regressione esistenti da preservare sempre:** `d57_frontend` (3), `d61_field_transform` (3), test di `sloth-lower` (1).

## 1. Avvio e stato persistente

1. Controlla `git status`, `git branch --show-current` e `git rev-parse --short HEAD`.
   - Se la working tree ha modifiche non committate estranee, fermati e segnalale.
   - Salva l'hash di partenza come `<BASE>` e crea un branch dedicato dall'`HEAD` corrente: `git checkout -b feat/sloth-2.0-complete`. Non fare `push`, `rebase` né modificare `main`.
2. Leggi `docs/LLM/prompt_for_dev.txt` (se presente) e allineati alle sue convenzioni stilistiche. Per decisioni tecniche, priorità e roadmap prevale questo prompt.
3. Crea `target/agent_run_log.md` (fuori da git) e aggiornalo dopo **ogni** task completato o bloccato con: stato (`[FATTO | BLOCCATO | MANUALE]`), commit hash, comandi test eseguiti, output sintetico esatto e decisioni applicate. Rileggilo se il contesto si riduce.
4. Prima di iniziare ogni traguardo, leggi da disco eventuali documenti di dettaglio non ancora consultati (`docs/specs/rfc-*.md`, `docs/specs/baseline.md`, `docs/specs/idiomi.md`).
5. **Registro decisioni (`docs/specs/decisioni.md`):** lascia intatte `D-57` e `D-61` (`Eseguita`); aggiorna `D-58`…`D-60` da `Proposta` a `Eseguita` man mano che le completi; registra eventuali nuove decisioni della Sezione 2 a partire dal numero successivo a `D-61` (mai sovrascrivere `D-61`).

## 2. Decisioni vincolanti (tutti i punti aperti sono CHIUSI)

Applica esattamente queste scelte:

1. **D-57 / D-61 (vincoli da mantenere):**
   - Ogni nuovo pass di lowering AST pre-risolutore (`sloth 2.0;`) va aggiunto dentro **`sloth-lower`** e dichiarato esplicitamente in **`sloth_lower::PASSES`** preservando l'ordine (`sugar → units → resolve → typecheck`).
   - Qualsiasi modifica al type checker o a `A6` (`Field -> Solid`) deve continuare a ispezionare **tutte** le firme overload del builtin (non solo la prima) e passare `d61_field_transform`.
2. **D-58 (Versione Rust):**
   - Aggiorna `rust-version` nel `Cargo.toml` root a `"1.100"` per coincidere con `rust-toolchain.toml` (`M0 BR-02`).
3. **D-59 (Conteggio builtin ≤ 184 per D-21):**
   - Ogni builtin nel registro ha un campo `"visibility"`: `visible`, `internal` (target di lowering come `hole_at`, `place_on`, `variable_fillet`, `gradient`, ecc.) o `deprecated` (alias 1.x emessi con `SLO-D0001`).
   - Il limite **≤ 184** di `D-21` si applica esclusivamente ai builtin `visible` (quelli esposti in Language Card e `docs/language.md`). Esponi `"visibility"` in `sloth builtins --json` e separa le tre sezioni in `docs/reference.md` e `scripts/audit_std.py`.
   - Contraddizione `std::fasteners` / O4 chiusa: `.hole(M3, ...)` è la forma canonica visibile; `screw_hole`, `heat_insert_hole` e `nut_trap` diventano alias `deprecated` (`SLO-D0001`); `fastener` resta `visible`.
4. **D-60 (Metriche M2 lessicale + BPE `o200k_base`):**
   - Riporta sempre **entrambe** le metriche (`lexical` e `bpe_o200k_base`) in `sloth tokens`, `measure_baseline.py` e `docs/specs/baseline.md`. Nessun file o dominio deve peggiorare in alcuna delle due metriche.
   - Soglie di uscita: M2 richiede ≥ −40% lessicale sulla mediana per dominio (B-06, B-08…B-13, cookbook, esempi; esteso −50%) e BPE ≥ −25% sui domini non organici (meccanica, pattern, reticoli, testo, assiemi) e ≥ −15% sulle tabelle migrate; M3 porta B-01/B-02/B-03 a ≥ −60% BPE (oltre ai cap lessicali ≤ 60, ≤ 120, ≤ 250).
5. **D-14 + M6 US-08 (Codici `SLO-` → `SLO-` e `--diag-compat 1`):**
   - Emissione canonica sempre con prefisso `SLO-`. Nell'output JSON includi `"legacy_code": "SLO-..."` per ogni codice mappato.
   - Implementa il flag CLI **`--diag-compat 1`** (`M6 US-08 AC-02`) che emette tutti i codici mappati con il prefisso `SLO-` per un ciclo di rilascio.
   - Input CLI (`--dfam`), `sloth.toml` e parser diagnostica accettano entrambi i prefissi (`SLO-` e `SLO-`).
   - Aggiungi in `scripts/check_docs.py` il controllo che ogni codice diagnostico citato nei documenti esista nel registro (`M6 US-08 AC-03`).
6. **D-47 vs O5 (`repeat`):**
   - Implementa `repeat` come unico metodo canonico visibile per tutti i 5 layout: `around:` (polare), `step:` (lineare/griglia), `along:` (percorso), `on:` (superficie con `seed:` obbligatorio) e `on: sphere(...)` (Fibonacci). Due layout in conflitto nella stessa chiamata sono errore (`M2 US-09 AC-04`).
   - `for i, x in L` (`D-47`) resta pienamente supportato per cicli procedurali.
   - I 10 builtin `linear_pattern`, `polar_pattern`, `grid_pattern`, `hex_pattern`, `path_pattern`, `spherical_pattern`, `surface_pattern`, `scatter`, `scatter_surface`, `instances` diventano alias `deprecated` (`SLO-D0001`).
7. **M1 (Cancello di chiusura in `sloth-core::gate` e codici `SLO-E99xx`):**
   - Estendi direttamente il modulo esistente **`sloth-core::gate`** (NON creare un `closure_gate.rs` duplicato), invocando i controlli di `sloth-analysis` sulla **mesh finale esportata** (`BR-06`).
   - **Rimuovi la costante `MAX_WARN_BOUNDARY_EDGES`** e ogni tolleranza residua sui bordi liberi (`D-03`). Tolleranza saldatura/coincidenza deterministica: `1e-6` mm. Triangoli degeneri: area `< 1e-9` mm² (`BR-04`).
   - Codici stabili:
     - `SLO-E9901`: bordi liberi (`free_edges > 0`)
     - `SLO-E9902`: spigoli non-manifold (`non_manifold_edges > 0`)
     - `SLO-E9903`: auto-intersezioni (`self_intersections > 0`)
     - `SLO-E9904`: triangoli degeneri (area `< 1e-9` mm²)
     - `SLO-E9905`: orientamento incoerente / normale invertita
     - `SLO-E9906`: nessuna geometria prodotta (blocca anche con `--allow-open-mesh`)
     - `SLO-W9900`: esportazione difettosa autorizzata esplicitamente da `--allow-open-mesh` (`MSG-03`, `report.json` → `"exported_defective": true`). `--lenient` da solo NON abilita mai l'esportazione (`D-07`).
   - Esportazione atomica multi-parte (`BR-05`, `D-04`): scrivi tutte le parti in `.sloth-tmp-<pid>-<ir_hash>` nello stesso volume della cartella target; esegui `sloth_core::gate` su tutte; rinomina solo se il 100% passa; in caso contrario rimuovi la temp dir, lascia intatti i file precedenti e stampa `MSG-02`.
8. **M0 US-04 (CLI unica):**
   - Riusa il crate CLI già in `Cargo.toml` se presente; altrimenti crea una tabella dichiarativa statica `const COMMANDS: &[CommandDef]` in `crates/sloth-cli/src/cli_spec.rs` che guidi parsing, `--help`, sincronizzazione `docs/cli.md` e il test `m62_help` (senza aggiungere dipendenze esterne).
9. **M3 (Meshing adattivo e semantiche default):**
   - Verifica `field_to_solid_adaptive` esistente; completalo o sostituiscilo con **octree + Dual Contouring deterministico** in un modulo dedicato `adaptive_mesher.rs` (non ingigantire `field.rs`): ordine di visita fisso Morton/lessicografico (indipendente dal numero di thread), risoluzione QEF clamped alla cella con fallback al punto di massa per conservare spigoli vivi (angolo diedro entro `1°` su cubo da campo, `AC-02`), emissione manifold/watertight senza crack. Mantieni `--mesher grid` per riprodurre i risultati 1.x (`D-16`).
   - `body`: default `caps: [flat, flat]`, `n: 2.0`, `d: w`, `cw: 0`, `cd: 0`, `rot: 0`; interpolazione cubica monotona (Fritsch-Carlson); `!` = spigolo vivo; stessa quota consecutiva = gradino; quote strettamente decrescenti o `w`/`d` negativi = errore con riga; `poly` conforme a `D-35` e `θ = 0` conforme a `D-34`.
   - `sil`: default `n: 2.0`; profilo `front` dimezzato (`x >= 0`) specchiato automaticamente; errore se le quote non si sovrappongono.
   - `along` (`stroke` alias): spline Catmull-Rom liscia (min 2 punti), frame a trasporto parallelo di Bishop, default `shape: ellipse`, rampe `w`/`h` (`O1`), proiezione ortogonale su `on:`, errore `MSG-02` su auto-intersezione del profilo.
   - Pennelli `.pull`/`.pinch`/`.smooth`/`.inflate`: falloff compatto (Wendland/smoothstep), nullo oltre `r`, spostamento esatto entro `0,01` mm, ordine di applicazione nel report.
   - Generatori (`hair`, `locks`, `scales`, `folds`): PRNG deterministico (`SplitMix64`) con `seed:` obbligatorio (errore se omesso).
   - `mesh()` e displacement map: import rifiuta mesh aperte/auto-intersecanti salvo `repair: true` (`MSG-03`); ampiezza displacement entro `±5%`.
   - Soglie iniziali di fedeltà (da stringere soltanto dopo la prima misura, `BR-05`): B-01 spessore ±`0,05` mm; B-03 Chamfer ≤ `1,0` mm e Hausdorff ≤ `3,0` mm; per il volto di riferimento (`D-36`) usa in CI una testa sintetica procedurale con seed fisso e segna `[MANUALE]` la sostituzione con export CC0 MakeHuman + revisione dello scultore.
10. **M4 (Soglie contatti, sessioni, compress, trace, compare, fit, bench):**
    - `inspect --contacts`: `intersect` se overlap volume `> 1e-4` mm³; `touch` se distanza `≤ 0,05` mm senza overlap; `clearance` se `0,05 < d ≤ 5,0` mm (o gioco dichiarato); `separate` se `d > 5,0` mm. Selettore semantico che cambia conteggio o diventa vuoto dopo modifica: `SLO-W0101` (`M4 US-02 AC-03`).
    - `sloth-mcp` sessioni (`session.open`, `session.edit`, `session.patch`, `session.undo`, `session.close`): IR e stack undo solo in memoria (`BR-02`), zero esportazioni file (`BR-03`), hash BLAKE3 del sorgente per conflitti (`MSG-02`), blocco dopo 3 errori consecutivi (`AC-03`), TTL 30 minuti via trait `Clock` iniettabile (`MSG-03`, testabile senza `sleep`).
    - `sloth compress`: `--max-err` default `0,5` mm; ottimizzazione deterministica derivative-free con seed fisso; nessuna scrittura se errore oltre soglia.
    - `sloth trace`: contorno deterministico (alpha/Otsu + boundary trace + Ramer-Douglas-Peucker a N punti esatti), zero ML.
    - `sloth compare`: rasterizzatore ortografico software deterministico matching `ref`, IoU + distanza media bordi + delta colore + heatmap PNG + JSON indicazioni locali.
    - `sloth fit`: ricerca derivative-free deterministica (pattern/Nelder-Mead) con `seed` e `budget` fissi, errore finale mai peggiore di quello iniziale.
    - Benchmark `scripts/bench_agents.py` + `bench/agent_tasks/` (≥ 30 compiti verificabili, lint + intervallo di confidenza + fixture PNG sintetiche per foto-a-modello e task `patch`), verificato via `--dry-run`/mock deterministico; **non** fare chiamate API live a pagamento a `claude-sonnet-5-5` se mancano le credenziali.
11. **M5 (Kit semantici `std/*.sloth` — default e intervalli chiusi):**
    - File incorporati nel binario con `include_str!` (`D-38`): `std/anatomy.sloth`, `std/mech.sloth`, `std/character.sloth`, importati con `use std::<modulo>::*;`, zero I/O disco/rete, **zero collisioni di nome** con qualsiasi builtin (`visible`, `internal` o `deprecated`) verificato in CI.
    - **`std::anatomy`** (default ricavati da `canon(testa)` usando altezza/larghezza del `body`, tutti sovrascrivibili; validazione esplicita con `MSG-01`: `{parametro} = {valore} è fuori dall'intervallo {min}…{max}.`):
      - `eye(testa, r: 5.5)` — `r ∈ [1, 30]` mm
      - `brow(testa, arch: 0.5, w: 4.5, tilt: 0)` — `arch ∈ [0, 1]`, `w ∈ [0.5, 20]` mm, `tilt ∈ [-45, 45]` deg
      - `nose(testa, len: 26, w: 12, tip: 4)` — `len ∈ [2, 60]` mm, `w ∈ [2, 40]` mm, `tip ∈ [0.5, 20]` mm
      - `lips(testa, w: 32, up: 3.1, lo: 4.0, cupid: 0.5)` — `w ∈ [4, 80]` mm, `up/lo ∈ [0.5, 20]` mm, `cupid ∈ [0, 1]`
      - `ear(testa, h: 28, w: 16, flare: 18)` — `h ∈ [4, 80]` mm, `w ∈ [2, 50]` mm, `flare ∈ [0, 60]` deg
      - `hand(size: 1.0, curl: 0.2)` — `size ∈ [0.2, 5.0]`, `curl ∈ [0, 1]`
      - `hair(testa, len: 40, locks: 24, curl: 0.3, seed: 1)` — `len ∈ [1, 300]` mm, `locks ∈ [1, 200]`, `curl ∈ [0, 1]`, `seed` obbligatorio
    - **`std::mech`** (validazione esplicita con `MSG-02`: `Non c'è spazio per le viti: servono almeno {n} mm di {dimensione}.`):
      - `screw_box` / scatola con coperchio e 4 viti M3 agli angoli (spazio minimo: `inner_x >= 2 * (boss_d + wall)` e `inner_y >= 2 * (boss_d + wall)` con `boss_d = 2.5 * screw_d`, calcolato dal parametro `screw`, default `M3`, `wall >= 1.2` mm)
      - `hex_panel` / pannello forato esagonale con bordo raccordato
      - `bracket`, `hinge`, `snap_fit` (gioco default letto da `fit_gap("slide")` / profilo stampa, sovrascrivibile), `hook`.
    - **`std::character`**: `torso`, `collar`, `cape`, `hat_band` ancorati a landmark richiesti (`@spalla.L`, `@spalla.R`, `@collo`, `@testa`); se un landmark manca, errore esplicito che nomina il landmark (`M5 US-03 AC-02`).
    - Soglie CI (`BR-02` rispettata: parti solo dopo che B-01…B-03 in M3 sono passati): B-01 ≤ 25, B-02 ≤ 30, B-04 ≤ 120, B-05 ≤ 250 (IoU ≥ 0,95), B-08 ≤ 40 (parti chiuse, zero interferenze), B-09 ≤ 30 token.
12. **M6 (Standard 2.0 — scelte chiuse su percorsi, LSP, `docs/it/` e release):**
    - Specifica formale in **`docs/spec/`** con `LICENSE` proprio `Apache-2.0` (`D-12`, `BR-05`), comprendente grammatica EBNF, tipi/dimensioni, semantica di valutazione e builtin, formato report/diagnostica.
    - Suite **`conformance/`** con `LICENSE` proprio `Apache-2.0`, **≥ 500 casi** (sintassi, tipi, errori, numerici, geometria con tolleranza Chamfer — MAI hash mesh dipendente da Manifold, `BR-01`), runner con flag **`--impl <comando>`** (`MSG-03`) e lint anti-Manifold (`AC-03`); 100% pass contro `sloth`.
    - `VERSIONING.md` (linguaggio vs compilatore, breaking change, deprecazione ≥ 1 versione minore `BR-03`, supporto 1.x 12 mesi `D-08`/`BR-04`) + avviso deprecazione compilando `sloth 1.2;` con 2.x (`MSG-01`).
    - **`sloth-lsp`** (nuovo crate nel workspace, porta il totale da **19 a 20 crate**) su stdio riutilizzando `sloth_core::frontend` + estensione VS Code minima in `editors/vscode/` (client LSP, completamento builtin con doc, goto-def, formattazione, resilienza su errori di sintassi, target **≤ 300 ms** su file da 1.000 righe misurato da un test). Aggiorna `docs/diagrams/crates.puml` (19 → 20).
    - **Lingua docs (`D-15`, `US-05`):** NON tradurre massivamente a tappeto tutta la documentazione italiana esistente (resta `[MANUALE]` la traduzione editoriale completa). Crea l'infrastruttura verificata in CI: `docs/it/` con intestazione commit inglese di riferimento, `MSG-02` (`Questa traduzione è indietro di {n} versioni rispetto all'inglese.`), check di obsolescenza in `scripts/check_docs.py` e almeno 1 pagina pilota allineata.
    - **Release & budget (`US-06`, `D-39`):** `.github/workflows/release.yml` su tag `v2.x.y` (Linux/Windows/macOS `x86_64` + `arm64`, checksum SHA256, SBOM CycloneDX, firma keyless Sigstore OIDC + istruzioni `cosign verify-blob`), più **`bench/budget.toml`** e script check CI (fail se tempo o memoria peggiorano oltre il **10%**).
    - **Governance & RFC (`US-07`):** verifica e completa `GOVERNANCE.md` (ruoli, tempi decisione, disaccordi, aggiunta manutentore), `rfcs/0000-template.md` (problema, proposta, alternative, compatibilità, migrazione, test di conformità), `SECURITY.md` e `.github/pull_request_template.md` (checklist obbligatoria che rifiuta RFC senza test di conformità).
13. **Dipendenze, licenze e vincoli di build:**
    - Non eseguire **mai** `cargo clean` (build iniziale Manifold WASM ≈ 18 min su un core).
    - Non copiare mai codice o testi da `sculta` (`D-13`). Mantieni gli header SPDX in ogni file nuovo o modificato (`AGPL-3.0-only` per implementazione, `Apache-2.0` per `docs/spec/` e `conformance/`, `D-12`).
    - Preferisci `std` e dipendenze già presenti in `Cargo.lock`. Aggiungi una nuova dipendenza solo se inevitabile e solo con licenze compatibili con `deny.toml` (`MIT`, `Apache-2.0`, `ISC`, `BSD-3-Clause`).
    - Per **BPE `o200k_base` in `sloth tokens`**: carica il vocabolario già versionato in `scripts/tokenizer/` con un tokenizer Rust minimo e puro, verificando che coincida con `scripts/measure_baseline.py`.
    - Isola ogni nuovo sottosistema in moduli piccoli e coesi (`cli_spec.rs`, `adaptive_mesher.rs`, `body_sil.rs`, `along.rs`, `inspect.rs`, `contacts.rs`, `mcp_session.rs`, `trace_compare.rs`, `compress_fit.rs`; M1 estende invece il già esistente **`sloth-core::gate`**); evita refactoring estetici su `field.rs`, `stdlib.rs`, `builtins/lib.rs`, `cli/main.rs`.

## 3. Strategia di test veloce (OBBLIGATORIA — non lanciare `--workspace` a ogni modifica)

1. **Durante l'implementazione di un singolo task:**
   - Solo `cargo check -p <crate_toccato>`
   - Solo `cargo test -p <crate_toccato> <filtro_test_specifico>`
   - Solo `python3 scripts/check_docs.py` se tocchi docs/script/SPDX.
   - Evita `--workspace` e `--release` nel ciclo interno modifica → verifica.
2. **Prima del commit atomico di ogni feature:**
   - `cargo fmt -p <crate_toccato> -- --check` (formatta se serve)
   - `cargo clippy -p <crate_toccato> --all-targets -- -D warnings`
   - `cargo test -p <crate_toccato>` (soli test del crate toccato; per `sloth-cli` solo i test di integrazione della feature se gli altri sono lenti).
   - Commit atomico: `git add <file_del_task>` + `git commit -m "<tipo>(<ambito>): <descrizione>"`.
3. **Gate di traguardo (una volta alla chiusura di ciascuna milestone M0, M1, M2, M3, M4, M5, M6):**
   - `cargo fmt --all --check`
   - `cargo clippy --workspace --all-targets -- -D warnings`
   - `cargo test --workspace --no-fail-fast`
   - `python3 scripts/check_docs.py`
   - Ai gate M1/M2/M3/M5: build `cargo build --release -p sloth-cli` (riusata finché non cambiano i sorgenti) + `scripts/measure_baseline.py --json target/baseline_<M>.json` + `scripts/check_equivalence.py`.
4. **Anti-loop:** massimo **5 tentativi** mirati sullo stesso fallimento prima di cambiare strategia (test minimale / isolamento). Se resta insoluto dopo un cambio di approccio completo, registra `BLOCCATO` in `target/agent_run_log.md` con comando/stack/causa esatta, esegui rollback pulito del solo task fallito e prosegui con il resto del piano.

## 4. Piano di esecuzione in ordine di dipendenza

### Fase 0 — Verifica rapida post D-57/D-61 & D-58
1. Esegui `python3 scripts/check_docs.py` e `cargo check --workspace --all-targets`.
2. Esegui i test rapidi sui fix recenti: `d57_frontend`, `d61_field_transform`, `cargo test -p sloth-lower`, più i test M2 (`m2_us02_units`, `m2_us03_at_color`, `m2_us05_tables`, `different_vertex_counts_are_resampled`).
3. Se presente `tiktoken`, salva `target/baseline_start.json` con `measure_baseline.py` + `check_equivalence.py` (senza sovrascrivere `docs/specs/baseline.md`) per aggiornare le misure di token ferme prima di `D-54`…`D-61` e confermare le metriche note (72/73 parti chiuse, 1.325.421 triangoli).
4. Applica **D-58** (`rust-version = "1.100"` in `Cargo.toml`, segna `D-58` `Eseguita` in `decisioni.md`).

### Fase 1 — M0 (`docs/specs/fondamenta.md`)
1. `US-03`: verifica `sloth serve` (forwarding argomenti, exit code `127`, `MSG-01`, zero nuove dipendenze in `sloth-cli`).
2. `US-04`: `cli_spec.rs` fonte unica per parsing, `--help`, sync `docs/cli.md` e test `m62_help`.
3. `US-05`: in `scripts/check_docs.py` verifica (a) rigenerazione `docs/reference.md` via `python3 scripts/gen_language_ref.py` (`MSG-02`), (b) compilazione con `sloth check` di tutti i blocchi di codice `sloth` non marcati `ignore` con motivo, (c) link relativi rotti con file e riga.
4. `US-06`: aggiungi al controllo asset (`scripts/check_readme_assets.ps1` / `check_docs.py`) la verifica che tutti i crate del workspace (ora 19, poi 20 in M6) compaiano in `docs/diagrams/crates.puml`.
5. `US-01` / `US-02` / `US-07`: verifica `.github/workflows/ci.yml` (matrice Linux/macOS/Windows, `kit-example` con `--kernel manifold`, confronto hash BLAKE3 cross-OS, artefatto `baseline.json` + soglie). Segna `[MANUALE]` protezione `main` e 20 run verdi GitHub.

### Fase 2 — M1 (`docs/specs/mesh-chiuse.md`)
1. Estendi **`sloth-core::gate`** con i codici `SLO-E9901…E9906` e `SLO-W9900`, **rimuovendo `MAX_WARN_BOUNDARY_EDGES`** e qualsiasi tolleranza sui bordi liberi (`D-03`, `D-05`, `D-07`, `BR-01`…`BR-06`).
2. Implementa esportazione atomica multi-parte su temp dir nello stesso volume (`US-04`, `US-05`, `MSG-02`) e JSON strutturato (`US-07`). Test `m1_us<NN>_ac<NN>`.
3. Correggi le **cause radice geometriche** (non aggirare alterando i `.sloth`):
   - `examples/mech_statue.sloth`
   - `tests/regressions/open_mesh/pinguino_nodi.sloth`
   - `tests/regressions/open_mesh/cappello_ciocche.sloth`
   - `tests/regressions/open_mesh/reticolo_parete.sloth` (`B-12`)
4. Fuzzer/property test deterministico su alberi di operazioni (primitive, booleane, `lattice`, deformazioni, campi) con shrinker che salva i casi difettosi in `tests/regressions/open_mesh/` (`US-08`: ≥ 10.000 alberi nel test CI e 100.000 in un test `--ignored` / run locale dedicata prima di chiudere M1).
5. **Gate M1:** 0 parti aperte su 73 (corpus + B-12), 0 mesh difettose esportate. Aggiorna `docs/specs/baseline.md`.

### Fase 3 — M2 (`docs/specs/linguaggio-conciso.md` + `idiomi.md`)
1. Applica **D-59** (visibilità builtin ≤ 184 `visible`) e **D-14** (`SLO-` canonico, `legacy_code` JSON, `--diag-compat 1`, alias input `--dfam`/`sloth.toml`, check docs su codici diagnostici).
2. Completa eventuali gap di `D-43`…`D-56` registrando ogni nuovo pass sintattico in **`sloth_lower::PASSES`**: `A1`–`A6` (`Field -> Solid` rispettando **`D-61`** su tutte le firme overload + primitiva unica con `MSG-03` su ambiguità), `A8` (`rows`), `A9` (default coerenti: centrate, `.ground()`, `ellipse` raggi, argomento tondo unico, diagnostiche trappole 1.x).
3. Completa `O1`–`O6`, `O8`: rampe `[a, b]` / `[a, b@.4, c]` (`US-06`), selettori semantici (`&`, `|`, `-`, errore se vuoto), relazioni (`.on`, `.beside`, `.flush`, `.centered`), operazioni a intento (sconfinamento tagli, `.hole(d:)`, `.hole(M3, at: corners()|grid()|ring()|along(), head:, insert:)`, `.pocket`, `.slot`, `.shell`, `.engrave`/`.emboss`), `repeat` (5 layout + deprecazione dei 10 builtin) + `for` (`D-47`), deformazioni senza cerimonia, default derivati.
4. Implementa/completa: `sloth fmt --migrate [--check] [--compact]` (`ir_hash` invariato salvo `D-17`, `MSG-02`), `sloth check --expand`, `SLO-I0002` (solo se `ir_hash` identico), `SLO-I0003` (tabelle ≥ 500 token), `sloth tokens` (lessicale + BPE `o200k_base` da `scripts/tokenizer/`), `sloth check --stats`, `sloth docs --card` (≤ 3.000 BPE, compilata in `check_docs.py`), `sloth idioms <dir>` (AST clone detection deterministico in Rust).
5. Consolidamento builtin (≤ 184 `visible`), aggiorna `scripts/audit_std.py` e `docs/specs/idiomi.md`.
6. **Gate M2:** suite workspace + `measure_baseline.py` + `check_equivalence.py` su copia migrata di corpus e banchi B-06, B-08…B-13 (`D-60`: lessicale + BPE). Aggiorna `D-59` e `D-60` a `Eseguita`.

### Fase 4 — M3 (`docs/specs/alta-fedelta.md` + `forme-parametriche.md`)
1. **Passo 1 — Meshing adattivo (`D-16`):** `adaptive_mesher.rs` (octree + Dual Contouring deterministico, QEF, Morton, zero crack, angolo diedro ≤ 1°, `--mesher grid`). Abilita subito **`A7` (`budget` / risoluzione automatica)** di M2 (`US-11`). Benchmark testa 80 × 90 × 110 mm a 0,2 mm in ≤ 60 s e ≤ 2 GB, 0 parti aperte, hash identico tra run.
2. **Passo 2 — `body` e `sil`:** `sym`, `spine`, `caps`, `facets`, `!`, gradini, `poly` (`D-35`), errori con riga. Test su B-03 e B-10.
3. **Passo 3 — Superficie `(θ, t)` (`D-34`), landmark (`mark`, `@nome`, `canon`), `.snap(to:)`, `along`/`stroke`, `fold`, `bump`, `dent`, `groove`, `relief`** (spessore locale + auto-intersezioni `MSG-02`). Abilita `.pose(@landmark: rot(...))` (`M2 US-19 AC-01`).
4. **Passo 4 — Pennelli (`.pull`, `.pinch`, `.smooth`, `.inflate`) e gabbie di controllo (`patch`/Catmull-Clark con crease + `loft`).**
5. **Passo 5 — Generatori deterministici (`hair`, `locks`, `scales`, `folds`, `seed:` obbligatorio), `mesh()` (`MSG-03`) e displacement map.**
6. **Gate M3:** crea versioni 2.0 dei banchi B-01, B-02, B-03, B-04, B-05, B-10, B-11 (preservando la baseline 1.x in `bench/banchi.json`), misura token lessicali, BPE, Chamfer, Hausdorff e chiusura (`0` parti aperte). Fissa soglie in CI (`BR-05`) e predisponi testa sintetica procedurale come riferimento provvisorio (`D-36` MakeHuman resta `[MANUALE]`).

### Fase 5 — M4 (`docs/specs/strumenti-ispezione-agenti.md`)
1. `sloth inspect [--part A] [--contacts] [--format json]` con schema JSON in `sloth schema` e `SLO-W0101` per selettori instabili.
2. `sloth-mcp` sessioni transazionali (`session.open`, `session.edit`, `session.patch`, `session.undo`, `session.close`) con hash BLAKE3, stop dopo 3 fallimenti consecutivi, `Clock` iniettabile per TTL 30 min.
3. `sloth docs --grammar gbnf` dal parser + test di campionamento di 1.000 programmi (≥ 99% senza errori sintassi) + check allineamento CI.
4. Ciclo chiuso: `ref` (`D-26`), `sloth trace`, `sloth compare`, `patch <addr> <val>`, `sloth compress` (`--max-err 0.5`), `sloth fit` (`seed` + `budget`).
5. Studio `sloth-serve` (`D-37`): pannello laterale unico ("Diagnostica" / "Ispeziona"), overlay `ref`, livello viewport mappa di distanza in mm, clic per copiare coordinate + landmark più vicino + `(θ, t)`.
6. Studio fattibilità WASM (`US-07`): verifica `cargo check --target wasm32-unknown-unknown -p sloth-core` e scrivi `docs/specs/wasm-feasibility.md`.
7. Benchmark `scripts/bench_agents.py` + `bench/agent_tasks/` (≥ 30 compiti verificabili, fixture PNG sintetiche, lint, intervalli di confidenza, verificato via `--dry-run`/mock).

### Fase 6 — M5 (`docs/specs/kit-semantici.md`)
1. Crea `std/anatomy.sloth`, `std/mech.sloth` e `std/character.sloth` secondo le firme, default e intervalli della Sezione 2.11, incorporati nel binario (`D-38`, `include_str!`), con check CI anti-collisione sui nomi builtin.
2. Verifica `MSG-01`, `MSG-02` e landmark mancanti (`US-03 AC-02`).
3. **Gate M5:** compila tutti i kit (`0` parti aperte) e misura in CI B-01 (≤ 25), B-02 (≤ 30), B-04 (≤ 120), B-05 (≤ 250, IoU ≥ 0,95), B-08 (≤ 40, zero interferenze), B-09 (≤ 30).

### Fase 7 — M6 (`docs/specs/standard-2-0.md`, parte tecnica)
1. **`docs/spec/` (`Apache-2.0`):** `LICENSE`, EBNF, tipi/dimensioni, semantica valutazione e builtin, formato report/diagnostica; check CI copertura 100% builtin di `docs/reference.md` (`AC-02`); test generazione programmi validi e mutati non validi dalla EBNF (`AC-03`).
2. **`conformance/` (`Apache-2.0`):** `LICENSE`, **≥ 500 casi** (sintassi, tipi, errori, numerici, geometria con tolleranza Chamfer), runner con `--impl <comando>` (`MSG-03`), lint anti-Manifold (`AC-03`); 100% pass contro `sloth`.
3. **`VERSIONING.md` + compatibilità 1.x:** politica completo/deprecazione/12 mesi 1.x (`D-08`), check CI presenza voce guida di migrazione per breaking change, avviso `MSG-01` su `sloth 1.2;`.
4. **`sloth-lsp` (20° crate) + `editors/vscode/`:** diagnostica/hover/completamento builtin con doc/goto-def/formattazione su stdio, riutilizzando `sloth_core::frontend`, resilienza sintassi, test di latenza **≤ 300 ms** su file da 1.000 righe. Aggiorna `docs/diagrams/crates.puml` (19 → 20).
5. **`docs/it/` (`D-15`):** scaffold + header commit inglese di riferimento + check CI `MSG-02` (avviso oltre una versione minore di ritardo) + 1 pagina pilota allineata.
6. **Release & budget (`US-06`, `D-39`):** `.github/workflows/release.yml` (tag `v2.x.y`, Linux/Windows/macOS `x86_64` + `arm64`, checksum SHA256, CycloneDX SBOM, firma keyless Sigstore OIDC + doc verifica), `bench/budget.toml` + script CI soglia +10%.
7. **Governance & RFC (`US-07`):** verifica/completa `GOVERNANCE.md`, `rfcs/0000-template.md`, `SECURITY.md` e `.github/pull_request_template.md` (checklist RFC con test di conformità obbligatorio).
8. **Azioni `[MANUALE]` da NON fingere completate:** ricerca anteriorità marchio `D-11` e parere legale, traduzione editoriale integrale inglese↔italiano di tutta `docs/` (`D-15`), attivazione remota branch protection GitHub e 20 run CI verdi, export manuale CC0 MakeHuman + revisione scultore (`D-36`), prima release taggata firmata Sigstore su GitHub, esecuzione API live a pagamento `claude-sonnet-5-5` × 5 ripetizioni (`D-41`).

## 5. Verifica finale e consegna

1. Esegui una sola volta al termine:
   - `cargo fmt --all --check`
   - `cargo clippy --workspace --all-targets -- -D warnings`
   - `cargo test --workspace --no-fail-fast`
   - `python3 scripts/check_docs.py`
   - `git status` e `git log --oneline <BASE>..HEAD`
2. Produci un riepilogo finale compatto e fattuale basato esclusivamente sugli output reali:
   - **Stato per milestone (M0…M6):** criteri di uscita soddisfatti vs non soddisfatti con i numeri esatti misurati (token lessicali e BPE, parti aperte/chiuse, conteggio builtin `visible`/`internal`/`deprecated`, casi `conformance/`, latenza LSP, tempi/memoria meshing, Chamfer/Hausdorff).
   - **Elenco commit** (`hash — messaggio`).
   - **Task `BLOCCATO`** (file, comando, ultime righe di errore, causa e cosa serve per sbloccarlo).
   - **Checklist `[MANUALE]`** per il manutentore (solo le azioni esterne/umane della Fase 1.5 e 7.8).