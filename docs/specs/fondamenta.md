# M0. Fondamenta: CI affidabile, documentazione allineata, CLI coerente

| | |
|---|---|
| **Status** | Ready for build |
| **Owner** | Manutentore del progetto (D-06) |
| **Platforms** | Singola: desktop (Linux, Windows, macOS) |
| **Milestone** | M0 della [Roadmap](../../Roadmap.md) |
| **Last updated** | 16 dicembre 2026 |

Stato di partenza in [baseline.md](baseline.md), decisioni in [decisioni.md](decisioni.md).

## 1. Feature Summary
Chi contribuisce o usa Sloth può fidarsi che la pipeline verde significhi "funziona su tutti i sistemi", che la documentazione descriva il programma reale e che la riga di comando abbia una sola definizione dei suoi comandi.

## 2. Feature Story
- **Problem today** — La CI era rossa (formattazione, licenze, dipendenza ritirata; corretti nel ramo di pulizia). La matrice dichiara macOS ma non lo esegue. Il job `manifold` ripete i test. Il README descriveva un sottocomando inesistente. Parsing e aiuto della CLI vivono in due posti.
- **What changes** — La CI copre tre sistemi operativi e rileva da sola la divergenza tra documentazione, aiuto e codice.
- **Success measures** — 20 esecuzioni consecutive verdi su Linux, Windows e macOS; 0 differenze tra `docs/reference.md` generato e committato; 0 esempi nei documenti che non compilano.

## 3. Personas

| Persona | Description | Main platform |
|---|---|---|
| Contributore | Modifica il codice e apre richieste di modifica | Desktop |
| Maker | Usa i binari e legge la documentazione | Desktop |
| Manutentore | Approva e rilascia | Desktop |

## 4. Scope

**In scope**
- Pipeline verde e riproducibile su tre sistemi, branch `main` protetto.
- Aiuto e parsing della CLI da un'unica definizione; sottocomando `sloth serve`.
- Controlli automatici di allineamento tra documenti, esempi e codice.
- Baseline di resa: banchi B-01…B-13 e token BPE.

**Out of scope**

| Item | Covered by / reason |
|---|---|
| Rinomina dei codici `FRM-` | [Standard 2.0](standard-2-0.md) (D-14) |
| Language server | [Standard 2.0](standard-2-0.md) |
| Nuovi comandi di analisi | [Strumenti per persone e agenti](strumenti-ispezione-agenti.md) |

## 5. User Stories & Acceptance Criteria

### US-01 — Come contributore, una pipeline verde significa che funziona ovunque
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | una modifica corretta | apro la richiesta | `fmt`, `clippy -D warnings`, test, release, doc e `deny` passano su Linux, Windows e macOS |
| AC-02 | Something goes wrong | una modifica che cambia l'output su un solo sistema | la CI gira | il job fallisce indicando il sistema e l'hash dell'artefatto diverso |
| AC-03 | Happy path | il branch `main` | provo a fare push diretto | è rifiutato: servono la richiesta di modifica e i controlli verdi |

### US-02 — Come manutentore, non pago per controlli duplicati
- **Priority:** Should

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | il job `manifold` ridondante | lo sostituisco | resta solo il controllo che compila e costruisce `control_box_kit.sloth` con `--kernel manifold` |
| AC-02 | Something goes wrong | una feature futura non attiva di default | la CI gira | un job a matrice di feature la copre |

### US-03 — Come maker, `sloth serve` avvia lo studio
- **Priority:** Should

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | `sloth-serve` installato accanto a `sloth` | eseguo `sloth serve file.sloth` | lo studio parte con gli stessi argomenti di `sloth-serve` |
| AC-02 | Something goes wrong | `sloth-serve` non trovato | eseguo `sloth serve` | leggo dove l'ho cercato e come installarlo, codice di uscita 127 |

### US-04 — Come contributore, aiuto e parsing hanno una sola definizione
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | la definizione dei comandi | cambio un'opzione | `--help`, `docs/cli.md` e il parsing cambiano insieme, generati |
| AC-02 | Something goes wrong | un'opzione presente nel parsing ma non nella definizione | la CI gira | il test `m62_help` fallisce |

