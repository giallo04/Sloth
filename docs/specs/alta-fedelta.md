# M3. Superfici organiche ad alta fedeltà

| | |
|---|---|
| **Status** | Ready for build (US-01); le storie successive partono dopo il risultato misurato del passo precedente |
| **Owner** | Manutentore del progetto (D-06) |
| **Platforms** | Singola: desktop (compilatore, anteprima, studio locale) |
| **Milestone** | M3 della [Roadmap](../../Roadmap.md) |
| **Last updated** | 15 dicembre 2026 |

Stato di partenza in [baseline.md](baseline.md). Dipende da [M1](mesh-chiuse.md): ogni nuova superficie nasce con il test di chiusura.

## 1. Feature Summary
Chi modella forme organiche (un volto, una mano, un tessuto) controlla la forma con pochi punti e curve e ottiene il dettaglio fine solo dove serve, senza esaurire tempo e memoria.

## 2. Feature Story
- **Problem today** — Si compone solo con primitive e campi su griglia densa. Una testa di 80 × 90 × 110 mm a 0,8 mm dà 381.756 triangoli; a 0,4 mm servirebbero circa 14 milioni di celle e a 0,2 mm circa 110 milioni, oltre il limite predefinito di 8 milioni. Un volto fedele è impensabile.
- **What changes** — Meshing adattivo, superfici a gabbia di controllo, pennelli localizzati, riferimenti anatomici e livelli di dettaglio. La fedeltà si misura contro una scansione di riferimento, non si promette a parole.
- **Success measures** — Soglie di distanza (Hausdorff e Chamfer) fissate dopo il primo banco di prova e fatte rispettare in CI; budget di tempo e memoria rispettati sul banco di prova più pesante.

## 3. Personas

| Persona | Description | Main platform |
|---|---|---|
| Modellatore | Scolpisce figure e volti con precisione | Desktop |
| Maker | Stampa le figure e vuole file leggeri e chiusi | Desktop |
| Assistente AI | Genera la forma dichiarativa a partire da una descrizione o da una foto | Desktop |

## 4. Scope

**In scope**
- Meshing adattivo (octree o banda stretta) con spigoli vivi conservati.
- Superfici a gabbia di controllo, reti di curve, lofting tra sezioni orientate.
- Pennelli dichiarativi, riferimenti nominati, simmetria controllata.
- Mappe di spostamento e importazione di mesh di base.
- Tre banchi di prova con soglie numeriche.

**Out of scope**

| Item | Covered by / reason |
|---|---|
| UV, texture, rig e animazione | D-09: fuori dalla 2.0 |
| Scultura interattiva con il mouse | Studio: valutata dopo il passo 3 |
| Ricostruzione da fotografie | Fuori portata; si importa una mesh di base (US-05) |
| Sintassi concisa per i pennelli | [Linguaggio conciso](linguaggio-conciso.md) |

## 5. User Stories & Acceptance Criteria

### US-01 — Come modellatore, il dettaglio fine costa solo dove c'è
- **Priority:** Must (passo 1, prerequisito di tutto)

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | la testa di 80 × 90 × 110 mm con dettaglio da 0,2 mm sulle sole zone fini | la compilo | termina entro 60 s e 2 GB di memoria sul computer di riferimento della CI, senza alzare il limite di celle |
| AC-02 | Happy path | un cubo con spigoli vivi | lo ottengo da un campo | gli spigoli restano vivi: angolo diedro entro 1° dal nominale |
| AC-03 | Something goes wrong | un modello che supera `max_triangles` | lo compilo | errore che indica il valore, il suo costo stimato e come ridurlo; mai troncamento silenzioso |
| AC-04 | Happy path | lo stesso modello su Linux, Windows e macOS | lo compilo | stesso hash del file esportato |
| AC-05 | Happy path | un modello 1.x | passo `--mesher grid` | ottengo il risultato 1.x identico (D-16) |
| AC-06 | Happy path | la baseline | rieseguo `measure_baseline.py` | 0 parti aperte, nessun peggioramento dei triangoli oltre il 10% sugli esempi esistenti |

