# Architettura To-Be (verso la 2.0)

Modello dell'architettura di arrivo, ricavato dalla [Roadmap](../../Roadmap.md), dalle specifiche M0–M6 e dal [registro delle decisioni](decisioni.md). Descrive **ciò che è pianificato**, non ciò che esiste: lo stato attuale è in [architecture.md](../architecture.md). Ogni elemento rimanda al traguardo e alla decisione che lo motivano; ciò che non ha ancora una decisione è marcato *proposta*.

Ultimo aggiornamento: 16 dicembre 2026.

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
| Esportazione | Fino a 32 bordi aperti esportati con avviso `FRM-W9900` | Il cancello controlla la mesh finale (BR-06); scrittura in cartella temporanea e rinomina; build atomica su più parti | M1 | D-03, D-04, D-05, D-07 |
| Sintassi | Prefissa e a catena; unità sempre esplicite | Catena canonica, `+` per le unioni, unità implicite per file, rampe `[a, b]`, `repeat`, `soft`, `sym` | M2 | D-18, D-19, D-29, D-31 |
| Migrazione | Assente | `sloth fmt --migrate [--check]`; converte solo se l'hash della geometria resta identico | M2 | D-01, D-40 |
| Tipi | `Solid` e `Field` distinti, conversioni a mano | Nessun tipo `Shape`; conversione implicita `Field`→`Solid` | M2 | D-20 |
| Registro builtin | 244, molti alias | ≤ 184 visibili; ogni nuova primitiva ne elimina una o rende almeno 5× | M2 | D-21 |
| Contesto LLM | `prompt.txt` di 83 KB scritto a mano, con la guida copiata dentro | Language Card ≤ 3.000 token generata da grammatica e registro (`sloth docs --card`) | M2, M4 | D-24 |
| Meshing campi | Griglia densa, limite 8 milioni di celle | Meshing adattivo; la griglia resta come `--mesher grid` | M3 | D-16 |
| Forme | Primitive e tabelle di punti nel progetto utente | `body`, `sil`, `along` nel nucleo; convenzione angolare θ | M3 | D-23, D-34, D-35 |
| Strumenti | `check`, `build`, `estimate`, `preview`, `docs` | Aggiunti `inspect`, `compare`, `trace`, `fit` (deterministico), `schema`, `sloth serve` | M4 | D-27, D-37 |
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
- Il cancello di chiusura non esiste ancora: oggi la classificazione dei bordi aperti sta in `sloth-core`. La sua collocazione in un crate separato è una scelta di implementazione ancora da fare.
