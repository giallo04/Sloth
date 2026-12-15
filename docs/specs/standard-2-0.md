# M6. Standard 2.0

| | |
|---|---|
| **Status** | Ready for build (US-01, US-02, US-06); le altre storie partono dopo M2 |
| **Owner** | Manutentore del progetto (D-06) |
| **Platforms** | Desktop (Linux, Windows, macOS) ed editor di testo (language server) |
| **Milestone** | M6 della [Roadmap](../../Roadmap.md) |
| **Last updated** | 15 dicembre 2026 |

Stato di partenza in [baseline.md](baseline.md). La 2.0 può rompere la compatibilità (D-01).

## 1. Feature Summary
Chi adotta Sloth in un'azienda può fidarsi che il linguaggio abbia una specifica scritta, una suite che dice se un'implementazione la rispetta, regole chiare su cosa cambia tra le versioni e release verificabili.

## 2. Feature Story
- **Problem today** — Il comportamento è definito solo dall'unica implementazione. Non ci sono specifica formale, suite di conformità, language server, firma delle release né un processo di proposta. I codici diagnostici portano ancora il prefisso del vecchio nome (`FRM-`, 106 codici).
- **What changes** — Una specifica con grammatica, tipi e semantica; una suite di conformità indipendente dal motore; versionamento e deprecazione dichiarati; strumenti per l'editor; release firmate.
- **Success measures** — Uno strumento o un'implementazione di terzi supera la suite usando solo la specifica; le release hanno firma, SBOM e binari per tre piattaforme; ogni cambiamento del linguaggio passa da una RFC.

## 3. Personas

| Persona | Description | Main platform |
|---|---|---|
| Adottante aziendale | Valuta Sloth e ne ha bisogno stabile e verificabile | Desktop |
| Implementatore terzo | Scrive uno strumento o un compilatore compatibile | Desktop |
| Maker | Usa l'editor con completamento ed errori in linea | Desktop |
| Contributore | Propone modifiche al linguaggio | Desktop |

## 4. Scope

**In scope**
- Specifica del linguaggio e suite di conformità (D-12).
- Politica di versionamento, deprecazione e compatibilità; supporto 1.x (D-08).
- Language server ed estensione per un editor di riferimento.
- Documentazione principale in inglese, traduzione italiana separata (D-15).
- Release firmate, SBOM, binari su tre piattaforme, budget di prestazioni in CI.
- Governance e processo RFC.
- Rinomina dei codici diagnostici (D-14) e verifica del marchio (D-11).

**Out of scope**

| Item | Covered by / reason |
|---|---|
| Nuove funzioni del linguaggio | M2, M3, M4 e RFC successive |
| Marketplace di moduli o gestore di pacchetti | Non pianificato: RFC dopo la 2.0 |
| Un secondo motore geometrico | D-10: possibile grazie alla suite, non pianificato |

## 5. User Stories & Acceptance Criteria

### US-01 — Come implementatore terzo, leggo una specifica completa
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | `docs/spec/` | la leggo | contiene grammatica (EBNF), sistema di tipi e dimensioni, semantica di valutazione e dei builtin, formato del report e dei diagnostici |
| AC-02 | Something goes wrong | un builtin documentato in `reference.md` ma assente dalla specifica | la CI gira | il controllo di copertura fallisce con il nome |
| AC-03 | Happy path | la grammatica EBNF | la confronto con il parser | un test genera programmi dalla grammatica e il parser li accetta; programmi mutati non validi vengono rifiutati |

### US-02 — Come implementatore terzo, verifico la mia implementazione con una suite
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | `conformance/` con almeno 500 casi (sintassi, tipi, errori, valori numerici, geometria con tolleranza) | la eseguo contro `sloth` | 100% dei casi passa |
| AC-02 | Happy path | un'altra implementazione | eseguo la suite con `--impl <comando>` | ottengo elenco dei casi falliti con riferimento alla sezione della specifica |
| AC-03 | Something goes wrong | un caso che dipende dal motore Manifold e non dalla specifica | lo scrivo | il lint della suite lo rifiuta: la geometria si confronta con tolleranza (Chamfer), non per hash di mesh |
| AC-04 | Happy path | la suite | la guardo | ha licenza Apache-2.0 (D-12) e un file `LICENSE` proprio |

