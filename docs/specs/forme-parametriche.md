# M3. Forme parametriche e superfici

| | |
|---|---|
| **Status** | Bozza da rivedere. Ready for build: US-01 (prototipi in 1.x); le altre partono se il prototipo dimostra la resa e dopo la RFC |
| **Owner** | Manutentore del progetto (D-06) |
| **Platforms** | Singola: desktop (compilatore, anteprima, studio locale) |
| **Milestone** | M3 della [Roadmap](../../Roadmap.md) |
| **Last updated** | 16 dicembre 2026 |

Stato di partenza in [baseline.md](baseline.md). Il passo 1 di M3 è in [Meshing adattivo](alta-fedelta.md), prerequisito di ogni dettaglio fine. Dipende da [M1](mesh-chiuse.md): ogni nuova forma nasce con il test di chiusura.

## 1. Feature Summary
Chi modella (un volto, una mano, un albero tornito, una maniglia) descrive la forma con sezioni, silhouette e tratti dal significato chiaro, e posiziona i dettagli sulla superficie invece che in coordinate assolute.

## 2. Feature Story
- **Problem today** — Per un dettaglio fine esiste solo la tabella di punti: il modulo testa usato come riferimento pesa 1.786 punti. Non si può dire "sopra la superficie di X".
- **What changes** — `body`, `sil` e `along` nel nucleo, coordinate di superficie e landmark, rilievi, pennelli, generatori. La tabella di punti resta la via d'uscita.
- **Success measures** — B-01 ≤ 60, B-02 ≤ 120 e B-03 ≤ 250 token lessicali, con le soglie di fedeltà fatte rispettare in CI e 0 parti aperte.

## 3. Personas

| Persona | Description | Main platform |
|---|---|---|
| Modellatore | Scolpisce figure e volti con precisione | Desktop |
| Maker | Disegna pezzi torniti, maniglie, gusci | Desktop |
| Assistente AI | Genera la forma dichiarativa da una descrizione o da una foto | Desktop |

## 4. Scope

**In scope**
- Prototipi in 1.x, `body` (B1), `sil` (B2), `along` (B3).
- Coordinate di superficie, landmark, `snap` (C1–C3).
- Rilievi e pieghe (B4), pennelli (B5), generatori (B6), gabbie di controllo (B7).
- Mappe di spostamento e mesh di base.
- Banchi di fedeltà.

**Out of scope**

| Item | Covered by / reason |
|---|---|
| Meshing adattivo | [Meshing adattivo](alta-fedelta.md) |
| Unità implicite, `sym`, `soft`, rampe, selettori | [Sintassi 2.0](linguaggio-conciso.md) |
| Organi già pronti (`eye`, `brow`, `lips`) | [Kit semantici](kit-semantici.md) |
| `ref`, `trace`, `compare`, `fit` | [Strumenti per persone e agenti](strumenti-ispezione-agenti.md) |
| UV, texture, rig e animazione | D-09: fuori dalla 2.0 |

## 5. User Stories & Acceptance Criteria

### US-01 — Come manutentore, provo l'API in 1.x prima di toccare il compilatore
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | `body` scritto come libreria di `fn` sopra `grid_solid` | ricostruisco la testa (B-03) | ho token, triangoli e distanza dalla geometria di riferimento, misurati |
| AC-02 | Happy path | `along` scritto con `field_tube` e `closest_point` | ricostruisco il sopracciglio (B-01) | il tratto aderisce alla superficie e i token sono misurati |
| AC-03 | Something goes wrong | la resa non è dimostrata | valuto la RFC | la RFC non parte e il motivo è registrato |

### US-02 — Come maker, descrivo un solido con sezioni parametriche (B1)
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | righe con `w`, `d`, `cd`, `n` | compilo `body(z, ...)` | solido chiuso che passa per ogni sezione |
| AC-02 | Happy path | due righe alla stessa quota, e una riga con `!` | compilo | ottengo un gradino e uno spigolo vivo |
| AC-03 | Happy path | `facets: 10` o `spine: path` | compilo | sezioni a piani sfaccettati, o asse curvo senza torsioni indesiderate |
| AC-04 | Something goes wrong | righe con quote non crescenti o larghezza negativa | compilo | errore con la riga |

### US-03 — Come maker, costruisco un solido da silhouette (B2)
- **Priority:** Should

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | profili fronte e fianco | compilo `sil` | le silhouette del solido coincidono con i profili entro la tolleranza dichiarata |
| AC-02 | Something goes wrong | profili con quote incompatibili | compilo | errore che indica l'intervallo scoperto |

