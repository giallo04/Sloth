# M1. Esportazione di sole mesh chiuse

| | |
|---|---|
| **Status** | Ready for build |
| **Owner** | Manutentore del progetto (D-06) |
| **Platforms** | Singola: desktop (riga di comando, studio locale, server per assistenti) |
| **Milestone** | M1 della [Roadmap](../../Roadmap.md) |
| **Last updated** | 15 dicembre 2026 |

Le regole che richiedono una scelta rimandano al [registro delle decisioni](decisioni.md). Lo stato di partenza è in [baseline.md](baseline.md).

## 1. Feature Summary
Chi modella con Sloth ottiene file che rappresentano solidi chiusi, pronti da stampare. Quando il modello non può produrne, lo viene a sapere con chiarezza e non riceve un file difettoso per sbaglio.

## 2. Feature Story
- **Problem today** — Una mesh con al massimo 32 bordi liberi viene esportata con un semplice avviso (`FRM-W9900`). Alla baseline succedeva a 2 parti su 73 (dopo D-17 ne resta 1) tra esempi e ricette, tra cui la figura mostrata nel README. Le auto-intersezioni, l'orientamento e i triangoli degeneri non sono controllati.
- **What changes** — La chiusura diventa una garanzia: un file difettoso esce solo se richiesto esplicitamente (D-03, D-05, D-07).
- **Success measures** — 0 parti aperte su 73 nei file del repository; nessun file difettoso esportato su almeno 100.000 modelli generati; ogni difetto indica la parte e, quando è noto, la zona.

## 3. Personas

| Persona | Description | Main platform |
|---|---|---|
| Maker | Scrive modelli e li stampa | Desktop |
| Assistente AI | Scrive e corregge modelli per conto di una persona | Desktop |

## 4. Scope

**In scope**
- Controllo di chiusura, auto-intersezioni, non-manifold, triangoli degeneri e orientamento.
- Blocco dell'esportazione, spiegazione del difetto, esportazione atomica.
- Correzione dei difetti dei due file aperti noti e delle cause nel motore.
- Test a proprietà e fuzzing sulla chiusura.

**Out of scope**

| Item | Covered by / reason |
|---|---|
| Qualità estetica e dettaglio organico | [Forme parametriche](forme-parametriche.md) |
| Sintassi più breve | [Linguaggio conciso](linguaggio-conciso.md) |
| Sporgenze, spessori e altre regole di stampabilità | Controlli DFAM esistenti |

## 5. User Stories & Acceptance Criteria

Ciclo di vita coperto: creare (US-01), vedere (US-02), modificare (US-03), annullare (US-04), ripristinare (US-05), scegliere l'eccezione (US-06), leggere come macchina (US-07), prevenire a monte (US-08).

### US-01 — Come maker, ottengo solo file chiusi, così posso stamparli senza ripararli
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | un modello valido | lo compilo | ricevo i file, tutti solidi chiusi (`is_closed_manifold: true`) |
| AC-02 | Something goes wrong | un modello che produce anche un solo bordo libero | lo compilo | non ricevo file, il codice di uscita è diverso da 0 e leggo il motivo |
| AC-03 | Something goes wrong | un modello con auto-intersezioni, bordi non-manifold o triangoli degeneri | lo compilo | come AC-02 |

### US-02 — Come maker, capisco dove è il difetto, così posso correggere il modello
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | una compilazione bloccata | leggo il risultato | vedo quale parte è difettosa, il tipo di difetto, il numero di elementi e una posizione in millimetri |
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
| AC-02 | Something goes wrong | un'interruzione durante la scrittura | riapro la cartella | non trovo file incompleti: la scrittura avviene in una cartella temporanea e poi con un rinomino |

### US-05 — Come maker, i file buoni precedenti restano, così un errore non mi fa perdere lavoro
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | file da una compilazione riuscita | la successiva fallisce | i file precedenti restano intatti |
| AC-02 | Something goes wrong | file precedenti rimasti | leggo l'esito | è chiaro che non corrispondono al modello attuale (MSG-02) |
| AC-03 | Happy path | un modello con più parti, una sola difettosa | lo compilo | nessuna parte viene esportata (BR-02) e l'esito elenca tutte le parti con il loro stato |

### US-06 — Come maker, posso esportare una mesh difettosa di proposito, così posso ispezionarla
- **Priority:** Should

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | un modello difettoso | passo `--allow-open-mesh` | ricevo il file con un avviso evidente (MSG-03) e `report.json` lo marca `exported_defective: true` |
| AC-02 | Something goes wrong | un modello che non produce geometria | passo `--allow-open-mesh` | non ricevo file e leggo il motivo |
| AC-03 | Something goes wrong | `--lenient` senza `--allow-open-mesh` | compilo un modello difettoso | il blocco resta (BR-03) |

### US-07 — Come assistente AI, leggo l'esito in forma strutturata, così posso correggere il modello
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | una compilazione | richiedo `--format json` | per ogni parte `is_closed_manifold` e il conteggio per tipo di difetto |
| AC-02 | Something goes wrong | una compilazione bloccata | richiedo `--format json` | ricevo parte, tipo di difetto, posizione, motivo e suggerimento, con codice `SLO-E99xx` stabile |

