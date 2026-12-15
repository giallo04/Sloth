# Esportazione di sole mesh chiuse

| | |
|---|---|
| **Status** | Draft / Unverified |
| **Owner** | ⚠ provisional: manutentore del progetto (Q1) |
| **Platforms** | Singola: desktop (riga di comando, studio locale, server per assistenti) |
| **Last updated** | 14 dicembre 2026 |

Non esiste un registro delle decisioni: ogni regola che richiede una scelta è provvisoria e collegata a una domanda aperta.

## 1. Feature Summary
Chi modella con Sloth ottiene file che rappresentano solidi chiusi, pronti da stampare. Quando il modello non può produrne, lo viene a sapere con chiarezza e non riceve un file difettoso per sbaglio.

## 2. Feature Story
- **Problem today** — Alcune mesh con piccoli buchi vengono esportate con un semplice avviso; alcuni modelli complessi non riescono a chiudersi.
- **What changes** — La chiusura diventa una garanzia: un file difettoso esce solo se richiesto esplicitamente.
- **Success measures** — Nessun file aperto esportato senza richiesta; tutti gli esempi pubblicati chiusi.

## 3. Personas

| Persona | Description | Main platform |
|---|---|---|
| Maker | Scrive modelli e li stampa | Desktop |
| Assistente AI | Scrive e corregge modelli per conto di una persona | Desktop |

## 4. Scope

**In scope**
- Controllo di chiusura, blocco dell'esportazione, spiegazione del difetto.

**Out of scope**

| Item | Covered by / reason |
|---|---|
| Qualità estetica e dettaglio organico | Roadmap, traguardo Alta fedeltà |
| Sintassi più breve | Roadmap, traguardo Linguaggio conciso |
| Sporgenze, spessori e altre regole di stampabilità | Controlli di stampabilità esistenti |

## 5. User Stories & Acceptance Criteria

Ciclo di vita coperto: creare (US-01), vedere (US-02), modificare (US-03), annullare (US-04), ripristinare (US-05).

### US-01 — Come maker, ottengo solo file chiusi, così posso stamparli senza ripararli
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | un modello valido | lo compilo | ricevo i file, tutti solidi chiusi |
| AC-02 | Something goes wrong | un modello che produce un buco, anche piccolo | lo compilo | non ricevo file e leggo il motivo |

### US-02 — Come maker, capisco dove è il difetto, così posso correggere il modello
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | una compilazione bloccata | leggo il risultato | vedo quale parte è difettosa e in che zona |
| AC-02 | Something goes wrong | un difetto di cui non si può stabilire la zona | leggo il risultato | vedo la parte coinvolta e che la zona non è nota |

### US-03 — Come maker, dopo una modifica il controllo si ripete, così non mi fido di un esito vecchio
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | un modello corretto | lo ricompilo | l'esito e i file sono aggiornati |
| AC-02 | Something goes wrong | una modifica che introduce un buco | lo ricompilo | l'esito segnala il difetto e nessun file viene presentato come aggiornato |

### US-04 — Come maker, posso interrompere una compilazione, così non restano file a metà
- **Priority:** Should

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | una compilazione lunga | la interrompo | non compare nessun file nuovo |
| AC-02 | Something goes wrong | un'interruzione durante la scrittura | riapro la cartella | non trovo file incompleti |

### US-05 — Come maker, i file buoni precedenti restano, così un errore non mi fa perdere lavoro
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | file da una compilazione riuscita | la successiva fallisce | i file precedenti restano intatti |
| AC-02 | Something goes wrong | file precedenti rimasti | leggo l'esito | è chiaro che non corrispondono al modello attuale |

### US-06 — Come maker, posso esportare una mesh aperta di proposito, così posso ispezionarla
- **Priority:** Should

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | un modello difettoso | chiedo esplicitamente l'esportazione aperta | ricevo il file con un avviso evidente |
| AC-02 | Something goes wrong | un modello che non produce geometria | chiedo l'esportazione aperta | non ricevo file e leggo il motivo |