### US-05 — Come maker, la documentazione compila
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | i blocchi ```` ```sloth ```` dei documenti | la CI gira | ognuno passa `sloth check`, o è marcato `ignore` con il motivo |
| AC-02 | Something goes wrong | `docs/reference.md` non rigenerato dopo una modifica ai builtin | la CI gira | il controllo fallisce e indica `python3 scripts/gen_language_ref.py` |
| AC-03 | Something goes wrong | un link relativo rotto | la CI gira | il controllo dei link fallisce con il file e la riga |

### US-06 — Come maker, il diagramma dei crate è completo
- **Priority:** Could

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | i 18 crate del workspace | apro `docs/img/crates.svg` | compare anche `sloth-serve`, in versione chiara e scura |
| AC-02 | Something goes wrong | un nuovo crate non nel diagramma | la CI gira | il controllo `scripts/check_readme_assets.ps1` fallisce |

### US-07 — Come manutentore, la baseline è riproducibile
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | `scripts/measure_baseline.py` | lo eseguo in CI | produce `baseline.json` come artefatto e fallisce se una metrica peggiora oltre la soglia del traguardo corrente |
| AC-02 | Something goes wrong | un esempio che non compila | lo script gira | esce con codice diverso da 0 e nomina il file |

### US-08 — Come manutentore, misuro la resa prima di cambiare il linguaggio
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | i banchi B-01…B-13 come file (i mancanti si scrivono o si recuperano dalla storia git, compreso il vecchio sopracciglio) | eseguo `measure_baseline.py` | riporta token lessicali e BPE per banco, con un tokenizer versionato nel repository (D-22) |
| AC-02 | Happy path | i risultati | apro `baseline.md` | ogni banco ha la sua baseline 1.x |
| AC-03 | Something goes wrong | un banco senza file o che non compila | lo script gira | esce con codice diverso da 0 e lo nomina |

## 6. User Journey & Screens
N/A — nessuna schermata; il percorso è: aprire una richiesta di modifica → leggere i controlli → correggere.

### 6.3 Web & Mobile Delivery
N/A — funzionalità a piattaforma singola.

## 7. Business Rules

| ID | Rule | Applies to (stories) | Platform | Source decision |
|---|---|---|---|---|
| BR-01 | Un controllo che fallisce non si disattiva per far passare la CI: si corregge o si registra come eccezione in `docs/specs/decisioni.md` | US-01 | Desktop | D-06 |
| BR-02 | La versione del compilatore Rust è unica: `rust-toolchain.toml` e CI la leggono dalla stessa fonte | US-01 | Desktop | — |
| BR-03 | Gli artefatti di compilazione sono confrontati con l'hash BLAKE3 tra i sistemi | US-01 | Desktop | — |
| BR-04 | `sloth serve` non aggiunge dipendenze al binario `sloth`: avvia `sloth-serve` come processo | US-03 | Desktop | — |

## 8. Information Captured
N/A — nessun dato personale raccolto; i log della CI restano sul servizio ospitante.

## 9. Messages & Errors

| ID | Trigger (story) | Message the user sees | Where (web) | Where (mobile) |
|---|---|---|---|---|
| MSG-01 | US-03 AC-02 | `sloth-serve` non trovato (cercato in {cartelle}). Compila con `cargo build --release -p sloth-serve`. | Terminale | N/A — nessuna versione mobile |
| MSG-02 | US-05 AC-02 | `docs/reference.md` non è aggiornato: esegui `python3 scripts/gen_language_ref.py`. | Log della CI | N/A — nessuna versione mobile |

## 10. Notifications
N/A — le notifiche di fallimento sono quelle della piattaforma di CI.

## 11. Who Can Do What
N/A — i permessi di `main` sono quelli del repository: solo il manutentore approva e unisce.

## 12. Dependencies & Assumptions
- **Depends on** — runner macOS gratuiti o a pagamento sulla piattaforma di CI; `pwsh` per lo script degli asset.
- **Assumptions** — il costo dei minuti di CI su macOS è accettabile; se non lo è, si esegue macOS solo su `main` e nelle release (da registrare come decisione).

## 13. Open Questions

| # | Question | Owner | Blocks | Due |
|---|---|---|---|---|
| Q1 | Il costo di macOS in CI è accettabile su ogni richiesta di modifica o solo su `main`? | Manutentore | US-01 AC-01 (macOS) | — |

Non blocca storie "Must": finché è aperta, macOS gira su `main` e nelle release.

## 14. Definition of Ready & Done

**Ready for build**
- [x] Every story has acceptance criteria, including a "something goes wrong" case
- [x] Every screen has a design link, or is logged as an open question (N/A)
- [x] Business rules, messages, and notifications are written out (or `N/A — reason`)
- [x] Who-can-do-what is confirmed against the access model (N/A)
- [x] Personal/sensitive information is flagged in §8 (N/A)
- [x] No open question blocks a Must story
- [x] Platform tagging and §6.3 complete (N/A, single platform)
- [ ] Reviewed with il manutentore

**Done**
- [ ] Behaviour matches every acceptance criterion
- [ ] User-facing wording matches §9
- [ ] **Exit criterion:** 20 esecuzioni consecutive della pipeline verdi su Linux, Windows e macOS; `main` protetto; 0 differenze tra documentazione, aiuto e codice; baseline di resa pubblicata in `baseline.md`.