### US-02 — Come modellatore, definisco una superficie con una gabbia di controllo
- **Priority:** Must (passo 2)

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | una gabbia di 50 vertici con tre pieghe nette | la suddivido | la superficie è chiusa e liscia, con le pieghe dove le ho segnate |
| AC-02 | Happy path | cinque sezioni orientate | le unisco con `loft` | il solido passa per ogni sezione entro 0,01 mm |
| AC-03 | Something goes wrong | una gabbia con una faccia che si auto-interseca | la compilo | errore che indica la faccia; nessun file (M1) |
| AC-04 | Something goes wrong | sezioni con numero di punti diverso | le unisco | errore che propone il ricampionamento automatico |

### US-03 — Come modellatore, scolpisco con pennelli localizzati
- **Priority:** Should (passo 3)

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | `brush.pull(at: p, radius: 4mm, by: 1mm)` su una superficie | la compilo | lo spostamento massimo è 1 mm entro 0,01 mm, nullo oltre il raggio |
| AC-02 | Happy path | pennelli `inflate`, `crease`, `smooth` | li applico in ordine diverso | il risultato dipende dall'ordine dichiarato e l'ordine è riportato nel report |
| AC-03 | Something goes wrong | un pennello che porta lo spessore sotto il minimo del processo | lo compilo | avviso DFAM con posizione, non un errore: la forma resta valida |

### US-04 — Come modellatore, uso punti e curve nominati e simmetria
- **Priority:** Should (passo 4)

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | punti `eye_inner`, `nose_tip`, `mouth_corner` sulla superficie | li uso come ancore | seguono la superficie quando la deformo |
| AC-02 | Happy path | `mirror(x)` con asimmetria controllata di 0,3 mm | lo compilo | la differenza tra i lati non supera 0,3 mm e il report la elenca |
| AC-03 | Something goes wrong | un'ancora fuori dalla superficie | la uso | errore con la distanza dalla superficie |

### US-05 — Come modellatore, aggiungo dettaglio con mappe di spostamento e mesh di base
- **Priority:** Could (passo 5)

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | una mesh di base chiusa importata con `mesh()` | la uso come punto di partenza | il solido risultante è chiuso e confrontabile con l'originale (Chamfer sotto la soglia) |
| AC-02 | Happy path | una mappa di spostamento in scala di grigi | la applico | l'ampiezza massima corrisponde al parametro entro 5% |
| AC-03 | Something goes wrong | una mesh importata aperta o con auto-intersezioni | la importo | errore con il conteggio dei difetti; riparazione solo su richiesta esplicita |

### US-06 — Come manutentore, la fedeltà si misura su banchi di prova
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | il busto stilizzato | lo compilo in CI | chiuso, entro il budget di tempo e memoria |
| AC-02 | Happy path | il volto neutro e una scansione di riferimento con licenza libera | lo compilo | distanza di Hausdorff e di Chamfer entro le soglie fissate dopo il primo risultato |
| AC-03 | Happy path | il volto con dettaglio fine (palpebre, labbra, capelli) | lo compilo | come AC-02, più una revisione scritta di un modellatore |
| AC-04 | Something goes wrong | una modifica che peggiora una distanza oltre l'1% | la CI gira | il job fallisce indicando la misura |

## 6. User Journey & Screens

### 6.1 Journey
Parto da una mesh di base o da una gabbia → la affino con pennelli → misuro la distanza dal riferimento → aumento il dettaglio solo dove la distanza è alta → ottengo un file chiuso e leggero.

### 6.2 Screens

| Screen | Stories | Web design | Mobile design | Design status |
|---|---|---|---|---|
| Anteprima con mappa di distanza dal riferimento | US-06 | Da fare (Q2) | N/A — nessuna versione mobile | Pending |

### 6.3 Web & Mobile Delivery
N/A — funzionalità a piattaforma singola.

## 7. Business Rules