### US-03 — Come adottante, so cosa cambia tra le versioni
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | la politica di versionamento | la leggo | definisce versione del linguaggio e del compilatore, cosa rompe la compatibilità, il periodo di deprecazione (almeno una versione minore con avviso) e il supporto 1.x per 12 mesi (D-08) |
| AC-02 | Something goes wrong | un cambiamento incompatibile senza voce nella guida di migrazione | la CI gira | il controllo della guida fallisce |
| AC-03 | Happy path | un file `sloth 1.2;` | lo compilo con la 2.x | compila con un avviso di deprecazione e la proposta di `sloth fmt --migrate` ([Linguaggio conciso](linguaggio-conciso.md), US-06) |

### US-04 — Come maker, l'editor mi aiuta mentre scrivo
- **Priority:** Should

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | `sloth-lsp` e l'estensione per VS Code | apro un file `.sloth` | errori in linea entro 300 ms su file da 1.000 righe, completamento dei builtin con documentazione, vai-alla-definizione, formattazione |
| AC-02 | Something goes wrong | un file con errore di sintassi | scrivo | il server non si blocca e segnala l'errore nella riga giusta |
| AC-03 | Happy path | qualunque editor che parla LSP | lo configuro | funziona senza l'estensione dedicata |

### US-05 — Come maker, leggo la documentazione nella mia lingua
- **Priority:** Should

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | `docs/` | la apro | la versione principale è in inglese (D-15) |
| AC-02 | Happy path | `docs/it/` | la apro | traduzione italiana con intestazione che indica il commit della versione inglese tradotta |
| AC-03 | Something goes wrong | una traduzione indietro di più di una versione minore | la CI gira | avviso visibile nella pagina e nel riepilogo della CI |

### US-06 — Come adottante, le release sono verificabili
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | un tag `v2.x.y` | la pipeline di rilascio gira | pubblica binari firmati per Linux, Windows e macOS (x86_64 e arm64), checksum e SBOM (CycloneDX) |
| AC-02 | Something goes wrong | una dipendenza con avviso di sicurezza o licenza non consentita | la pipeline gira | il rilascio si ferma (già coperto da `cargo deny`) |
| AC-03 | Happy path | il budget di prestazioni (`bench/budget.toml`) | la CI gira | fallisce se il tempo o la memoria su un caso peggiora oltre il 10% rispetto alla release precedente |
| AC-04 | Happy path | la verifica della firma | la eseguo con la chiave pubblicata | passa per ogni artefatto |

### US-07 — Come contributore, propongo una modifica con una RFC
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | `rfcs/0000-template.md` | apro una RFC | segue il modello: problema, proposta, alternative, compatibilità, migrazione, test di conformità |
| AC-02 | Something goes wrong | una RFC che cambia il linguaggio senza test di conformità | chiedo l'unione | la revisione la respinge (lista di controllo obbligatoria) |
| AC-03 | Happy path | `GOVERNANCE.md` | lo leggo | definisce ruoli, tempi di decisione, come si risolve un disaccordo e come si aggiunge un manutentore |

### US-08 — Come adottante, i codici di errore portano il nome giusto
- **Priority:** Should

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | un errore nella 2.0 | lo leggo | il codice ha prefisso `SLO-` (D-14) |
| AC-02 | Happy path | `--diag-compat 1` | compilo | i codici escono con il prefisso `FRM-` per un ciclo di rilascio |
| AC-03 | Something goes wrong | un codice presente nei documenti ma non nel registro | la CI gira | il controllo fallisce |

### US-09 — Come manutentore, il nome è libero da conflitti
- **Priority:** Should

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | una ricerca di anteriorità sul nome "Sloth" e sul logo | la completo (con un parere legale) | l'esito è registrato in `docs/specs/decisioni.md` |
| AC-02 | Something goes wrong | un conflitto trovato | lo registro | si apre una rinomina pianificata prima della 2.0 (D-11) |

## 6. User Journey & Screens

### 6.1 Journey
Leggo la specifica → eseguo la suite contro il mio strumento → vedo i casi falliti con il riferimento alla sezione → correggo → ripeto fino al 100%.

### 6.2 Screens
N/A — nessuna schermata di prodotto; l'estensione per l'editor usa l'interfaccia dell'editor.