### US-04 — Come maker, posiziono sulla superficie (C1, C2, C3)
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | un punto `(θ, t)` su una `body` | lo uso | cade sulla superficie, senza stime in coordinate assolute |
| AC-02 | Happy path | `testa.mark("occhio.L", at: (30, 100))` | deformo la testa | `@occhio.L` segue la superficie |
| AC-03 | Happy path | `.snap(to: testa)` | compilo | la primitiva va sul punto più vicino, allineata alla normale |
| AC-04 | Something goes wrong | un landmark non definito | lo uso | errore con l'elenco dei landmark disponibili |

### US-05 — Come maker, traccio un profilo lungo un percorso (B3)
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | `along(path, w: [4, 6, 2.5], h: .9)` | compilo | larghezza e spessore rispettano i valori entro 0,05 mm |
| AC-02 | Happy path | `on:` un corpo organico | compilo | il tratto segue la superficie |
| AC-03 | Something goes wrong | un percorso il cui profilo si auto-interseca | compilo | errore con la posizione; nessun file (D-05) |

### US-06 — Come modellatore, aggiungo rilievi, pieghe e incisioni conformi (B4)
- **Priority:** Should

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | `fold`, `bump`, `dent`, `groove`, `relief` con `on:` | compilo | seguono la normale della superficie |
| AC-02 | Something goes wrong | un'incisione più profonda dello spessore locale | compilo | errore con lo spessore disponibile |

### US-07 — Come modellatore, scolpisco con pennelli localizzati (B5)
- **Priority:** Should

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | `.pull(@zigomo.L, 2, r: 9)` | compilo | spostamento massimo 2 mm entro 0,01 mm, nullo oltre il raggio |
| AC-02 | Happy path | `pinch`, `smooth`, `inflate` in ordine diverso | compilo | il risultato segue l'ordine scritto e il report lo elenca |
| AC-03 | Something goes wrong | un pennello che porta lo spessore sotto il minimo del processo | compilo | avviso DFAM con la posizione |

### US-08 — Come modellatore, uso gabbie di controllo per ciò che le sezioni non descrivono (B7)
- **Priority:** Could

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | una gabbia con pieghe nette | la suddivido | superficie chiusa e liscia, con le pieghe dove le ho segnate |
| AC-02 | Happy path | sezioni orientate con numero di punti diverso | le unisco con `loft` | si ricampionano da sole e il solido passa per ogni sezione entro 0,01 mm |
| AC-03 | Something goes wrong | una faccia che si auto-interseca | compilo | errore che indica la faccia; nessun file |

### US-09 — Come maker, genero ripetizioni che non scrivo a mano (B6)
- **Priority:** Could

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | `hair(..., seed: 1)` eseguito due volte | confronto | stesso hash |
| AC-02 | Something goes wrong | un generatore senza `seed` | compilo | errore: il seme è obbligatorio |

### US-10 — Come modellatore, importo mesh di base e mappe di spostamento
- **Priority:** Could

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | una mesh chiusa importata con `mesh()` | la uso come base | il risultato è chiuso e confrontabile con l'originale |
| AC-02 | Happy path | una mappa di spostamento in scala di grigi | la applico | l'ampiezza massima corrisponde al parametro entro il 5% |
| AC-03 | Something goes wrong | una mesh aperta o auto-intersecante | la importo | errore con il conteggio dei difetti; riparazione solo su richiesta |

### US-11 — Come manutentore, resa e fedeltà si misurano sui banchi
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | B-01, B-02, B-03 | la CI gira | token entro l'obiettivo e distanze di Chamfer e Hausdorff entro le soglie |
| AC-02 | Happy path | il volto con palpebre, labbra e capelli e una scansione libera | lo compilo | distanze entro le soglie, più una revisione scritta di un modellatore |
| AC-03 | Something goes wrong | una modifica che peggiora una distanza oltre l'1% | la CI gira | il job fallisce indicando la misura |

## 6. User Journey & Screens

### 6.1 Journey
Sbozzo la forma con `body` o `sil` → segno i landmark → aggiungo tratti e rilievi sulla superficie → misuro la distanza dal riferimento → aggiungo sezioni solo dove la distanza è alta.

### 6.2 Screens

| Screen | Stories | Web design | Mobile design | Design status |
|---|---|---|---|---|
| Anteprima con mappa di distanza dal riferimento | US-11 | Da fare (Q3) | N/A — nessuna versione mobile | Pending |

