# Architettura To-Be (verso la 2.0)

Modello dell'architettura di arrivo, ricavato dalla [Roadmap](../../Roadmap.md), dalle specifiche M0–M6 e dal [registro delle decisioni](decisioni.md). Descrive **ciò che è pianificato**, non ciò che esiste: lo stato attuale è in [architecture.md](../architecture.md). Ogni elemento rimanda al traguardo e alla decisione che lo motivano; ciò che non ha ancora una decisione è marcato *proposta*.

Ultimo aggiornamento: 18 dicembre 2026 (colonna As-Is riallineata al codice; aggiunto il §7).

## 1. Requisiti che guidano il modello

| Tipo | Requisito | Fonte |
|---|---|---|
| Funzionale | Sintassi 2.0 almeno 40% più concisa (mediana di ogni dominio) a geometria identica | M2, D-22 |
| Funzionale | Solo mesh chiuse in uscita; un file difettoso solo con `--allow-open-mesh` | M1, D-03, D-05, D-07 |
| Funzionale | Dettaglio fine (testa a 0,2 mm) senza griglia densa | M3, D-16 |
| Funzionale | Ciclo chiuso: misurare la distanza dal riferimento, non intuirla | M4, D-26, D-27 |
| Non funzionale | Stessi byte a parità di sorgente su Linux, macOS e Windows | Principio 3, D-33 |
| Non funzionale | Superficie del linguaggio ≤ 184 builtin visibili (obiettivo 160) | D-21 |
| Non funzionale | Language Card ≤ 3.000 token, generata e compilata in CI | D-24 |
| Vincolo | La 2.0 può rompere la 1.x, con migrazione automatica; la 1.x riceve correzioni per 12 mesi | D-01, D-08 |
| Vincolo | Implementazione AGPL-3.0-only o commerciale; specifica e conformità Apache-2.0; niente codice da `sculta` | D-12, D-13 |

## 2. Disegno ad alto livello

```
 sorgente 2.0 (.sloth)                         riferimento (immagine, mesh)
        │                                                │
        ▼                                                ▼
┌─ Front end ───────────────────────────┐        ┌─ Strumenti (M4) ─────────┐
│ syntax → resolve → typeck             │        │ inspect · compare · trace │
│  + migrazione 1.x→2.0 (fmt --migrate) │        │ fit (seme e budget)       │
│  + unità implicite (D-18)             │        └──────────┬────────────────┘
│  + std/*.sloth incorporati (D-38)     │                   │
└───────────────┬───────────────────────┘                   │
                ▼                                           │
┌─ Evaluate ─────────────┐   ┌─ Kernel ──────────────────┐  │
│ eval → IR (BLAKE3)     │──►│ mesher adattivo (D-16)    │◄─┘
│ nucleo: body, sil,     │   │ Manifold WASM (D-10)      │
│ along, repeat, soft    │   │ griglia: --mesher grid    │
└────────────────────────┘   └──────────┬────────────────┘
                                        ▼
                      ┌─ Cancello mesh chiusa (M1) ─┐
                      │ bordi liberi, non-manifold, │
                      │ auto-intersezioni, degeneri,│
                      │ orientamento (D-05)         │
                      └──────────┬──────────────────┘
                                 ▼
                 Analysis (DFAM) → Export atomico (BR-05)
                                 ▼
                 STL · 3MF · OBJ · PLY · GLB · PNG · report.json

Superfici di accesso: sloth (CLI, con `sloth serve`) · sloth-serve · sloth-mcp · sloth-lsp (proposta, M6)
```

## 3. Componenti: da As-Is a To-Be

