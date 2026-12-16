# M3, passo 1. Meshing adattivo

| | |
|---|---|
| **Status** | Ready for build |
| **Owner** | Manutentore del progetto (D-06) |
| **Platforms** | Singola: desktop (compilatore, anteprima, studio locale) |
| **Milestone** | M3 della [Roadmap](../../Roadmap.md), passo 1 |
| **Last updated** | 16 dicembre 2026 |

Stato di partenza in [baseline.md](baseline.md). Dipende da [M1](mesh-chiuse.md). Il resto di M3 (sezioni, superfici, pennelli, banchi di fedeltà) è in [Forme parametriche e superfici](forme-parametriche.md).

## 1. Feature Summary
Chi modella ottiene il dettaglio fine solo dove serve, senza esaurire tempo e memoria.

## 2. Feature Story
- **Problem today** — I campi si estraggono su una griglia densa. Una testa di 80 × 90 × 110 mm a 0,8 mm dà 381.756 triangoli; a 0,4 mm servirebbero circa 14 milioni di celle e a 0,2 mm circa 110 milioni, oltre il limite predefinito di 8 milioni.
- **What changes** — Meshing a octree o banda stretta, con spigoli vivi conservati.
- **Success measures** — La testa con dettaglio da 0,2 mm si compila entro 60 s e 2 GB.

## 3. Personas

| Persona | Description | Main platform |
|---|---|---|
| Modellatore | Scolpisce figure e volti con precisione | Desktop |
| Maker | Vuole file leggeri e chiusi | Desktop |

## 4. Scope

**In scope**
- Meshing adattivo deterministico con spigoli vivi conservati.
- `--mesher grid` per riprodurre i risultati 1.x.

**Out of scope**

| Item | Covered by / reason |
|---|---|
| Nuove forme e superfici | [Forme parametriche](forme-parametriche.md) |
| Risoluzione scelta dal compilatore (A7) | [Sintassi 2.0](linguaggio-conciso.md), US-11 |

## 5. User Stories & Acceptance Criteria

### US-01 — Come modellatore, il dettaglio fine costa solo dove c'è
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | la testa di 80 × 90 × 110 mm con dettaglio da 0,2 mm sulle sole zone fini | la compilo | termina entro 60 s e 2 GB sul computer di riferimento della CI, senza alzare il limite di celle |
| AC-02 | Happy path | un cubo con spigoli vivi ottenuto da un campo | lo compilo | l'angolo diedro resta entro 1° dal nominale |
| AC-03 | Something goes wrong | un modello che supera `max_triangles` | lo compilo | errore con il valore, il costo stimato e come ridurlo; mai troncamento silenzioso |
| AC-04 | Happy path | lo stesso modello su Linux, Windows e macOS | lo compilo | stesso hash del file esportato |
| AC-05 | Happy path | un modello 1.x | passo `--mesher grid` | ottengo il risultato 1.x identico (D-16) |
| AC-06 | Happy path | la baseline | rieseguo `measure_baseline.py` | 0 parti aperte, nessun aumento dei triangoli oltre il 10% sugli esempi esistenti |

## 6. User Journey & Screens
N/A — nessuna schermata: si compila come oggi.

### 6.3 Web & Mobile Delivery
N/A — funzionalità a piattaforma singola.

## 7. Business Rules

| ID | Rule | Applies to (stories) | Platform | Source decision |
|---|---|---|---|---|
| BR-01 | Il meshing è deterministico: stessa sorgente, stesso hash su tre sistemi | US-01 | Desktop | — |
| BR-02 | Il comportamento osservabile è definito dalla suite di conformità, non dal motore | US-01 | Desktop | D-10 |
| BR-03 | La griglia densa resta disponibile come `--mesher grid` | US-01 | Desktop | D-16 |
| BR-04 | I limiti di costo (tempo, memoria, triangoli) sono errori espliciti | US-01 | Desktop | — |

## 8. Information Captured
N/A — nessun dato personale.

## 9. Messages & Errors

| ID | Trigger (story) | Message the user sees | Where (web) | Where (mobile) |
|---|---|---|---|---|
| MSG-01 | US-01 AC-03 | Il modello supera il limite di {n} triangoli (stima {m}). Riduci il dettaglio di {zona} o alza `max_triangles`. | Terminale e diagnostica | N/A — nessuna versione mobile |

## 10. Notifications
N/A — strumento locale senza notifiche.

## 11. Who Can Do What
N/A — strumento locale senza account né ruoli.

## 12. Dependencies & Assumptions
- **Depends on** — M1 (chiusura garantita); motore Manifold per le booleane.
- **Assumptions** — il meshing adattivo può restare deterministico in virgola mobile (ordine di visita fisso, nessuna dipendenza dal numero di thread).

## 13. Open Questions
Nessuna.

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
- [ ] **Exit criterion:** la testa di baseline a 0,2 mm si compila entro 60 s e 2 GB; 0 parti aperte.
