<div align="center">

# Forma

**Un linguaggio tipizzato per modelli 3D stampabili, pensato per essere scritto da LLM.**

Descrivi l'oggetto, ottieni STL pronti per Bambu Studio e un report JSON con misure e verifiche di stampabilità.

[![CI](https://github.com/OWNER/forma/actions/workflows/ci.yml/badge.svg)](https://github.com/OWNER/forma/actions/workflows/ci.yml)
[![Rust](https://img.shields.io/badge/rust-1.89-orange.svg)](rust-toolchain.toml)
[![Licenza](https://img.shields.io/badge/licenza-DA_DEFINIRE-lightgrey.svg)](#licenza)
[![Stato](https://img.shields.io/badge/stato-pre--release-yellow.svg)](STATUS.md)

[Perché Forma](#perché-forma) ·
[Esempio](#esempio) ·
[Installazione](#installazione) ·
[Uso](#uso) ·
[Architettura](#architettura) ·
[Stato](#stato-del-progetto) ·
[Contribuire](#contribuire)

</div>

---

## Perché Forma

I CAD a codice esistenti funzionano bene per le persone, ma gli LLM sbagliano sempre negli stessi modi: unità implicite, origini ambigue, tolleranze dimenticate, geometria non stampabile, errori che non si riescono a riparare. Forma risponde a ciascuno di questi problemi nel linguaggio stesso.

| Problema tipico degli LLM | Contromisura in Forma |
| --- | --- |
| Numeri senza unità | Le unità sono obbligatorie (`12.5mm`, `45deg`). Un numero nudo è un errore con fix automatico |
| Origine e allineamento ambigui | `align:` esplicito, ancore nominate, frame |
| Risultati calcolati e dimenticati | I valori sono immutabili e un valore non usato è un errore. Gli utensili `void` si sottraggono e non si sommano |
| Geometria non stampabile | Validatori DFAM: sbalzi, pareti sottili, base d'appoggio, corpi disconnessi |
| Tolleranze ignorate | `tol(...)`, `fit: "slide"`, giochi da profilo stampante/materiale |
| Errori non riparabili | Diagnostici JSON con codici stabili (`FRM-Exxxx`) e fix meccanici |
| API vaste e non deterministiche | Una sola via per ogni operazione, niente ricorsione né I/O, output identico bit per bit |
| Requisiti non verificabili | `assert`, `expect`, `assume`, funzioni di misura (`volume`, `no_overlap`, `min_distance`, …) |

## Caratteristiche

- **Linguaggio tipizzato con dimensioni fisiche**: `Length`, `Angle`, `Area`, `Volume`, `Mass`. Sommare mm e gradi non compila.
- **Kernel geometrico Manifold** compilato in WASM, con fallback BSP per singola operazione.
- **Strato 2D → 3D**: profili `Shape2` (booleani, offset, raccordi) con `extrude` (anche con `twist` e `scale`) e `revolve`.
- **Libreria standard**: primitive, booleani, pattern, foratura con compensazione, viteria (`M2`–`M8`), scatole con coperchio.
- **Analisi DFAM** con orientamento automatico e disposizione sul piatto (`plate`).
- **Build riproducibile**: IR con hash-consing BLAKE3, STL canonicalizzato, `project_hash` nel report.
- **Esecuzione parallela e isolata** per elemento esportabile (`--jobs N`), con limiti di tempo, passi e triangoli.
- **Messaggi in italiano e inglese** (`--lang it|en`).

## Esempio

```forma
forma 1.0;

param side: Length = 40mm in 20mm..=100mm;

part Cube {
    let body = box([side, side, side]);
    drill(body, at: anchor(body, "top"), d: 8mm, depth: "through", fit: "slide")
}
```

```console
$ forma build cube.forma --set side=50mm --out out/
out/Cube.stl      (STL binario, bbox 50.000 x 50.000 x 50.000 mm)
out/report.json   (metriche, diagnostici, hash del progetto)
```

Esempi più completi in [`examples/`](examples/):

- [`arduino_enclosure.forma`](examples/arduino_enclosure.forma): scatola con coperchio per Arduino Uno, con report DFAM.
- [`control_box_kit.forma`](examples/control_box_kit.forma): scatola ventilata, manopola rivoluzionata e pignone elicoidale, con `assembly` e `plate`.

Un errore tipico e la sua correzione automatica:

```forma
part P { box([10, 10, 5]) }
```

```console
$ forma check p.forma --fix
# FRM-E4012 × 3 → box([10mm, 10mm, 5mm])
```

## Installazione

Servono Rust (la versione è fissata in [`rust-toolchain.toml`](rust-toolchain.toml)) e Git.

```console
git clone https://github.com/OWNER/forma.git
cd forma
cargo build --release -p forma-cli
```

Per usare il kernel Manifold (WASM) al posto del solo fallback BSP:

```console
cargo build --release -p forma-cli --features manifold
```

## Uso

```console
# verifica sintassi, tipi e asserzioni
cargo run -p forma-cli -- check examples/arduino_enclosure.forma

# genera STL e report
cargo run -p forma-cli -- build examples/control_box_kit.forma --out out/

# esporta solo il piatto di stampa
cargo run -p forma-cli -- build examples/control_box_kit.forma --only Print --out out/
```

Opzioni principali:

| Opzione | Effetto |
| --- | --- |
| `--set nome=valore` | sovrascrive un `param` (`--set wall=3mm`) |
| `--only Nome,…` | esporta solo le `part`, `plate` o `assembly` indicate |
| `--out <dir>` | cartella di output |
| `--kernel auto\|manifold\|fallback` | sceglie il backend geometrico (anche `FORMA_KERNEL` o `[kernel]` in `forma.toml`) |
| `--jobs <N>` | elementi compilati in parallelo, con risultato deterministico |
| `--lang it\|en` | lingua dei messaggi |
| `--format text\|json` | formato dei diagnostici |

Altri sottocomandi, come `forma schema diagnostic|report`, sono descritti nella specifica.

### Configurazione

Un file `forma.toml` nella radice del progetto imposta i valori di default:

```toml
[process]
printer = "bambu-a1"
material = "pla"
quality = "standard"

[limits]
timeout_ms = 60000

[kernel]
# vedi la specifica per le chiavi disponibili
```

## Architettura

```mermaid
flowchart LR
    SRC[".forma"] --> LEX["Lexer"]
    LEX --> PAR["Parser + AST"]
    PAR --> RES["Resolver"]
    RES --> TYP["Type checker"]
    TYP --> EVA["Evaluator"]
    EVA --> IR["IR + hash-consing"]
    IR --> KER{"Kernel"}
    KER -->|"Manifold WASM"| MESH["Mesh"]
    KER -->|"fallback BSP"| MESH
    MESH --> ORI["Orienter + plate"]
    ORI --> DFAM["Analyzer DFAM"]
    DFAM --> EXP["Exporter"]
    EXP --> STL["STL"]
    EXP --> REP["report.json"]
```

Il repository è un workspace Cargo; ogni crate ha un compito preciso:

| Crate | Ruolo |
| --- | --- |
| `forma-diag` | diagnostici, catalogo dei codici, traduzioni `it`/`en` |
| `forma-units` | algebra delle dimensioni e conversione di unità |
| `forma-syntax` | lexer, parser, AST, formatter |
| `forma-resolve` | risoluzione dei nomi e dei moduli |
| `forma-typeck` | tipi, dimensioni, ruoli `body`/`void` |
| `forma-ir` | nodi IR e hash-consing BLAKE3 |
| `forma-geom2` | geometria 2D (booleani, offset, triangolazione) |
| `forma-kernel` | kernel BSP e fallback, tassellazione |
| `forma-kernel-manifold` | backend Manifold in WASM (`wasmtime`) |
| `forma-eval` | valutatore e libreria standard |
| `forma-analysis` | validatori DFAM, orientamento, disposizione sul piatto |
| `forma-export` | STL binario e `report.json` |
| `forma-core` | pipeline completa, limiti di esecuzione, profili |
| `forma-cli` | comando `forma` |

Dettagli e motivazioni delle scelte di progetto sono nella specifica
([`Forma_Linguaggio_e_compilatore_v1_2.md`](docs/Forma_Linguaggio_e_compilatore_v1_2.md)) e in [`crates/forma-kernel/KERNEL.md`](crates/forma-kernel/KERNEL.md).

## Stato del progetto

Forma è in sviluppo attivo e non ha ancora una release. Lo stato dettagliato per modulo è in [`STATUS.md`](STATUS.md).

| Milestone | Contenuto | Stato |
| --- | --- | --- |
| M0 | Backend Manifold/WASM con fallback BSP | ✅ completata |
| M1 | Cubo forato e staffa NEMA-17 con STL e report verificati | ✅ completata |
| M2 | Scatola per Arduino con coperchio e report DFAM | ✅ completata |
| M3 | CLI, server MCP, documentazione generata | 🚧 in corso (manca il server MCP) |
| M4 | Rilascio | ⏳ da fare |

Non ancora disponibili: testo e font (`text`, `text2d`, `text_cut`), import di mesh (`mesh`), anteprima PNG, `forma calibrate`, server MCP.

## Contribuire

Il progetto è sviluppato con il contributo di agenti LLM e di persone. Prima di aprire una pull request esegui gli stessi controlli della CI:

```console
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check
```

Una modifica che aggiunge un diagnostico deve registrarlo nel catalogo di `forma-diag` con le traduzioni `it` e `en`.

## Licenza

Da definire. Il kernel Manifold incluso è distribuito con la propria licenza: vedi [`crates/forma-kernel-manifold/NOTICE`](crates/forma-kernel-manifold/NOTICE).