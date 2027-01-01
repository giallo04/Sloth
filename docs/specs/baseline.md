# Stato di partenza misurato

Misurato il 15 dicembre 2026 sul commit `93c52b2` più il rinomino di `mech_statue.sloth` (D-02), con Rust 1.100.0 (la stessa versione della CI) e il kernel `manifold`. Ogni numero si riproduce con i comandi in fondo. I traguardi della [Roadmap](../../Roadmap.md) misurano i propri criteri di uscita **contro questi valori**.

## Chiusura delle mesh

Comando: `python3 scripts/measure_baseline.py` (compila con `--lenient --allow-open-mesh --export stl`, così si misura la chiusura e non le regole di stampabilità).

| Misura | Valore |
|---|---|
| File compilati (esempi + ricette del cookbook) | 72 (11 + 61), tutti con codice di uscita 0 |
| Parti prodotte | 73 |
| Parti chiuse (`is_closed_manifold: true`) | 71 |
| **Parti aperte** | **2** |
| Triangoli totali | 1.329.668 |
| Tempo totale di compilazione | circa 69 s (il più lento: `bone_bracket.sloth`, 5,8 s) |

Le due parti aperte, entrambe con 9 bordi liberi e nessuno spigolo non-manifold, vengono oggi esportate con l'avviso `FRM-W9900` ("sicura per la stampa"):

| File | Parte | Triangoli | Bordi liberi |
|---|---|---|---|
| `examples/mech_statue.sloth` (la figura mostrata nel README) | `MechStatue` | 12.543 | 9 |
| `docs/cookbook/gallery_low_poly_penguin.sloth` | `PinguinoLowPoly` | 2.769 | 9 |

Sono i **casi di regressione iniziali di M1**: con D-03 nessuno dei due può più essere esportato finché non è corretto.

Dove nasce la tolleranza: `sloth-core` classifica una mesh con al massimo 32 bordi liberi e senza spigoli non-manifold come "sicura per la stampa" e la esporta con `FRM-W9900`. Il test `examples_gate` compila gli esempi con `allow_open_mesh: false`, ma passa lo stesso perché questa classificazione non è un errore.

### Dopo M1 (run autonoma 1, `feat/sloth-2.0-complete`)

Stesso comando, con il cancello stretto di `sloth-core::gate` (nessuna soglia, D-03) e `target/release/sloth` compilato **senza LTO** (`CARGO_PROFILE_RELEASE_LTO=off`, `rustc` 1.97.1: il container non ha la 1.100 e ha 4 GB di RAM). Snapshot in `target/baseline_m1.json` e `target/equiv_m1.json` (non tracciati).

| Misura | Valore |
|---|---|
| File compilati | 72, tutti con codice di uscita 0 (con `--lenient --allow-open-mesh`) |
| Parti prodotte | 73 |
| Parti chiuse topologicamente (`is_closed_manifold: true`) | **73/73** |
| Parti senza alcun difetto per il cancello (bordi liberi, non-manifold, auto-intersezioni, degeneri, orientamento) | **72/73** |
| Triangoli totali | 1.325.418 |

Le due parti aperte della baseline sono corrette dalla causa radice in `Mesh::canonicalize` e `Mesh::stitch_t_junctions` (le 9 + 9 bordi di `mech_statue` e del pinguino; anche `cappello_ciocche` e `reticolo_parete`, B-12). **Resta una parte difettosa: `PiCase` in `docs/cookbook/gallery_mechanical_enclosure.sloth`, 4 coppie di triangoli che si attraversano** (penetrazione 0,05-0,47 mm, vicino a (45.7, 10.6, 4.4) mm). Il vecchio gate non guardava le auto-intersezioni. `[BLOCCATO]`: causa non analizzata; senza `--allow-open-mesh` quella parte non viene esportata (`SLO-E9903`).

Fuzzer deterministico (seed `0x51070001`, 10.000 alberi): 111 difetti, tutti bloccati dal cancello e elencati in `tests/regressions/open_mesh/fuzz_known.txt` (60 `SLO-E9904`, 50 `SLO-E9903`, 15 `SLO-E9901`, 1 `SLO-E9902`); sono bug aperti del kernel, non corretti.

## Concisione

| Misura | Valore |
|---|---|
| Token mediani per ricetta del cookbook (61 file) | 55 |
| Token mediani per esempio completo (11 file) | 1.035 |
| Ricetta più lunga | 2.526 token |
| Operazioni `move`/`paint`/`rotate`/`scale`/`mirror` scritte a catena di metodi | 56 |
| Le stesse scritte come chiamata di funzione | 279 |
| Letterale con unità sul vettore (`[1, 2, 3]mm`) | non accettato |

I token sono lessicali (identificatori, numeri, stringhe, punteggiatura; commenti esclusi) e li calcola lo stesso script. La metrica serve a confrontare prima e dopo, non a essere un conteggio dei token di un modello linguistico.

## Resa

Banchi della roadmap, misurati il 16 dicembre 2026 con Rust 1.100.0 sul commit `dee8b3c` più i file in `bench/`. Token BPE: `o200k_base` (D-32), sul sorgente senza commenti e righe vuote.