### 6.3 Web & Mobile Delivery
N/A — funzionalità a piattaforma singola (desktop).

## 7. Business Rules

| ID | Rule | Applies to (stories) | Platform | Source decision |
|---|---|---|---|---|
| BR-01 | La suite di conformità non dipende dal motore geometrico: confronta con tolleranza | US-02 | Desktop | D-10 |
| BR-02 | Ogni cambiamento del linguaggio ha una RFC, un test di conformità e una voce nella guida di migrazione | US-03, US-07 | Desktop | D-06 |
| BR-03 | Una funzione deprecata resta per almeno una versione minore con avviso | US-03 | Desktop | D-01 |
| BR-04 | `1.x` riceve solo correzioni di sicurezza e di errori per 12 mesi dopo la 2.0 | US-03 | Desktop | D-08 |
| BR-05 | Specifica e suite: `Apache-2.0`; implementazione: `AGPL-3.0-only` o commerciale | US-01, US-02 | Desktop | D-12 |
| BR-06 | Le release si firmano da una pipeline automatica, mai da una macchina personale | US-06 | Desktop | — |

## 8. Information Captured

| Field | Description | Personal or sensitive? |
|---|---|---|
| Chiave di firma delle release | Segreto del progetto | Yes |
| Contatti del manutentore in `GOVERNANCE.md` e `SECURITY.md` | Indirizzi pubblici di contatto | Yes |

La chiave privata sta nei segreti della piattaforma di CI, mai nel repository.

## 9. Messages & Errors

| ID | Trigger (story) | Message the user sees | Where (web) | Where (mobile) |
|---|---|---|---|---|
| MSG-01 | US-03 AC-03 | `sloth 1.2;` è deprecato. Esegui `sloth fmt --migrate` per passare a `sloth 2.0;`. | Terminale e editor | N/A — nessuna versione mobile |
| MSG-02 | US-05 AC-03 | Questa traduzione è indietro di {n} versioni rispetto all'inglese. | Pagina della documentazione | N/A — nessuna versione mobile |
| MSG-03 | US-02 AC-02 | Caso {id} fallito (specifica §{sezione}): atteso {a}, ottenuto {b}. | Terminale | N/A — nessuna versione mobile |

## 10. Notifications
N/A — le notifiche di sicurezza seguono `SECURITY.md`.

## 11. Who Can Do What
N/A — nessun account: i ruoli del progetto (manutentore, contributore) sono definiti in `GOVERNANCE.md`.

## 12. Dependencies & Assumptions
- **Depends on** — M2 (sintassi 2.0 definitiva), M1 (comportamento di chiusura nella specifica), M0 (CI su tre sistemi), M4 (grammatica generata).
- **Assumptions** — un revisore indipendente può leggere la specifica e costruire uno strumento minimo; l'archivio di firma è disponibile gratuitamente sulla piattaforma di CI.

## 13. Open Questions

| # | Question | Owner | Blocks | Due |
|---|---|---|---|---|
| Q1 | Parere legale sul marchio e sul logo (D-11) | Manutentore | US-09 | prima della 2.0 |
| Q2 | Il formato di firma (Sigstore o chiave dedicata) | Manutentore | US-06 AC-01 | prima della prima release 2.x |

Nessuna questione blocca la costruzione delle storie "Must" (US-01, US-02, US-03, US-06 fino alla scelta di Q2, US-07).

## 14. Definition of Ready & Done

**Ready for build**
- [x] Every story has acceptance criteria, including a "something goes wrong" case
- [x] Every screen has a design link, or is logged as an open question (N/A)
- [x] Business rules, messages, and notifications are written out (or `N/A — reason`)
- [x] Who-can-do-what is confirmed against the access model (N/A)
- [x] Personal/sensitive information is flagged in §8
- [x] No open question blocks a Must story
- [x] Platform tagging and §6.3 complete (N/A)
- [ ] Reviewed with il manutentore

**Done**
- [ ] Behaviour matches every acceptance criterion
- [ ] User-facing wording matches §9
- [ ] Personal information is only visible to the right people
- [ ] **Exit criterion:** un'implementazione o uno strumento di terzi supera la suite di conformità usando solo la specifica; release 2.0 firmata con SBOM per tre piattaforme; politica di versionamento e RFC in vigore.
