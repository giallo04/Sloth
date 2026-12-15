# M2. Linguaggio conciso

| | |
|---|---|
| **Status** | Ready for build (fase A); fase B soggetta a RFC per ogni proposta |
| **Owner** | Manutentore del progetto (D-06) |
| **Platforms** | Singola: desktop (compilatore, formattatore, studio, server per assistenti) |
| **Milestone** | M2 della [Roadmap](../../Roadmap.md) |
| **Last updated** | 15 dicembre 2026 |

Stato di partenza in [baseline.md](baseline.md). La 2.0 può rompere la compatibilità (D-01), a patto di migrazione automatica.

## 1. Feature Summary
Chi scrive modelli esprime la stessa geometria con meno testo e senza perdere potenza: le forme frequenti hanno scorciatoie leggibili, e i file scritti in 1.x si convertono da soli.

## 2. Feature Story
- **Problem today** — Gli esempi usano quasi solo chiamate annidate (279 contro 56 catene di metodi) e ripetono unità, nomi e conversioni. L'esempio medio è di 1.035 token, la ricetta mediana di 55.
- **What changes** — Fase A: la guida e gli esempi usano le forme concise che esistono già. Fase B: la versione 2 del linguaggio aggiunge scorciatoie con equivalenza dimostrata.
- **Success measures** — Almeno 30% di token in meno sulla mediana del cookbook e degli esempi, a geometria identica; 100% dei file 1.x migrati da `sloth fmt --migrate` senza modifiche a mano.

## 3. Personas

| Persona | Description | Main platform |
|---|---|---|
| Maker | Scrive e legge modelli a mano | Desktop |
| Assistente AI | Genera modelli: meno token significa meno costo ed errori | Desktop |

## 4. Scope

**In scope**
- Riscrittura di guida, esempi e cookbook con metodi, liste e `smooth_union([...])`.
- Cinque proposte di sintassi (tabella in §7), ciascuna con RFC.
- `sloth fmt --migrate` e la dichiarazione `sloth 2.0;`.
- Messaggi di errore che suggeriscono la forma concisa.

**Out of scope**

| Item | Covered by / reason |
|---|---|
| Nuove primitive geometriche | [Alta fedeltà](alta-fedelta.md) |
| Specifica formale della grammatica | [Standard 2.0](standard-2-0.md) |
| Macro definite dall'utente | Non pianificate: richiedono una RFC separata dopo la 2.0 |

## 5. User Stories & Acceptance Criteria

### US-01 — Come maker, la guida mostra la forma più breve che già funziona
- **Priority:** Must (fase A)

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | i 72 file di esempi e ricette | li riscrivo con metodi e liste | ogni file produce lo stesso `ir_hash` o, se l'albero cambia, una distanza di Chamfer sotto 0,001 mm |
| AC-02 | Something goes wrong | una riscrittura che cambia la geometria | il test di equivalenza gira | fallisce e indica file e parte |
| AC-03 | Happy path | `docs/language.md` | lo leggo | il primo esempio di ogni capitolo usa la forma a metodi |

### US-02 — Come maker, scrivo un vettore con l'unità una volta sola
- **Priority:** Must (fase B)

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | `[14, -2.5, 16.5]mm` | lo compilo con `sloth 2.0;` | equivale a `[14mm, -2.5mm, 16.5mm]` |
| AC-02 | Something goes wrong | `[14, 2mm, 3]mm` | lo compilo | errore che indica l'elemento con unità doppia |
| AC-03 | Something goes wrong | `[14, -2.5, 16.5]mm` in un file `sloth 1.2;` | lo compilo | errore che suggerisce `sloth fmt --migrate` |

### US-03 — Come maker, indico posizione e colore sulla primitiva
- **Priority:** Should (fase B)

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | `sphere(r: 2.8mm, at: p, color: skin)` | lo compilo | equivale a `sphere(r: 2.8mm).move(by: p).paint(color: skin)` (stesso `ir_hash`) |
| AC-02 | Something goes wrong | `at:` su una primitiva che non lo ammette | lo compilo | errore con l'elenco delle primitive che lo ammettono |

### US-04 — Come maker, fondo molte forme con un blocco
- **Priority:** Should (fase B)

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | `blend(k: 2mm) { head; torso; limbs }` | lo compilo | equivale a `smooth_union([head, torso, limbs], k: 2mm)` |
| AC-02 | Something goes wrong | un'istruzione nel blocco che non produce un solido | lo compilo | errore che indica la riga e il tipo trovato |

### US-05 — Come maker, scrivo `sphere` e il linguaggio sceglie solido o campo
- **Priority:** Could (fase B; la più rischiosa, vedi Q1)

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | `sphere` dove è atteso un campo | lo compilo | usa la forma campo e il risultato è identico a `field_sphere` |
| AC-02 | Something goes wrong | un contesto in cui il tipo atteso è ambiguo | lo compilo | errore che chiede di annotare il tipo, mai una scelta silenziosa |
| AC-03 | Happy path | `part` che restituisce un campo | la compilo | la conversione in solido è implicita, con l'avviso `SLO-I0001` la prima volta (disattivabile) |