| Banco | Contenuto | Dominio | Token lessicali | Token BPE | Chiuso |
|---|---|---|---:|---:|---|
| B-01 | Sopracciglio (un lato) | organico | 2.176 | 2.932 | sì |
| B-02 | Labbra | organico | 4.468 | 5.770 | sì |
| B-03 | Testa e collo | organico | 14.744 | 18.623 | sì |
| B-04 | Mano posabile | organico | 539 | 565 | sì |
| B-05 | Cappello con capelli | organico | 582 | 577 | sì |
| B-06 | Staffa con fori e filetto | meccanica | 181 | 190 | sì |
| B-07 | Mascotte low-poly | organico | 1.476 | 2.078 | sì |
| B-08 | Scatola con coperchio, viti ed etichetta | testo | 350 | 359 | sì |
| B-09 | Pannello forato esagonale | pattern | 97 | 107 | sì |
| B-10 | Albero tornito | meccanica | 184 | 197 | sì |
| B-11 | Maniglia curva | meccanica | 330 | 418 | sì |
| B-12 | Reticolo graduato con pareti | reticoli | 107 | 129 | **no** |
| B-13 | Assieme di tre parti | assiemi | 265 | 279 | sì |

| Dominio | Banchi | Mediana lessicale | Mediana BPE |
|---|---|---:|---:|
| assiemi | B-13 | 265 | 279 |
| meccanica | B-06, B-10, B-11 | 184 | 197 |
| organico | B-01, B-02, B-03, B-04, B-05, B-07 | 1.826 | 2.505 |
| pattern | B-09 | 97 | 107 |
| reticoli | B-12 | 107 | 129 |
| testo | B-08 | 350 | 359 |

Da sapere prima di usare questi numeri come riferimento:

- **B-01, B-02 e B-03** si leggono dalla storia git (file e funzioni in `bench/banchi.json`), senza rimettere il modulo nel repository. Si contano solo le tabelle di punti e le funzioni che le usano, non gli helper condivisi (`grid_solid`, `full_rings`) né l'intestazione. B-03 non include l'utensile di taglio della mandibola.
- **B-04, B-05, B-06 e B-08…B-13 sono stati scritti per la baseline** con l'aiuto di un assistente AI. Chi scrive la versione 1.x influenza il risparmio che si misurerà: vanno rivisti prima di considerarli congelati.
- **B-05** non ha immagini di riferimento: l'obiettivo IoU ≥ 0,95 non è ancora misurabile.
- **B-12 non si chiude:** il reticolo da solo è chiuso, l'unione con la parete no. È un caso per M1.
- La chiusura non dice che il pezzo sia stampabile: diversi banchi hanno avvisi `FRM-P00xx` (sbalzi, pareti sottili).

## Fedeltà organica

| Misura | Valore |
|---|---|
| Limite predefinito di celle per un campo | 8.000.000 |
| Testa di 80 × 90 × 110 mm a celle da 0,8 mm | 381.756 triangoli, STL di 19 MB, circa 5 s |
| La stessa testa a 0,4 mm | circa 14 milioni di celle: **oltre il limite** |
| La stessa testa a 0,2 mm | circa 110 milioni di celle: **oltre il limite** |
| Meshing | marching tetrahedra su griglia densa, nessun adattamento |
| Superfici a gabbia di controllo, pennelli, mappe di spostamento | assenti |

## Piattaforma e CI

| Elemento | Stato |
|---|---|
| Job `check` (fmt, clippy, test, release, doc, asset del README) | Linux |
| Job `cross-os` | Linux e Windows. Il commento nel file dice "ubuntu/macos/windows", ma **macOS non c'è** (misura di partenza; aggiunto dopo, D-33) |
| Job `manifold` | ridondante: la feature è già attiva di default |
| Job `deny` | attivo; licenze `ISC` e `BSD-3-Clause` consentite in `deny.toml` (confermate con D-42) |
| Esecuzione verde su GitHub | da confermare: la lettura dei log non è stata possibile da qui |
| Test locali con Rust 1.100.0 | 894 passati, 9 ignorati, 0 falliti (misura del 14 dicembre sul ramo di pulizia) |

## Interfaccia e documentazione

| Elemento | Stato |
|---|---|
| Sottocomandi della CLI | `build`, `check`, `estimate`, `preview`, `fmt`, `schema`, `builtins`, `docs`, `calibrate`, `version` |
| `sloth serve` | non esiste: lo studio è il binario separato `sloth-serve` |
| `sloth inspect`, `sloth fmt --migrate` | non esistono |
| Server per assistenti | `sloth-mcp`: `check`, `build`, `estimate`, `preview`, `docs`; senza stato di sessione |
| Parsing e testi di aiuto della CLI | scritti a mano, in due posti |
| Codici diagnostici | 106 distinti, tutti con il prefisso `FRM-` (resto del vecchio nome) |
| Crate del workspace | 18 |
| Specifica formale, suite di conformità, language server | assenti |

## Come riprodurre

```bash
cargo build --release -p sloth-cli
pip install tiktoken==0.14.0
python3 scripts/measure_baseline.py --json target/baseline.json
```

Il contenuto di `target/baseline.json` è il riepilogo che questa pagina riporta; ogni traguardo aggiorna la tabella corrispondente quando chiude un criterio di uscita.
