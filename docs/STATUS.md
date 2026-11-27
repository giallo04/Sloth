# Forma — Stato

Stati: TODO · WIP · REVIEW · DONE · BLOCKED · FUORI SCOPE. Priorità: P0 > P1 > P2 > P3.

Ultimo aggiornamento: **27/11/2026**, fino a M-36 fase 13i (overload tipizzati anche per move, rotate, ellipse; align composito, fit, grid_pattern, tipi e dimensioni degli argomenti validati dal registro; sonda come test delle firme) e primi passi del typeck guidato dal registro (box, extrude, revolve, trasformazioni, pattern, slice). Gate (`fmt`, `clippy`, `test`) ed esempi (`check`/`build`) **verdi dopo la 13i** (27/11, 7 passi con exit 0).

| ID | Modulo | Pri | Stato | Dipende da |
| --- | --- | --- | --- | --- |
| M-00 | Spike WASM + Manifold | P0 | DONE | — |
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
| M-12 | Testo (`text`, `text2d`, `text_cut`) | P2 | **FUORI SCOPE** (rimosso il 27/11) | — |
| M-13 | Analyzer DFAM | P1 | DONE | M-07, M-09, M-11 |
| M-14 | Orienter + plate | P1 | DONE | M-13 |
| M-15 | Core + host + CLI base | P0 | DONE | M-08, M-11 |
| M-16 | Anteprima PNG | P2 | TODO | M-13, M-15 |
| M-17 | calibrate | P2 | TODO (da riesaminare: dipendeva dal testo) | M-15 |
| M-18 | Host JS e distribuzione | P2 | TODO | M-15 |
| M-19 | Server MCP | P2 | TODO | M-15, M-16 |
| M-20 | Limiti, isolamento, `--jobs` | P1 | DONE | M-15 |
| M-21 | Catalogo diagnostici | P2 | **WIP**: registro dei codici usati completo, `help` en/it. Restano severità nel catalogo, fixture in `tests/diag` (solo `E1001–E1008`), e il test di completezza scansiona anche `i18n.rs` (un codice rimosso dal sorgente non viene segnalato) | M-05, M-08 |
| M-22 | Reference dei builtin generata dal registro | P2 | **WIP** (27/11: `forma docs [--topic] [--format md|json]` e `forma builtins --json` generati dal registro; mancano indice per scopo (tag), bundle e reference in CI) | M-21, M-36 |
| M-23 | Valutazione LLM (compile rate, pass@1, con/senza docs) | P3 | TODO | M-19, M-20, M-22, M-35, M-37 |
| M-24 | Hardening di release | P3 | TODO | tutti |
| M-25 | Completamento runtime stdlib | P0 | DONE | M-07, M-08 |
| M-26 | `mesh`: import STL/OBJ come `Solid` | P2 | DONE (27/11) | M-08, M-07 |
| M-27 | Dimensione fisica nei `Vec2/Vec3` (runtime e typeck) | P1 | **WIP**: fasi 1, 2a, 2b, 2c e residui a, c, d chiusi. Resta (b): `Vec + Vec` con dimensioni diverse non è controllato a runtime (rimandato; `check` sugli esempi è pulito) | M-05 |
| M-28 | Curve e percorsi: `Value::Path`, `Ty::Path2/Path3`, `path`, `spline`, `arc`, `helix`, frame a minima rotazione, `offset_path` | P1 | **DONE** (27/11): fatti `Value::Path`, `Ty::Path2/Path3`, nodo IR `Path` (foglia, hash sui punti) e i builtin `path`, `spline` (Catmull-Rom), `arc`, `helix`, `offset_path` (solo 2D, miter); il typeck segnala `E4012` sui punti letterali senza unita. Il frame a minima rotazione e' stato fatto in M-29 (`sweep`) | M-27, M-25, M-36 |
| M-29 | `sweep`, `loft`, `pipe` (`Extrude` copre già il caso rettilineo con `twist_rad`/`scale_top`) | P1 | **WIP**: fatti `sweep` (frame a minima rotazione, `twist`/`scale` lungo il percorso, solo percorsi aperti, errore se la curva e' troppo stretta per il profilo) e `pipe` (sweep di un cerchio). Fatto `loft` (27/11: sezioni con buchi, `interp` linear/smooth, `samples`, `steps`; nodo `IrOp::Loft`). `loft.at` accetta anche `Vec2/Vec3` (`kind_accepts` e `eval_loft`); esempio `examples/knob_loft.forma`, `param_effects` verde. Restano i percorsi chiusi | M-28 |
| M-30 | Layer **Field** (SDF) come nodi IR `F*` con meshing deterministico; `field_from_solid`, `field_to_solid`; API Solid→Solid `blend`, `lattice`, `displace`. Si parte con lo spike M-30a | P1 | TODO | M-06, M-07, M-20, M-21, M-36, crate `forma-spatial` (volume con segno: soddisfatto) |
| M-31 | `refine`/`subdivide`, `smooth`, `simplify`, `remesh` (spike M-31a su Manifold; vedi decisione 5) | P2 | TODO | M-26, M-07 |
| M-32 | Deformazioni `twist`, `taper`, `bend`, FFD, `warp` (in Rust: `manifold_warp` richiede una callback host non esposta) | P2 | TODO | M-30, M-31 |
| M-33 | Kernel per i nodi IR già esistenti `Offset`, `Shell`, `Fillet` (oggi `UnsupportedOp`) via SDF; `fillet`, `thicken`, `grow/shrink`; `offset` smista per tipo; `hollow` guadagna `method: "offset"`; nessun builtin `shell` | P1 | TODO | M-30 |
| M-34 | DFAM per forme organiche: `max_cells`, soglia triangoli per BSP, diagnostici con `help` | P2 | TODO | M-13, M-21, M-30 |
| M-35 | Esempi organici + test di determinismo (hash IR e STL identici su più run/OS, `fallback` vs `manifold`) | P2 | TODO | M-29, M-30, M-33 |
| M-36 | **Registro unico dei builtin** (crate `forma-builtins`) | P1 | **WIP**, vedi «M-36» | M-21 |
| M-37 | **Documentazione per LLM** (guida, cookbook, bundle, `forma docs`, MCP, README) | P1 | **WIP** (`docs/language.md` v1.7) | M-36, M-21, M-22 |

**Milestone:** M0, M1 (cubo forato + staffa NEMA-17), M2 (`arduino_enclosure.forma`) = DONE · M3 = CLI+MCP+docs (CLI ok; mancano server MCP, reference generata, docs generati) · **M3.5 = modellazione organica + documentazione per LLM** (M-27…M-37; esempi target: manopola con `loft`, vaso con maniglia a `pipe`, staffa «ossea» con `blend` e `lattice`) · M4 = rilascio, dopo M3.5.

**Blocchi:** nessuno.

## Verifiche

| Verifica | Esito |
| --- | --- |
| `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` | OK dopo 13b |
| `cargo test --workspace --no-fail-fast` | OK dopo 13b. `forma-typeck` non ha test propri (i test `m27_*` stanno in `forma-core/tests/p0_pipeline.rs`) |
| `cargo test --workspace --features manifold`, `cargo deny check` | OK (27/11, wasmtime 51) |
| `build control_box_kit.forma --kernel fallback` | exit 1: `E9900` su `Base` (12479 triangoli, 41 boundary edge) e `Pinion` (7770, 128). Limite del BSP su mesh dense |
| `build control_box_kit.forma` (kernel `auto`) e `--kernel manifold` | exit 0, stessi triangoli (restano avvisi `P0002` su `Base`, `P0004` su `Lid`) |
| Dopo 13c (27/11) | OK: `fmt`, `clippy`, `test` (29 in `p0_pipeline`, inclusi i 6 `m36_*`), `check`/`build` di `arduino_enclosure.forma` (kernel `auto`) e `control_box_kit.forma --kernel manifold`. Restano solo avvisi DFAM (`P0002`, `P0004`) |
| Dopo 13d (27/11) | OK: gate completo, 7 passi con exit 0 (`align` composito, `fit`, `grid_pattern` validati con `E4013`; `check` degli esempi senza nuovi rifiuti) |
| Dopo loft (27/11) | OK: mt, clippy, 	est (kernel loft 7/7, param_effects incluso), uild examples/knob_loft.forma (1660 triangoli, 30 x 30 x 18 mm), 	est --features manifold |

## Esempi

- `examples/knob_loft.forma`: manopola con `loft` (primo esempio target M3.5).
- `examples/arduino_enclosure.forma`: milestone M2, test `milestone_m2_arduino_enclosure_builds_base_and_lid`.
- `examples/control_box_kit.forma`: si costruisce con il kernel predefinito `auto` (Manifold, nessun `E9900`/`I9901`, 27/11); fallisce solo con `--kernel fallback` esplicito (limite del BSP, M-34). Nessuna scelta da codificare in `forma.toml`. Ripulito dagli argomenti ignorati (`lip_h`, `head`, commit ac73ade). Non dimostrato se i `P0004` residui sul `Lid` dipendano da altro.
- `examples/aereo.forma` rimosso (aveva errori; ha fatto emergere il bug di `revolve`, corretto). `test.forma` in root: file personale non tracciato, da eliminare o ignorare.

## M-36: registro dei builtin

**Fatto (fasi 1–13i).** Crate `forma-builtins`: tutti i 105 nomi hanno una firma (modulo, parametri, tipo, default, ritorno; `doc` ed `example` stanno in `forma-builtins/src/docs.rs` (tabella `DOCS`, metodi `Sig::doc()`/`Sig::example()`)). `bind_positions` (funzione pura: nome sconosciuto con «did you mean», duplicato, posizionale in eccesso, obbligatorio mancante, vincolo `ONE_OF`), `ALT_SIGS` con `bind_any` per gli overload (oggi solo `slice` su `Solid`), `OVERLOADS` come documentazione. In `forma-eval`, `enforce_bind` in `call_builtin` rifiuta la chiamata **prima dell'esecuzione**, **di default** (opt-out `FORMA_BIND_ENFORCE=0`). Dalla 13c il controllo provvisorio (`QUERIED`, `check_named_args`) e la modalità ombra (`FORMA_BIND_SHADOW`) sono rimossi: l'unica fonte dei nomi validi è la firma del registro.

- Codici: `E5311` nome sconosciuto, `E5312` duplicato, `E5313` obbligatorio mancante o `ONE_OF` violato (`d`/`r` insieme o assenti), `E5315` posizionali in eccesso (nuovo, nel catalogo con `help`).
- **Decisione in vigore (opzione 1):** i posizionali si contano in ordine fra i soli posizionali; `get_arg` fa lo stesso. `box(align: "center", [1mm, 2mm, 3mm])` assegna il vettore a `size`. Verificata da `m36_positional_after_named_binds_by_order`. Il typeck legge l'argomento tramite `bound_arg` (`forma-typeck/src/lib.rs`, usa `bind_any` del registro, stessa regola di evaluator e enforce) per `box`, `extrude`, `revolve`, per le trasformazioni e i pattern (`move`, `rotate`, `rotate_about`, `scale`, `mirror`, `symmetric`, `to_frame`, `attach`, `trim`, `with_anchor`, `linear/grid/polar_pattern`) e per `slice`. `forma-typeck` ora dipende da `forma-builtins`. Test: `m36_typeck_*`.
- Overload (13h): `enforce_bind` prova tutte le firme del nome (`REGISTRY` + `ALT_SIGS`, via `find_all`) e accetta la prima che si lega per nomi e numero e supera i controlli di tipo, dimensione ed enumerati (`check_arg_values`); altrimenti riporta l'errore di valore della prima firma legata, o quello di binding. Test `m36_overload_types_are_checked_on_the_right_signature`. Limite: la scelta resta per nomi/numero/tipo, quindi un overload ambiguo accetta la prima firma compatibile. `ALT_SIGS` contiene `slice`, `move` (Shape2: Vec2 o Vec3), `rotate` (Shape2: Angle o Vec3) ed `ellipse` (rx, ry posizionali); la firma principale di `move`/`rotate` e' Solid + Vec3, `ellipse.size` e' Vec2. Restano `Any` `union` e `intersection` (manca un kind per liste tipizzate); `area` ha due firme (13j).
- `polyhedron`: una faccia `[0, 2, 1]` di soli numeri puri e' un `Vec3` adimensionale; ora e' accettata come terna di indici (prima `E4010`).
- L'enforce controlla nomi, numero e **tipo** degli argomenti (`kind_accepts` in `forma-eval/src/stdlib.rs`, `E4010` con tipo atteso e trovato). `Length` e `Angle` sono verificati anche nella dimensione (`dim_error`): un angolo dove serve una lunghezza e viceversa e' `E4010`, un numero nudo diverso da zero e' `E4012`, lo zero nudo vale in qualunque unita'. `Any`, `BBox`, `Volume`, `Area`, `Mass` non sono controllati. `polar_pattern.axis` e' `Any` (accetta `Vec3` o testo).

**Fase 13j (27/11).** `range(stop)` e `range(start, stop)`: nel registro solo `start` e' obbligatorio; `start = 0` e `step = 1` di default solo senza unita', con unita' `step` e' obbligatorio (`E5120`). `min`/`max`/`clamp` verificano la stessa dimensione (`E4001`, lo zero nudo vale per ogni unita'; helper `common_dim` in `core_fns.rs`). `area`: firma `Solid` piu' overload `Shape2` in `ALT_SIGS`. `sin`/`cos`/`tan`: decisione `deg`/`rad` obbligatorio (l'enforce lo impone gia': numero nudo diverso da zero = `E4012`), esempi del registro con `30deg`, test `m36_trig_requires_angle`. Rimossi `forma-typeck/src/builtins.rs` (modulo non montato) e il mojibake nei commenti. `union`/`intersection` restano `Any`: manca un kind per liste tipizzate. Test `m36_range_*`, `m36_min_max_clamp_*`, `m36_area_*`, `m36_one_of_group_*` (quest'ultimo e' solo di fumo).

**Fase 14 (27/11).** `doc`/`example` per ogni builtin, test `m36_registry_examples_compile` (`forma-core/tests/m36_docs.rs`), `forma builtins`, `forma docs`. Rinviati alla fase 15: `range(5)` con default e `Kind::LengthList` per `loft.at`. Negli esempi `sin`/`cos`/`tan` usano `sin(0)` finche' registro (`Angle`) e runtime (numero grezzo) non sono allineati; `mesh` e' escluso dal test (serve un file).

**Da fare**
0. **Test di coerenza registro/runtime (FATTO):** `forma-builtins/tests/names_read.rs` (ogni nome dichiarato compare come stringa in `forma-eval`) e `forma-core/tests/param_effects.rs` (56 casi: ogni parametro opzionale deve cambiare volume, bbox o baricentro; confronto dentro il linguaggio, perche l'exporter orienta il pezzo e annulla le traslazioni). Ha trovato due bug, corretti: `rect(r:)` era ignorato (ora angoli arrotondati) e `polar_pattern(axis:)` leggeva solo stringhe mentre il registro dichiara `Vec3` (ora accetta `Vec3` allineato a x/y/z o stringa; il segno del verso non e' rispettato; asse non allineato = `E4010`). Un nuovo parametro opzionale va aggiunto a `CASES`. Limiti: `EXCEPTIONS` vuota; non coperti `mesh`, `frame`, `attach`, `project`, `tol`, `trim.plane`, `trim.normal`.
1. **13c: FATTA** (test `m36_*` in `p0_pipeline.rs`; rimossi `QUERIED`, `check_named_args`, `shadow_bind`). Conseguenza: un nome presente nella firma ma mai letto dal builtin non è più segnalato, quindi le firme del registro devono coincidere con i nomi realmente letti (da verificare rigenerando la sonda dal registro). Con `FORMA_BIND_ENFORCE=0` non resta alcun controllo sui nomi.
2. Firme tipizzate per overload: fatto il meccanismo e `slice` (13h); fatti anche `move`/`rotate`/`ellipse` (13i); resta `union`/`intersection` (serve un kind per liste tipizzate); `Kind::{BBox, Volume, Area, Mass}` esistono ma non sono usati (`bbox`, `volume`, `area`, `mass` restano `Any`); default descrittivi come `"(or r)"` non validabili.
3. `BuiltinError { code, message, help, data }` al posto di `Err(String)`: un codice per causa (oggi ~40 errori con prefisso `E5310:` restano `E5310`; quelli senza prefisso escono `E5313`/`E5314`/`E5310`). `E4050` (`ngon` con `d` e `r`) è probabilmente irraggiungibile dopo l'enforce: da verificare con un test e poi rimuovere.
4. Typeck guidato dal registro (fatto per posizionali/nominati di `box`, `extrude`, `revolve`, trasformazioni, pattern e `slice`; resta il resto del `match fn_name` e `offset`), validazione dei valori enumerati (FATTA per `keep`, `open`, `head`, `clearance`, `join`, `axis` di `symmetric`: tabella `ENUMS` + `check_enum` in `forma-builtins`, controllo nell'enforce, `E4013` con elenco e «did you mean»; `align` composito (`check_align`), `fit` (`check_fit`, `FITS`) e `align` di `grid_pattern` sono validati via `check_value`, unico punto chiamato dall'enforce; il typeck non li usa ancora), `sync_test` esteso al typeck, sonda e esempi rigenerati dal registro, poi vietare dichiarazioni fuori dal registro.
5. **FATTO in `enforce_bind` (13e).** Restano da potare i `unwrap_or`/`opt_f64` ormai ridondanti per i parametri non `Any`. La dimensione di `Length`/`Angle` e' controllata (13f). Rifiutare gli opzionali di tipo sbagliato (causa di entrambi i bug trovati da `param_effects`; il typeck non conosce la doppia forma di `polar_pattern.axis`) (oggi `opt_f64`/`and_then(...).unwrap_or(default)` in `features.rs` e altrove).
6. Definizione di «fatto» per ogni builtin nuovo: voce nel registro + esempio che compila (test; richiede prima il campo `example` in `Sig`) + un diagnostico con `help` + riga nel cookbook se introduce un concetto.

**Incoerenze di firma note (da risolvere con `bind_args`)**
- `ellipse([a, b])`: dimensioni totali; `ellipse(rx, ry)`: raggi.
- Diametro posizionale, raggio solo col nome: secondo posizionale di `cylinder`, `capsule`, `ngon`, primo di `sphere`. `cylinder`: `d2`/`r2` non numerici ignorati, vince `d2`.
- `ngon` con `circumscribed: true`: il raggio dato è quello inscritto.
- `range`: FATTO in 13j (`range(5)`, `range(2, 5)`; con unita' `step` obbligatorio).
- `floor/ceil/round` perdono la dimensione; `pow(2, 0.5)` dà «missing `n`» (fuorviante); `cross` dà sempre `Vec3<Length>` (dovrebbe essere `da * db`); `lerp`, `abs`, `min`, `max`, `clamp`, `round_to` restituiscono il tipo del primo argomento.
- `revolve`: `angle` non numerico vale 360deg; senza `segments` il numero è calcolato su un raggio fisso di 20 mm. `polyhedron`: facce con più di 3 indici triangolate a ventaglio.
- `union`/`hull` con ruoli misti: errore con `(E4203)` fra parentesi, esce `E5310`; `union`, `intersection`, `hull` perdono ancore e `print`; `symmetric` non specchia le ancore e azzera `print`; `axis` non testuale vale `"x"`.
- `volume`/`mass` usano il volume assoluto; `center_of_mass` restituisce sempre `Vec3<Length>`; ogni chiamata di `bbox/volume/area/mass/center_of_mass/component_count` costa una valutazione (cache per hash IR).
- `frame` sostituisce in silenzio i valori non vettoriali; `standoff`/`tol` trattano come 0 `hole_d`, `plus`, `minus` non numerici; `hole_comp()` e `process_capability()` ignoravano argomenti in eccesso (ora coperti da `E5315`).
- Operatori: `==` fra tipi diversi è «falso» senza errore a runtime, `5mm == 5` è vero a runtime ma `E4001` nel typeck; `drill` senza `depth` fora in modo passante senza avviso; `a + b` sui solidi perde le ancore.
- `fit` è l'eccezione che dà errore (`resolve_fit_gap`).
- Record: l'uguaglianza nel typeck è esatta e `E4010` stampa solo «expected Record, found Record» (`Display` di `Ty::Record` deve elencare i campi).
- Versione: `E2001` «incompatible pragma version» senza `help`; `1.0`, `1.1`, `1.2` hanno la stessa semantica (nessuna differenza implementata).
- Stampante sconosciuta in `process`: ricade su 256³ senza avviso (valutare un `W5301` analogo). `meta` (`title`, `intent`, `author`): campi mai letti.

## Debito aperto

- **`loft`:** `at` con 2 o 3 elementi e' controllato in `eval_loft` (`E4012` senza unita', test `m36_loft_at_without_unit_is_e4012`); con 4 o piu' elementi la dimensione non e' ancora verificata (serve `Kind::LengthList` o un accessore per elemento). Il kind `List` ora accetta `Vec2/Vec3` in `kind_accepts` (stessa causa di `slice` e del caso `for`). Test `m36_loft_at_accepts_two_and_three_sections` presente.

- **Funzioni `fn` dell'utente:** ora allineate ai builtin (`bind_user_args` in `forma-eval/src/lib.rs`: `E5311`, `E5312`, `E5313`, `E5315`; test `m36_user_fn_*`). Resta che i default sono valutati nell'ambito del chiamante e che `bind_user_args` duplica la logica di `bind_positions` (unificare quando il registro supporterà firme non statiche).
- **Typeck guidato dal registro, parziale:** fatti `box`, `extrude`, `revolve`, trasformazioni, pattern, `slice`. Restano i `.first()` e i tipi scritti a mano nel `match` per `norm`, `distance`, `dot`, `abs`/`min`/`max`/`clamp`/`lerp`/`round_to`, `range`/`linspace`, `union`/`hull`/`intersection`, `vec2`/`vec3`. Il tipo di ritorno non si può derivare da `Sig.ret`: `Kind::Solid` non distingue `body` da `void` e molti ritorni sono `Any`. Se la chiamata non si lega, `bound_arg` dà `None` e il tipo diventa `Error` (l'errore lo dà l'evaluator: E5311/E5312/E5313/E5315). `offset` è ancora sempre `Shape2` (M-33). `slice` si decide dal tipo dell'operando: una lista inferita come `Vec3` resta `Shape2`. Il test `m36_typeck_slice_on_list_is_a_list` potrebbe non essere discriminante (non verificato che fallisca senza la patch).
- **`E4050`:** rimosso (b69b3bb). `d`/`r` insieme o assenti = `E5313` via `ONE_OF` (cylinder, sphere, capsule, circle, ngon). Il test `m36_*` copre solo `cylinder`.
- **DFAM:** i rilievi con lo stesso codice nella stessa parte sono fusi in un diagnostico (`count`, `regions` in `data`, area totale nel messaggio) in `findings_to_diagnostics`. Resta che tutti i diagnostici DFAM puntano a `1:1` (`sf.span(0, 0)`): servirebbe la posizione sorgente della parte; il messaggio non dice dove sta la regione.
- **Registro vs runtime sui tipi:** `sin/cos/tan` dichiarano `a: Angle` nel registro ma il typeck restituisce `Num` e la guida dice «numero grezzo»; `sign` è `Int` nel typeck. Verificare con un test e allineare.
- **Guida:** `use std::<modulo>::*;` serve solo per `std::fasteners` (`fastener`, `screw_hole`, `nut_trap`, `heat_insert_hole`) e `std::enclosure` (`box_with_lid`); senza, `E3002` su un nome esistente (aggiunto alla guida). Non verificato `use std::fasteners::screw_hole;` senza `*`.

- **Diagnostici:** `E9901` (mesh chiusa ma capovolta) è irraggiungibile da sorgente (`mirror` dà volume positivo): coperto solo dai test del kernel; riprovare con `mesh` e M-30. Parole chiave usate come identificatori (`plate`) danno `E2001` senza `help`. Fix meccanici (`fixes`) da aggiungere per gli errori frequenti (unità mancante, parola chiave come identificatore).
- **M-05:** `.origin` su `Frame` dà `E4040` (rendere `Frame` opaco o esporne i campi); un caso `for` con `[a, b]` inferito `List` non è più riproducibile (regressione `m27_for_body_vec2_literal_keeps_vec2`).
- **`mesh`:** non ripara mesh aperte; i triangoli degeneri scartati non danno avviso.
- **Kernel:** il BSP `fallback` lascia boundary edge su mesh dense (M-34); `NonManifoldResult` è emesso solo da `build_polyhedron_mesh`; `forma-core` segnala `E9900`/`E9901` per parte. `KERNEL.md` è datato (precede sprint 6–7 e il volume con segno).
- **Pulizia:** `forma-typeck/src/builtins.rs` rimosso (13j); commenti con mojibake (`Ã¨`, `Â§`, `mmÂ³`) in `sync_test.rs`, `probe_builtins.rs`, `value.rs`, `KERNEL.md`, `mesh.rs`, `forma-units/src/lib.rs`, `core_fns.rs`, `wasm.rs` e altri; riferimenti `§x` alla spec obsoleta in `ast.rs`, `dfam.rs`, `core_fns.rs`, `stdlib.rs`.
- **Sonda `probe_builtins.forma`:** ora il test `probe_has_no_unimplemented_builtins` fallisce su qualunque `FRM-E…` (non solo `E9910`); tolte le `part` `T_min_list`/`T_max_list` (`min`/`max` accettano solo due argomenti, la forma con lista non esiste: feature da decidere). Restano i rilievi DFAM (`P000x`), che non sono errori. Non rigenerata dal registro: le chiamate sono scritte a mano.

## Modellazione organica (M3.5): fatti e decisioni

**Fatti verificati sul codice**
- `IrOp` ha già `Extrude{twist_rad, scale_top}`, `Revolve`, `Polyhedron`, `Hull`, `Fillet`, `Chamfer`, `Shell`, `Offset` e lo strato 2D; mancano `Path`, `Field`, `Sweep`, `Loft`. L'hash usa `canonical_f64_bits`: i costruttori dei nuovi nodi devono rifiutare NaN/∞.
- `Fillet`/`Chamfer`/`Shell`/`Offset` 3D danno `UnsupportedOp` (`bounds.rs::unsupported_name`). `KernelError::NotSolid` va riusato per `Path`/`Field` dove serve un solido. Ogni nuovo nodo richiede il caso in `analytic_bounds`.
- Perimetro per un nuovo `IrOp` (modello: `Offset2`): `forma-ir/src/node.rs` (enum, `for_each_child`, hash, arena), `forma-kernel/src/bounds.rs`, `region.rs` per i 2D, `forma-eval/src/*_fns.rs`; quattro crate, circa sei file.
- Typeck: `Ty` ha `Vec2/Vec3/Shape2/Solid/Frame/List/Record`; mancano `Path2/Path3/Field`. Runtime: le funzioni sono valori ma non esistono lambda (i campi non possono essere closure).
- Manifold: `wasm.rs` usa solo alloc/delete, `of_meshgl64`/`get_meshgl64`, `transform`, `batch_boolean`, `batch_hull`; il wasm esporta anche `refine*`, `smooth*`, `simplify`, `level_set`, `warp`, `decompose`, `project`, `slice`, `cross_section_offset`. `level_set` e `warp` richiedono una callback host non gestita dal wrapper.
- `GeometryKernel` ha solo `backend_name/evaluate/evaluate_owned`; cache per `IrHash`; Manifold ricade per operazione sul fallback, quindi i nuovi generatori di mesh si scrivono in Rust e valgono per entrambi i backend. `canonicalize()` (weld 1e-5, stitch fino a 5e-4, quantizzazione f32, ordinamento) è il punto di convergenza del determinismo.
- `offset` è solo 2D; `hollow` non usa `IrOp::Shell` (scala rispetto al bbox: corretto solo per forme prismatiche). `rand(seed, index)` (splitmix32 + xoshiro128**, vettori di test indipendenti) ha `rand_value` `pub(crate)` in `forma-eval`. Nomi liberi: `smooth loft sweep pipe shell fillet blend lattice displace noise field_*`.
- `LimitsConfig` ha 4 campi; `max_cells` va aggiunto in struct, `Default`, `set`, messaggio, `apply_to_eval`, `EvalOptions`, `[limits]` di `forma.toml` e `--limit`.
- `forma-analysis` dipende da `forma-kernel`; `bvh.rs` ha solo `first_hit`: nessuna query di punto più vicino o di segno. Il kernel non può dipendere da `forma-analysis`: serve un crate condiviso.
- `Diagnostic` ha già `code`, `severity`, `message`, `span`, `help`, `fixes` (`Machine|Suggestion`), `data`, `stack`; `check --fix` applica i `Machine`. Manca il contenuto, non il formato.
- Orientamento: `Mesh::volume_mm3()` è assoluto; il segno è in `signed_volume_mm3()` e `check_manifold().is_outward_oriented`; `is_valid_solid()` = chiusa + 2-manifold + normali uscenti. Ogni nuovo generatore di mesh (campi, loft, sweep, `mesh`) deve passare da `is_valid_solid()`.

**Decisioni**
1. **API a due livelli.** Livello 1 (per LLM): funzioni Solid→Solid o Shape2/Path→Solid con parametri nominati e default (`blend`, `fillet`, `thicken`, `grow/shrink`, `lattice`, `displace`, `taper/twist/bend`, `loft`, `sweep`, `pipe`, `spline`, `helix`), senza campi né griglie. Livello 2 (avanzato): tipo `Field` (`field_sphere`, `smooth_union`, `field_from_solid`, `field_to_solid`). Nessuna sintassi nuova.
2. **Risoluzione automatica ma deterministica:** `quality: "draft"|"normal"|"fine"` → `cell_size` dal bbox analitico; il valore risolto entra nell'hash e nel report; `cell` esplicito possibile; bbox del campo sempre finito.
3. **Stesso schema di M-25:** `Field` e `Path` sono nodi IR (`IrOp::F*`, `IrOp::Path` foglia) con `Value::Path/Field` e `Ty::Path2/Path3/Field`; ogni nuovo `IrOp` in `for_each_child`, hash, kernel, `analytic_bounds`, analisi.
4. **Tutto torna `Solid` 2-manifold con normali uscenti**; ogni generatore ha un test sul volume con segno.
5. **Manifold vs riferimento Rust:** `smooth`/`smooth_by_normals` non si usano per default (algoritmo diverso: stesso sorgente, mesh diverse fra backend). Un'operazione passa a Manifold solo con test di equivalenza dopo `canonicalize` (candidati: `simplify`, `refine` lineare; spike M-31a). Su mesh dense i backend già divergono (`E9900` col fallback, nessun errore con Manifold): il determinismo vale per i risultati validi.
6. **Nuovo crate `forma-spatial`:** BVH con punto più vicino, distanza con segno (pseudonormali angolo-pesate, solo algebra), primo colpo. Lo usano `forma-kernel` e `forma-analysis` (che cede `bvh.rs`).
7. **Determinismo numerico:** nei campi solo operazioni IEEE esatte (+, −, ×, ÷, `sqrt`, `min`, `max`); `sin/cos/exp` dal crate `libm`, non dalla libm di sistema; nessuna riduzione parallela non ordinata; tabelle di meshing fisse; PRNG di `rand` spostato in un crate di basso livello; `seed` obbligatorio in `displace`/`noise`.
8. **Booleane fra mesh dense:** non via BSP; comporre nel dominio del campo (`blend`) o usare Manifold. In `fallback` sopra una soglia di triangoli, diagnostico (M-34).
9. **Limiti e diagnostici:** `max_cells`; `field_to_solid` rispetta `max_triangles` e `timeout_ms`; nuovi diagnostici (risoluzione troppo fine, campo non limitato, mesh non chiusa, curvatura del percorso minore dello spessore del profilo) con `help` e nel catalogo.
10. **Nomi e overload:** `offset` smista per tipo (come `slice`); un solo nome per «svuota»: `hollow` con `method: "bbox"` (default, compatibile byte per byte) o `"offset"` (via `IrOp::Shell`, `open: none/top/bottom`), nessun `shell` pubblico. Verbi in `snake_case`, parametri nominati, unità obbligatorie. Parametro dimensione = `size` (totale), raggio = `r`, diametro = `d`; mai lo stesso nome con significati diversi.
11. **Spike M-30a:** `field_sphere` + `smooth_union` + `field_to_solid` end-to-end (IR, hash, STL), determinismo, volume con segno, tempi su griglia 200³ (incluso `canonicalize` su ~1M triangoli). Solo se passa si procede con M-30/M-32/M-33.
12. **Sweep (M-29):** frame a minima rotazione deterministici; auto-intersezione con diagnostico; per curve strette, `pipe` come SDF di capsule lungo la polilinea.

**Rischi:** determinismo cross-platform dei campi (algebra IEEE + `libm`, spike, test M-35); esplosione di triangoli/celle (`max_cells`, `quality`, risoluzione nel report); prestazioni di `canonicalize` e BSP su mesh dense (booleane nel dominio del campo); raccordi via SDF che arrotondano anche dettagli voluti (tolleranza documentata, `cell` esplicito); ≈60 builtin nuovi, ingestibili senza M-36.

## Documentazione per LLM (M-37, M-22)

**Obiettivo:** un LLM che non ha mai visto Forma produce codice che compila al primo colpo e, se sbaglia, si corregge dai diagnostici. Fonte unica = codice e test attuali; spec v1.2 e `README.md` sono obsoleti (il README ha segnaposto `OWNER` e licenza `DA_DEFINIRE`, rimanda alla spec, non elenca tutte le opzioni della CLI).

1. **`docs/language.md` (v1.7):** guida scritta a mano, verificata sul codice; il test `m37_language_md_complete_forma_blocks_compile` compila i blocchi ```forma che iniziano con `forma ` (frammenti `assembly`/`plate` saltati). Ancora da fare: rileggere le firme matematiche/liste e gli errori di `call_user_fn`; ridurre a ≈3–4k token sostituendo la sezione funzioni con l'indice generato dal registro.
2. **Reference generata** (M-22) dal registro, per modulo e per «cosa vuoi fare».
3. **Cookbook** `docs/cookbook/*.forma`: 30–50 ricette compilate in CI con asserzioni sul report; include i tre esempi target di M3.5.
4. **Errori comuni e anti-pattern** dal catalogo e dai fallimenti reali (parole chiave come identificatori, unità mancanti, `Num` al posto di `Length`, `vec3(10, 20, 30)`, `hollow` vs `shell`, nomi di argomento sbagliati).
5. **Bundle** `llms-min.txt` (guida + indice firme) e `llms-full.txt` (+ reference + cookbook), generati in CI con la dimensione in token nel log.
6. **CLI e MCP:** oggi solo `build`, `check`, `fmt`, `schema`, `version`, `help`; nuovi `forma docs [--topic X] [--format md|json]` e `forma builtins --json`; risorse e prompt nel server MCP (M-19).
7. **Ciclo di correzione:** il formato c'è (`check --json`, `check --fix`); il lavoro è di contenuto (`help` per codice, `fixes` per gli errori meccanici, errori dei builtin strutturati, sezione della guida su come leggere il JSON).
8. **Misura:** M-23 esegue compiti campione con e senza bundle e traccia compile rate e pass@1.
9. **README riscritto dal codice** (installazione, CLI reale, esempio verificato in CI, link a guida e cookbook).

## CI e hardening

- **Fatto:** `.gitattributes` (LF), `rustfmt.toml`, `rust-cache`, toolchain fissata a `1.100.0` (alzarla in un commit dedicato), `deny.toml` con `advisories` (`yanked = "deny"`) e `sources` (solo crates.io), wasmtime 17 → 51 (28 advisory chiusi; STL di `arduino_enclosure` e `control_box_kit` con Manifold identici byte per byte), job separati `check`, `manifold` (`--features forma-core/manifold`, builda `control_box_kit.forma` con `--kernel manifold`) e `deny`.
- **Residui:** job `manifold` mai eseguito su GitHub; `rust-version = "1.85"` da rivedere; job per la sonda (nessun `E9910`, STL 2-manifold); `sync_test` esteso al typeck; test comparativo `fallback` vs `manifold` su `arduino_enclosure` e test end-to-end CLI/env/TOML per `--kernel` e `I9901`; fuzz lexer 5 min (M-02); sezione `[limits]` di `forma.toml` non verificata; mojibake in `wasm.rs`.

## Prossimi sprint

**Sprint 8 (in corso).** Fatti: gate, rimozione del testo, M-21 (registro codici), volume con segno, M-26, argomenti sconosciuti (poi assorbiti da M-36 13b), coerenza `trim`/`grid_pattern`/header, M-27 residui a, c, d. Restano:
- `control_box_kit.forma`: verificare i `P0004` residui sul `Lid` (il kernel non è un problema: `auto` usa Manifold);
- `docs/language.md`: fatti `call_user_fn`, moduli e firme di `slice`; resta la verifica con test delle avvertenze matematiche (`floor`/`round`, `pow`, `sin`/`cos`);
- M-27 (b); hardening CI e M-02;
- M-16 → M-19 (MCP) per M3, in parallelo;
- M-21: severità nel catalogo, fixture, test end-to-end di `E9901` quando raggiungibile.

**Sprint 9 — fondamenta di documentazione e curve:** M-36 (overload tipizzati, errori strutturati, typeck da registro), bozza M-37 con guida breve + primo cookbook, M-28 (Path/spline).
**Sprint 10 — sweep e spike:** M-29 (vaso con maniglia), `forma-spatial`, spike M-30a.
**Sprint 11 — campi e mesh:** M-30 completo (se lo spike passa) con `blend`, `lattice`, `displace`; M-31.
**Sprint 12 — raccordi, deformazioni, DFAM:** M-33, M-32, M-34.
**Sprint 13 — chiusura M3.5:** M-35, M-22 sulla stdlib completa, M-37 finale (bundle, `forma docs`, MCP), baseline M-23.

## Metodo di lavoro (Windows)

- Patch come script PowerShell che normalizza LF/CRLF e si ferma se il blocco non compare esattamente una volta (Notepad salva CRLF, `.gitattributes` impone LF).
- PowerShell 5 legge i `.ps1` come ANSI: salvare gli script in UTF-8 con BOM o usare solo ASCII nei blocchi. Dopo ogni patch a un `.md`: `Select-String -Path docs\STATUS.md -Pattern 'Ã|â†|Â'`. Prima di leggere l'output di `cargo` con simboli: `chcp 65001`.
- Non usare nomi di funzione che coincidono con alias (`R`, `rd`, `sc`…): `rd` ha cancellato un file.