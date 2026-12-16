# M5. Kit semantici

| | |
|---|---|
| **Status** | Bozza da rivedere. Parte dopo che B-01…B-03 hanno dimostrato la resa delle primitive |
| **Owner** | Manutentore del progetto (D-06) |
| **Platforms** | Singola: desktop (compilatore, studio, server per assistenti) |
| **Milestone** | M5 della [Roadmap](../../Roadmap.md) |
| **Last updated** | 16 dicembre 2026 |

Stato di partenza in [baseline.md](baseline.md). Dipende dalle [forme parametriche](forme-parametriche.md) (M3).

## 1. Feature Summary
Chi modella volti, scatole o personaggi scrive una riga per organo o per elemento meccanico, con parametri dal significato chiaro e sempre sovrascrivibili.

## 2. Feature Story
- **Problem today** — Occhi, labbra, coperchi con viti e cerniere si ricostruiscono da zero in ogni file.
- **What changes** — `std::anatomy`, `std::mech` e `std::character`, scritti in Sloth: sono anche il miglior corpus di esempi.
- **Success measures** — Al massimo 25–30 token per organo, 40 per la scatola (B-08) e 30 per il pannello (B-09).

## 3. Personas

| Persona | Description | Main platform |
|---|---|---|
| Maker | Vuole contenitori e supporti stampabili | Desktop |
| Modellatore | Compone volti e figure | Desktop |
| Assistente AI | Compone il modello da parti dal significato noto | Desktop |

## 4. Scope

**In scope**
- `std::anatomy`: `eye`, `brow`, `nose`, `lips`, `ear`, `hand`, `hair`, con `canon()` e landmark.
- `std::mech`: scatole con coperchio e viti agli angoli, supporti, cerniere, incastri a scatto, ganci, pannelli forati.
- `std::character`: busto, abiti, accessori.

**Out of scope**

| Item | Covered by / reason |
|---|---|
| Primitive (`body`, `along`, landmark) | [Forme parametriche](forme-parametriche.md) |
| Fori, selettori, relazioni, `repeat` | [Sintassi 2.0](linguaggio-conciso.md) |
| Rig e animazione | D-09: fuori dalla 2.0 |
| Volti di persone reali o personaggi di terzi | D-02 |

## 5. User Stories & Acceptance Criteria

### US-01 — Come modellatore, scrivo un organo in una riga
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | `lips(testa, w: 32, up: 3.1, lo: 4.0, cupid: .5)` | compilo | labbra chiuse, aderenti alla testa |
| AC-02 | Happy path | `brow(testa, arch: .6, w: 5, tilt: 8)` | compilo | il sopracciglio segue la superficie in ≤ 25 token |
| AC-03 | Happy path | un organo senza proporzioni dichiarate | compilo | le ricava da `canon()`, e ogni valore è sovrascrivibile |
| AC-04 | Something goes wrong | un parametro fuori dall'intervallo ammesso | compilo | errore con nome, valore e intervallo |

### US-02 — Come maker, scrivo un elemento meccanico in una riga
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | la scatola di B-08 con coperchio e quattro viti M3 | la scrivo con `std::mech` | ≤ 40 token, parti chiuse e senza interferenze |
| AC-02 | Happy path | il pannello di B-09 | lo scrivo con `std::mech` | ≤ 30 token |
| AC-03 | Happy path | un incastro a scatto | compilo | il gioco segue il processo di stampa e si può sovrascrivere |
| AC-04 | Something goes wrong | dimensioni che non lasciano spazio alle viti | compilo | errore con la dimensione minima |

### US-03 — Come modellatore, compongo busto, abiti e accessori
- **Priority:** Could

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | un elemento di `std::character` su un busto | compilo | usa landmark e relazioni, ed è chiuso |
| AC-02 | Something goes wrong | un landmark richiesto che il busto non ha | compilo | errore che lo nomina |

### US-04 — Come contributore, ogni kit è codice Sloth verificato
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | i file sorgente dei kit | la CI gira | compilano tutti, con 0 parti aperte |
| AC-02 | Happy path | i banchi B-01, B-02, B-04, B-05, B-08, B-09 | la CI gira | i token e le soglie sono entro gli obiettivi |
| AC-03 | Something goes wrong | una modifica a un kit che peggiora un banco | la CI gira | il job fallisce indicando il banco |

## 6. User Journey & Screens
N/A — nessuna schermata nuova: `use std::mech::*;` → una riga per elemento → compilo.

### 6.3 Web & Mobile Delivery
N/A — funzionalità a piattaforma singola.

## 7. Business Rules

| ID | Rule | Applies to (stories) | Platform | Source decision |
|---|---|---|---|---|
| BR-01 | I kit sono scritti in Sloth e stanno sopra le primitive del nucleo | tutte | Desktop | D-23 |
| BR-02 | Nessun kit prima che B-01…B-03 abbiano dimostrato la resa | tutte | Desktop | — |
| BR-03 | Ogni parametro ha un significato anatomico o meccanico e un default sovrascrivibile | US-01..US-03 | Desktop | D-25 |
| BR-04 | Nessun contenuto che riproduca persone reali o personaggi di terzi | tutte | Desktop | D-02 |

## 8. Information Captured
N/A — nessun dato personale.

## 9. Messages & Errors

| ID | Trigger (story) | Message the user sees | Where (web) | Where (mobile) |
|---|---|---|---|---|
| MSG-01 | US-01 AC-04 | `{parametro}` = {valore} è fuori dall'intervallo {min}…{max}. | Terminale e diagnostica | N/A — nessuna versione mobile |
| MSG-02 | US-02 AC-04 | Non c'è spazio per le viti: servono almeno {n} mm di {dimensione}. | Terminale e diagnostica | N/A — nessuna versione mobile |

## 10. Notifications
N/A — strumento locale senza notifiche.

## 11. Who Can Do What
N/A — strumento locale senza account né ruoli.

## 12. Dependencies & Assumptions
- **Depends on** — M3 (primitive e landmark); operazioni a intento di M2 per `std::mech` (tramite M3 e la sintassi 2.0); file dei banchi ([Fondamenta](fondamenta.md), US-08).
- **Assumptions** — i moduli scritti in Sloth si possono distribuire insieme al compilatore (vedi Q1).

## 13. Open Questions

| # | Question | Owner | Blocks | Due |
|---|---|---|---|---|
| Q1 | Oggi `std::*` contiene builtin scritti in Rust: come si distribuisce e si importa un modulo `std` scritto in Sloth? | Manutentore | US-04 e quindi tutti i kit | prima di iniziare M5 |

## 14. Definition of Ready & Done

**Ready for build**
- [x] Every story has acceptance criteria, including a "something goes wrong" case
- [x] Every screen has a design link, or is logged as an open question (N/A)
- [x] Business rules, messages, and notifications are written out (or `N/A — reason`)
- [x] Who-can-do-what is confirmed against the access model (N/A)
- [x] Personal/sensitive information is flagged in §8 (N/A)
- [ ] No open question blocks a Must story (Q1 blocca US-04)
- [x] Platform tagging and §6.3 complete (N/A, single platform)
- [ ] Reviewed with il manutentore

**Done**
- [ ] Behaviour matches every acceptance criterion
- [ ] User-facing wording matches §9
- [ ] **Exit criterion:** B-01, B-02, B-04 e B-05 agli obiettivi "con il kit" (≤ 25 e ≤ 30 token per organo; mano ≤ 120; cappello ≤ 250 con IoU ≥ 0,95); B-08 ≤ 40 e B-09 ≤ 30 token con `std::mech`.
