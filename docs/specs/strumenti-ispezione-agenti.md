# M4. Ciclo chiuso e strumenti per persone e agenti

| | |
|---|---|
| **Status** | Ready for build (US-01…US-07); US-08…US-12 in bozza, da rivedere |
| **Owner** | Manutentore del progetto (D-06) |
| **Platforms** | Singola: desktop (riga di comando, server per assistenti, studio locale) |
| **Milestone** | M4 della [Roadmap](../../Roadmap.md) |
| **Last updated** | 16 dicembre 2026 |

Idee ispirate a [sculta](https://github.com/wrong-nebula/sculta), licenza GPL-3.0: si prendono solo le idee, mai il codice né i testi (D-13). Stato di partenza in [baseline.md](baseline.md).

## 1. Feature Summary
Chi usa Sloth, a mano o tramite un assistente AI, può interrogare un solido ("quanti fori ha, quanto è sottile") e correggere il modello a piccoli passi, con un esito verificabile a ogni passo.

## 2. Feature Story
- **Problem today** — Un assistente vede solo l'esito di una compilazione intera: `sloth-mcp` non ha stato di sessione, `edges` e `faces` non hanno nomi stabili, e non esiste un comando che descriva un solido. Ogni correzione costa una build completa e molti token.
- **What changes** — Un comando `inspect`, selettori con nomi stabili, un grafo dei contatti tra parti, sessioni transazionali con annullamento e una grammatica per la generazione vincolata.
- **Success measures** — Su un insieme pubblico di compiti, il tasso di successo di un assistente cresce e i token per compito calano rispetto alla linea di base misurata prima di iniziare.

## 3. Personas

| Persona | Description | Main platform |
|---|---|---|
| Assistente AI | Scrive e corregge modelli attraverso `sloth-mcp` | Desktop |
| Maker | Ispeziona un modello prima di stamparlo | Desktop |
| Contributore | Estende i compiti del benchmark | Desktop |

## 4. Scope

**In scope**
- `sloth inspect` (fori, piani, simmetrie, spessore minimo).
- Selettori semantici con nomi stabili.
- Grafo dei contatti (intersezione, contatto, gioco, separati).
- Sessioni transazionali nel server `sloth-mcp`.
- Grammatica per generazione vincolata, generata dal parser.
- Ciclo chiuso con le immagini di riferimento: `ref`, `trace`, `compare`, `fit`.
- Selezione nello studio, modifiche locali (`patch`), `sloth compress`.
- Benchmark pubblico e riproducibile.
- Studio di fattibilità WASM / npm.

**Out of scope**

| Item | Covered by / reason |
|---|---|
| Modalità rigorosa e blocco dell'esportazione | [Mesh chiuse](mesh-chiuse.md) |
| Import glTF, export STEP, disegni SVG | Da valutare dopo M3 con una RFC; non pianificati qui |
| Language Card e costo in token (E1, E2), minatore (E6) | [Sintassi 2.0](linguaggio-conciso.md) |
| Addestramento o ottimizzazione di modelli linguistici | Fuori portata del progetto |

## 5. User Stories & Acceptance Criteria

### US-01 — Come assistente AI, descrivo un solido senza compilarlo tutto
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | una parte compilata | eseguo `sloth inspect file.sloth --part A --format json` | ricevo ingombro, volume, componenti, fori (posizione, diametro, profondità), piani principali, simmetrie rilevate, spessore minimo con posizione |
| AC-02 | Something goes wrong | una parte inesistente | eseguo `inspect` | errore con l'elenco delle parti disponibili |
| AC-03 | Something goes wrong | un modello che non compila | eseguo `inspect` | gli errori di compilazione, nello stesso formato di `check` |
| AC-04 | Happy path | lo stesso file due volte | eseguo `inspect` | output identico byte per byte (determinismo) |

### US-02 — Come assistente AI, scelgo bordi e facce per nome
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | `edges: top & outer` su una scatola (selettori di M2) | lo compilo | seleziona il bordo esterno superiore, anche dopo aver cambiato le dimensioni |
| AC-02 | Something goes wrong | un nome che non esiste per quel solido | lo compilo | errore con i nomi validi |
| AC-03 | Something goes wrong | un nome che dopo una modifica seleziona un insieme diverso o vuoto | lo compilo | avviso `SLO-W0xxx` con conteggio prima e dopo |

### US-03 — Come maker, vedo come si toccano le parti di un assemblaggio
- **Priority:** Should

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | due parti | eseguo `inspect --contacts` | per ogni coppia: `intersect`, `touch`, `clearance` (gioco in mm) o `separate` |
| AC-02 | Something goes wrong | una coppia con intersezione non dichiarata | eseguo `check_interferences` | errore con il volume di sovrapposizione |
| AC-03 | Happy path | un gioco dichiarato (`clearance: 0.3mm`) | misuro | segnala se il gioco reale è fuori tolleranza |

### US-04 — Come assistente AI, lavoro in una sessione e annullo gli errori
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | una sessione aperta con `session.open` | applico una modifica con `session.edit` | ricevo solo l'esito incrementale (parti cambiate, difetti nuovi) |
| AC-02 | Happy path | una modifica che peggiora l'esito | chiamo `session.undo` | torno allo stato precedente e l'esito è quello di prima |
| AC-03 | Something goes wrong | tre modifiche consecutive che falliscono | applico la quarta | il server chiede di fermarsi e consultare la persona (comportamento già presente per `check` e `build`) |
| AC-04 | Something goes wrong | due sessioni sullo stesso file | modifico da entrambe | l'ultima vince solo se la base coincide; altrimenti errore di conflitto |
| AC-05 | Happy path | una sessione inattiva per 30 minuti | provo a usarla | errore `session expired` e istruzioni per riaprirla |

### US-05 — Come assistente AI, genero codice sempre valido
- **Priority:** Should

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | `sloth docs --grammar gbnf` | lo eseguo | emette una grammatica GBNF generata dal parser |
| AC-02 | Happy path | 1.000 programmi campionati dalla grammatica | li passo a `check` | almeno il 99% non ha errori di sintassi |
| AC-03 | Something goes wrong | la grammatica divergente dal parser dopo una modifica | la CI gira | il test di allineamento fallisce |

### US-06 — Come contributore, misuro quanto gli strumenti aiutano
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | un insieme di almeno 30 compiti (descrizione, vincoli misurabili sul solido) | eseguo `scripts/bench_agents.py` con un modello fissato | ottengo tasso di successo, token e tempo per compito |
| AC-02 | Something goes wrong | un compito con un vincolo non verificabile | lo aggiungo | il lint del benchmark lo rifiuta |
| AC-03 | Happy path | due esecuzioni con stesso modello e seme | le confronto | la variabilità è dichiarata (intervallo di confidenza) |

### US-07 — Come manutentore, so se vale la pena distribuire in WASM / npm
- **Priority:** Could

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | `sloth-core` con il motore Manifold | provo la compilazione in `wasm32` | documento dimensione, prestazioni (rispetto al nativo) e funzioni che mancano |
| AC-02 | Something goes wrong | una dipendenza non portabile | la individuo | la nomino con una proposta di sostituzione |

### US-08 — Come maker, dichiaro le immagini di riferimento e ne estraggo le silhouette (D1, D2)
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | `ref front "foto/fronte.png" height: 220;` | apro lo studio | l'immagine è sovrapposta al modello in scala |
| AC-02 | Happy path | `sloth trace foto/fronte.png --points 12` eseguito due volte | confronto | stessi 12 punti, pronti per `sil` |
| AC-03 | Something goes wrong | un file immagine mancante | compilo | errore con il percorso cercato |

### US-09 — Come assistente AI, misuro la distanza dal riferimento (D3)
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | un modello con `ref` | eseguo `sloth compare` | ricevo IoU di silhouette, distanza dei bordi, differenza per colore, mappa di calore PNG e JSON con indicazioni locali |
| AC-02 | Something goes wrong | un modello senza `ref` | eseguo `compare` | errore che spiega come dichiararlo |

### US-10 — Come maker, correggo un punto senza riscrivere il file (D5, D6)
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | un clic sul modello nello studio | lo faccio | copio coordinate, landmark più vicino e `(θ, t)` |
| AC-02 | Happy path | `patch` su `testa.rows[90].w` | lo eseguo | cambia solo quel valore |
| AC-03 | Something goes wrong | un indirizzo inesistente | eseguo `patch` | il file non cambia e leggo gli indirizzi validi |

### US-11 — Come maker, comprimo le tabelle di punti esistenti (E3)
- **Priority:** Should

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | una tabella di punti | eseguo `sloth compress` | ottengo `body` o `along` con sezioni ed errore massimo riportati |
| AC-02 | Something goes wrong | l'errore supera la soglia | eseguo `compress` | il file non cambia |

### US-12 — Come maker, lascio che i parametri si adattino alla silhouette (D4)
- **Priority:** Could (solo se la validazione su B-03 è positiva)

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | `param w = 36 in 30..44`, seme e budget di valutazioni | eseguo `sloth fit` due volte | stesso risultato, con errore di silhouette non maggiore di quello iniziale |
| AC-02 | Something goes wrong | nessun parametro con intervallo | eseguo `fit` | errore che spiega come marcarne uno |

## 6. User Journey & Screens

### 6.1 Journey
L'assistente apre una sessione → legge `inspect` → propone una modifica → riceve l'esito incrementale → la tiene o la annulla → chiude con una build completa che passa M1.

### 6.2 Screens

| Screen | Stories | Web design | Mobile design | Design status |
|---|---|---|---|---|
| Pannello "Ispeziona" nello studio locale (fori, piani, contatti evidenziati nel 3D) | US-01, US-03 | Da fare (Q1) | N/A — nessuna versione mobile | Pending |

### 6.3 Web & Mobile Delivery
N/A — funzionalità a piattaforma singola.

## 7. Business Rules

| ID | Rule | Applies to (stories) | Platform | Source decision |
|---|---|---|---|---|
| BR-01 | Ogni nuovo strumento ha uscita JSON con schema pubblicato (`sloth schema`) | US-01..US-04 | Desktop | — |
| BR-02 | Gli strumenti sono deterministici e non scrivono sul disco sorgente | tutte | Desktop | — |
| BR-03 | Una sessione non esporta file: l'esportazione resta una build completa soggetta a M1 | US-04 | Desktop | D-03 |
| BR-04 | Il codice di `sculta` non si copia né si adatta; ogni funzione si descrive dal comportamento | tutte | Desktop | D-13 |
| BR-05 | I nomi dei selettori sono parte della specifica e non cambiano dentro una versione maggiore | US-02 | Desktop | — |
| BR-06 | Il benchmark gira su un modello e un seme dichiarati; i risultati si pubblicano con il commit | US-06 | Desktop | — |
| BR-07 | Le immagini di riferimento non entrano nel repository senza licenza e fonte registrata | US-08, US-09 | Desktop | D-26 |
| BR-08 | `trace` e `fit` sono algoritmi deterministici senza modelli di apprendimento | US-08, US-12 | Desktop | D-27 |

## 8. Information Captured

| Field | Description | Personal or sensitive? |
|---|---|---|
| Sorgente `.sloth` nella sessione | Resta in memoria locale, mai inviato in rete da Sloth | No |
| Percorso del file | Può contenere il nome utente | Yes |
| Immagini di riferimento | Possono ritrarre persone reali; restano in locale | Yes |

## 9. Messages & Errors

| ID | Trigger (story) | Message the user sees | Where (web) | Where (mobile) |
|---|---|---|---|---|
| MSG-01 | US-02 AC-02 | Nome `{nome}` non valido per questo solido. Validi: {elenco}. | Terminale e diagnostica | N/A — nessuna versione mobile |
| MSG-02 | US-04 AC-04 | Il file è cambiato dopo l'apertura della sessione: riapri la sessione. | Risposta del server | N/A — nessuna versione mobile |
| MSG-03 | US-04 AC-05 | Sessione scaduta: riaprila con `session.open`. | Risposta del server | N/A — nessuna versione mobile |

## 10. Notifications
N/A — strumento locale senza notifiche.

## 11. Who Can Do What
N/A — strumento locale; il server ascolta su stdio e non apre porte di rete.

## 12. Dependencies & Assumptions
- **Depends on** — M0 (definizione unica dei comandi e registro dei builtin), M1 (esito di chiusura per parte), M2 per la grammatica definitiva.
- **Assumptions** — l'`inspect` si calcola sulla mesh e sull'IR senza ricompilare tutto; la sessione conserva l'IR in memoria. Il benchmark misura la linea di base **prima** di introdurre gli strumenti.

## 13. Open Questions

| # | Question | Owner | Blocks | Due |
|---|---|---|---|---|
| Q1 | Disegno del pannello "Ispeziona" | Manutentore | nessuna storia (US-01 è completa su CLI e JSON) | — |
| Q2 | Quale modello e quale seme fissano la linea di base del benchmark | Manutentore | US-06 AC-01 | prima di iniziare US-04 |

Nessuna questione blocca la costruzione delle storie "Must"; Q2 va risolta prima di dichiarare chiuso il traguardo.

## 14. Definition of Ready & Done

**Ready for build**
- [x] Every story has acceptance criteria, including a "something goes wrong" case
- [x] Every screen has a design link, or is logged as an open question
- [x] Business rules, messages, and notifications are written out (or `N/A — reason`)
- [x] Who-can-do-what is confirmed against the access model (N/A)
- [x] Personal/sensitive information is flagged in §8
- [x] No open question blocks a Must story
- [x] Platform tagging and §6.3 complete (N/A, single platform)
- [ ] Reviewed with il manutentore

**Done**
- [ ] Behaviour matches every acceptance criterion
- [ ] User-facing wording matches §9
- [ ] Personal information is only visible to the right people
- [ ] **Exit criterion:** benchmark pubblico e riproducibile con almeno 30 compiti, con foto-a-modello e correzioni locali, a confronto con la 1.x; miglioramento misurato di tasso di successo, token, numero di iterazioni e distanza dal riferimento, riportati come distribuzione su più ripetizioni.
