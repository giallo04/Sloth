# Forma â€” Stato

Stati: TODO Â· WIP Â· REVIEW Â· DONE Â· BLOCKED Â· FUORI SCOPE. PrioritÃ : P0 > P1 > P2 > P3.

Ultimo aggiornamento: **27/11/2026**, fino a M-36 **fase 15** (kind `LengthList`/`ShapeList`). Ultimo gate completamente verde registrato: dopo la 13i (7 passi con exit 0). Dopo 13j, 14 e 15 il gate va rieseguito e il risultato riportato in Â«VerificheÂ».

| ID | Modulo | Pri | Stato | Dipende da |
| --- | --- | --- | --- | --- |
| M-00 | Spike WASM + Manifold | P0 | DONE | â€” |
| M-01 | Workspace, CI, diag, units | P0 | DONE | M-00 |
| M-02 | Lexer | P0 | WIP (manca run fuzz 5 min: `cargo +nightly fuzz run fuzz_lexer`) | M-01 |
| M-03 | Parser, AST, formatter | P0 | DONE | M-02 |
| M-04 | Resolver | P0 | DONE | M-03 |
| M-05 | Type checker | P0 | DONE | M-04 |
| M-06 | IR, hash-consing | P0 | DONE | M-01 |
| M-07 | Kernel Manifold, tassellazione | P0 | DONE | M-00, M-06 |
| M-08 | Evaluator + stdlib base | P0 | DONE | M-05, M-06, M-07 |
| M-09 | Profili, tolleranze | P1 | DONE | M-08 |
| M-10 | Features, fasteners, enclosure | P1 | DONE | M-08, M-09 |
| M-11 | Exporter STL + report | P0 | DONE | M-07, M-08 |
| M-12 | Testo (`text`, `text2d`, `text_cut`) | P2 | **FUORI SCOPE** (rimosso il 27/11) | â€” |
| M-13 | Analyzer DFAM | P1 | DONE | M-07, M-09, M-11 |
| M-14 | Orienter + plate | P1 | DONE | M-13 |
| M-15 | Core + host + CLI base | P0 | DONE | M-08, M-11 |
| M-16 | Anteprima PNG | P2 | TODO | M-13, M-15 |
| M-17 | calibrate | P2 | TODO (da riesaminare: dipendeva dal testo) | M-15 |
| M-18 | Host JS e distribuzione | P2 | TODO | M-15 |
| M-19 | Server MCP | P2 | TODO | M-15, M-16 |
| M-20 | Limiti, isolamento, `--jobs` | P1 | DONE | M-15 |
| M-21 | Catalogo diagnostici | P2 | **WIP**: registro dei codici usati completo, `help` en/it. Restano severitÃ  nel catalogo, fixture in `tests/diag` (solo `E1001â€“E1008`), e il test di completezza scansiona anche `i18n.rs` (un codice rimosso dal sorgente non viene segnalato) | M-05, M-08 |
| M-22 | Reference dei builtin generata dal registro | P2 | **WIP** (`forma docs [--topic] [--format md|json]` e `forma builtins --json` generati dal registro; mancano indice per scopo (tag), bundle e reference in CI) | M-21, M-36 |
| M-23 | Valutazione LLM (compile rate, pass@1, con/senza docs) | P3 | TODO | M-19, M-20, M-22, M-35, M-37 |
| M-24 | Hardening di release | P3 | TODO | tutti |
| M-25 | Completamento runtime stdlib | P0 | DONE | M-07, M-08 |
| M-26 | `mesh`: import STL/OBJ come `Solid` | P2 | DONE (27/11) | M-08, M-07 |
| M-27 | Dimensione fisica nei `Vec2/Vec3` (runtime e typeck) | P1 | **WIP**: fasi 1, 2a, 2b, 2c e residui a, c, d chiusi. Resta (b): `Vec + Vec` con dimensioni diverse non Ã¨ controllato a runtime (rimandato; `check` sugli esempi Ã¨ pulito) | M-05 |
| M-28 | Curve e percorsi: `Value::Path`, `Ty::Path2/Path3`, `path`, `spline`, `arc`, `helix`, `offset_path` | P1 | **DONE** (27/11): `Value::Path`, `Ty::Path2/Path3`, nodo IR `Path` (foglia, hash sui punti), builtin `path`, `spline` (Catmull-Rom), `arc`, `helix`, `offset_path` (solo 2D, miter); il typeck segnala `E4012` sui punti letterali senza unitÃ . Il frame a minima rotazione Ã¨ in M-29 (`sweep`) | M-27, M-25, M-36 |
| M-29 | `sweep`, `loft`, `pipe` (`Extrude` copre giÃ  il caso rettilineo con `twist_rad`/`scale_top`) | P1 | **WIP**: fatti `sweep` (frame a minima rotazione, `twist`/`scale` lungo il percorso, solo percorsi aperti, errore se la curva Ã¨ troppo stretta per il profilo), `pipe` (sweep di un cerchio) e `loft` (sezioni con buchi, `interp` linear/smooth, `samples`, `steps`; nodo `IrOp::Loft`; `at` accetta anche `Vec2/Vec3`; esempio `examples/knob_loft.forma`). Restano i percorsi chiusi | M-28 |
| M-30 | Layer **Field** (SDF) come nodi IR `F*` con meshing deterministico; `field_from_solid`, `field_to_solid`; API Solidâ†’Solid `blend`, `lattice`, `displace`. Si parte con lo spike M-30a | P1 | TODO | M-06, M-07, M-20, M-21, M-36, crate `forma-spatial` (volume con segno: soddisfatto) |
| M-31 | `refine`/`subdivide`, `smooth`, `simplify`, `remesh` (spike M-31a su Manifold; vedi decisione 5) | P2 | TODO | M-26, M-07 |
| M-32 | Deformazioni `twist`, `taper`, `bend`, FFD, `warp` (in Rust: `manifold_warp` richiede una callback host non esposta) | P2 | TODO | M-30, M-31 |
| M-33 | Kernel per i nodi IR giÃ  esistenti `Offset`, `Shell`, `Fillet` (oggi `UnsupportedOp`) via SDF; `fillet`, `thicken`, `grow/shrink`; `offset` smista per tipo; `hollow` guadagna `method: "offset"`; nessun builtin `shell` | P1 | TODO | M-30 |
| M-34 | DFAM per forme organiche: `max_cells`, soglia triangoli per BSP, diagnostici con `help` | P2 | TODO | M-13, M-21, M-30 |
| M-35 | Esempi organici + test di determinismo (hash IR e STL identici su piÃ¹ run/OS, `fallback` vs `manifold`) | P2 | TODO | M-29, M-30, M-33 |
| M-36 | **Registro unico dei builtin** (crate `forma-builtins`) | P1 | **WIP**, vedi Â«M-36Â» | M-21 |
| M-37 | **Documentazione per LLM** (guida, cookbook, bundle, `forma docs`, MCP, README) | P1 | **WIP** (`docs/language.md` v1.7) | M-36, M-21, M-22 |