### US-08 — Come manutentore, le cause dei difetti si trovano prima della release, così gli utenti non le incontrano
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | `examples/mech_statue.sloth` e `tests/regressions/open_mesh/pinguino_nodi.sloth` (D-17) | li compilo | entrambe le parti sono chiuse e i file sono nel test di regressione |
| AC-02 | Happy path | un generatore di alberi di operazioni (primitive, booleane, `lattice`, deformazioni, campi) | la CI ne compila almeno 10.000 per esecuzione | nessuna mesh aperta esportata |
| AC-03 | Something goes wrong | un albero generato che produce una mesh difettosa | la CI lo trova | il caso è ridotto al minimo e salvato in `tests/regressions/` |

## 6. User Journey & Screens

### 6.1 Journey
Scrivo il modello, compilo, leggo l'esito. Se è chiuso, ricevo i file. Altrimenti individuo il difetto, correggo e ricompilo.

### 6.2 Screens

| Screen | Stories | Web design | Mobile design | Design status |
|---|---|---|---|---|
| Pannello diagnostica dello studio locale: elenco dei difetti con evidenziazione nel viewport 3D | US-02 | Da fare (nessuna scelta bloccante: usa i componenti esistenti di `sloth-serve`) | N/A — nessuna versione mobile | Pending |

### 6.3 Web & Mobile Delivery
N/A — funzionalità a piattaforma singola.

## 7. Business Rules

| ID | Rule | Applies to (stories) | Platform | Source decision |
|---|---|---|---|---|
| BR-01 | Nessuna soglia di difetti tollerati: anche un solo bordo libero blocca | US-01 | Desktop | D-03 |
| BR-02 | Se una parte è difettosa, la build non produce file per nessuna parte | US-01, US-05 | Desktop | D-04 |
| BR-03 | L'esportazione difettosa richiede ogni volta `--allow-open-mesh`; `--lenient` non la attiva | US-06 | Desktop | D-07 |
| BR-04 | Sono difetti: bordi liberi, spigoli non-manifold, auto-intersezioni, triangoli degeneri (area sotto 1e-9 mm²), orientamento incoerente delle facce | US-01 | Desktop | D-05 |
| BR-05 | La scrittura è atomica: cartella temporanea nello stesso volume, poi rinomino; in caso di errore la cartella di destinazione resta com'era | US-04, US-05 | Desktop | — |
| BR-06 | Il controllo gira sulla mesh finale esportata, dopo l'ultima trasformazione, non su stadi intermedi | US-01 | Desktop | — |

## 8. Information Captured

| Field | Description | Personal or sensitive? |
|---|---|---|
| Esito di chiusura | Parte, stato, tipo di difetto, conteggio, posizione | No |
| Percorso del file sorgente | Può contenere il nome utente nel computer | Yes |

## 9. Messages & Errors

| ID | Trigger (story) | Message the user sees | Where (web) | Where (mobile) |
|---|---|---|---|---|
| MSG-01 | US-01 | La parte “{nome}” non è chiusa ({n} bordi liberi, {tipo}): nessun file è stato esportato. | Terminale e diagnostica | N/A — nessuna versione mobile |
| MSG-02 | US-05 | I file presenti vengono da una compilazione precedente. | Terminale e diagnostica | N/A — nessuna versione mobile |
| MSG-03 | US-06 | Esportata una mesh difettosa su tua richiesta: controllala prima di stampare. | Terminale e diagnostica | N/A — nessuna versione mobile |
| MSG-04 | US-02 | Difetto vicino a ({x}, {y}, {z}) mm. | Terminale e diagnostica | N/A — nessuna versione mobile |

## 10. Notifications
N/A — strumento locale senza notifiche.

## 11. Who Can Do What
N/A — strumento locale senza account né ruoli: chi lo esegue può compiere ogni azione.

## 12. Dependencies & Assumptions
- **Depends on** — motore geometrico (Manifold) e generazione delle superfici organiche. La correzione delle cause per i campi coincide con il meshing adattivo di [Meshing adattivo](alta-fedelta.md): in M1 si interviene sull'estrazione attuale, in M3 la si sostituisce senza perdere i test.
- **Assumptions** — "chiusa" significa senza bordi liberi né giunzioni ambigue; il motore garantisce che le booleane tra solidi chiusi producono solidi chiusi, e il controllo verifica anche questa ipotesi.

## 13. Open Questions

Nessuna questione blocca una storia "Must". Q1, Q2, Q3 e Q5 sono risolte da D-06, D-03, D-04 e D-05.

| # | Question | Owner | Blocks | Due |
|---|---|---|---|---|
| Q4 | Disegno del pannello diagnostica | Manutentore | nessuna storia (US-02 è completa sul terminale e in JSON) | — |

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
- [ ] **Exit criterion:** 0 parti aperte nei 72 file di baseline; 100.000 modelli generati senza una mesh difettosa esportata; la tolleranza dei 32 bordi non esiste più nel codice.