### 6.3 Web & Mobile Delivery
N/A — funzionalità a piattaforma singola.

## 7. Business Rules

| ID | Rule | Applies to (stories) | Platform | Source decision |
|---|---|---|---|---|
| BR-01 | Nessuna nuova forma entra senza test di chiusura | tutte | Desktop | D-03 |
| BR-02 | `body`, `sil` e `along` sono nel nucleo | US-02, US-03, US-05 | Desktop | D-23 |
| BR-03 | Una primitiva nuova elimina almeno un builtin o rende almeno 5 volte | US-02..US-09 | Desktop | D-21 |
| BR-04 | Stessa sorgente e stesso seme danno lo stesso hash | tutte | Desktop | — |
| BR-05 | Le soglie di fedeltà si fissano dopo il primo risultato di ogni banco e poi solo si stringono | US-11 | Desktop | D-22 |
| BR-06 | Le scansioni di riferimento hanno licenza libera e fonte registrata | US-11 | Desktop | D-26 |

## 8. Information Captured

| Field | Description | Personal or sensitive? |
|---|---|---|
| Mesh di riferimento (scansione di un volto) | Può ritrarre una persona reale | Yes |

Si usa solo una scansione pubblicata con consenso e licenza libera; mai il volto di una persona identificabile senza consenso scritto.

## 9. Messages & Errors

| ID | Trigger (story) | Message the user sees | Where (web) | Where (mobile) |
|---|---|---|---|---|
| MSG-01 | US-04 AC-04 | Landmark `@{nome}` non definito. Disponibili: {elenco}. | Terminale e diagnostica | N/A — nessuna versione mobile |
| MSG-02 | US-05 AC-03 | Il tratto si auto-interseca vicino a {posizione}: riduci `w` o aggiungi un punto al percorso. | Terminale e diagnostica | N/A — nessuna versione mobile |
| MSG-03 | US-10 AC-03 | La mesh importata ha {n} bordi liberi. Importala con `repair: true` se vuoi la riparazione. | Terminale e diagnostica | N/A — nessuna versione mobile |

## 10. Notifications
N/A — strumento locale senza notifiche.

## 11. Who Can Do What
N/A — strumento locale senza account né ruoli.

## 12. Dependencies & Assumptions
- **Depends on** — [M1](mesh-chiuse.md); [meshing adattivo](alta-fedelta.md); `sym`, `soft` e unità implicite di [M2](linguaggio-conciso.md) per la sintassi 2.0 (i prototipi 1.x non aspettano); file dei banchi e baseline ([Fondamenta](fondamenta.md), US-08).
- **Assumptions** — sezioni a superellisse bastano per la testa; dove non bastano (orecchie, narici) si usano sezione `poly`, booleane e `along`.

## 13. Open Questions

| # | Question | Owner | Blocks | Due |
|---|---|---|---|---|
| Q1 | Quale scansione di riferimento con licenza libera usare | Manutentore | US-11 AC-02 | prima del volto |
| Q2 | Convenzione dell'angolo θ (proposta: 0 sul lato frontale) | Manutentore | RFC di US-04 | prima della RFC |
| Q3 | Disegno dell'anteprima con la mappa di distanza | Manutentore | nessuna storia | — |
| Q4 | Forma della sezione `poly` (la roadmap la cita senza definirla) | Manutentore | RFC di US-02 | prima della RFC |

Nessuna questione blocca US-01.

## 14. Definition of Ready & Done

**Ready for build**
- [x] Every story has acceptance criteria, including a "something goes wrong" case
- [x] Every screen has a design link, or is logged as an open question
- [x] Business rules, messages, and notifications are written out (or `N/A — reason`)
- [x] Who-can-do-what is confirmed against the access model (N/A)
- [x] Personal/sensitive information is flagged in §8
- [x] No open question blocks the start of a Must story
- [x] Platform tagging and §6.3 complete (N/A, single platform)
- [ ] Reviewed with il manutentore

**Done**
- [ ] Behaviour matches every acceptance criterion
- [ ] User-facing wording matches §9
- [ ] Personal information is only visible to the right people
- [ ] **Exit criterion:** la testa di baseline a celle equivalenti a 0,2 mm si compila in ≤ 60 s e 2 GB; B-01, B-02 e B-03 raggiungono i token obiettivo con le soglie di fedeltà in CI; 0 parti aperte.