**Milestone:** M0, M1 (cubo forato + staffa NEMA-17), M2 (`arduino_enclosure.forma`) = DONE Â· M3 = CLI+MCP+docs (CLI ok; mancano server MCP, reference generata, docs generati) Â· **M3.5 = modellazione organica + documentazione per LLM** (M-27â€¦M-37; esempi target: manopola con `loft`, vaso con maniglia a `pipe`, staffa Â«osseaÂ» con `blend` e `lattice`) Â· M4 = rilascio, dopo M3.5.

**Blocchi:** nessuno.

## Verifiche

| Verifica | Esito |
| --- | --- |
| Gate (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --no-fail-fast`) + `check`/`build` degli esempi | Verde dopo 13i (27/11, 7 passi con exit 0). **Da rieseguire dopo 13j, 14 e 15** |
| `cargo test --workspace --features manifold`, `cargo deny check` | OK (27/11, wasmtime 51) |
| `build control_box_kit.forma --kernel fallback` | exit 1: `E9900` su `Base` (12479 triangoli, 41 boundary edge) e `Pinion` (7770, 128). Limite del BSP su mesh dense (M-34) |
| `build control_box_kit.forma` (kernel `auto`) e `--kernel manifold` | exit 0, stessi triangoli (restano avvisi DFAM `P0002` su `Base`, `P0004` su `Lid`) |
| `build examples/knob_loft.forma` | 1660 triangoli, 30 x 30 x 18 mm |
| Fase 15 (27/11) | Patch applicata; primo build fallito per import mancante delle varianti in `forma-builtins/src/lib.rs`, corretto qualificando `Kind::`. Gate superato 

Note: `forma-typeck` non ha test propri (i test `m27_*` e `m36_typeck_*` stanno in `forma-core/tests/p0_pipeline.rs`).

## Esempi

- `examples/knob_loft.forma`: manopola con `loft` (primo esempio target M3.5).
- `examples/arduino_enclosure.forma`: milestone M2, test `milestone_m2_arduino_enclosure_builds_base_and_lid`.
- `examples/control_box_kit.forma`: si costruisce con il kernel predefinito `auto` (Manifold, nessun `E9900`/`I9901`); fallisce solo con `--kernel fallback` esplicito (limite del BSP, M-34). Nessuna scelta da codificare in `forma.toml`. Ripulito dagli argomenti ignorati (`lip_h`, `head`, commit ac73ade). Non dimostrato se i `P0004` residui sul `Lid` dipendano da altro.
- `examples/aereo.forma` rimosso (aveva errori; ha fatto emergere il bug di `revolve`, corretto). `test.forma` in root: file personale non tracciato, da eliminare o ignorare.

## M-36: registro dei builtin

**Stato.** Crate `forma-builtins` (`src/lib.rs` firme, `src/docs.rs` tabella `DOCS` con `Sig::doc()`/`Sig::example()`). Tutti i 105 nomi hanno una firma (modulo, parametri, tipo, default, ritorno).

- `bind_positions`: funzione pura (nome sconosciuto con Â«did you meanÂ», duplicato, posizionale in eccesso, obbligatorio mancante, vincolo `ONE_OF`).
- `ALT_SIGS` + `find_all`: overload. Oggi: `slice`, `move` (Shape2: Vec2 o Vec3), `rotate` (Shape2: Angle o Vec3), `ellipse` (rx, ry posizionali), `area` (Shape2). `OVERLOADS` resta come documentazione.
- `enforce_bind` in `call_builtin` (`forma-eval/src/stdlib.rs`) rifiuta la chiamata **prima dell'esecuzione**, di default (opt-out `FORMA_BIND_ENFORCE=0`, che disattiva ogni controllo sui nomi). Prova tutte le firme del nome e accetta la prima che si lega per nomi e numero e supera `check_arg_values` (tipo via `kind_accepts`, dimensione via `dim_error`, enumerati via `check_value`); altrimenti riporta l'errore di valore della prima firma legata, o quello di binding. Limite: un overload ambiguo accetta la prima firma compatibile.
- Dalla 13c l'unica fonte dei nomi validi Ã¨ la firma del registro (rimossi `QUERIED`, `check_named_args`, modalitÃ  ombra). Conseguenza: le firme devono coincidere con i nomi realmente letti.
- **Codici:** `E5311` nome sconosciuto, `E5312` duplicato, `E5313` obbligatorio mancante o `ONE_OF` violato (`d`/`r` insieme o assenti; sostituisce `E4050`, rimosso in b69b3bb), `E5315` posizionali in eccesso, `E4010` tipo o dimensione sbagliati, `E4012` numero nudo dove serve un'unitÃ , `E4013` valore enumerato non valido.
- **Decisione in vigore (opzione 1):** i posizionali si contano in ordine fra i soli posizionali; `get_arg` fa lo stesso. `box(align: "center", [1mm, 2mm, 3mm])` assegna il vettore a `size` (test `m36_positional_after_named_binds_by_order`).
- **Kind:** `Length` e `Angle` sono verificati anche nella dimensione (angolo dove serve lunghezza = `E4010`, numero nudo diverso da zero = `E4012`, zero nudo valido con qualunque unitÃ ). `Any`, `BBox`, `Volume`, `Area`, `Mass` non sono controllati. `polar_pattern.axis` Ã¨ `Any` (accetta `Vec3` o testo). `polyhedron`: una faccia di soli numeri puri Ã¨ accettata come terna di indici.
- **Fase 15 (27/11):** nuovi `Kind::LengthList` e `Kind::ShapeList`. `loft.at` Ã¨ `LengthList` (tipo e dimensione di ogni elemento validati dall'enforce, anche con 4+ elementi); `union` e `intersection` sono `ShapeList` (ogni elemento `Solid` o `Shape2`, `E4010` altrimenti; l'omogeneitÃ  resta del builtin). `hull` resta `List` (non verificato se accetti anche liste di punti). Rimosso il blocco duplicato di validazione di `at` in `eval_loft`. Test: `m36_union_requires_list_of_shapes`, `m36_loft_at_dimension_is_checked_by_registry`. Verificato sul codice: `sin/cos/tan` non sono incoerenti (parametro `Angle`, enforce giÃ  attivo, ritorno `Num` nel typeck; test `m36_trig_requires_angle`).
- **13j:** `range(stop)`/`range(start, stop)` (solo `start` obbligatorio nel registro; `start = 0`, `step = 1` senza unitÃ ; con unitÃ  `step` obbligatorio, `E5120`); `min`/`max`/`clamp` verificano la stessa dimensione (`E4001`, helper `common_dim`); `area` con overload `Shape2`; rimosso `forma-typeck/src/builtins.rs`.
- **14:** `doc`/`example` per ogni builtin, test `m36_registry_examples_compile` (`forma-core/tests/m36_docs.rs`; `mesh` escluso: serve un file), `forma builtins`, `forma docs`. Negli esempi `sin/cos/tan` usano ancora `sin(0)` nella vecchia forma; ora gli esempi del registro dichiarano `30deg`/`60deg`/`45deg` e il test li compila.
- **Coerenza registro/runtime:** `forma-builtins/tests/names_read.rs` (ogni nome dichiarato compare come stringa in `forma-eval`) e `forma-core/tests/param_effects.rs` (56 casi: ogni parametro opzionale deve cambiare volume, bbox o baricentro; confronto dentro il linguaggio perchÃ© l'exporter orienta il pezzo). Ha trovato e fatto correggere `rect(r:)` ignorato e `polar_pattern(axis:)` con `Vec3`. Un nuovo parametro opzionale va aggiunto a `CASES`. `EXCEPTIONS` vuota; non coperti `mesh`, `frame`, `attach`, `project`, `tol`, `trim.plane`, `trim.normal`.
- **Funzioni `fn` dell'utente:** allineate ai builtin (`bind_user_args` in `forma-eval/src/lib.rs`: `E5311`, `E5312`, `E5313`, `E5315`; test `m36_user_fn_*`). Resta che i default sono valutati nell'ambito del chiamante e che `bind_user_args` duplica la logica di `bind_positions`.
- **Typeck guidato dal registro (parziale):** `bound_arg` (`forma-typeck/src/lib.rs`, usa `bind_any`) per `box`, `extrude`, `revolve`, trasformazioni (`move`, `rotate`, `rotate_about`, `scale`, `mirror`, `symmetric`, `to_frame`, `attach`, `trim`, `with_anchor`), pattern (`linear/grid/polar_pattern`) e `slice`. `forma-typeck` dipende da `forma-builtins`. Test `m36_typeck_*`.

**Da fare (M-36)**
1. Kind di ritorno e di argomento `BBox`, `Volume`, `Area`, `Mass` per `bbox`, `volume`, `area`, `mass` (oggi `Any`); `sign` Ã¨ `Int` nel typeck. Prima leggere `sync_test.rs`: potrebbe confrontare i `ret` del registro col typeck. Default descrittivi come `"(or r)"` non sono validabili.
2. `BuiltinError { code, message, help, data }` al posto di `Err(String)`: un codice per causa (oggi ~40 errori con prefisso `E5310:` restano `E5310`; quelli senza prefisso escono `E5313`/`E5314`/`E5310`).
3. Typeck guidato dal registro: restano i `.first()` e i tipi scritti a mano nel `match fn_name` per `norm`, `distance`, `dot`, `abs`/`min`/`max`/`clamp`/`lerp`/`round_to`, `range`/`linspace`, `union`/`hull`/`intersection`, `vec2`/`vec3`, e `offset` (sempre `Shape2` fino a M-33). Il tipo di ritorno non si puÃ² derivare da `Sig.ret`: `Kind::Solid` non distingue `body` da `void` e molti ritorni sono `Any`. Se la chiamata non si lega, `bound_arg` dÃ  `None` e il tipo diventa `Error` (l'errore lo dÃ  l'evaluator). `slice` si decide dal tipo dell'operando: una lista inferita come `Vec3` resta `Shape2`; il test `m36_typeck_slice_on_list_is_a_list` potrebbe non essere discriminante (non verificato che fallisca senza la patch). Il typeck non usa ancora `check_value` per gli enumerati.
4. Estendere `sync_test` al typeck; rigenerare sonda ed esempi dal registro; poi vietare dichiarazioni fuori dal registro.
5. Potare i `unwrap_or`/`opt_f64` ormai ridondanti per i parametri non `Any` (rifiuto dei tipi sbagliati giÃ  fatto in `enforce_bind`).
6. Definizione di Â«fattoÂ» per ogni builtin nuovo: voce nel registro + esempio che compila (`m36_registry_examples_compile`) + un diagnostico con `help` + riga nel cookbook se introduce un concetto + caso in `param_effects` per ogni parametro opzionale.

**Incoerenze di firma note**
- `ellipse([a, b])`: dimensioni totali; `ellipse(rx, ry)`: raggi.
- Diametro posizionale, raggio solo col nome: secondo posizionale di `cylinder`, `capsule`, `ngon`, primo di `sphere`. `cylinder`: `d2`/`r2` non numerici ignorati, vince `d2`.
- `ngon` con `circumscribed: true`: il raggio dato Ã¨ quello inscritto.
- `floor/ceil/round` perdono la dimensione; `pow(2, 0.5)` dÃ  Â«missing `n`Â» (fuorviante); `cross` dÃ  sempre `Vec3<Length>` (dovrebbe essere `da * db`); `lerp`, `abs`, `min`, `max`, `clamp`, `round_to` restituiscono il tipo del primo argomento.
- `revolve`: `angle` non numerico vale 360deg; senza `segments` il numero Ã¨ calcolato su un raggio fisso di 20 mm. `polyhedron`: facce con piÃ¹ di 3 indici triangolate a ventaglio.
- `union`/`hull` con ruoli misti: errore con `(E4203)` fra parentesi, esce `E5310`; `union`, `intersection`, `hull` perdono ancore e `print`; `symmetric` non specchia le ancore e azzera `print`; `axis` non testuale vale `"x"`.
- `volume`/`mass` usano il volume assoluto; `center_of_mass` restituisce sempre `Vec3<Length>`; ogni chiamata di `bbox/volume/area/mass/center_of_mass/component_count` costa una valutazione (cache per hash IR).
- `frame` sostituisce in silenzio i valori non vettoriali; `standoff`/`tol` trattano come 0 `hole_d`, `plus`, `minus` non numerici.
- Operatori: `==` fra tipi diversi Ã¨ Â«falsoÂ» senza errore a runtime, `5mm == 5` Ã¨ vero a runtime ma `E4001` nel typeck; `drill` senza `depth` fora in modo passante senza avviso; `a + b` sui solidi perde le ancore.
- `fit` Ã¨ l'eccezione che dÃ  errore (`resolve_fit_gap`).
- Record: l'uguaglianza nel typeck Ã¨ esatta e `E4010` stampa solo Â«expected Record, found RecordÂ» (`Display` di `Ty::Record` deve elencare i campi).
- Versione: `E2001` Â«incompatible pragma versionÂ» senza `help`; `1.0`, `1.1`, `1.2` hanno la stessa semantica.
- Stampante sconosciuta in `process`: ricade su 256Â³ senza avviso (valutare un `W5301`). `meta` (`title`, `intent`, `author`): campi mai letti.

## Debito aperto

- **DFAM:** i rilievi con lo stesso codice nella stessa parte sono fusi in un diagnostico (`count`, `regions` in `data`, area totale nel messaggio) in `findings_to_diagnostics`. Resta che tutti i diagnostici DFAM puntano a `1:1` (`sf.span(0, 0)`): servirebbe la posizione sorgente della parte.
- **Guida:** `use std::<modulo>::*;` serve solo per `std::fasteners` (`fastener`, `screw_hole`, `nut_trap`, `heat_insert_hole`) e `std::enclosure` (`box_with_lid`); senza, `E3002` su un nome esistente (giÃ  nella guida). Non verificato `use std::fasteners::screw_hole;` senza `*`.
- **Diagnostici:** `E9901` (mesh chiusa ma capovolta) Ã¨ irraggiungibile da sorgente (`mirror` dÃ  volume positivo): coperto solo dai test del kernel; riprovare con `mesh` e M-30. Parole chiave usate come identificatori (`plate`) danno `E2001` senza `help`. Fix meccanici (`fixes`) da aggiungere per gli errori frequenti (unitÃ  mancante, parola chiave come identificatore).
- **M-05:** `.origin` su `Frame` dÃ  `E4040` (rendere `Frame` opaco o esporne i campi); un caso `for` con `[a, b]` inferito `List` non Ã¨ piÃ¹ riproducibile (regressione `m27_for_body_vec2_literal_keeps_vec2`).
- **`mesh`:** non ripara mesh aperte; i triangoli degeneri scartati non danno avviso.
- **Kernel:** il BSP `fallback` lascia boundary edge su mesh dense (M-34); `NonManifoldResult` Ã¨ emesso solo da `build_polyhedron_mesh`; `forma-core` segnala `E9900`/`E9901` per parte. `KERNEL.md` Ã¨ datato (precede sprint 6â€“7 e il volume con segno).
- **Pulizia:** commenti con mojibake (sequenze di caratteri corrotti al posto di `Ã¨`, `Â§`, `Â³`) in `sync_test.rs`, `probe_builtins.rs`, `value.rs`, `KERNEL.md`, `mesh.rs`, `forma-units/src/lib.rs`, `core_fns.rs`, `wasm.rs` e altri; riferimenti `Â§x` alla spec obsoleta in `ast.rs`, `dfam.rs`, `core_fns.rs`, `stdlib.rs`.
- **Sonda `probe_builtins.forma`:** il test `probe_has_no_unimplemented_builtins` fallisce su qualunque `FRM-Eâ€¦`; `min`/`max` accettano solo due argomenti (la forma con lista Ã¨ una feature da decidere). Restano i rilievi DFAM (`P000x`), che non sono errori. Non rigenerata dal registro: le chiamate sono scritte a mano.

## Modellazione organica (M3.5): fatti e decisioni

**Fatti verificati sul codice**
- `IrOp` ha giÃ  `Extrude{twist_rad, scale_top}`, `Revolve`, `Polyhedron`, `Hull`, `Fillet`, `Chamfer`, `Shell`, `Offset`, lo strato 2D, `Path`, `Loft` e `Sweep`; manca `Field`. L'hash usa `canonical_f64_bits`: i costruttori dei nuovi nodi devono rifiutare NaN/âˆž.
- `Fillet`/`Chamfer`/`Shell`/`Offset` 3D danno `UnsupportedOp` (`bounds.rs::unsupported_name`). `KernelError::NotSolid` va riusato per `Path`/`Field` dove serve un solido. Ogni nuovo nodo richiede il caso in `analytic_bounds`.
- Perimetro per un nuovo `IrOp` (modello: `Offset2`): `forma-ir/src/node.rs` (enum, `for_each_child`, hash, arena), `forma-kernel/src/bounds.rs`, `region.rs` per i 2D, `forma-eval/src/*_fns.rs`; quattro crate, circa sei file.
- Typeck: `Ty` ha `Vec2/Vec3/Shape2/Solid/Frame/List/Record/Path2/Path3`; manca `Field`. Runtime: le funzioni sono valori ma non esistono lambda (i campi non possono essere closure).
- Manifold: `wasm.rs` usa solo alloc/delete, `of_meshgl64`/`get_meshgl64`, `transform`, `batch_boolean`, `batch_hull`; il wasm esporta anche `refine*`, `smooth*`, `simplify`, `level_set`, `warp`, `decompose`, `project`, `slice`, `cross_section_offset`. `level_set` e `warp` richiedono una callback host non gestita dal wrapper.
- `GeometryKernel` ha solo `backend_name/evaluate/evaluate_owned`; cache per `IrHash`; Manifold ricade per operazione sul fallback, quindi i nuovi generatori di mesh si scrivono in Rust e valgono per entrambi i backend. `canonicalize()` (weld 1e-5, stitch fino a 5e-4, quantizzazione f32, ordinamento) Ã¨ il punto di convergenza del determinismo.
- `offset` Ã¨ solo 2D; `hollow` non usa `IrOp::Shell` (scala rispetto al bbox: corretto solo per forme prismatiche). `rand(seed, index)` (splitmix32 + xoshiro128**) ha `rand_value` `pub(crate)` in `forma-eval`. Nomi liberi: `smooth shell fillet blend lattice displace noise field_*`.
- `LimitsConfig` ha 4 campi; `max_cells` va aggiunto in struct, `Default`, `set`, messaggio, `apply_to_eval`, `EvalOptions`, `[limits]` di `forma.toml` e `--limit`.
- `forma-analysis` dipende da `forma-kernel`; `bvh.rs` ha solo `first_hit`: nessuna query di punto piÃ¹ vicino o di segno. Il kernel non puÃ² dipendere da `forma-analysis`: serve un crate condiviso.
- `Diagnostic` ha giÃ  `code`, `severity`, `message`, `span`, `help`, `fixes` (`Machine|Suggestion`), `data`, `stack`; `check --fix` applica i `Machine`. Manca il contenuto, non il formato.
- Orientamento: `Mesh::volume_mm3()` Ã¨ assoluto; il segno Ã¨ in `signed_volume_mm3()` e `check_manifold().is_outward_oriented`; `is_valid_solid()` = chiusa + 2-manifold + normali uscenti. Ogni nuovo generatore di mesh deve passare da `is_valid_solid()`.

**Decisioni**
1. **API a due livelli.** Livello 1 (per LLM): funzioni Solidâ†’Solid o Shape2/Pathâ†’Solid con parametri nominati e default (`blend`, `fillet`, `thicken`, `grow/shrink`, `lattice`, `displace`, `taper/twist/bend`, `loft`, `sweep`, `pipe`, `spline`, `helix`), senza campi nÃ© griglie. Livello 2 (avanzato): tipo `Field` (`field_sphere`, `smooth_union`, `field_from_solid`, `field_to_solid`). Nessuna sintassi nuova.
2. **Risoluzione automatica ma deterministica:** `quality: "draft"|"normal"|"fine"` â†’ `cell_size` dal bbox analitico; il valore risolto entra nell'hash e nel report; `cell` esplicito possibile; bbox del campo sempre finito.
3. **Stesso schema di M-25:** `Field` e `Path` sono nodi IR (`IrOp::F*`, `IrOp::Path` foglia) con `Value::Path/Field` e `Ty::Path2/Path3/Field`; ogni nuovo `IrOp` in `for_each_child`, hash, kernel, `analytic_bounds`, analisi.
4. **Tutto torna `Solid` 2-manifold con normali uscenti**; ogni generatore ha un test sul volume con segno.
5. **Manifold vs riferimento Rust:** `smooth`/`smooth_by_normals` non si usano per default (algoritmo diverso: mesh diverse fra backend). Un'operazione passa a Manifold solo con test di equivalenza dopo `canonicalize` (candidati: `simplify`, `refine` lineare; spike M-31a). Su mesh dense i backend giÃ  divergono (`E9900` col fallback, nessun errore con Manifold): il determinismo vale per i risultati validi.
6. **Nuovo crate `forma-spatial`:** BVH con punto piÃ¹ vicino, distanza con segno (pseudonormali angolo-pesate, solo algebra), primo colpo. Lo usano `forma-kernel` e `forma-analysis` (che cede `bvh.rs`).
7. **Determinismo numerico:** nei campi solo operazioni IEEE esatte (+, âˆ’, Ã—, Ã·, `sqrt`, `min`, `max`); `sin/cos/exp` dal crate `libm`, non dalla libm di sistema; nessuna riduzione parallela non ordinata; tabelle di meshing fisse; PRNG di `rand` spostato in un crate di basso livello; `seed` obbligatorio in `displace`/`noise`.
8. **Booleane fra mesh dense:** non via BSP; comporre nel dominio del campo (`blend`) o usare Manifold. In `fallback` sopra una soglia di triangoli, diagnostico (M-34).
9. **Limiti e diagnostici:** `max_cells`; `field_to_solid` rispetta `max_triangles` e `timeout_ms`; nuovi diagnostici (risoluzione troppo fine, campo non limitato, mesh non chiusa, curvatura del percorso minore dello spessore del profilo) con `help` e nel catalogo.
10. **Nomi e overload:** `offset` smista per tipo (come `slice`); un solo nome per Â«svuotaÂ»: `hollow` con `method: "bbox"` (default, compatibile byte per byte) o `"offset"` (via `IrOp::Shell`, `open: none/top/bottom`), nessun `shell` pubblico. Verbi in `snake_case`, parametri nominati, unitÃ  obbligatorie. Parametro dimensione = `size` (totale), raggio = `r`, diametro = `d`; mai lo stesso nome con significati diversi.
11. **Spike M-30a:** `field_sphere` + `smooth_union` + `field_to_solid` end-to-end (IR, hash, STL), determinismo, volume con segno, tempi su griglia 200Â³ (incluso `canonicalize` su ~1M triangoli). Solo se passa si procede con M-30/M-32/M-33.
12. **Sweep (M-29):** frame a minima rotazione deterministici; auto-intersezione con diagnostico; per curve strette, `pipe` come SDF di capsule lungo la polilinea.

**Rischi:** determinismo cross-platform dei campi (algebra IEEE + `libm`, spike, test M-35); esplosione di triangoli/celle (`max_cells`, `quality`, risoluzione nel report); prestazioni di `canonicalize` e BSP su mesh dense (booleane nel dominio del campo); raccordi via SDF che arrotondano anche dettagli voluti (tolleranza documentata, `cell` esplicito); â‰ˆ60 builtin nuovi, ingestibili senza M-36.

## Documentazione per LLM (M-37, M-22)

**Obiettivo:** un LLM che non ha mai visto Forma produce codice che compila al primo colpo e, se sbaglia, si corregge dai diagnostici. Fonte unica = codice e test attuali; spec v1.2 e `README.md` sono obsoleti (il README ha segnaposto `OWNER` e licenza `DA_DEFINIRE`, rimanda alla spec, non elenca tutte le opzioni della CLI).

1. **`docs/language.md` (v1.7):** guida scritta a mano, verificata sul codice; il test `m37_language_md_complete_forma_blocks_compile` compila i blocchi ```forma che iniziano con `forma ` (frammenti `assembly`/`plate` saltati). Da fare: rileggere le firme matematiche/liste e gli errori di `call_user_fn`; verificare con test le avvertenze matematiche (`floor`/`round`, `pow`, `sin`/`cos`); ridurre a â‰ˆ3â€“4k token sostituendo la sezione funzioni con l'indice generato dal registro.
2. **Reference generata** (M-22) dal registro, per modulo e per Â«cosa vuoi fareÂ» (tag).
3. **Cookbook** `docs/cookbook/*.forma`: 30â€“50 ricette compilate in CI con asserzioni sul report; include i tre esempi target di M3.5.
4. **Errori comuni e anti-pattern** dal catalogo e dai fallimenti reali (parole chiave come identificatori, unitÃ  mancanti, `Num` al posto di `Length`, `vec3(10, 20, 30)`, `hollow` vs `shell`, nomi di argomento sbagliati).
5. **Bundle** `llms-min.txt` (guida + indice firme) e `llms-full.txt` (+ reference + cookbook), generati in CI con la dimensione in token nel log.
6. **CLI e MCP:** fatti `forma docs [--topic X] [--format md|json]` e `forma builtins --json`; restano risorse e prompt nel server MCP (M-19).
7. **Ciclo di correzione:** il formato c'Ã¨ (`check --json`, `check --fix`); il lavoro Ã¨ di contenuto (`help` per codice, `fixes` per gli errori meccanici, errori dei builtin strutturati, sezione della guida su come leggere il JSON).
8. **Misura:** M-23 esegue compiti campione con e senza bundle e traccia compile rate e pass@1.
9. **README riscritto dal codice** (installazione, CLI reale, esempio verificato in CI, link a guida e cookbook).

## CI e hardening

- **Fatto:** `.gitattributes` (LF), `rustfmt.toml`, `rust-cache`, toolchain fissata a `1.100.0` (alzarla in un commit dedicato), `deny.toml` con `advisories` (`yanked = "deny"`) e `sources` (solo crates.io), wasmtime 17 â†’ 51 (28 advisory chiusi; STL di `arduino_enclosure` e `control_box_kit` con Manifold identici byte per byte), job separati `check`, `manifold` (`--features forma-core/manifold`, builda `control_box_kit.forma` con `--kernel manifold`) e `deny`.
- **Residui:** job `manifold` mai eseguito su GitHub; `rust-version = "1.85"` da rivedere; job per la sonda (nessun `E9910`, STL 2-manifold); `sync_test` esteso al typeck; test comparativo `fallback` vs `manifold` su `arduino_enclosure` e test end-to-end CLI/env/TOML per `--kernel` e `I9901`; fuzz lexer 5 min (M-02); sezione `[limits]` di `forma.toml` non verificata; mojibake in `wasm.rs`.

## Prossimi sprint

**Sprint 8 (in corso).** Fatti: gate, rimozione del testo, M-21 (registro codici), volume con segno, M-26, argomenti sconosciuti (assorbiti da M-36), coerenza `trim`/`grid_pattern`/header, M-27 residui a, c, d. Restano:
- `control_box_kit.forma`: verificare i `P0004` residui sul `Lid`;
- `docs/language.md`: verifica con test delle avvertenze matematiche;
- M-27 (b); hardening CI e M-02;
- M-16 â†’ M-19 (MCP) per M3, in parallelo;
- M-21: severitÃ  nel catalogo, fixture, test end-to-end di `E9901` quando raggiungibile.

**Sprint 9 â€” fondamenta di documentazione e curve:** M-36 (kind di ritorno, errori strutturati, typeck da registro), bozza M-37 con guida breve + primo cookbook, M-28 (fatto).
**Sprint 10 â€” sweep e spike:** M-29 (vaso con maniglia, percorsi chiusi), `forma-spatial`, spike M-30a.
**Sprint 11 â€” campi e mesh:** M-30 completo (se lo spike passa) con `blend`, `lattice`, `displace`; M-31.
**Sprint 12 â€” raccordi, deformazioni, DFAM:** M-33, M-32, M-34.
**Sprint 13 â€” chiusura M3.5:** M-35, M-22 sulla stdlib completa, M-37 finale (bundle, `forma docs`, MCP), baseline M-23.

## Metodo di lavoro (Windows)

- Patch come script PowerShell che normalizza LF/CRLF e si ferma se il blocco non compare esattamente una volta (Notepad salva CRLF, `.gitattributes` impone LF). I crate stanno sotto `crates\`.
- PowerShell 5 legge i `.ps1` come ANSI: salvare gli script in UTF-8 con BOM o usare solo ASCII nei blocchi. Dopo ogni patch a un `.md`: `Select-String -Path docs\STATUS.md -Pattern '\u00C3|\u00E2\u2020|\u00C2'` (deve restare vuoto). Prima di leggere l'output di `cargo` con simboli: `chcp 65001`.
- Non usare nomi di funzione che coincidono con alias (`R`, `rd`, `sc`â€¦): `rd` ha cancellato un file.