| Area | As-Is (misurato nella repo) | To-Be | Traguardo | Decisioni |
|---|---|---|---|---|
| Esportazione | Il cancello di `sloth-core::gate` blocca ogni difetto (nessuna soglia: `SLO-E9901`…`SLO-E9906`) e, se una parte è bloccata, nessuna parte produce file; `--allow-open-mesh` esporta con `SLO-W9900`; scrittura atomica multi-parte su cartella temporanea ancora da completare | Il cancello controlla la mesh finale (BR-06); scrittura in cartella temporanea e rinomina; build atomica su più parti | M1 | D-03, D-04, D-05, D-07 |
| Sintassi | **Parziale.** Le riscritture di `sloth 2.0;` (`.at`, `.color`, `#colore`, `rows`, `sym`, `soft`/`hard`, `.hole`, `.shell`, `.on`, `.engrave`, rampe, `for` indicizzato) e le unità implicite sono implementate; prefissa e a catena restano valide | Catena canonica, `+` per le unioni, unità implicite per file, rampe `[a, b]`, `repeat`, `soft`, `sym` | M2 | D-18, D-19, D-29, D-31 |
| Migrazione | `sloth fmt --migrate` esiste (`sloth-core::migrate`, `migrate_sugar`); `--check` non verificato | `sloth fmt --migrate [--check]`; converte solo se l'hash della geometria resta identico | M2 | D-01, D-40 |
| Tipi | `Solid` e `Field` distinti, conversioni a mano | Nessun tipo `Shape`; conversione implicita `Field`→`Solid` | M2 | D-20 |
| Registro builtin | 245 (244 + `hole_at`, D-46), molti alias; conteggio da ridefinire (D-59) | ≤ 184 visibili; ogni nuova primitiva ne elimina una o rende almeno 5× | M2 | D-21 |
| Contesto LLM | `prompt.txt` ancora a mano (guida copiata dentro); `sloth docs --card` e `--grammar gbnf` esistono | Language Card ≤ 3.000 token generata da grammatica e registro (`sloth docs --card`) | M2, M4 | D-24 |
| Meshing campi | Griglia densa, limite 8 milioni di celle | Meshing adattivo; la griglia resta come `--mesher grid` | M3 | D-16 |
| Forme | Primitive e tabelle di punti nel progetto utente | `body`, `sil`, `along` nel nucleo; convenzione angolare θ | M3 | D-23, D-34, D-35 |
| Strumenti | `check`, `build`, `estimate`, `preview`, `docs`, `inspect`, `tokens`, `serve`, `schema` | Mancano `compare`, `trace`, `fit` (deterministico) e `check --expand` | M4 | D-27, D-37 |
| Kit | Nessuno | `std/*.sloth` incorporati: `std::anatomy`, `std::mech`, `std::character`; vietati nomi doppi con i builtin | M5 | D-23, D-38 |
| Diagnostica | Prefisso `FRM-` | Prefisso `SLO-`; i vecchi codici sono alias per un ciclo | M0, M6 | D-14 |
| CI | Linux, macOS, Windows; `docs-consistency` | Esecuzioni verdi consecutive; confronto degli hash tra sistemi; rigenerazione di `reference.md` | M0 | D-33 |
| Standard | Il comportamento coincide con l'implementazione | Specifica e suite di conformità indipendenti dal motore; release firmate (Sigstore, SBOM) | M6 | D-10, D-12, D-39 |

## 4. Flussi chiave

1. **Scrittura da parte di un LLM:** Language Card (≤ 3.000 token) → sorgente 2.0 → `sloth check` (con `--expand` per vedere la forma lunga) → `sloth build`. Gli errori portano la correzione già scritta.
2. **Ciclo chiuso:** riferimento → `trace`/`compare` → distanza misurata in mm → `fit` con seme e budget dichiarati → nuovo sorgente.
3. **Esportazione:** mesh finale → cancello → solo se tutte le parti passano si scrive; altrimenti nessun file e il difetto è indicato con parte e zona.
4. **Migrazione:** file 1.x → `fmt --migrate` → confronto dell'`ir_hash`; il file cambia solo se l'hash non cambia.

## 5. Compromessi e cosa rivedere

| Scelta | Vantaggio | Costo | Da rivedere quando |
|---|---|---|---|
| Blocco assoluto sulle mesh difettose (D-03) | Garanzia semplice | Più errori visibili agli utenti | I falsi positivi del cancello superano una soglia da fissare in M1 (*proposta*) |
| Forme brevi dopo una RFC ciascuna | Resa misurata, niente gonfiaggio | Rilascio più lento | Il minatore trova idiomi sopra soglia senza RFC (D-28) |
| Kit scritti in Sloth (D-38) | Corpus di esempi e nessun codice nativo da mantenere | Tempo di compilazione dei kit | I kit superano il budget di tempo della Language Card |
| Manifold WASM come riferimento (D-10) | Determinismo cross-OS | Costo di wasmtime (prima build lunga) | Un secondo motore supera la suite di conformità |
| Meshing adattivo accanto alla griglia | Dettaglio fine nei limiti di memoria | Due percorsi da tenere coerenti | La griglia non serve più a riprodurre i risultati 1.x |

## 6. Ipotesi e punti non decisi

- `sloth-lsp` compare nelle specifiche M6 ma non ha una decisione: *proposta*.
- Le soglie di tempo e memoria del meshing adattivo (testa a 0,2 mm in 60 s e 2 GB) sono obiettivi di M3, non misure.
- Il cancello di chiusura è il modulo `sloth-core::gate`, che usa `sloth-analysis::closure` sulla mesh finale; la soglia di 32 bordi (D-03) non esiste più. Resta una scelta di implementazione se spostarlo in un crate separato.

## 7. Revisione architetturale del 18 dicembre 2026