### US-06 — Come maker, i miei file 1.x si convertono da soli
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | un file `sloth 1.2;` | eseguo `sloth fmt --migrate` | ottengo un file `sloth 2.0;` con la stessa geometria (`ir_hash` uguale) |
| AC-02 | Something goes wrong | un costrutto non migrabile in automatico | eseguo `--migrate` | il file non cambia e leggo riga, motivo e modifica manuale suggerita |
| AC-03 | Happy path | un file già 2.0 | eseguo `--migrate` | nessuna modifica |
| AC-04 | Happy path | `--migrate --check` | lo eseguo in CI | esce con 1 se la migrazione cambierebbe qualcosa |

### US-07 — Come assistente AI, ricevo suggerimenti verso la forma breve
- **Priority:** Should

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | una chiamata annidata di tre trasformazioni | eseguo `check` | un suggerimento `SLO-I0002` mostra la forma a metodi equivalente |
| AC-02 | Something goes wrong | il suggerimento produrrebbe un albero diverso | eseguo `check` | non viene emesso |

## 6. User Journey & Screens

### 6.1 Journey
Apro un file 1.x → `sloth fmt --migrate` → controllo la differenza → compilo e confronto l'hash → proseguo in 2.0.

### 6.2 Screens
N/A — nessuna schermata nuova. Lo studio evidenzia le forme migrabili nell'editor (Could).

### 6.3 Web & Mobile Delivery
N/A — funzionalità a piattaforma singola.

## 7. Business Rules

| ID | Rule | Applies to (stories) | Platform | Source decision |
|---|---|---|---|---|
| BR-01 | Ogni scorciatoia ha una forma espansa equivalente e un test di equivalenza sul hash dell'IR | US-01..US-05 | Desktop | — |
| BR-02 | Nessuna scorciatoia sceglie il significato in silenzio: se il tipo è ambiguo, errore | US-05 | Desktop | — |
| BR-03 | La versione del linguaggio sta nella prima riga (`sloth 2.0;`); un compilatore 2.x legge anche `sloth 1.x;` con avviso | US-06 | Desktop | D-01 |
| BR-04 | Una proposta entra nella 2.0 solo con una RFC accettata, esempi prima/dopo e misura dei token risparmiati | US-02..US-05 | Desktop | D-06 |
| BR-05 | La metrica è quella di `scripts/measure_baseline.py` (token lessicali, commenti esclusi) | tutte | Desktop | — |
| BR-06 | La geometria di riferimento è quella successiva a D-17: i tre file che usavano `sfaccettato` sono l'unica eccezione alla geometria identica rispetto alla baseline | US-01 | Desktop | D-17 |

Le proposte, con il risparmio atteso sul caso tipico:

| Proposta | 1.x | 2.0 |
|---|---|---|
| Unità sul vettore | `[14mm, -2.5mm, 16.5mm]` | `[14, -2.5, 16.5]mm` |
| Posizione e colore sulla primitiva | `paint(move(field_sphere(r: 2.8mm), by: p), color: skin)` | `sphere(r: 2.8mm, at: p, color: skin)` |
| Blocco di fusione | `smooth_union([a, b, c], k: 2mm)` | `blend(k: 2mm) { a; b; c }` |
| Primitive uniche | `field_sphere` / `sphere` | `sphere` |
| Conversione implicita | `field_to_solid(f)` finale | assente |

## 8. Information Captured
N/A — nessun dato personale.

## 9. Messages & Errors

| ID | Trigger (story) | Message the user sees | Where (web) | Where (mobile) |
|---|---|---|---|---|
| MSG-01 | US-02 AC-03 | Questa scrittura richiede `sloth 2.0;`. Esegui `sloth fmt --migrate`. | Terminale e diagnostica | N/A — nessuna versione mobile |
| MSG-02 | US-06 AC-02 | Riga {n}: non migrabile in automatico ({motivo}). Modifica a mano così: {suggerimento}. | Terminale | N/A — nessuna versione mobile |
| MSG-03 | US-05 AC-02 | `sphere` è ambigua qui: indica se serve un solido o un campo. | Terminale e diagnostica | N/A — nessuna versione mobile |

## 10. Notifications
N/A — strumento locale senza notifiche.

## 11. Who Can Do What
N/A — strumento locale senza account né ruoli.

## 12. Dependencies & Assumptions
- **Depends on** — formattatore (`sloth-syntax`) e risolutore (`sloth-resolve`); il registro dei builtin come fonte unica ([Fondamenta](fondamenta.md), US-04).
- **Assumptions** — le forme concise non rallentano la compilazione di più del 5%; l'ambiguità di US-05 si risolve con i tipi già presenti nel verificatore.

## 13. Open Questions

| # | Question | Owner | Blocks | Due |
|---|---|---|---|---|
| Q1 | Le primitive uniche (US-05) valgono la complessità dell'inferenza? Decide la RFC dopo il prototipo | Manutentore | US-05 (Could) | — |

Nessuna questione blocca una storia "Must".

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
- [ ] **Exit criterion:** mediana dei token del cookbook e degli esempi ridotta di almeno il 30% rispetto a 55 e 1.035; geometria identica per tutti i 72 file (salvo D-17); `sloth fmt --migrate` converte il 100% dei file 1.x del repository.