| ID | Rule | Applies to (stories) | Platform | Source decision |
|---|---|---|---|---|
| BR-01 | Nessuna nuova superficie entra senza test di chiusura (M1) | tutte | Desktop | D-03 |
| BR-02 | Il meshing è deterministico: stessa sorgente, stesso hash su tre sistemi | US-01 | Desktop | — |
| BR-03 | Il comportamento osservabile è definito dalla suite di conformità, non dal motore | US-01 | Desktop | D-10 |
| BR-04 | La griglia densa resta disponibile come `--mesher grid` | US-01 | Desktop | D-16 |
| BR-05 | Le soglie numeriche si fissano dopo il primo risultato di ogni banco e poi solo si stringono | US-06 | Desktop | — |
| BR-06 | Le scansioni di riferimento hanno licenza libera (CC0 o equivalente) e fonte registrata nel repository | US-06 | Desktop | — |
| BR-07 | I limiti di costo (tempo, memoria, triangoli) sono errori espliciti, mai troncamenti | US-01 | Desktop | — |

## 8. Information Captured

| Field | Description | Personal or sensitive? |
|---|---|---|
| Mesh di riferimento (scansione di un volto) | Può ritrarre una persona reale | Yes |

Si usa solo una scansione pubblicata con consenso e licenza libera; mai il volto di una persona identificabile senza consenso scritto.

## 9. Messages & Errors

| ID | Trigger (story) | Message the user sees | Where (web) | Where (mobile) |
|---|---|---|---|---|
| MSG-01 | US-01 AC-03 | Il modello supera il limite di {n} triangoli (stima {m}). Riduci il dettaglio di {zona} o alza `max_triangles`. | Terminale e diagnostica | N/A — nessuna versione mobile |
| MSG-02 | US-02 AC-03 | La faccia {i} della gabbia si auto-interseca. | Terminale e diagnostica | N/A — nessuna versione mobile |
| MSG-03 | US-05 AC-03 | La mesh importata ha {n} bordi liberi. Importala con `repair: true` se vuoi la riparazione. | Terminale e diagnostica | N/A — nessuna versione mobile |

## 10. Notifications
N/A — strumento locale senza notifiche.

## 11. Who Can Do What
N/A — strumento locale senza account né ruoli.

## 12. Dependencies & Assumptions
- **Depends on** — M1 (chiusura garantita); registro dei builtin come fonte unica; motore Manifold per le booleane.
- **Assumptions** — il meshing adattivo può restare deterministico in virgola mobile (ordine di visita fisso, nessuna dipendenza dal numero di thread); una scansione libera adatta esiste. Il passo 1 si misura sulla testa di baseline prima di iniziare il passo 2.

## 13. Open Questions

| # | Question | Owner | Blocks | Due |
|---|---|---|---|---|
| Q1 | Quale scansione di riferimento con licenza libera usare | Manutentore | US-06 AC-02 e AC-03 | prima del passo 3 |
| Q2 | Disegno dell'anteprima con la mappa di distanza | Manutentore | nessuna storia | — |

Q1 non blocca US-01, US-02 e US-06 AC-01, che sono i primi da costruire. Blocca solo le soglie del volto.

## 14. Definition of Ready & Done

**Ready for build**
- [x] Every story has acceptance criteria, including a "something goes wrong" case
- [x] Every screen has a design link, or is logged as an open question
- [x] Business rules, messages, and notifications are written out (or `N/A — reason`)
- [x] Who-can-do-what is confirmed against the access model (N/A)
- [x] Personal/sensitive information is flagged in §8
- [x] No open question blocks a Must story at the start (Q1 blocca US-06 AC-02/03 più avanti)
- [x] Platform tagging and §6.3 complete (N/A, single platform)
- [ ] Reviewed with il manutentore

**Done**
- [ ] Behaviour matches every acceptance criterion
- [ ] User-facing wording matches §9
- [ ] Personal information is only visible to the right people
- [ ] **Exit criterion:** i tre banchi di prova passano con soglie fissate e fatte rispettare in CI; la testa di baseline a 0,2 mm si compila entro 60 s e 2 GB; 0 parti aperte.