Fatta leggendo il codice (non compilato né eseguito in questa sessione: i numeri di riga sono quelli del commit `9df09fa`). Ogni punto dice cosa si è osservato, perché conta e cosa si propone. Le proposte sono registrate come D-57…D-60 e **non sono implementate**.

| # | Osservazione (verificata) | Rischio | Proposta |
|---|---|---|---|
| 1 | *(risolto, D-57)* `check_source` e `build_source` ripetevano la stessa sequenza di sei passi front end; ora c'è `frontend()`. | Una modifica a un passo, per esempio una nuova riscrittura, può arrivare a `build` e non a `check` (o viceversa). | D-57: fatto, test `d57_frontend`. |
| 2 | *(risolto, D-57)* Le riscritture dell'AST (`sugar.rs`, 636 righe; `units.rs`, 1.577) stavano in `sloth-typeck` ma giravano prima di `sloth-resolve`; ora sono in `sloth-lower`; `migrate_sugar.rs` e `features.rs` (eval) toccano le stesse forme. | Il nome del crate dice "controllo dei tipi", il comportamento è "abbassamento della sintassi"; l'ordine `sugar` → unità è implicito. | D-57: fatto; l'ordine è `sloth_lower::PASSES`. |
| 3 | *(eseguita in M1)* Il cancello in `sloth-core::gate` applica D-03 e D-05 senza soglie; `MAX_WARN_BOUNDARY_EDGES` è stata rimossa. | D-03 e D-05 sono decisioni, ma il codice applica ancora la vecchia regola. | M1: portare la soglia a 0 (D-03) con i test `m1_us<NN>_ac<NN>`. |
| 4 | `Cargo.toml` dichiara `rust-version = "1.85"`, `rust-toolchain.toml` fissa 1.100.0. | La minima dichiarata non è verificata. | D-58. |
| 5 | `hole_at` porta i builtin a 245; `decisioni.md` e `idiomi.md` parlano ancora di 244 e di un limite di 184. Le riscritture lasciano visibili i nomi lunghi (D-19). | Il limite di D-21 non è più controllabile senza una regola di conteggio. | D-59. |
| 6 | La metrica di uscita di M2 è lessicale. Misurato: −15,0% lessicale e −8,6% BPE sulla somma; B-01 −56,8% e −13,7%. | Un traguardo può risultare raggiunto con un guadagno reale molto minore per un modello. | D-60. |
| 7 | File molto grandi: `sloth-kernel/src/field.rs` 4.912 righe, `sloth-eval/src/stdlib.rs` 4.626, `sloth-builtins/src/lib.rs` 3.415, `sloth-cli/src/main.rs` 2.216 con aiuto scritto a mano. | Costi di revisione e rischio di divergenza (già osservato tra aiuto e documenti, M0). | Dopo M3: dividere per modulo `std::*`; generare l'aiuto della CLI dal registro. Nessuna decisione ancora. |

### Scelte già prese: cosa terrei e cosa rivedrei

| Scelta | Giudizio | Motivo (dai dati del repo) |
|---|---|---|
| D-19, D-44 e seguenti: sintassi corta come riscrittura prima del risolutore | Tenere | Stesso `ir_hash` della forma lunga; migrazione verificabile. Il costo è il punto 2. |
| D-10 Manifold in WASM | Tenere, con un'avvertenza | Determinismo tra sistemi; prima compilazione di circa 18 minuti su un solo core (misura delle sessioni precedenti). Un secondo motore resta fuori finché la suite di conformità non esiste (M6). |
| D-16 meshing adattivo | Tenere, è il collo di bottiglia | Il blocco è la griglia a 8 milioni di celle; `field_to_solid_adaptive` esiste ma M3 passo 1 non è fatto. |
| D-21 limite di 184 | Rivedere la regola di conteggio | Punto 5. |
| D-22/BR-05 metrica lessicale | Rivedere | Punto 6. |
| D-33 macOS in CI a ogni push | Tenere | Repository pubblico: costo nullo. |

### Cosa non è stato verificato

Compilazione, `cargo test`, `clippy`, `fmt`, misure di token e geometria dopo D-54…D-56. Il conteggio di 245 viene da `docs/reference.md` (firme per modulo: 46, 1, 4, 20, 13, 10, 111, 7, 18, 9, 6), non da `sloth builtins --json`.

### Aggiunta del 18 dicembre 2026 (eseguita)

Eseguendo `examples_gate` è emersa una regressione già presente in `9df09fa`: 12 esempi non compilavano (`FRM-E4010`, `smooth_union` su un `Solid` dopo `field.move`). Causa e correzione in D-61. Confronto prima/dopo su 72 file (esempi e ricette, `sloth build`): 60 identici per `ir_hash`, triangoli, volume e chiusura; 12 corretti; 0 peggiorati; 72 parti chiuse su 73; 1.325.421 triangoli.