### US-07 — Come assistente AI, leggo l'esito in forma strutturata, così posso correggere il modello
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | una compilazione | richiedo l'esito strutturato | so per ogni parte se è chiusa |
| AC-02 | Something goes wrong | una compilazione fallita | richiedo l'esito strutturato | ricevo parte, motivo e suggerimento |

## 6. User Journey & Screens

### 6.1 Journey
Scrivo il modello, compilo, leggo l'esito. Se è chiuso, ricevo i file. Altrimenti individuo il difetto, correggo e ricompilo.

### 6.2 Screens

| Screen | Stories | Web design | Mobile design | Design status |
|---|---|---|---|---|
| Pannello diagnostica dello studio locale | US-02 | Q4 | N/A — nessuna versione mobile | Pending |

### 6.3 Web & Mobile Delivery
N/A — funzionalità a piattaforma singola.

## 7. Business Rules

| ID | Rule | Applies to (stories) | Platform | Source decision |
|---|---|---|---|---|
| BR-01 | ⚠ provisional: nessuna soglia di difetti tollerati | US-01 | Desktop | Q2 |
| BR-02 | ⚠ provisional: se una parte è difettosa, la build non produce file per nessuna parte | US-01, US-05 | Desktop | Q3 |
| BR-03 | L'esportazione aperta richiede ogni volta una scelta esplicita | US-06 | Desktop | Comportamento attuale dell'opzione dedicata |

## 8. Information Captured

| Field | Description | Personal or sensitive? |
|---|---|---|
| Esito di chiusura | Parte, stato, motivo | No |
| Percorso del file sorgente | Può contenere il nome utente nel computer | Yes |

## 9. Messages & Errors

| ID | Trigger (story) | Message the user sees | Where (web) | Where (mobile) |
|---|---|---|---|---|
| MSG-01 | US-01 | La parte “{nome}” non è chiusa: nessun file è stato esportato. | Terminale e diagnostica | N/A — nessuna versione mobile |
| MSG-02 | US-05 | I file presenti vengono da una compilazione precedente. | Terminale e diagnostica | N/A — nessuna versione mobile |
| MSG-03 | US-06 | Esportata una mesh aperta su tua richiesta: controllala prima di stampare. | Terminale e diagnostica | N/A — nessuna versione mobile |

## 10. Notifications
N/A — strumento locale senza notifiche.

## 11. Who Can Do What
N/A — strumento locale senza account né ruoli: chi lo esegue può compiere ogni azione.

## 12. Dependencies & Assumptions
- **Depends on** — motore geometrico e generazione delle superfici organiche.
- **Assumptions** — “chiusa” significa senza bordi liberi né giunzioni ambigue; le auto-intersezioni sono da decidere (Q5).

## 13. Open Questions

| # | Question | Owner | Blocks | Due |
|---|---|---|---|---|
| Q1 | Chi approva questa specifica? | Manutentore | — | — |
| Q2 | Si elimina del tutto la tolleranza attuale di 32 bordi aperti? (proposta: sì) | Manutentore | US-01 | — |
| Q3 | Con più parti, si blocca tutta la build o solo la parte difettosa? (proposta: tutta) | Manutentore | US-05 | — |
| Q4 | Disegno del pannello diagnostica | Manutentore | US-02 | — |
| Q5 | Le auto-intersezioni bloccano l'esportazione? (proposta: sì) | Manutentore | US-01 | — |

## 14. Definition of Ready & Done

**Ready for build**
- [x] Every story has acceptance criteria, including a "something goes wrong" case
- [x] Every screen has a design link, or is logged as an open question
- [x] Business rules, messages, and notifications are written out (or `N/A — reason`)
- [x] Who-can-do-what is confirmed against the access model (N/A)
- [x] Personal/sensitive information is flagged in §8
- [ ] No open question blocks a Must story
- [x] Platform tagging and §6.3 complete (N/A, single platform)
- [ ] Reviewed with il manutentore

**Done**
- [ ] Behaviour matches every acceptance criterion
- [ ] User-facing wording matches §9
- [ ] Personal information is only visible to the right people
