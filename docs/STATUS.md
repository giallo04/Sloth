# Forma — Stato

Stati: TODO · WIP · REVIEW · DONE · BLOCKED · FUORI SCOPE. Priorità: P0 > P1 > P2 > P3.

Ultima verifica reale: **26/11/2026** (audit dello STATUS contro repo e output di `cargo`; ricognizione di IR, typeck, kernel, wrapper Manifold e dispatch dei builtin per il piano organico e la documentazione; passate sul codice per la guida `docs/language.md`; **sprint 8: volume con segno nel kernel, segnalazione delle mesh capovolte in `forma-core`, M-27 fasi 1, 2a, 2b, 2c; gate verde (`fmt --check`, `clippy -D warnings`, `cargo test --workspace --no-fail-fast`) dopo la fase 2c; esempi rieseguiti**).

| ID | Modulo | Pri | Stato | Agente | Dipende da |
| --- | --- | --- | --- | --- | --- |
| M-00 | Spike WASM + Manifold | P0 | DONE | Claude (sprint 5) | — |
| M-01 | Workspace, CI, diag, units | P0 | DONE | Claude (sprint 3) | M-00 |
| M-02 | Lexer | P0 | WIP (manca fuzz 5 min) | Claude (sprint 3) | M-01 |
| M-03 | Parser, AST, formatter | P0 | DONE | Gemini (sprint 2) | M-02 |
| M-04 | Resolver | P0 | DONE | Gemini (sprint 2) | M-03 |
| M-05 | Type checker | P0 | DONE | Gemini (sprint 2) + sprint 7 | M-04 |
| M-06 | IR, hash-consing | P0 | DONE | Gemini (sprint 2) | M-01 |
| M-07 | Kernel Manifold, tassellazione | P0 | DONE | Gemini (sprint 2) | M-00, M-06 |
| M-08 | Evaluator + stdlib base | P0 | DONE (M-26 chiuso il 27/11; `text`, `text2d`, `text_cut` fuori scope, vedi M-12) | Gemini (sprint 2) + Claude (sprint 7) | M-05, M-06, M-07 |
| M-09 | Profili, tolleranze | P1 | DONE | Gemini (sprint 2) | M-08 |
| M-10 | Features, fasteners, enclosure | P1 | DONE | Gemini (sprint 2) | M-08, M-09 |
| M-11 | Exporter STL + report | P0 | DONE | Gemini (sprint 2) | M-07, M-08 |
| M-12 | Testo (`text`, `text2d`, `text_cut`) | P2 | **FUORI SCOPE** (rimosso da resolver, typeck e `UNIMPLEMENTED` il 27/11) | — | M-08 |
| M-13 | Analyzer DFAM | P1 | DONE | Claude + Gemini (sprint 4) | M-07, M-09, M-11 |
| M-14 | Orienter + plate | P1 | DONE | Claude + Gemini (sprint 4) | M-13 |
| M-15 | Core + host + CLI base | P0 | DONE | Gemini (sprint 2) | M-08, M-11 |
| M-16 | Anteprima PNG | P2 | TODO | — | M-13, M-15 |
| M-17 | calibrate | P2 | TODO (da riesaminare: dipendeva dal testo per le etichette) | — | M-15 |
| M-18 | Host JS e distribuzione | P2 | TODO | — | M-15 |
| M-19 | Server MCP | P2 | TODO | — | M-15, M-16 |
| M-20 | Limiti, isolamento, --jobs | P1 | DONE | Gemini (sprint 5) | M-15 |
| M-21 | Catalogo diagnostici | P2 | **WIP** (≈10 codici registrati su ≈85 usati) | Claude (sprint 7) | M-05, M-08 |
| M-22 | Reference dei builtin **generata dal registro** (M-36): una voce per funzione con firma, unità, default, errori, esempio verificato; completa solo dopo M-33 | P2 | TODO (nessuna reference nel repo) | — | M-21, M-36 |
| M-23 | Valutazione LLM, benchmark: compile rate e pass@1 su compiti campione, con e senza docs; serve a iterare M-37 | P3 | TODO | — | M-19, M-20, M-22, M-35, M-37 |
| M-24 | Hardening di release | P3 | TODO | — | tutti |
| M-25 | Completamento runtime stdlib | P0 | DONE (sprint 7: Shape2, core, misure, rounded/chamfer, trim/capsule/polyhedron) | Claude + Gemini (sprint 6–7) | M-07, M-08 |
| M-26 | `mesh`: import STL/OBJ come `Solid` | P2 | **DONE** (27/11: STL binario/ASCII e OBJ, nodo `Polyhedron`, E5320-E5323) | — | M-08, M-07 |
| M-27 | Dimensione fisica nei `Vec2/Vec3`, a runtime e nel typeck. **Fasi 1, 2a, 2b, 2c FATTE (26/11, gate verde):** `Value::Vec2([f64;2], Dim)` / `Vec3([f64;3], Dim)`; dimensione propagata in letterali, indice, `for`, campi `.x/.y/.z`, `Display`, `Vec * k`, `Vec / k`, `dot`, `norm`, `distance`, `normalize`, `vec2`, `vec3`; typeck allineato (vedi «Lavori del 26/11»). **Residui:** (a) controllo di coerenza delle dimensioni nel letterale `[a, b]` (`[1mm, 2deg]` → `E4001`); (b) errore a runtime per `Vec + Vec` con dimensioni diverse (rimandato finché non si vede l'effetto sugli esempi: `check` sugli esempi è pulito); (c) test propri nel typeck (`forma-typeck` ha 0 test); (d) `[a, b]` nel corpo di un `for` inferito `List<Length>` (M-05) | P1 | **WIP** (fasi 1–2c fatte; restano i residui a–d) | Claude | M-05 |
| M-28 | Curve e percorsi: `Value::Path(NodeId)` + `Ty::Path2/Path3` (foglia IR come `Shape2`); builtin `path(points)`, `spline(points, closed)`, `arc`, `helix`, campionamento per lunghezza d'arco, tangente/normale, frame a minima rotazione, `offset_path` | P1 | TODO | — | M-27, M-25, M-36 |
| M-29 | Sweep, loft, pipe: `sweep(Shape2, Path3, twist, scale)`, `loft([Shape2], …)`, `pipe(Path3, r)` a raggio variabile (`Extrude` copre già il caso rettilineo con `twist_rad`/`scale_top`) | P1 | TODO | — | M-28 |
| M-30 | Layer **Field** (SDF) come nodi IR `F*` + meshing deterministico (dual contouring o marching cubes con tabelle fisse), `field_from_solid` (mesh → SDF con pseudonormali), `field_to_solid`. API per LLM a livello Solid→Solid: `blend(a, b, radius)`, `lattice(solid, cell, strut)`, `displace(solid, amplitude, scale, seed)`; il tipo `Field` resta avanzato. Iniziare con spike M-30a | P1 | TODO | — | M-06, M-07, M-20, M-21, M-36, **crate `forma-spatial`**, ~~sprint 8 punto 4 (volume con segno)~~ **soddisfatto il 26/11** |
| M-31 | Operazioni su mesh: `refine`/`subdivide`, `smooth`, `simplify`, `remesh`. Manifold esporta `refine`, `refine_to_length`, `refine_to_tolerance`, `smooth`, `smooth_by_normals`, `simplify`, ma il wrapper non le usa e la semantica può divergere dal fallback Rust (vedi decisione 5). `hull` esiste già | P2 | TODO | — | M-26, M-07 |
| M-32 | Deformazioni: `twist`, `taper`, `bend`, FFD a reticolo, `warp` con campo. In Rust (il `manifold_warp` richiede una callback host non esposta dal wrapper) | P2 | TODO | — | M-30, M-31 |
| M-33 | Realizzare nel kernel i nodi IR **già esistenti** `Offset`, `Shell`, `Fillet` (oggi `UnsupportedOp`: confermato in `bounds.rs::unsupported_name`) via SDF; builtin `fillet`, `thicken`, `grow/shrink`; `offset` smista per tipo (Shape2 → `Offset2`, Solid → `Offset`), come già fa `slice`; `hollow` guadagna `method: "offset"` (via `IrOp::Shell`), **nessun builtin `shell`** separato. `Chamfer` generico resta fuori (esiste `chamfer_box`) | P1 | TODO | — | M-30 |
| M-34 | DFAM per forme organiche: overhang/thin su mesh ad alta densità, limite `max_cells`, soglia triangoli per le booleane BSP (**dato reale:** `control_box_kit.forma` con `--kernel fallback` lascia 41 e 128 boundary edge a ≈12k e ≈7,7k triangoli), diagnostici dedicati con `help` | P2 | TODO | — | M-13, M-21, M-30 |
| M-35 | Esempi organici + test di determinismo (hash IR e STL identici su più run/OS, `fallback` vs `manifold`); ogni esempio entra anche nel cookbook M-37 | P2 | TODO | — | M-29, M-30, M-33 |
| M-36 | **Registro unico dei builtin** (fonte di verità) con overload tipizzati: per ogni firma nome, modulo `std::*`, parametri (nome, tipo, dimensione, default), ritorno, riassunto en/it, esempio, codici di errore, stato `implemented`. Sostituisce le liste del resolver, il `match` per nome del typeck (oggi controlla solo alcuni argomenti), `UNIMPLEMENTED` di `sync_test` e le liste `*_fns`; abilita errori strutturati dei builtin (oggi `Err(String)` senza codice) e la reference generata. Crate di basso livello usato da resolver, typeck, eval e generatore docs | P1 | **WIP** (fase 1 fatta: crate `forma-builtins` con 105 nomi, test `registry_matches_resolver`; fase 2 fatta (commit 2ec7537): firme di ~50 builtin nel registro, corretti `hollow` e `polar_pattern`; fase 3 applicata: 15 funzioni di `core_fns.rs` (sign ... angle_between); fase 4: 12 funzioni matematiche e vettoriali; fase 5 applicata: 8 forme e profili (`cylinder sphere capsule polyhedron circle ellipse ngon revolve`); fase 6 applicata: ultimi 16 nomi (operazioni, misure, tolleranze); **tutti i nomi del registro hanno una firma**; fase 7: `ONE_OF`, `OVERLOADS`, nuovi `Kind`; fase 8: `bind_positions` puro con test; fase 9 applicata: modalita' ombra `FORMA_BIND_SHADOW` in `call_builtin` (solo stderr); fase 10: `slice` fra gli overload, l'ombra salta le funzioni in `OVERLOADS`; fase 11: `rounded_box` con `segments`; fase 12: `ALT_SIGS` (slice su Solid), `find_all`, `bind_any`, ombra attiva su tutti i nomi; fase 13a: `FORMA_BIND_ENFORCE`; fase 13b applicata: rifiuto anticipato **di default** (opt-out `FORMA_BIND_ENFORCE=0`), `get_arg` conta i posizionali fra i soli posizionali; poi 13c: rimuovere `QUERIED`/`check_named_args`) | — | M-21 |
| M-37 | **Documentazione del linguaggio per LLM**: guida breve (cheat sheet), reference generata, cookbook di esempi compilati in CI, errori comuni, bundle a più livelli di dimensione, comando `forma docs`, risorse MCP, **README riscritto**. Fonte unica = codice e test attuali (la spec v1.2 e il README sono considerati obsoleti). Bozza **v1.5** di `docs/language.md` scritta (26/11): sintassi, versione, `for`, `process`, primitive, profili 2D, trasformazioni, ancore, fori e pattern verificati sul codice; non riletti: firme matematiche/liste ed errori di `call_user_fn`. Da aggiornare con M-27 (dimensione dei vettori, `vec2`/`vec3` con soli numeri puri danno `Vec<Num>`) | P1 | WIP (bozza v1.5) | Claude | M-36, M-21, M-22 (reference) |

**Milestone:** M0 = DONE · M1 = DONE (cubo forato + staffa NEMA-17, STL e report JSON) · M2 = DONE (`examples/arduino_enclosure.forma`: base + coperchio + report DFAM) · M3 = CLI+MCP+docs (CLI ok; **mancano server MCP, catalogo completo, registro builtin e docs generati**) · **M3.5 = Modellazione organica + documentazione per LLM** (M-27…M-37; esempi target: manopola ergonomica con `loft`, vaso con maniglia a `pipe`, staffa «ossea» con `blend` e infill `lattice`) · M4 = rilascio (dopo M3.5, perché reference e guida devono coprire la stdlib completa).

**Blocchi:** nessuno.

## Verifiche reali (26/11/2026)

| Verifica | Esito |
| --- | --- |
| `cargo fmt --all --check` | OK (dopo M-27 fase 2c) |
| `cargo clippy --workspace --all-targets -- -D warnings` | OK (dopo M-27 fase 2c; `vec_value` rimossa) |
| `cargo test --workspace --no-fail-fast` | **OK: tutti i test passano** dopo M-27 fase 2c. Per crate: `forma-analysis` 11, `forma-core` 4 unit + 12 `p0_pipeline` (2 della sonda ignorati), `forma-diag` 11, `forma-eval` 26, `forma-geom2` 28, `forma-ir` 1 + 5, `forma-kernel` 24 (1 ignorato) + 3 `orientation` + 2 `revolve_sign`, `forma-kernel-manifold` 9, `forma-syntax` 20, `forma-units` 6. **`forma-typeck` ha 0 test propri** |
| `cargo test --workspace --features manifold` | **OK** (27/11, dopo wasmtime 51) |
| `cargo deny check` | **OK** (27/11): advisories, bans, licenses, sources |
| `forma check` su `arduino_enclosure.forma` e `control_box_kit.forma` | exit 0 su entrambi: il typeck con `vec2`/`vec3` ora `Vec<Num>` non rompe gli esempi |
| `forma build control_box_kit.forma --kernel fallback` | **exit 1**: due `FRM-E9900` «not a closed 2-manifold» su `Base` (12479 triangoli, 41 boundary edge) e `Pinion` (7770 triangoli, 128 boundary edge), entrambi con 0 non-manifold edge (ramo «non chiusa», non «capovolta»); `Lid` solo `W9900` (9 boundary edge) |
| `forma build control_box_kit.forma --kernel manifold` | **exit 0**: nessun `E9900` né `W9900`; restano avvisi `P0002` su `Base` e `P0004` su `Lid` |
| Controllo «mesh capovolta» (`E9900`) sugli esempi | nessun ramo «capovolta» scattato su `control_box_kit.forma`; `arduino_enclosure.forma` coperto dal test `milestone_m2_arduino_enclosure_builds_base_and_lid` (verde) |

## Lavori del 26/11/2026 (sprint 8)

**Sprint 8 punto 4: volume con segno (FATTO)**
- `forma-kernel/src/mesh.rs`: nuovo `Mesh::signed_volume_mm3()` (teorema della divergenza, senza `.abs()`); `volume_mm3()` resta il valore assoluto, quindi i ≈20 chiamanti esistenti non cambiano.
- `ManifoldCheck` ha il campo `is_outward_oriented` (volume con segno > 0) e il metodo `is_valid_solid()` (chiusa, 2-manifold, normali uscenti). `is_closed_manifold` **non** dipende dal segno, di proposito: `repair_after_quantization` lo usa come condizione di uscita e una mesh solo capovolta farebbe girare 5 riparazioni inutili. `ManifoldCheck` non contiene `f64` perché deriva `Eq`.
- **Bug trovato e corretto:** in `build_polyhedron_mesh` il controllo `volume_mm3() < 0.0` non era mai vero (il volume era assoluto, nonostante il doc-comment «firmato»), quindi un `polyhedron` con winding invertito non veniva mai raddrizzato. Ora usa `signed_volume_mm3()` e valida con `is_valid_solid()`; `KernelError::NonManifoldResult` è emesso da lì.
- Nuovo `forma-kernel/tests/orientation.rs` (3 test: tetraedro valido; tetraedro capovolto chiuso ma non valido, con `volume_mm3` ancora assoluto; `build_polyhedron_mesh` che raddrizza l'input invertito).
- **`forma-core/src/lib.rs` (≈454–465, riga 459):** nuovo ramo `E9900` quando la mesh è chiusa ma `!is_outward_oriented` («closed but inverted (signed volume <= 0): normals point inward»), prima del controllo `!is_closed_manifold` esistente. Scelta di progetto: il segnale passa da `forma-core` (un diagnostico per parte) e non da `evaluate` del kernel, per non bloccare l'intera pipeline e non cambiare il comportamento del Manifold. `NonManifoldResult` resta quindi non emesso dai risultati di `evaluate`.
- Il codice `E9900` resta non registrato (M-21) e ora ha due cause (non chiusa; chiusa ma capovolta).

**M-27 fase 1: `Dim` nei vettori a runtime (FATTA)**
- `Value::Vec2([f64; 2], Dim)` e `Value::Vec3([f64; 3], Dim)`; `as_vec2`/`as_vec3` restituiscono ancora solo i numeri.
- Costante adimensionale: `Dim::NUM` (`forma-units/src/lib.rs:35`). Costanti presenti: `NUM`, `LENGTH`, `AREA`, `VOLUME`, `ANGLE`, `MASS`.

**M-27 fase 2a (FATTA, `forma-eval`: `lib.rs`, `value.rs`)**
- `literal_dim` e `vec_dim`; `Display` con unità; indice `v[i]`, `for` su vettore e campi `.x/.y/.z` usano la dimensione del vettore; `Vec * k` e `Vec / k` propagano la dimensione, anche per `Vec2` (il runtime prima li supportava solo per `Vec3`).

**M-27 fase 2b (FATTA, `core_fns.rs`, `stdlib.rs`)**
- `dot` = prodotto delle dimensioni; `norm` e `distance` = dimensione del vettore (`distance` tollera un operando adimensionale e rifiuta dimensioni in conflitto); `normalize` adimensionale; `vec2`/`vec3` ricavano la dimensione dagli argomenti; rimossa `vec_value` (inutilizzata). Test: moduli `core_fns::vec_dim_fn_tests` e `value::vec_dim_tests`.

**M-27 fase 2c (FATTA, `forma-typeck`, commit `f5a768a`)**
- `Ty::from_dim(d)` (`types.rs`): `Num` se `d == Dim::NUM`, altrimenti `Qty(d)`. `Ty::Num` e `Ty::Qty(Dim::NUM)` sono tipi **distinti** (il `Display` li stampa entrambi «Num»); senza normalizzazione `Length / Length` dava `Qty(NUM)` e poteva produrre falsi `E4001`.
- `Qty * Qty` e `Qty / Qty` passano da `from_dim`. `Vec2/Vec3 * Qty` e `Vec2/Vec3 / Qty` combinano le dimensioni con `checked_mul`/`checked_div` (`E4003` su overflow); `Vec * Int|Num` conserva la dimensione.
- `dot` → `from_dim(d1 * d2)`; `norm` e `distance` → `from_dim(dimensione del vettore)`; `vec2`/`vec3` prendono la prima dimensione non adimensionale fra gli argomenti (nel `match` su `fn_name.as_str()` di `check_call`).
- **Decisione:** `vec2`/`vec3` con soli numeri puri danno `Vec<Num>` (prima ripiego su `LENGTH`), come il runtime: una sola fonte di verità e unità sempre obbligatorie. Un sorgente come `vec3(10, 20, 30)` ora è un errore di tipo dove serve una lunghezza. Il letterale `[a, b]` ricava già la dimensione dal primo `Qty` e ricade su `NUM` (typeck, `lib.rs` ≈480–505).
- Nota: `lerp`, `abs`, `min`, `max`, `clamp`, `round_to` restituiscono ancora il tipo del primo argomento.

**Metodo di lavoro:** patch come script PowerShell con helper (`Patch`/`P2`) che normalizza LF/CRLF e si ferma se il blocco non compare esattamente una volta (utile perché Notepad salva in CRLF mentre `.gitattributes` impone LF nel repo). Per leggere i file grandi: estratti con `Select-String` e funzione `Show file da a`. **Attenzione all'encoding:** PowerShell 5 legge i `.ps1` come ANSI, quindi un blocco con caratteri non ASCII (`è`, `→`, `à`) finisce nel file come mojibake. Salvare gli script in «UTF-8 con BOM» oppure usare solo ASCII nei blocchi sostituiti; dopo ogni patch a un `.md` controllare con `Select-String -Path docs\STATUS.md -Pattern 'Ã|â†|Â'`. Per leggere l'output di `cargo` con simboli, eseguire prima `chcp 65001`.

## Lavori del 27/11/2026 (sprint 8, punti 9 e 12)

- **Punto 9 fatto** (64e03a7): `check_named_args` + pila `QUERIED` in `stdlib.rs` rifiutano argomenti con nome sconosciuto (`E5311`, con "did you mean") e duplicati (`E5312`). `control_box_kit.forma` ripulito (ac73ade): usa `lip_h` e `head`. Righe di `stdlib.rs` slittate di circa 70 rispetto ai numeri citati piu' sopra (`call_builtin` ora a 434).
- **Punto 12 (parziale)**: `split_error_code` in `forma-eval/src/lib.rs` classifica gli errori senza prefisso: `E5313` argomento mancante, `E5314` argomento non numerico o non valido, `E5310` resto. Test in `error_code_tests`.
- **Da registrare nel catalogo (M-21)**: `E5311`, `E5312`, `E5313`, `E5314` (con `help`).
- **Residui del punto 9**: argomenti posizionali in eccesso non rilevati; un nome non letto perche' il builtin esce prima con `?` puo' dare un secondo errore fuorviante.
## Lavori del 27/11/2026 (M-21, prima tranche)

- `forma-diag/src/i18n.rs`: modulo `catalog` con `help` en/it per ~26 codici (`print`, operatori, builtin, `E5311-E5314`, `E9900` con suggerimento `--kernel manifold`, `W5301`, `W9900`). `Diagnostic::new` riempie il `help` dal catalogo, quindi arriva anche al JSON; `with_help` dei call site lo sovrascrive. `localize` in italiano usa `it_help` se il `help` e' ancora quello del catalogo. I codici del lexer `E1003-E1008` restano autodocumentati dal call site (`SELF_DOCUMENTED`).
- Test (`catalog_tests`, `catalog_help_tests`): scansione dei sorgenti; fallisce se un codice usato non e' registrato ne' in `NOT_YET_REGISTERED`, o se un codice registrato resta nella lista. Restano ~48 codici da registrare (E2xxx, E3xxx, E4xxx residui, E5302/E5402/E5404, E6105/E6106, E7001, E9001-E9004, E9999, I9901, P0001-P0011): servono le cause lette dal codice.
- Da fare: severita' nel catalogo, un codice dedicato per `E9900` capovolta, fixture in `tests/diag`.
## Lavori del 27/11/2026 (M-21, seconda tranche)

- Registrati con `help` en/it: `E2002`, `E2011`, `E3001`, `E4004`, `E5111`, `E5120`, `E5302`, `E9002`, `E9004` (cause lette dal codice). `NOT_YET_REGISTERED` scende a ~39 codici; `E9999` resta di proposito (sentinella dei test).
- Da verificare: che `--limit max_loop_iterations=N` e `timeout_ms=N` siano i nomi reali del CLI (citati nel `help` di E9002/E9004).
- Limite noto del test di completezza: scansiona anche `i18n.rs`, quindi un codice rimosso dal sorgente ma ancora in `NOT_YET_REGISTERED` non viene segnalato.
## Lavori del 27/11/2026 (M-21, terza tranche)

- Registrati con `help` en/it altri 25 codici: parser (`E2003-E2005`, `E2010`, `E2020`, `E2030`, `E2031`, `E2042`, `E2060`), resolver/typeck (`E3003-E3006`, `E3101`, `E3403`, `E4020`, `E4051`, `E4090`, `E4202`), pipeline (`E5402`, `E5404`, `E6106`, `E9001`, `E9003`, `I9901`). `help` di `E5404`/`E6106` prudenti (messaggio generato in funzioni non lette).
- Restano in `NOT_YET_REGISTERED`: `E6105`, `E7001` (messaggio incorpora un errore esterno), `P0001-P0011` (i rilievi DFAM portano il proprio `help`: decidere se `SELF_DOCUMENTED`), `E9999` (sentinella dei test).
## Lavori del 27/11/2026 (M-21, quarta tranche)

- `P0001-P0010` in `SELF_DOCUMENTED`: i rilievi DFAM portano un `help` proprio da `Finding::new` (dipende dai valori), passato con `.with_help`. `E6105` ed `E7001` registrati con `help` prudente (`--only`, altro `--kernel`).
- `NOT_YET_REGISTERED` contiene ora solo sentinelle di test: `E9999` e `P0011` (codice non valido in `dfam.rs`). Il registro dei codici usati e' completo.
- Da fare: separare `E9900` (non chiusa / capovolta) in due codici, campo severita' nel catalogo con test, fixture in `tests/diag`; il test di completezza scansiona anche `i18n.rs` (un codice rimosso dal sorgente non verrebbe segnalato).
## Lavori del 27/11/2026 (M-21, quinta tranche)

- `E9900` separato: resta "non chiusa" (con suggerimento `--kernel manifold`); la mesh chiusa ma capovolta ora emette `E9901` (`forma-core/src/lib.rs`), registrato nel catalogo con `help`.
- Test end-to-end di `E9901` ancora da scrivere: `polyhedron` raddrizza l'input invertito, quindi serve un sorgente che produca davvero una mesh capovolta (candidato: `mirror` su un solido, da verificare con `forma build`).
## Lavori del 27/11/2026 (E9901 verificato, test typeck M-27)

- `E9901` (mesh chiusa ma capovolta): **irraggiungibile da sorgente oggi**. Verificato il 27/11 con `mirror(box(...), [1, 0, 0])`: exit 0, volume +1000 mm3, nessun diagnostico. Coperto dai test unitari del kernel (`orientation.rs`); da riprovare con M-26 (`mesh`) e M-30 (campi). Sostituisce la nota "test end-to-end da scrivere" della quinta tranche.
- Test del typeck in `p0_pipeline.rs` (prefisso `m27_`): `dot` -> `Area`, `norm` -> `Length`, `Length / Length` -> `Num`, `vec3(1, 2, 3)` rifiutato dove serve `Vec3<Length>`, `Vec3<Length> * Length` -> `Vec3<Area>` (e non `Vec3<Length>`). Chiudono il residuo (c) di M-27 per la fase 2c.
## Lavori del 27/11/2026 (M-27 residuo a)

- Typeck: il letterale `[a, b]`/`[a, b, c]` con `Qty` di dimensioni diverse (`[1mm, 2deg]`) da `E4001` invece di diventare `Vec2<Length>`; `Int`/`Num` restano ammessi accanto ai `Qty`. Test `m27_mixed_dimension_literal_is_rejected`. Chiude il residuo (a).
- Residuo (d) (`[a, b]` nel corpo di un `for` inferito `List`): ipotesi, elemento `Ty::Error` (iter di tipo non riconosciuto) che fa ricadere il letterale su `List`; serve il caso minimo.
- Correzione: `E5313`/`E5314` (punto 12) coprono solo i messaggi senza prefisso; gli ~40 errori con prefisso `E5310:` restano `E5310`.
## Lavori del 27/11/2026 (M-27 residuo d)

- Residuo (d) (`[a, b]` nel corpo di un `for` inferito `List<Length>`): **non riproducibile il 27/11** con tre casi minimi (range, lista di Length, lista letterale con annotazione `Vec2<Length>` su `r[0]`), tutti exit 0. Probabilmente risolto da M-27 fase 2c. Test di regressione `m27_for_body_vec2_literal_keeps_vec2`, con controllo negativo (`Vec2<Area>` rifiutato).
- M-27: restano solo il residuo (b) (`Vec + Vec` con dimensioni diverse a runtime, rimandato) e, per M-05, un caso `for` diverso dai tre se dovesse riapparire.
## Lavori del 27/11/2026 (sprint 8, punto 10 e verifica limiti)

- `grid_pattern`: `align` diverso da `"corner"`/`"center"` ora da `E4013`.
- `trim` con `normal:`: senza `keep` resta "tieni il lato opposto alla normale" (compatibile); `keep: "above"` esplicito tiene il lato verso cui punta la normale.
- Il fix dell'header mancante inserisce `forma 1.2;` (parser.rs).
- Verificato: `--limit k=v` esiste e `LimitsConfig` ha `max_steps`, `max_loop_iterations`, `max_triangles`, `timeout_ms`: i `help` di E9001-E9004 sono corretti. Non verificato: la sezione `[limits]` di forma.toml.
- Test: `sprint8_p10_grid_pattern_align_is_validated`, `sprint8_p10_trim_normal_respects_keep`.
## Lavori del 27/11/2026 (M-37, language.md v1.6)

- `docs/language.md` aggiornata: E5311/E5312 (argomenti sconosciuti e duplicati), E5313/E5314, dimensioni nei vettori (`dot`, `norm`, `distance`, `vec2`/`vec3`, `Vec * Qty`), letterale `[1mm, 2deg]` -> E4001, `grid_pattern.align`, `trim` con `keep`, header `forma 1.2;`, help del catalogo nel JSON, E9900/E9901, `control_box_kit` solo con `--kernel manifold`.
- Test `m37_language_md_complete_forma_blocks_compile`: compila i blocchi ```forma che iniziano con `forma `; i frammenti sono saltati. Chiude il vincolo CI di M-37 per i blocchi completi.
- Ancora da fare nella guida: rilettura delle firme matematiche/liste e di `call_user_fn`; frammenti (`assembly`/`plate`) non compilati.
- Debito M-36: l'uguaglianza fra record nel typeck e' esatta (nomi e tipi dei campi) e il messaggio E4010 stampa solo "expected Record, found Record": Display di Ty::Record deve elencare i campi. Il blocco della sezione 1 di language.md dichiarava un record con due campi mentre box_with_lid ne restituisce tre.## Esempi

- `examples/arduino_enclosure.forma`: milestone M2, test `milestone_m2_arduino_enclosure_builds_base_and_lid` verde; `check` exit 0.
- `examples/control_box_kit.forma` (26/11): kit centralina (scatola con coperchio, manopola, pignone; usa Shape2, misure, `assembly`, `plate`). `check` exit 0. **Causa dell'exit 1 chiarita:** con `--kernel fallback` `build` dà due `E9900` veri (non chiusa) su `Base` e `Pinion` (numeri nella tabella «Verifiche»); con `--kernel manifold` exit 0, nessun `E9900` né `W9900`. Conclusione: limite del BSP `fallback` su mesh dense, non difetto del sorgente né del controllo di orientamento. **L'esempio è affidabile solo con `--kernel manifold`** (decidere se documentarlo o farlo scegliere dall'esempio/`forma.toml`).
  - Avvisi con Manifold: `P0002` su `Base` (sporgenza 75°, 5,7 mm²) e `P0004` su `Lid` (pareti 0,66–0,68 mm su ≈1,2 mm² per area). Con il fallback i `P0004` coprivano aree molto più grandi (14–95 mm²): in gran parte erano artefatti del BSP.
  - **Non dimostrato:** se i `P0004` residui dipendano dagli argomenti ignorati. **Argomenti ignorati confermati dal codice:** `corner_r`, `lip_height` e `fit` in `box_with_lid`; `kind:` in `screw_hole` (il parametro corretto è `head`, con `"none"|"counterbore"|"countersink"`). Da riverificare dopo lo sprint 8 punto 9.
- `examples/aereo.forma`: **rimosso dal repo** (aveva errori). Ha però fatto emergere il bug di `revolve` (vedi sprint 7). I diagnostici `P0004–P0009` e `W9900` visti su quel file non sono più riproducibili.
- `test.forma` (root): file personale non tracciato, da eliminare o mettere in `.gitignore`.

## Riepilogo sprint chiusi (1–7)

- **Sprint 1–3:** pipeline completa AST → resolver → typeck → IR BLAKE3 → kernel BSP → exporter STL/report → CLI. `forma-diag` con i18n `it`/`en`, schemi JSON (`forma schema [diagnostic|report]`) e `--lang`. Lexer con 20 test + fuzz deterministico.
- **Sprint 4 (M-13, M-14):** crate `forma-analysis` (overhang, thin, base, orient, plate con `FRM-P0001`), blocchi `print { … }` / `process { … }`, `PartReport`, sezione `[dfam]` in `forma.toml`.
- **Sprint 5 (M-20, M-00):** `LimitsConfig` (`max_steps`, `max_loop_iterations`, `max_triangles`, `timeout_ms`), `--jobs <N>` deterministico con isolamento per artefatto; crate `forma-kernel-manifold` (wasmtime, fallback BSP per singola operazione, modalità stretta), `--kernel auto|manifold|fallback`, `FORMA_KERNEL`, `[kernel]` in `forma.toml`, `I9901` / `E6106`.
- **Sprint 6 (M-25 fasi 0–2 + C1):** `E9910` per builtin non implementati; gruppo A (core, 15 funzioni); strato `Shape2` (`forma-geom2`, `IrOp::*2`, `extrude_region`/`revolve_region`); `capsule`, `polyhedron`.
- **Sprint 7 (M-25 chiuso):** `trim`, `project`, `slice(Solid)`; `rounded_box`, `chamfer_box`; `center_of_mass`, `component_count`, `contains`, `overlap_volume`, `no_overlap`, `min_distance`; fix `ParamRange`; sonda `probe_builtins.forma`.
  - **Fix kernel (commit `e9e2fe3`):** `revolve_region` generava triangoli con winding invertito (solido capovolto). Corretto in `forma-kernel/src/sweep.rs`, test di regressione `crates/forma-kernel/tests/revolve_sign.rs`.
  - **Correzione rispetto allo STATUS precedente:** M-21 (catalogo) e M-22 (docs generati) **non erano chiusi**: vedi sotto.

## Debito emerso dall'audit (26/11/2026)

**Catalogo diagnostici (M-21, WIP)**
- `forma-diag/src/i18n.rs` registra solo `E1001, E1002, E4012, E5001, E9910, I5001, W2001, W3001, W5201, W5401`.
- Usati nel codice ma **non registrati (75)**: `E1003–E1008`, `E2xxx`, `E3xxx`, `E4xxx`, `E5xxx`, `E6104–E6106`, `E7001`, `E9001–E9004`, `E9900`, `E9999`, `I9901`, `P0001–P0011`, `W5301`, `W9900`.
- `tests/diag` contiene fixture solo per `E1001–E1008`.
- Il test `i18n_it_translates_known_codes` controlla solo i codici già presenti, non la completezza.
- Da fare: registro unico (severità + messaggio en/it) e test che fallisce se un codice usato nel sorgente non è registrato.
- Codici visti come prefisso nelle stringhe di errore dei builtin (da registrare): `E4010`, `E4013`, `E4030`, `E4040` (campo `BBox` sconosciuto), `E5110` (indici di `slice` su lista), `E5310`, `E4050` (`d` e `r` insieme), `E4052` (`pm` negativo), `E2040`/`E2041` (`print`), `E3002` (funzione non definita), `E4001` (operandi incompatibili), `E4003` (esponente di dimensione), `E4201` (`body` + `void`), `E5102` (divisione o resto per zero).
- `E9900` è usato per due cause diverse (mesh non chiusa; mesh chiusa ma capovolta): valutare un codice dedicato in fase di registrazione. **Il `help` di `E9900` (non chiusa) deve suggerire `--kernel manifold`** (il BSP `fallback` lascia boundary edge su mesh dense, verificato su `control_box_kit.forma`).

**Docs generati (M-22, TODO):** nel repo non esiste nessuna reference dei builtin (`.md` presenti: `README.md`, `docs/STATUS.md`, `KERNEL.md`, README del fuzz; **`docs/language.md` è la sola guida, in bozza**). `sync_test.rs` verifica solo `UNIMPLEMENTED` contro il runtime, non genera documentazione.

**Kernel / analisi**
- ~~`check_manifold` cieco al segno del volume~~ **RISOLTO il 26/11** (`signed_volume_mm3`, `is_outward_oriented`, `is_valid_solid()`, `E9900` in `forma-core`). Era un prerequisito bloccante di M-30, ora soddisfatto.
- `KernelError::NonManifoldResult` è emesso da `build_polyhedron_mesh`; resta non emesso dai risultati di `evaluate` (scelta documentata sopra).
- **BSP `fallback` su mesh dense:** lascia boundary edge (vedi Esempi e M-34).

**Pulizia codice**
- `core_fns.rs:257`: ramo `E9910` per `slice(Solid)` probabilmente morto (la funzione è implementata in `solid_fns.rs::eval_slice_solid`, che restituisce `None` se il primo argomento non è un `Solid`, e il dispatch cade su `core_fns::slice(List)`). Il grep sul letterale `"slice"` non mostra alcun ramo alla riga 257: verificare con `Get-Content crates\forma-eval\src\core_fns.rs | Select-Object -Skip 245 -First 25`.
- `forma-typeck/src/builtins.rs` (modulo non montato): allineare o rimuovere.
- Commenti con encoding errato (`Ã¨` al posto di `è`, `Â§` al posto di `§`, `mmÂ³`) in `sync_test.rs`, `probe_builtins.rs`, `value.rs`, `KERNEL.md`, `mesh.rs` (commento di `area_mm2`), `forma-units/src/lib.rs` (≈56) e altri file. Il commento di `volume_mm3`/`signed_volume_mm3` è già stato corretto.
- `KERNEL.md` è datato (precede gli sprint 6–7 e le modifiche del 26/11 sul volume con segno): aggiornarlo prima di estendere il kernel.
- Commenti e doc-comment con riferimenti `§x` alla spec obsoleta (visti, tra gli altri, in `ast.rs`, `dfam.rs`, `core_fns.rs`, `stdlib.rs`): ripulire nella stessa passata.

**Decisione sul testo (in corso)**
- **Testo fuori scope** (`text`, `text2d`, `text_cut`). Pulizia **FATTA il 27/11** (resolver, typeck, sync_test; `UNIMPLEMENTED` = solo `mesh`). Elenco originale:
  - togliere `TEXT_EXPORTS` da `forma-resolve/src/builtins.rs` e dall'import/`all_declared()` di `sync_test.rs`;
  - togliere i tre nomi da `UNIMPLEMENTED` in `sync_test.rs`.
- **`mesh` va implementato (M-26).** Resta dichiarato in `PRELUDE_BUILTINS` e nella typeck (`forma-typeck/src/lib.rs`, ≈riga 826) e resta in `UNIMPLEMENTED` finché non è pronto. Punti da definire: firma (percorso file, unità, eventuale `scale`), formati (STL binario/ASCII, OBJ), nodo IR con hash del contenuto del file (per il determinismo), import diretto in Manifold come per `polyhedron`, controllo manifold/volume con segno in ingresso (disponibile: `is_valid_solid()` e raddrizzamento come in `build_polyhedron_mesh`), limiti (`max_triangles`) e diagnostici dedicati (file mancante, mesh non chiusa) da registrare nel catalogo (M-21). Con M-26 chiuso `UNIMPLEMENTED` diventa vuota e si abilita `probe_has_no_unimplemented_builtins` (togliere `#[ignore]`).
- Quando `UNIMPLEMENTED` sarà vuota, `E9910` non sarà più raggiungibile da codice utente valido: coprire il ramo `None =>` di `stdlib.rs` con un test unitario diretto su `call_builtin` con nome inesistente.

**Documentazione del linguaggio**
- **Sonda e esempi con nomi di parametro sbagliati (confermato).** `slot` legge `w` e `l`, `rib` legge `length`, `height`, `thickness`, `taper`; `probe_builtins.forma` li chiama con `length:`/`width:` e `base:`/`thick:`. La sonda controlla solo l'assenza di `E9910`, quindi i suoi nomi non provano nulla e va rigenerata dal registro. Non sono invece alias: `anchor(s, "top")` / `anchor(s, name: "top")` e `pocket(size: …)` / `pocket(profilo, …)` sono lo stesso parametro in forma posizionale o con nome (`pocket` accetta vettore, `Length` o profilo).
- **Argomenti con nome sconosciuti ignorati in silenzio (confermato).** `get_arg(args, pos, name)` (`stdlib.rs:151`) cerca per nome e, se manca, prende `args.get(pos)` solo se quell'argomento non ha nome (`pos` è l'indice nella lista completa; i parametri solo-nome usano `usize::MAX`); nessun builtin controlla gli argomenti che non ha chiesto, né i duplicati (vince il primo) o gli argomenti posizionali in eccesso. Conseguenze misurate in `control_box_kit.forma`: `box_with_lid` riceve `corner_r`, `lip_height` e `fit`, che il codice non legge (legge `inner`, `wall`, `lid_t`, `lip_h`, `screw`, `insert`); la costante `lip = 4mm` dell'esempio non ha effetto e `lip_h` resta 3 mm; `screw_hole` riceve `kind:`, che non esiste (legge `size`, `depth`, `clearance`, `head`). Per un LLM è il difetto più insidioso: un nome sbagliato non produce errore né effetto. M-36 li rifiuta con «forse intendevi…»; fino ad allora serve una correzione provvisoria (sprint 8, punto 9).
- **Opzionali con tipo sbagliato tornano al default in silenzio (confermato).** `opt_f64` in `features.rs:55` fa `and_then(as_f64).unwrap_or(default)`; lo stesso schema vale per `clearance`, `head`, `comp`, `align`, `join`, `keep`, `insert`, ecc. (`and_then(as_str/as_bool).unwrap_or(...)`). Un `lip_h: "4"` o un `align: 3` non danno errore e usano il default. Il registro M-36 deve rifiutarli con diagnostico (tipo e dimensione attesi).
- **Versione dopo `forma`: il controllo esiste** (`forma-core/src/lib.rs:66`, `check_pragma_version`, chiamato in due punti): `SPEC_VERSION = (1, 2)`, errore «incompatible pragma version» se `MAJOR ≠ 1` o `MINOR > 2`; `COMPILER_VERSION = "1.2.0"`. Quindi `1.0`, `1.1`, `1.2` passano; `1.3` e `2.0` no. Il fix automatico per l'header mancante inserisce `forma 1.2;` (allineato il 27/11). L'errore di incompatibilità riusa `E2001` (senza `help`); decidere se `1.0` e `1.2` devono davvero avere la stessa semantica (nessuna differenza è implementata).
- **Incoerenze di firma da risolvere in M-36 (utili a un LLM):**
  - `ellipse([a, b])` interpreta `a`, `b` come **dimensioni totali**, mentre `ellipse(rx, ry)` li interpreta come **raggi**.
  - `trim(s, normal: …)` **ignora `keep`** (`eval_trim` sovrascrive `keep_above` con `false` nel ramo `normal`): con `normal` si tiene sempre il lato opposto a quello indicato dalla normale; con `plane: Frame` `keep` funziona.
  - `grid_pattern`: il default di `align` è `"corner"` e qualunque valore diverso da `"center"` vale `"corner"` (nessun errore per valori sbagliati).
  - `offset` è solo 2D: `offset(solido, …)` non è un overload (vedi M-33).
  - `ngon(n, …)`: con `circumscribed: true` il raggio dato è quello inscritto; senza, è quello dei vertici.
  - **Diametro posizionale, raggio solo col nome:** il secondo argomento posizionale di `cylinder`, `capsule`, `ngon` e il primo di `sphere` sono diametri (`get_diam_or_radius`, `stdlib.rs:174`, `shape2_fns.rs:15`); `r` esiste solo come nome. Un LLM che scrive `cylinder(10mm, 5mm)` pensando a un raggio ottiene un diametro. Un `d` non numerico è trattato come assente (messaggio «missing required diameter»).
  - **`fit` è l'eccezione che dà errore** (`resolve_fit_gap`, `stdlib.rs:189`): accetta testo (nome di accoppiamento) o lunghezza, solo col nome; altro → «invalid `fit` argument». `frame(origin, x, z)` invece sostituisce in silenzio con i default i valori non vettoriali.
  - `standoff` e `tol` trattano come 0 un `hole_d`, `plus` o `minus` non numerici; `a + b` sui solidi perde le ancore mentre `a - b` conserva quelle di `a`; l'evaluator accetta `+` fra ruoli diversi solo se il typeck non lo ha già bloccato con `E4201`.
  - **Operatori:** `==` fra tipi diversi dà «falso» senza errore a runtime (solidi, liste); a runtime `5mm == 5` è vero perché la dimensione non conta, mentre il typeck lo rifiuta con `E4001`; `%` richiede operandi dello stesso tipo nel typeck; `drill` senza `depth` fora in modo passante (diagonale del bbox + 1 mm) senza avviso.
  - **Somma e differenza di vettori (da M-27):** a runtime `Vec + Vec` non controlla che le dimensioni coincidano (vale quella del primo operando); il controllo spetta al typeck; l'errore `E4001` a runtime è un residuo di M-27.
- **`for`:** il valore del `for` è la lista dei valori del corpo, uno per iterazione non filtrata (verificato in `lib.rs`); un filtro non booleano vale «falso» senza errore. (Gli elementi di un `for` su `Vec2`/`Vec3` ora portano la dimensione del vettore: risolto in M-27 fase 2a.)
- **Sintassi confermata dal parser (per la guida):** `fn` richiede `-> Tipo`; `param` richiede `: Tipo = default`; `assert`/`expect` richiedono `, "msg"`; `inspect` richiede `, espr`; `place espr, copies: N`; `Vec2`/`Vec3` con o senza `<T>`; `List<T>`. `print` è ammesso solo direttamente nel corpo di una `part` (`E2040`) e al massimo uno per `part` (`E2041`).
- **`process` e `meta`:** `process { … }` legge `material`, `printer`, `quality`, `nozzle`, `layer`, `density`, `hole_comp`, `capability`, `sag`, `plate_gap`, `build_volume` (`Vec3`), `overhang`, `max_bridge`, `min_wall`, `supports`, `bodies`; un campo sconosciuto dà `W5301`. Materiali: `pla`, `petg`, `abs`, `asa`, `tpu`, `generic`; un materiale sconosciuto dà `W5301` e ricade su `pla`. Stampanti in `dfam.rs::build_volume`: `bambu-a1-mini` 180³; `bambu-a1`, `-p1p`, `-p1s`, `-p2s`, `-x1c`, `-x1e`, `generic-256` 256³; `bambu-h2d`, `bambu-h2c` 300×320×325; `generic-220` 220×220×250. **Una stampante sconosciuta ricade su 256³ senza diagnostico**: valutare un avviso analogo a `W5301`. Nessun riferimento nel codice a `title`, `intent`, `author` di `meta`: campi liberi mai letti.
- **README e spec obsoleti:** riscrivere `README.md` dal codice (CLI reale: `build`, `check`, `fmt`, `schema`, `version`, `help`; nessun `docs`); togliere o aggiornare i riferimenti `§x` nei commenti e nei doc-comment; i commenti con mojibake vanno ripuliti nella stessa passata. Guida in `docs/language.md` (bozza v1.5, ricavata solo dal codice).
- Un builtin si dichiara oggi in quattro punti (liste del resolver, `match` per nome nel typeck, dispatch in `stdlib.rs` e `*_fns.rs`, `sync_test.rs`) e i suoi errori sono stringhe libere, alcune con prefisso di codice e molte senza, tutte senza `help`: rischio di deriva e messaggi poco utili a un LLM, risolti da M-36.
- Diagnostici senza `help` (es. `E2001` su parola chiave usata come identificatore, generato in `parse_ident` con il solo messaggio «expected identifier»): per un LLM che si autocorregge il `help` è l'informazione più utile, vedi M-21/M-37. Fanno eccezione `E2001` per header mancante (ha `help` e fix meccanico) e gli errori lessicali `E1001–E1008`.

**Altro debito aperto (da sprint 7)**
- M-05 / spec §6.5: `.origin` su `Frame` dà `FRM-E4040` (rendere `Frame` opaco nella spec o esporne i campi; verificato: `access_field` non ha un ramo per `Frame`, solo `Record`, `BBox`, `Dim`, `Vec2`, `Vec3`). `BBox` espone almeno `size` e `center`; un campo diverso dà `E4040` («unknown BBox field»).
- M-05: `[a, b]` nel corpo di un `for` inferito come `List<Length>` invece di `Vec2<Length>` (serve caso minimo; probabilmente collegato al letterale di M-27).
- M-03: parole chiave usate come identificatori (es. `plate`) danno `E2001 expected identifier` senza `help`.
- ~~Gruppo A: `dot`, `norm`, `distance` restituiscono `Num`~~ **RISOLTO il 26/11** (M-27 fasi 2b e 2c).

## Modellazione organica (M3.5)

### Fatti verificati (26/11/2026)

1. **IR.** `IrOp` ha già `Extrude{twist_rad, scale_top}`, `Revolve`, `Polyhedron`, `Hull`, `Fillet`, `Chamfer`, `Shell`, `Offset` (3D) e lo strato 2D `Shape2/Union2/Intersection2/Difference2/Offset2/Transform2`. Non esistono `Path`, `Field`, `Sweep`, `Loft`. L'hash usa `canonical_f64_bits` (`-0.0` → `+0.0`, NaN canonico), `update_f64`, `update_f64_slice`, `update_hash(es)`: i nuovi nodi si agganciano senza toccare l'hasher, ma i costruttori devono rifiutare NaN/∞ (altrimenti hash uguali per valori diversi).
2. **`Fillet`/`Chamfer`/`Shell`/`Offset` 3D danno `UnsupportedOp`** (confermato in `bounds.rs::unsupported_name`; il test del kernel usa `Fillet` per verificare che bounds e mesh diano lo stesso errore). `KernelError::NotSolid` esiste già per i nodi 2D: va riusato per `Path`/`Field` usati dove serve un solido. Ogni nuovo nodo richiede anche il suo caso in `analytic_bounds` (stessi errori fra percorso analitico e percorso mesh).
3. **Typeck.** `Ty` ha già `Vec2(Dim)`, `Vec3(Dim)`, `Shape2`, `Solid(role)`, `Frame`, `List`, `Record`; mancano `Path2/Path3/Field`.
4. **Runtime.** `Value` ha `Qty{value, dim}`, `Shape2(NodeId)`, `Solid(SolidVal)`, `Vec2([f64;2], Dim)`, `Vec3([f64;3], Dim)`, `Fn(Arc<UserFn>)`, `Builtin(&'static str)`. Le funzioni sono quindi valori, ma non esistono lambda: i campi non possono essere closure (e non devono, per l'hash).
5. **Wrapper Manifold.** `wasm.rs` usa solo alloc/delete, `of_meshgl64`/`get_meshgl64`, `transform`, `batch_boolean`, `batch_hull`. Il `manifold.wasm` **esporta però** `refine`, `refine_to_length`, `refine_to_tolerance`, `smooth`, `smooth_by_normals`, `smooth_out`, `simplify`, `level_set`, `level_set_seq`, `warp`, `decompose`, `project`, `slice`, `cross_section_offset`. `level_set` e `warp` prendono una funzione: servirebbe una callback dal host verso il wasm, che il wrapper non gestisce → per i campi e le deformazioni l'implementazione di riferimento resta Rust.
6. **Kernel.** `GeometryKernel` ha solo `backend_name/evaluate/evaluate_owned`; la cache è per `IrHash` in `FallbackMeshKernel`/`FrozenCache`. Il Manifold ricade per singola operazione sul fallback: i nuovi generatori di mesh si scrivono in Rust e valgono per entrambi i backend.
7. **Sweep/offset esistenti.** `sweep.rs`: solo `extrude_region` e `revolve_region`; `forma-geom2::offset`: solo offset 2D di `Region`.
8. **Builtin.** Il dispatch è un grosso `match name` in `stdlib.rs::call_builtin` (riga 368) che delega a moduli (`features::call` ≈1074, `solid_fns::call_solid_ext` ≈1402, `shape2_fns::call_shape2` ≈1405, `core_fns::call_core` ≈1408), ciascuno con la propria lista di nomi. `offset` è oggi **solo 2D** (`shape2_fns::eval_offset2`, con `join` e `miter_limit`); `hollow` (in `features.rs`) **non usa `IrOp::Shell`**: scala il solido verso l'interno rispetto al bbox (`Mat4::scale` su x/y/z) e lo sottrae; lo spessore parete è corretto solo per forme prismatiche, non per superfici curve. `rand(seed, index)` esiste in `core_fns.rs`: splitmix32 + xoshiro128**, con vettori di test generati da un'implementazione Python indipendente; `rand_value` è però `pub(crate)` in `forma-eval`. Nomi liberi: `smooth`, `loft`, `sweep`, `pipe`, `shell`, `fillet`, `blend`, `lattice`, `displace`, `noise`, `field_*`.
9. **Limiti.** `LimitsConfig` ha quattro campi con `set()` a match e messaggio di errore elencativo; `max_cells` va aggiunto in struct, `Default`, `set`, messaggio, `apply_to_eval`, `EvalOptions`, `[limits]` di `forma.toml` e `--limit`.
10. **Canonicalizzazione.** `canonicalize()` (weld 1e-5, stitch fino a 5e-4, quantizzazione f32, ordinamento) è il punto di convergenza del determinismo anche per le nuove mesh. Il BSP stile `csg.js` non è pensato per mesh dense (confermato dai boundary edge di `control_box_kit.forma`).
11. **BVH.** `forma-analysis` dipende da `forma-kernel` e contiene `bvh.rs` con la sola `first_hit` (raggio) e `geom.rs` con `Tri`: **non c'è una query di punto più vicino né di segno**. Il kernel non può dipendere da `forma-analysis` (ciclo): serve un crate condiviso.
12. **Perimetro per aggiungere un `IrOp`** (misurato su `IrOp::Offset2`, che fa da modello): `forma-ir/src/node.rs` (enum, `for_each_child` ≈186, hash ≈215, costruttore in arena ≈414), `forma-kernel/src/bounds.rs` (≈89), `forma-kernel/src/region.rs` per i nodi 2D, `forma-eval/src/*_fns.rs` per il builtin. Quattro crate, circa sei file per nodo.
13. **Typeck superficiale.** Il typeck tipizza i builtin con un `match fn_name.as_str()` (`check_call`, `lib.rs` ≈820 in poi) che dà il tipo di ritorno e controlla solo pochi argomenti (`Shape2` per `extrude`/`revolve`, `Fit` per i fori). `offset` e `slice` risultano sempre `Shape2` anche con un `Solid` (per `slice` esiste già l'overload runtime fra lista e solido). `arg_tys` è un `Vec<(Option<String>, Ty, Option<&Expr>)>`.
14. **Dichiarazione di un builtin in quattro punti:** liste `PRELUDE_BUILTINS`/`FASTENERS_EXPORTS`/`ENCLOSURE_EXPORTS`/`TEXT_EXPORTS` nel resolver; `match` per nome nel typeck; `match` in `stdlib.rs::call_builtin` (con deleghe a `features`, `shape2_fns`, `core_fns`, `solid_fns`); `UNIMPLEMENTED` in `sync_test`, che rileva i builtin mancanti chiamandoli senza argomenti e cercando il prefisso `E9910:`.
15. **Errori dei builtin non strutturati.** I builtin restituiscono `Err(String)` con testo libero (es. «box dimensions must be > 0»); solo alcuni portano un codice, incorporato come prefisso della stringa (`E4010`, `E4013`, `E4030`, `E5110`, `E5310`, `E9910`), mentre molti non ne hanno (es. «missing `w` in `slot`», «`rib` dimensions must be > 0», «missing `axis`»). In `eval_call` (`lib.rs` ≈1200) `split_error_code(&msg)` separa il prefisso dal testo; `split_error_code` (`lib.rs:1525`) assegna **`E5310` a ogni stringa senza prefisso** (`E` + 4 cifre + `: `): argomento mancante, tipo sbagliato e valore fuori intervallo compaiono tutti come `E5310`; anche `E4052` in `tol` è scritto tra parentesi e non come prefisso, quindi esce come `E5310`. Un diagnostico `E5310` va letto dal messaggio.
16. **Diagnostici già adatti all'autocorrezione.** `Diagnostic` ha `code`, `severity`, `message`, `span`, `help`, `fixes: Vec<Fix>` (con `Applicability::Machine|Suggestion` ed `Edit` su offset), `data` JSON e `stack`; `check --fix` applica le correzioni meccaniche e `i18n::localize` restituisce messaggio e `help` localizzati. Manca il contenuto (catalogo M-21: ≈75 codici senza `help` registrato), non il formato.
17. **Documentazione obsoleta.** `README.md` e i commenti nel codice rimandano a una spec v1.2 (§6.5, §9, §10.8, §12, §13…) che non è nel repo e che non va considerata attendibile; il README ha segnaposto (`OWNER`, licenza «DA_DEFINIRE»), rimanda alla spec per i sottocomandi e non elenca tutte le opzioni della CLI. Regola per M-37: ogni affermazione della documentazione deve poter essere verificata su codice o test, non sulla spec.
18. **Lettura degli argomenti.** `get_arg`, `req_f64`, `req_solid` (`stdlib.rs:151–172`), `get_diam_or_radius` (`stdlib.rs:174`), `resolve_fit_gap` (`stdlib.rs:189`), `opt_f64` (`features.rs:55`) e `req_shape2` (`shape2_fns.rs:9`) sono gli unici punti di lettura; i parametri solo-nome passano `usize::MAX` come posizione. Un'unica funzione `bind_args` (M-36) sostituisce tutti, così i controlli su nomi, duplicati, eccessi e tipi si scrivono una volta. `EvalArg { name: Option<String>, value: Value }`.
19. **Orientamento delle mesh.** `Mesh::volume_mm3()` è assoluto; per il segno usare `signed_volume_mm3()` o `check_manifold().is_outward_oriented`. Ogni nuovo generatore di mesh (campi, loft, sweep, `mesh`) deve passare da `is_valid_solid()`; `forma-core` segnala con `E9900` le mesh chiuse ma capovolte.

### Decisioni di progetto

1. **API a due livelli, pensata per chi genera il testo.**
   - *Livello 1 (LLM-facing):* funzioni Solid→Solid o Shape2/Path→Solid con parametri nominati e default sensati: `blend(a, b, radius)`, `fillet(s, r)`, `thicken`, `grow/shrink`, `lattice`, `displace`, `taper/twist/bend`, `loft`, `sweep`, `pipe`, `spline`, `helix`. L'LLM non deve mai gestire campi, griglie o risoluzioni.
   - *Livello 2 (avanzato):* tipo `Field` con `field_sphere`, `smooth_union`, `field_from_solid`, `field_to_solid`, per chi vuole comporre a mano. Nessuna sintassi nuova (niente lambda né blocchi `field {}`).
2. **Risoluzione automatica ma deterministica.** Parametro `quality: "draft" | "normal" | "fine"` (default `"normal"`) che si traduce in una `cell_size` calcolata dal bbox analitico del campo; il valore risolto entra nell'hash del nodo e nel report. `cell` esplicito resta possibile. Il bbox del campo è sempre finito e calcolato analiticamente (come `analytic_bounds`).
3. **Stesso schema dello strato 2D (M-25).** `Field` e `Path` sono nodi IR (`IrOp::F*`, `IrOp::Path` come foglia), con `Value::Path(NodeId)` / `Value::Field(NodeId)` e `Ty::Path2/Path3/Field`. Ogni nuovo `IrOp` va aggiunto a `for_each_child`, hash, kernel, `analytic_bounds` e analisi (match esaustivi).
4. **Tutto torna `Solid` 2-manifold con normali uscenti.** Ogni generatore di mesh ha un test con volume con segno positivo (prerequisito soddisfatto dal 26/11).
5. **Manifold vs riferimento Rust.** Le operazioni che Manifold esporta ma con algoritmo diverso (`smooth`, `smooth_by_normals`) non si usano per default: lo stesso sorgente darebbe mesh diverse fra `--kernel fallback` e `--kernel manifold`, contro il contratto di determinismo. Regola: un'operazione passa a Manifold solo con test di equivalenza dopo `canonicalize`. Candidati: `simplify`, `refine` lineare (semantica uguale e replicabile in Rust). Verificare con spike M-31a. **Nota emersa dal 26/11:** su mesh dense i due backend già divergono nell'esito (`E9900` col fallback, nessun errore con Manifold); il contratto di determinismo vale per i risultati validi, e il fallback va trattato come riferimento per geometrie di complessità limitata.
6. **Nuovo crate `forma-spatial`:** BVH con query di punto più vicino, distanza con segno da mesh chiusa (pseudonormali angolo-pesate: solo algebra, nessuna trigonometria), raggio/primo colpo. Lo usano `forma-kernel` (`field_from_solid`) e `forma-analysis` (che cede `bvh.rs`).
7. **Determinismo numerico.** Nei campi solo operazioni IEEE esatte (+, −, ×, ÷, `sqrt`, `min`, `max`); per `sin`, `cos`, `exp` (gyroid, rumore) il crate puro Rust `libm`, non la libm di sistema: 1 ulp di differenza può ribaltare il segno di un vertice di cella e cambiare la topologia. Nessuna riduzione parallela non ordinata; tabelle di meshing fisse; PRNG: riusare l'algoritmo di `rand` (splitmix32 + xoshiro128**, già coperto da vettori indipendenti) spostandolo in un crate condiviso a basso livello, perché oggi `rand_value` è `pub(crate)` in `forma-eval` e il kernel non può dipendere da eval; parametro `seed` obbligatorio in `displace`/`noise`.
8. **Booleane fra mesh dense.** Non passare dal BSP: comporre nel dominio del campo (`blend`) o usare Manifold. In `fallback` sopra una soglia di triangoli emettere un diagnostico (M-34) invece di bloccarsi o produrre mesh aperte.
9. **Limiti e diagnostici.** `max_cells` in `LimitsConfig`; `field_to_solid` rispetta anche `max_triangles` e `timeout_ms`; diagnostici nuovi (risoluzione troppo fine, campo non limitato, mesh non chiusa, curvatura del percorso minore dello spessore del profilo nello sweep), tutti con `help` e registrati nel catalogo M-21.
10. **Nomi e overload (coerenza per l'LLM).** `offset` smista per tipo (Shape2 → 2D, Solid → 3D), come già fa `slice`; il typeck deve restituire il tipo giusto in base all'argomento (oggi `offset` è sempre `Shape2`). **Un solo nome per «svuota»:** `hollow` resta e riceve `method: "bbox"` (default, comportamento attuale, compatibile byte per byte) o `"offset"` (parete uniforme su qualsiasi solido via `IrOp::Shell`, con `open: none/top/bottom`); niente `shell` pubblico, per evitare due funzioni quasi uguali. La guida (M-37) avverte che `"bbox"` vale solo per forme prismatiche. Verbi in `snake_case`, parametri nominati, unità sempre obbligatorie, nessun parametro numerico «magico». **Coerenza dei parametri nei builtin nuovi:** se un parametro indica una dimensione si chiama `size` (totale), se un raggio `r`, se un diametro `d`; mai lo stesso nome con significati diversi (vedi `ellipse`).
11. **Spike M-30a (come M-00).** `field_sphere` + `smooth_union` + `field_to_solid` end-to-end (IR, hash, STL), con determinismo, volume con segno e tempi su griglia 200³ (incluso `canonicalize` su ~1M triangoli). Solo se passa si procede con M-30/M-32/M-33.
12. **Sweep (M-29).** Frame a minima rotazione (parallel transport) deterministici; auto-intersezione rilevata con diagnostico; per curve strette l'alternativa è il percorso via campo (`pipe` come SDF di capsule lungo la polilinea).

### Rischi

- Determinismo cross-platform dei campi (mitigazione: algebra IEEE + `libm`, spike M-30a, test M-35).
- Esplosione di triangoli/celle (mitigazione: `max_cells`, `quality`, risoluzione effettiva visibile nel report).
- Prestazioni di `canonicalize` e del BSP su mesh dense (mitigazione: misure nello spike; booleane nel dominio del campo). Il BSP produce già mesh aperte a ≈7–12k triangoli.
- Raccordi via SDF arrotondano anche dettagli voluti: `fillet` con tolleranza documentata e `cell` esplicito disponibile.
- Superficie del linguaggio in crescita (≈60 builtin nuovi): senza M-36 la deriva fra resolver, typeck, runtime e docs diventa ingestibile.

## Documentazione per LLM (M-36, M-37, M-22)

**Obiettivo:** un LLM che non ha mai visto Forma deve produrre codice che compila al primo colpo e, quando sbaglia, correggersi dai diagnostici. La documentazione è quindi un prodotto del repo, verificato in CI, non un testo scritto a parte.

### M-36 Registro unico dei builtin
- Un file dichiarativo (o tabella Rust) con, per ogni funzione: `name`, `module` (`std::shapes`, `std::curves`, `std::organic`…), `params` (nome, tipo, dimensione fisica, default, descrizione), `returns`, `summary` en/it, `example`, `errors` (codici del catalogo M-21), `since`, `see_also`.
- Da qui si generano: elenco nomi del resolver, firme del typeck (con controllo di tipo e dimensione di **tutti** gli argomenti, non solo di alcuni), controlli di `sync_test` (lo stato `implemented` sostituisce `UNIMPLEMENTED` e il trucco di chiamare il builtin senza argomenti), reference (M-22), bundle per LLM (M-37).
- **Errori strutturati dei builtin:** un tipo `BuiltinError { code, message, help, data }` al posto di `Err(String)`, con i casi comuni (argomento mancante, tipo o unità sbagliati, valore fuori intervallo) prodotti in un punto solo dal registro e con `help` che riporta la firma attesa, p.es. «`box(size: Vec3|Length, align: Str = "bottom")`». I diagnostici esistenti (`help`, `fixes`, `data`) sono già il contenitore giusto.
- **Argomenti con nome sconosciuti, duplicati o mancanti** rifiutati con diagnostico e suggerimento («forse intendevi `w`»), calcolato dalla distanza di edit come già fa `suggest_unit` per le unità. **Opzionali con tipo sbagliato** (oggi sostituiti dal default) rifiutati con il tipo atteso nel `help`; **valori di stringa enumerati** (`align`, `head`, `join`, `keep`, `open`, …) validati contro l'elenco ammesso, compreso `grid_pattern.align`.
- **Overload tipizzati** nella stessa tabella (`offset(Shape2, …) → Shape2` e `offset(Solid, …) → Solid`; `slice` su lista, `Solid`). Migrazione dei ≈130 builtin esistenti in un'unica passata, poi vietare dichiarazioni fuori dal registro (test che fallisce).
- **Definizione di «fatto» per ogni builtin nuovo:** voce nel registro + esempio che compila (test) + almeno un diagnostico di errore con `help` + riga nel cookbook se introduce un concetto nuovo.

### Formato del registro (proposta per M-36)

Dati in Rust (`static`, controllati a compile-time) in un crate di basso livello; ogni funzione ha una o più firme:

```rust
Sig {
    name: "rib", module: "std::features",
    params: &[
        P::req("length",    Ty::LENGTH, pos: 0),
        P::req("height",    Ty::LENGTH, pos: 1),
        P::req("thickness", Ty::LENGTH, pos: 2),
        P::opt("taper",     Ty::LENGTH, pos: 3, default: "0mm"),
    ],
    ret: Ret::Solid(Body),
    status: Status::Implemented,
    doc: Doc { en: "Rib along X, base at z=0, centred in XY.", it: "Nervatura lungo X, base a z=0, centrata in XY." },
    example: "rib(length: 20mm, height: 8mm, thickness: 2mm)",
    errors: &["E4014"],
}
// overload per tipo: due `Sig` con lo stesso nome
Sig { name: "offset", params: &[P::req("shape", Ty::Shape2, 0), P::req("delta", Ty::LENGTH, 1)], ret: Ret::Shape2, .. }
Sig { name: "offset", params: &[P::req("solid", Ty::Solid, 0), P::req("delta", Ty::LENGTH, 1)], ret: Ret::Solid(Body), .. }
```

Una sola funzione `bind_args(sig, args) -> Result<Bound, BuiltinError>` sostituisce `get_arg`/`req_f64`/`opt_f64`: assegna nome o posizione, rifiuta nomi sconosciuti, duplicati, posizionali in eccesso, tipi e dimensioni sbagliati, e costruisce il messaggio con la firma attesa. Gli stessi dati alimentano resolver, typeck, `sync_test`, reference (M-22) e bundle (M-37).

### M-37 Documentazione del linguaggio
1. **`docs/language.md` (guida breve, obiettivo ≈3–4k token).** Sintassi, tipi, unità e quantità, `part`/`assembly`, ruoli `body`/`void`, blocchi `print {}`/`process {}`, convenzioni di nomi, formato dei diagnostici, i cinque errori più comuni con la correzione. Scritta a mano, ogni frase controllata contro il parser. **Stato: bozza v1.5 (26/11), ancora oltre l'obiettivo di lunghezza: la sezione funzioni verrà sostituita dall'indice generato dal registro.**
2. **Reference generata** (M-22) dal registro, una sezione per modulo, ordinata per «cosa vuoi fare» oltre che alfabetica.
3. **Cookbook** (`docs/cookbook/*.forma`): 30–50 ricette brevi (scatola parametrica, fori e inserti, pattern, loft, pipe, blend, lattice…), ognuna compilata in CI con asserzioni sul report (volume, manifold, diagnostici attesi). Include i tre esempi target di M3.5.
4. **Errori comuni e anti-pattern** derivati dal catalogo e dai fallimenti reali (parole chiave come identificatori, unità mancanti, `Num` al posto di `Length`, `vec3(10, 20, 30)` senza unità, `hollow` vs `shell`, nomi di argomento ignorati come `kind:` al posto di `head:`).
5. **Bundle a livelli**: `llms-min.txt` (guida breve + indice firme), `llms-full.txt` (+ reference + cookbook), generati dalla CI con la dimensione in token stampata nel log.
6. **Accesso da riga di comando e MCP** (oggi esistono solo `build`, `check`, `fmt`, `schema`, `version`, `help`; `forma docs` è nuovo): `forma docs [--topic X] [--format md|json]`, `forma builtins --json`; risorse e prompt nel server MCP (M-19) così l'agente carica solo ciò che serve.
7. **Ciclo di correzione.** Il formato c'è già (`forma check --json` con `code`, `span`, `message`, `help`, `fixes` e `data`; `check --fix` per le correzioni `Machine`). Il lavoro è di contenuto: `help` per ogni codice del catalogo (M-21), `fixes` per gli errori meccanici più frequenti (unità mancante, parola chiave come identificatore), errori dei builtin strutturati (M-36), e una sezione della guida che spiega all'LLM come leggere e applicare il JSON.
8. **Misura**: M-23 esegue compiti campione con e senza bundle e traccia compile rate e pass@1; le regressioni di docs si vedono come regressioni di benchmark.
9. **README riscritto dal codice**: installazione, uso reale della CLI, esempio che compila (verificato in CI), link alla guida e al cookbook; niente affermazioni non coperte da test.

## CI / hardening

- **Fatto:** `.gitattributes` (`* text=auto eol=lf`), `rustfmt.toml` (`max_width = 100`, `newline_style = "Unix"`), `Swatinem/rust-cache@v2` e `cargo-deny-action` in `ci.yml`.
- **Residui:**
  - **FATTO 27/11 (fissata a `1.100.0`; resta da rivedere `rust-version = "1.85"`):** `rust-toolchain.toml` usava `channel = "stable"` senza versione fissa: fissarla (es. `1.89`) per stabilizzare i lint clippy;
  - **FATTO 27/11 (job `manifold` nel workflow, wasmtime 51; non ancora eseguito su GitHub):** job CI dedicato con `--features manifold` e aggiornamento `wasmtime` (17.0.3 → 51.0.0); **deve costruire `control_box_kit.forma` con `--kernel manifold`** (con `fallback` dà `E9900`; oggi l'esempio non ha un test);
  - job CI per la sonda `probe_builtins.forma` (nessun `FRM-E9910`, STL 2-manifold);
  - **FATTO 27/11:** `deny.toml`: aggiungere sezioni `advisories` e `sources` esplicite;
  - estendere `forma-eval/src/sync_test.rs` al confronto con `forma-typeck`;
  - **FATTO 27/11 (test `m27_*` in `p0_pipeline.rs`):** test del typeck per M-27 fase 2c (`forma-typeck` aveva 0 test propri): in `p0_pipeline.rs`, vicino a `m04_m05_type_and_dimension_errors_are_caught`: `dot` di due `Vec3<Length>` assegnato ad `Area` compila; `norm(v)` assegnato a `Length` compila; `Length / Length` usato come `Num` compila; `vec3(1, 2, 3)` dove serve `Vec3<Length>` dà errore; `Vec3<Length> * Length` dà `Vec3<Area>`;
  - test comparativo `arduino_enclosure.forma` (`fallback` vs `manifold`) e test end-to-end CLI/env/TOML per `--kernel` e `I9901` in `p0_pipeline.rs`;
  - M-02: run di 5 minuti di `cargo +nightly fuzz run fuzz_lexer` per passare a `DONE`;
  - **FATTO 27/11 (`m37_language_md_complete_forma_blocks_compile`, solo blocchi completi); era: test che compila ogni blocco ```forma di `docs/language.md`** (vincolo di M-37);
  - **test end-to-end per `E9900` «capovolta»** in `p0_pipeline.rs` (oggi coperto solo dai test unitari del kernel e dal ramo in `forma-core`, non da un sorgente `.forma` che lo provochi).

## Prossimi sprint

### Sprint 8 — in corso (aggiornato 26/11)

1. Gate: `fmt --check`, `clippy -D warnings` e `cargo test --workspace --no-fail-fast` **verdi dopo M-27 fase 2c (26/11)**; `cargo test --workspace --features manifold` e `cargo deny check` verdi il 27/11 (wasmtime 51).
2. **FATTO 27/11.** Rimozione del testo da resolver e `sync_test` (vedi sopra) e del ramo morto di `slice` (se ancora presente).
3. (**FATTO in gran parte il 27/11: registro completo; restano severita nel catalogo e fixture in `tests/diag`**) **M-21 vero:** registro unico dei codici con test di completezza (≈75 codici da registrare), con campo `help` per ogni codice; includere i codici dei builtin (`E4010`, `E4013`, `E4030`, `E5110`, `E5310`), il codice dell'errore di versione, la distinzione fra i due usi di `E9900` e il `help` che suggerisce `--kernel manifold`.
4. ~~`check_manifold` con volume con segno.~~ **FATTO 26/11.**
5. **`control_box_kit.forma`:** causa dell'exit 1 chiarita (limite del BSP `fallback`, exit 0 con `manifold`). Restano: decidere se documentarlo o farlo scegliere `manifold` all'esempio; correggere gli argomenti ignorati (`box_with_lid`: `corner_r`, `lip_height`, `fit` → usare `lip_h` o implementarli; `screw_hole`: `kind:` → `head:`); verificare se i `P0004` residui sul `Lid` spariscono; audit di tutti gli argomenti con nome degli esempi contro quelli realmente letti dal codice (es. `align:` in `grid_pattern`, `fit:` in `pocket`/`drill`).
6. Hardening CI e chiusura M-02.
7. **FATTO 27/11.** **M-26 `mesh`** (import STL/OBJ), poi abilitare la sonda come criterio di chiusura (M-31 ne dipende).
8. M-16 → M-19 (Server MCP) per M3, in parallelo.
9. **Argomenti con nome sconosciuti nei builtin esistenti** (correzione provvisoria prima di M-36; **FATTO (commit 64e03a7: E5311 nome sconosciuto, E5312 duplicato, con test; residui: posizionali in eccesso, possibili falsi positivi sui nomi letti solo in certi rami)**): ogni modulo `*_fns` dichiara i nomi ammessi per funzione e un controllo comune in `call_builtin` (`stdlib.rs:368`) rifiuta nomi sconosciuti, duplicati e posizionali in eccesso con un diagnostico e un «forse intendevi…»; test che compila tutti gli esempi e la sonda corretta.
10. **FATTO 27/11.** **Piccole correzioni di coerenza emerse dall'audit:** `trim` con `normal` deve rispettare `keep` (o la guida lo documenta come regola); `grid_pattern.align` rifiuta valori diversi da `"corner"`/`"center"`; il fix dell'header mancante suggerisce `forma 1.2;`.
11. **Residui di `docs/language.md`**: rileggere le firme delle funzioni matematiche e di lista e gli errori di `call_user_fn`; aggiornare con M-27 (dimensioni dei vettori, `vec2`/`vec3`, `Vec * Qty`).
12. **`E5310` come codice «jolly»:** far sì che gli errori dei builtin senza prefisso non escano tutti come `E5310` (con M-36 ricevono un codice per causa; prima, almeno un prefisso esplicito per i casi comuni: argomento mancante, tipo sbagliato).
13. **M-27, residui:** test del typeck (vedi CI), letterale `[a, b]` con dimensioni discordanti (`E4001`), errore runtime `Vec + Vec`, caso `for` di M-05. Fasi 1, 2a, 2b, 2c chiuse.

### Sprint 9 — fondamenta di documentazione e curve
M-36 (registro unico con overload tipizzati, migrazione dei builtin esistenti, errori strutturati dei builtin e typeck che controlla tutti gli argomenti), bozza di M-37 sul linguaggio **attuale** (guida breve + primo cookbook, così le funzioni nuove nascono già documentate), M-27 (residui, se non chiusi nello sprint 8), M-28 (Path/spline).

### Sprint 10 — sweep e spike
M-29 (sweep/loft/pipe; esempio: vaso con maniglia), crate `forma-spatial`, spike M-30a.

### Sprint 11 — campi e mesh
M-30 completo (se lo spike passa) con `blend`, `lattice`, `displace`; M-31 (refine/smooth/simplify con spike M-31a su Manifold).

### Sprint 12 — raccordi, deformazioni, DFAM
M-33 (`Offset`/`Shell`/`Fillet`, `thicken`), M-32 (deformazioni), M-34 (DFAM organico, `max_cells`, soglia BSP).

### Sprint 13 — chiusura M3.5
M-35 (esempi + determinismo cross-OS e fallback vs manifold), M-22 sulla stdlib completa, M-37 finale (bundle, `forma docs`, risorse MCP), baseline M-23, chiusura M3.5.

## Lavori del 27/11/2026 (sprint 8: punto 2 e M-26)

- **Testo rimosso** (`text`, `text2d`, `text_cut`): fuori da resolver, typeck e `sync_test`; ramo morto `slice(Solid)` di `core_fns.rs` eliminato. Test `text_builtins_are_not_declared`.
- **M-26 `mesh(path, scale: 1, unit: "mm")` FATTO.** Nessun nuovo `IrOp`: il builtin legge il file e crea un `IrOp::Polyhedron` (validazione e raddrizzamento delle normali in `build_polyhedron_mesh`). L'hash IR dipende dalla geometria dopo unita' e scala, non dal percorso.
  - `forma-eval/src/mesh_io.rs`: parser STL binario/ASCII e OBJ (formato riconosciuto dal contenuto), weld esatto con `-0.0` normalizzato, triangoli degeneri scartati, limite triangoli, `open_edge_count` (mesh non chiusa o orientata in modo incoerente).
  - `forma-eval/src/mesh_fn.rs`: percorso relativo alla cartella del `.forma`; rifiuta percorsi assoluti, `..` e symlink che escono (`E5320`); unita' `mm|um|cm|m|inch`; file oltre 512 MiB rifiutato.
  - `EvalOptions` e `EvalContext` hanno `base_dir` e `max_triangles` (`LimitsConfig::apply_to_eval` copia `max_triangles`); la cartella base e' il genitore di `file_name` in `build_source`.
  - Diagnostici registrati con `help` en/it: `E5320` (file/percorso), `E5321` (formato), `E5322` (mesh non valida o non chiusa), `E5323` (troppo grande).
  - `UNIMPLEMENTED` e' vuota; sonda `probe_has_no_unimplemented_builtins` abilitata. Test end-to-end in `forma-core/tests/mesh_import.rs`.
- **Limiti noti:** `mesh` non ripara mesh aperte; i triangoli degeneri scartati non generano ancora un avviso; `E9901` resta da riprovare con una mesh importata; il ramo `None =>` di `call_builtin` (`E9910`) non e' piu' raggiungibile da codice valido e va coperto con un test diretto.
- **Metodo:** negli script PowerShell non usare nomi di funzione che coincidono con alias (`R`, `rd`, `sc`...): `rd` ha cancellato un file.

## Lavori del 27/11/2026 (CI, supply chain, wasmtime)

- **Toolchain fissata:** `rust-toolchain.toml` e CI usano `1.100.0` (prima `stable`, che cambiava i lint clippy senza preavviso). Quando si alza la versione, farlo in un commit dedicato.
- **CI (`ci.yml`):** tre job separati: `check` (fmt, clippy, test), `manifold` (test con feature + build di `control_box_kit.forma` con `--kernel manifold`, unico modo affidabile) e `deny`. La feature si attiva con `--features forma-core/manifold`: `forma-cli` non la espone.
- **`deny.toml`:** sezioni `advisories` (con `yanked = "deny"`, nessun `ignore`) e `sources` (solo crates.io); licenza `Zlib` ammessa (`foldhash`, dipendenza di wasmtime 51).
- **wasmtime 17 -> 51:** 28 advisory chiusi (alcuni su Cranelift). `wasm.rs` non ha richiesto modifiche di API; feature `cranelift`, `runtime`, `std`. **Non regressione verificata:** gli STL di `arduino_enclosure` (2) e `control_box_kit` (4) con Manifold sono identici byte per byte prima e dopo.
- **Test diretto sul ramo `E9910`** di `call_builtin` (`unknown_builtin_name_returns_e9910`), ora che `UNIMPLEMENTED` e' vuota.
- **Residui:** il job `manifold` di CI non e' ancora stato eseguito su GitHub (solo i comandi in locale); mojibake nei commenti di `wasm.rs` (la ricodifica automatica non si applica); `MSRV` del workspace (`rust-version = "1.85"`) da rivedere dopo wasmtime 51; ancora aperti: job CI per la sonda, estensione di `sync_test` al typeck, fuzz del lexer (M-02).

## Lavori del 27/11/2026 (M-36, registro dei builtin: stato)

- **Fase 1 applicata:** crate `forma-builtins` con 105 nomi e test `registry_matches_resolver` (test verdi; verificare in `git log` che sia committata).
- **Fase 2 FATTA e committata (2ec7537):** firme di ~50 builtin migrate nel registro; corretti `hollow` e `polar_pattern`. Restano circa 55 nomi del registro senza firma (fase 3).
- **Fase 3 applicata (27/11):** firme delle 15 funzioni di `core_fns.rs` (soglia di `migrated_count_does_not_shrink` portata a 70). Restano senza firma 35 nomi: `abs min max sqrt pow floor ceil round len str vec2 vec3` (in `stdlib.rs`), `cylinder sphere capsule polyhedron circle ellipse ngon`, `union intersection hull cutter move rotate symmetric to_frame bbox revolve`, `volume area mass center_of_mass component_count`, `hole_comp process_capability`. **Fase 4:** quelli di `stdlib.rs` e le forme.
- Spuntate le righe obsolete: sprint 8 punti 1, 2, 3, 7, 10 e i residui CI chiusi.

## Lavori del 27/11/2026 (M-36 fase 3: osservazioni dalla lettura di `core_fns.rs`)

- **`range` richiede sempre tre argomenti** (`start`, `stop`, `step`): `range(5)` e `range(0, 5)` danno errore di argomento mancante. Per un LLM e' un'aspettativa tradita; decidere se aggiungere i default (`start = 0`, `step = 1`) quando `bind_args` sara' pronto.
- **`cross` restituisce sempre `Vec3<Length>`** a prescindere dalla dimensione degli ingressi (coerente col resto? no: `dot` e `norm` propagano la dimensione). Da correggere con la dimensione `da * db`, come per M-27.
- **`slice`** e' registrato solo nell'overload su lista; l'overload su `Solid` (`solid_fns.rs`) va aggiunto come seconda firma quando il registro supportera' gli overload.
- Nomi dei parametri di `angle_between` e `cross` dedotti da `vec_pair`/`get_arg` (non letto `vec_pair`): verificare.
- Debito di commenti in `core_fns.rs`: mojibake nell'intestazione e in `arg_vec_dim`, un `\n` letterale nel commento alla riga ~306, riferimenti `Â§9.1` e `Â§5.5` alla spec obsoleta.

## Lavori del 27/11/2026 (M-36 fase 4: matematica e vettori di `stdlib.rs`)

- **Fase 4 applicata:** firme di `abs min max sqrt pow floor ceil round len str vec2 vec3` (soglia di `migrated_count_does_not_shrink` a 82). **Restano 24 nomi senza firma:** `cylinder sphere capsule polyhedron circle ellipse ngon`; `union intersection hull cutter move rotate symmetric to_frame bbox revolve`; `volume area mass center_of_mass component_count`; `hole_comp process_capability`.
- **Osservazioni dalla lettura del codice (da correggere con `bind_args`):**
  - `floor`, `ceil`, `round` usano `req_f64` e restituiscono `Int`: la dimensione si perde (`floor(2.5mm)` dÃ  `2`, senza unita').
  - `min` e `max` prendono la dimensione di `a` e non controllano quella di `b` (`min(5mm, 3deg)` non da' errore; `round_to`, `lerp` e `range` invece la controllano con `same_dim`).
  - `clamp` legge `lo` e `hi` con `req_f64`: le dimensioni di `lo`/`hi` non sono confrontate con quella di `x`.
  - `abs` e' l'unica fra queste che rifiuta tipi non numerici con un messaggio proprio; `sin`/`cos`/`tan` leggono `a` come numero grezzo e non verificano che sia un angolo.
  - `pow` richiede `n` intero (`as_i64`): `pow(2, 0.5)` da' Â«missing `n`Â» (messaggio fuorviante, e finisce in `E5313`).
  - Tutti questi errori sono stringhe libere senza prefisso (`E5313`/`E5314`/`E5310`).

## Lavori del 27/11/2026 (M-36 fase 5: forme e profili)

- **Fase 5 applicata:** firme di `cylinder sphere capsule polyhedron circle ellipse ngon revolve` (soglia di `migrated_count_does_not_shrink` a 90). **Restano 16 nomi senza firma:** `union intersection hull cutter move rotate symmetric to_frame bbox`; `volume area mass center_of_mass component_count`; `hole_comp process_capability`.
- **Limite del formato:** il registro non esprime Â«`d` oppure `r`Â» ne' le due forme di `ellipse`; sono modellate come opzionali con default descrittivo. `bind_args` (fase successiva) richiede un vincolo Â«uno diÂ» fra parametri.
- **Da verificare:** `circle` letto solo nel corpo; `get_diam_or_radius_2d` non letta (assunta uguale alla versione 3D).
- **Osservazioni dal codice (da correggere con `bind_args`):**
  - `segments`, `align`, `circumscribed` di tipo sbagliato tornano in silenzio al default; `segments` minimo imposto con `max` (3, 6, 4) senza avviso.
  - `cylinder`: `d2`/`r2` non numerici ignorati; se presenti entrambi vince `d2`. Gli errori di dimensione (Â«invalid `cylinder` dimensionsÂ», Â«`sphere` radius must be > 0Â») non hanno prefisso e escono come `E5310`.
  - `revolve`: `angle` non numerico vale 360deg senza errore; con `segments` assente il numero e' calcolato su un raggio fisso di 20 mm, a prescindere dal profilo.
  - `polyhedron` richiede almeno 4 vertici e 4 facce; le facce con piu' di 3 indici sono triangolate a ventaglio dal primo indice.
  - `ellipse`: `size` Vec2 = dimensioni totali, `rx, ry` = raggi (incoerenza gia' nota).

## Lavori del 27/11/2026 (M-36 fase 6: operazioni, misure, tolleranze)

- **Fase 6 applicata:** firme di `union intersection hull cutter move rotate symmetric to_frame bbox volume area mass center_of_mass component_count hole_comp process_capability`. Il test `migrated_count_does_not_shrink` ora richiede che **ogni** nome del registro abbia una firma.
- **Limiti del formato (da risolvere prima di `bind_args`):**
  - mancano i `Kind` `BBox`, `Volume`, `Area`, `Mass`: `bbox`, `volume`, `area`, `mass` restituiscono `Any`;
  - overload non espressi (una sola firma con `Any`): `union`/`intersection` (lista di `Solid` o di `Shape2`; `hull` solo `Solid`), `move` (Solid: `Vec3`; Shape2: `Vec2` o `Vec3`, si usano x e y), `rotate` (Solid: `Vec3` di angoli; Shape2: `Angle` o `Vec3`, si usa z), `area` (Solid o Shape2);
  - funzioni senza parametri (`hole_comp`, `process_capability`): `&[]`.
- **Osservazioni dal codice (da correggere con `bind_args`):**
  - `union`/`hull` con ruoli misti danno un errore con `(E4203)` fra parentesi, quindi esce come `E5310`; `intersection` ammette ruoli misti.
  - `union`, `intersection`, `hull` perdono ancore e `print`; `symmetric` conserva le ancore di `s` **senza specchiarle** (l'ancora resta al lato originale) e azzera `print`.
  - `symmetric`: un `axis` non testuale vale `"x"` in silenzio; un asse non valido da' errore senza codice.
  - `volume` e `mass` usano `volume_mm3()` (valore assoluto, non il segno); `mass` = volume in cm3 per la densita' di `process`. `volume` rifiuta i `Shape2`, `area` li accetta.
  - `center_of_mass` restituisce sempre `Vec3<Length>`.
  - `hole_comp()` e `process_capability()` ignorano gli argomenti in eccesso (nessun controllo dei posizionali).
  - `bbox`, `volume`, `area`, `mass`, `center_of_mass`, `component_count` valutano la mesh con il kernel: ogni chiamata nel sorgente costa una valutazione (la cache e' per hash IR).

## Lavori del 27/11/2026 (M-36 fase 7: vincoli e overload nel registro)

- **Fase 6 committata.** Fase 7 (solo dati, nessun cambio di runtime): `Kind::{BBox, Volume, Area, Mass}` (non ancora usati dalle firme; `bbox`, `volume`, `area`, `mass` restano `Any`), tabella `ONE_OF` (`d`/`r` in `cylinder sphere capsule circle ngon`), tabella `OVERLOADS` (note per `union intersection move rotate area ellipse`), funzione `one_of`, test `one_of_and_overloads_reference_real_entries`.
- **Come funziona oggi il controllo dei nomi (letto in `stdlib.rs`):** `call_builtin` mette un frame in `QUERIED`, esegue il builtin, poi `check_named_args` confronta i nomi passati con quelli che `get_arg` ha effettivamente chiesto. Conseguenze: (1) se il builtin esce prima con `?`, l'errore originale vince e il nome sbagliato non e' segnalato; (2) i nomi validi dipendono dai rami percorsi, non dalla firma; (3) `get_arg` usa `args.get(pos)` sulla lista completa, quindi `f(x: 1, 2)` non assegna il `2` alla posizione 1.
- **Fase 8 (proposta):** `bind_positions(sig, arg_names: &[Option<&str>])` in `forma-builtins`, funzione pura che non conosce `Value`: assegna ogni argomento a un parametro (nome, oppure i posizionali in ordine ai parametri con `pos`) e restituisce indice-parametro -> indice-argomento, oppure errore (nome sconosciuto con Â«forse intendeviÂ», duplicato, posizionale in eccesso, obbligatorio mancante, violazione di `ONE_OF`). I tipi restano controllati da `forma-eval`. Cambia la semantica del punto (3): i posizionali dopo un nominato verrebbero contati in ordine fra i soli posizionali. Da decidere prima dell'aggancio.

## Lavori del 27/11/2026 (M-36 fase 8: `bind_positions`)

- **Fase 7 committata. Fase 8 applicata:** `bind_positions(sig, args: &[Option<&str>]) -> Result<Vec<Option<usize>>, BindError>` in `forma-builtins` (nessuna dipendenza). Errori: `UnknownName` (con Â«did you meanÂ»), `Duplicate` (anche posizionale su un parametro gia' passato per nome), `TooManyPositional`, `Missing`, `OneOf`. Test: `bind_positional_and_named`, `bind_errors`, `every_migrated_signature_binds_its_required_params`.
- **Decisione assunta (non confermata dall'utente): opzione 1.** I posizionali si contano in ordine fra i soli posizionali: `box(align: "center", [1mm, 2mm, 3mm])` assegna il vettore a `size`. Oggi `get_arg` usa l'indice nella lista completa, quindi lo stesso codice non assegnerebbe il posizionale. Non e' ancora agganciata: il runtime e' invariato.
- **Non ancora fatto:** codici di diagnostico per `TooManyPositional` e `OneOf` (oggi solo `E5311`, `E5312`, `E5313` esistono); aggancio a `call_builtin` (sostituisce `QUERIED`/`check_named_args`); verifica che `control_box_kit.forma`, `arduino_enclosure.forma` e i test non dipendano dalla semantica attuale dei posizionali dopo un nominato; firme con `Any` e default descrittivi (`"(or r)"`) non validabili per tipo.
- **Limite del test generico:** controlla solo che gli obbligatori si leghino; non verifica che le firme coincidano con i nomi realmente letti dal runtime (stesso problema della sonda).

## Lavori del 27/11/2026 (M-36 fase 9: modalita' ombra)

- **Fase 8 committata.** `forma-eval` dipende ora da `forma-builtins` (prima solo dev-dependency). `call_builtin` chiama `shadow_bind` dopo `check_named_args`: con `FORMA_BIND_SHADOW` impostata, ogni chiamata **riuscita** viene confrontata con `bind_positions` e le discrepanze vanno su stderr come `[bind-shadow] nome: errore`. Senza la variabile nessun cambio di comportamento.
- **Uso:** `$env:FORMA_BIND_SHADOW=1; cargo test --workspace --no-fail-fast -- --nocapture 2>&1 | Select-String 'bind-shadow' | Sort-Object -Unique`, e `forma build` sui due esempi.
- **Lettura dei risultati:** una chiamata valida rifiutata dal registro indica una firma sbagliata (nome, posizione, obbligatorio/opzionale), non un errore dell'utente. Atteso: `ellipse` (parametri alternativi). Gli esempi non hanno posizionali dopo un nominato (grep grossolano, non conclusivo).
- **Prossimo:** correggere le firme finche' l'ombra e' muta su test ed esempi, poi sostituire `QUERIED`/`check_named_args` con `bind_positions` e assegnare i codici a `TooManyPositional` e `OneOf`.

## Lavori del 27/11/2026 (M-36 fase 10: primi risultati dell'ombra)

- **Fase 9 committata (360950e).** Ombra su test ed esempi: gli esempi (`arduino_enclosure`, `control_box_kit` con fallback) sono muti. Tre discrepanze nei test: `rounded_box` non ha `segments` nella firma (errore della firma, letto dal test `rounded_box_matches_closed_form`; corpo non letto); `slice` ha l'overload su `Solid` (`s`, `z` o `plane`) non modellato.
- **Fase 10:** `slice` aggiunto a `OVERLOADS`; `shadow_bind` salta le funzioni elencate in `OVERLOADS` (6 nomi: `union intersection move rotate area ellipse slice`), perche' una sola firma `Any` darebbe falsi positivi. Effetto collaterale: su questi nomi l'ombra e' cieca.
- **Da fare:** leggere `rounded_box` e aggiungere `segments`; sostituire `OVERLOADS` testuale con firme tipizzate per overload; solo poi sostituire `QUERIED`/`check_named_args`.

## Lavori del 27/11/2026 (M-36 fase 11: `rounded_box`)

- Letto `eval_rounded_box`: legge `size` (pos 0), `r` (pos 1), `align` (pos 2) e `segments` (solo nome, minimo 6, default da `sag`). Aggiunto `segments` alla firma. Errori senza prefisso `E5xxx` specifico: tutti `E5310` (Â«dimensions must be > 0Â», Â«r >= 0Â», Â«2 * r <= min(size)Â»).
- **Stato dell'ombra:** muta su test ed esempi, ma cieca sui 7 nomi in `OVERLOADS` (`union intersection move rotate area ellipse slice`).
- **Prossimo:** firme tipizzate per overload (rimpiazzano `OVERLOADS` testuale e riaccendono l'ombra su quei nomi), poi sostituzione di `QUERIED`/`check_named_args` con `bind_positions` e codici per `TooManyPositional`/`OneOf`.

## Lavori del 27/11/2026 (M-36 fase 12: firme alternative)

- **Fase 11 committata (a983965).** Dalla rilettura delle firme: `union`, `intersection`, `move`, `rotate`, `area`, `ellipse` si legano gia' con la firma unica (stessi nomi di parametro fra gli overload; `ellipse(rx, ry)` lega a `size` e `ry`). Il salto dell'ombra della fase 10 era eccessivo. Solo `slice` su `Solid` richiede una seconda firma.
- **Fase 12:** `ALT_SIGS` (fuori da `REGISTRY`: i nomi restano unici per `names_are_unique` e `sync_test`), `find_all`, `bind_any` (riesce se una firma si lega). `shadow_bind` usa `bind_any` e non salta piu' i nomi di `OVERLOADS`.
- **Limite:** `bind_any` non distingue gli overload per tipo, solo per nomi e numero di argomenti; i tipi dei valori restano a `forma-eval`. `OVERLOADS` resta come documentazione a parole.

## Lavori del 27/11/2026 (M-36 fase 13a: rifiuto anticipato dietro flag)

- **Fase 12 committata (50ffb26).** Ombra muta su test ed esempi, anche con `FORMA_BIND_SHADOW` attiva l'intera suite e' verde.
- **Fase 13a:** `enforce_bind` all'inizio di `call_builtin`: con `FORMA_BIND_ENFORCE` impostata la chiamata deve legarsi a una firma (`bind_any`), altrimenti errore prima dell'esecuzione. Codici: `UnknownName` E5311, `Duplicate` E5312, `Missing` e `OneOf` E5313, `TooManyPositional` **E5315 (nuovo, registrato nel catalogo con help en/it)**. Senza la variabile nessun cambio.
- **Effetto atteso:** un nome sbagliato non e' piu' coperto da un errore successivo del builtin; si rilevano anche i posizionali in eccesso (residuo del punto 9).
- **Rischio da misurare in 13b:** `bind_any` conta i posizionali fra i soli posizionali, mentre `get_arg` usa ancora l'indice nella lista completa: una chiamata come `f(x: 1, 2)` si lega ma il runtime non assegna il `2`. Va unificato quando `get_arg` passa al registro.
- **Da fare in 13b:** rendere l'enforce il default, rimuovere `QUERIED`/`check_named_args`/`shadow_bind`, test su un sorgente `.forma` per E5311/E5312/E5313/E5315, aggiornare `docs/language.md` (sezione 7, avvertenze 1 e 3).

## Lavori del 27/11/2026 (M-36 fase 13b: enforce di default)

- **Fase 13a committata, suite ed esempi verdi con il flag.**
- **13b:** `enforce_bind` e' attivo di default (`FORMA_BIND_ENFORCE=0` lo spegne). `get_arg` ora usa il n-esimo argomento **senza nome**: `box(align: "center", [1mm, 2mm, 3mm])` assegna il vettore a `size`. Prima il posizionale dopo un nominato restava scoperto. I parametri solo-nome (`usize::MAX`) non cambiano.
- **Effetto utente:** nomi sconosciuti, duplicati e posizionali in eccesso (E5315) sono rifiutati prima dell'esecuzione, anche se il builtin avrebbe fallito per altro.
- **Da fare in 13c:** test end-to-end su sorgente `.forma` per E5311/E5312/E5313/E5315; togliere `QUERIED`, `check_named_args`, `shadow_bind`; aggiornare `docs/language.md` (sezione 7, avvertenze 1 e 3; nuovo E5315).
