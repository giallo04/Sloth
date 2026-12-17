# M2. Sintassi 2.0 e operazioni a intento

| | |
|---|---|
| **Status** | Bozza da rivedere. Ready for build: US-01, US-16 e US-18; le leve 2.0 partono ognuna dopo la propria RFC. RFC A1, A2/A3 e A8 accettate e implementate |
| **Owner** | Manutentore del progetto (D-06) |
| **Platforms** | Singola: desktop (compilatore, formattatore, studio, server per assistenti) |
| **Milestone** | M2 della [Roadmap](../../Roadmap.md) |
| **Last updated** | 17 dicembre 2026 |

Stato di partenza in [baseline.md](baseline.md), idiomi misurati in [idiomi.md](idiomi.md). La 2.0 può rompere la compatibilità (D-01), a patto di migrazione automatica.

## 1. Feature Summary
Chi scrive modelli, a mano o tramite un assistente AI, dichiara intenzioni invece di trascrivere numeri: meno testo per la stessa geometria, in ogni modulo, e i file 1.x si convertono da soli.

## 2. Feature Story
- **Problem today** — Gli esempi usano quasi solo chiamate annidate (279 contro 56 catene) e ripetono unità, nomi e conversioni. Lo stesso spreco compare in ogni modulo `std::*`. L'esempio mediano è di 1.035 token, la ricetta mediana di 55.
- **What changes** — Fase 0: guida ed esempi usano le forme concise già valide. Poi `sloth 2.0`: sintassi senza cerimonia (leve A) e operazioni a intento (leve O), scelte sul corpus con il minatore di idiomi.
- **Success measures** — Almeno 40% di token in meno sulla mediana di ogni dominio dei banchi, a geometria identica (salvo D-17); al massimo due argomenti espliciti mediani per chiamata; 100% dei file 1.x migrati.

## 3. Personas

| Persona | Description | Main platform |
|---|---|---|
| Maker | Scrive e legge modelli a mano | Desktop |
| Assistente AI | Genera modelli: meno token significa meno costo ed errori | Desktop |
| Manutentore | Approva le RFC sulla base delle misure | Desktop |

## 4. Scope

**In scope**
- Leve di sintassi A1–A10 e operazioni a intento O1–O8 della roadmap.
- Minatore di idiomi, audit degli 11 moduli `std::*`, consolidamento dei builtin.
- `sloth fmt --migrate`, dichiarazione `sloth 2.0;`, Language Card, costo in token visibile.
- Vincite rapide in una 1.x minore.

**Out of scope**

| Item | Covered by / reason |
|---|---|
| `body`, `sil`, `along`, coordinate di superficie | [Forme parametriche](forme-parametriche.md) |
| Meshing adattivo (prerequisito di US-11) | [Meshing adattivo](alta-fedelta.md) |
| Kit semantici | [Kit semantici](kit-semantici.md) |
| Specifica formale della grammatica | [Standard 2.0](standard-2-0.md) |
| Macro definite dall'utente | Non pianificate: richiedono una RFC separata dopo la 2.0 |

## 5. User Stories & Acceptance Criteria

### US-01 — Come maker, la guida mostra la forma più breve che già funziona
- **Priority:** Must (fase 0)

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | i 72 file di esempi e ricette | li riscrivo con metodi e liste | ogni file produce lo stesso `ir_hash` o, se l'albero cambia, una distanza di Chamfer sotto 0,001 mm |
| AC-02 | Something goes wrong | una riscrittura che cambia la geometria | il test di equivalenza gira | fallisce e indica file e parte |
| AC-03 | Happy path | `docs/language.md` | lo leggo | il primo esempio di ogni capitolo usa la forma a metodi |

### US-02 — Come maker, scrivo i numeri senza unità (A1)
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | `sloth 2.0;` e `[14, -2.5, 16.5]` dove è atteso un vettore posizione | lo compilo | equivale a `[14mm, -2.5mm, 16.5mm]` |
| AC-02 | Happy path | `unit cm;` in testa al file | compilo `box(2)` | il lato è 20 mm |
| AC-03 | Something goes wrong | un `let` senza unità usato sia come lunghezza sia come angolo | lo compilo | errore che indica i due usi |
| AC-04 | Something goes wrong | la somma di una lunghezza e un angolo | lo compilo | errore di dimensioni, come in 1.x |
| AC-05 | Happy path | `let r = 5; sphere(r: r)` | lo compilo | equivale a `sphere(r: 5mm)` |
| AC-06 | Happy path | `w * 0.5 + 2` con `w` lunghezza | lo compilo | `2` vale 2 mm, o 2 cm con `unit cm;` |
| AC-07 | Something goes wrong | una libreria con `const R = 5;` senza usi dimensionali, e un file che la usa come raggio | lo compilo | errore che propone `5mm` nella libreria |
| AC-08 | Happy path | un file 1.x con suffissi `mm` e `deg` | eseguo `sloth fmt --migrate` | toglie solo i suffissi ridondanti e l'`ir_hash` non cambia |
| AC-09 | Happy path | `sphere(r: 10 / 2)` | lo compilo | il raggio è 5 mm |
| AC-10 | Something goes wrong | `let n = 5;` usato come raggio e come estremo di un intervallo | lo compilo | errore che indica i due usi |

### US-03 — Come maker, scrivo una catena con posizione e colore in linea (A2, A3)
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | `sphere(2.8).at(14, -2.5, 16.5).color(#8a6242)` | lo compilo | stesso `ir_hash` della forma 1.x con `move` e `paint` |
| AC-02 | Happy path | `.at(x: 14)` | lo compilo | gli assi omessi valgono zero |
| AC-03 | Something goes wrong | `#8a62` | lo compilo | errore che indica il formato atteso |

### US-04 — Come maker, dichiaro simmetria e fusione liscia come ambiti (A4, A5)
- **Priority:** Should

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | `sym x { sphere(5.5).at(18, -30, 100) }` | lo compilo | ottengo la sfera e il suo specchio rispetto a x = 0 |
| AC-02 | Happy path | `soft(2) { testa + torso + braccia }` | lo compilo | equivale a `smooth_union` con `k: 2mm`; `-` e `&` sono differenza e intersezione lisce |
| AC-03 | Happy path | `hard { ... }` dentro `soft` | lo compilo | dentro `hard` le booleane sono nette |
| AC-04 | Something goes wrong | un'istruzione nel blocco che non produce una forma | lo compilo | errore che indica la riga e il tipo trovato |

### US-05 — Come maker, scrivo tabelle compatte e non incontro trappole (A8, A9)
- **Priority:** Should

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | righe `4.68 -32.82 41 ;` | le compilo | stessi punti della tabella 1.x |
| AC-02 | Happy path | `box(10)` in `sloth 2.0` | lo compilo | è centrato; `.ground()` lo appoggia su z = 0 (D-25) |
| AC-03 | Something goes wrong | una riga di tabella con un valore in meno | la compilo | errore con riga e numero di valori attesi |
| AC-04 | Something goes wrong | una delle trappole 1.x elencate in A9 | la compilo in 2.0 | la diagnostica propone la forma corretta |

### US-06 — Come maker, faccio variare un valore con una rampa (O1)
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | `tube(path, r: [3, .8])` | lo compilo | il raggio va da 3 a 0,8 mm lungo l'arco del percorso |
| AC-02 | Happy path | `[a, b@.4, c]` | lo compilo | il valore vale `b` al 40% dell'asse |
| AC-03 | Something goes wrong | un nodo fuori da 0–1 o non crescente | lo compilo | errore che indica il nodo |
| AC-04 | Something goes wrong | una rampa su un parametro che non può variare | la compilo | errore con l'elenco dei parametri che la accettano |

### US-07 — Come maker, scelgo geometria e posizioni per nome (O2, O3)
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | `s.fillet(1, edges: vertical & outer)` | lo compilo | raccorda gli stessi bordi del campo `edges()` equivalente |
| AC-02 | Happy path | `b.on(a.top)` | lo compilo | `b` poggia sulla faccia superiore di `a` |
| AC-03 | Something goes wrong | un selettore che non seleziona nulla | lo compilo | errore con i selettori validi per quel solido |

### US-08 — Come maker, scrivo fori, tasche, gusci e incisioni come intenzioni (O4, O8)
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | `base.hole(d: 4)` | lo compilo | foro passante, senza facce coincidenti e senza `depth` o `move` scritti a mano |
| AC-02 | Happy path | `.hole(M3, at: corners(6), depth: 3)` | lo compilo | quattro fori per vite M3 a 6 mm dai bordi |
| AC-03 | Happy path | `.engrave("A1", on: top, depth: .8)` | lo compilo | il frame si ricava dalla faccia |
| AC-04 | Something goes wrong | un default non ricavabile dalla geometria | compilo senza scriverlo | errore che nomina il parametro mancante, mai un valore inventato |

### US-09 — Come maker, ripeto e deformo con un solo modo (O5, O6)
- **Priority:** Should

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | `s.repeat(6, around: z)` | lo compilo | stesso risultato di `polar_pattern` |
| AC-02 | Happy path | `s.repeat(40, on: superficie, seed: 1)` due volte | confronto | stesso hash |
| AC-03 | Happy path | `box(6, 6, 20).twist(90)` | lo compilo | torsione sull'intera estensione, centrata sul riquadro |
| AC-04 | Something goes wrong | `repeat` con due layout insieme | lo compilo | errore che chiede di sceglierne uno |

### US-10 — Come maker, scrivo `sphere` e il linguaggio sceglie solido o campo (A6)
- **Priority:** Could (la leva più rischiosa; forma ristretta da D-20)

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | `sphere` dove è atteso un campo | lo compilo | risultato identico a `field_sphere` |
| AC-02 | Happy path | `part` che restituisce un campo | la compilo | la conversione in solido è implicita |
| AC-03 | Something goes wrong | un contesto in cui la scelta è ambigua | lo compilo | errore che chiede di annotare il tipo, mai una scelta silenziosa |

### US-11 — Come maker, non scrivo la risoluzione (A7)
- **Priority:** Should (dopo il meshing adattivo)

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | un file senza `cell:` né `quality:` | lo compilo | la cella si ricava dalla caratteristica più piccola dichiarata e dal `budget` |
| AC-02 | Something goes wrong | un `budget` di triangoli insufficiente | lo compilo | errore con stima e rimedio, mai un troncamento |

### US-12 — Come maker, i miei file 1.x si convertono da soli
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | un file `sloth 1.2;` | eseguo `sloth fmt --migrate` | ottengo un file `sloth 2.0;` con la stessa geometria |
| AC-02 | Something goes wrong | un costrutto non migrabile in automatico | eseguo `--migrate` | il file non cambia e leggo riga, motivo e modifica manuale suggerita |
| AC-03 | Happy path | un file già 2.0 | eseguo `--migrate` | nessuna modifica |
| AC-04 | Happy path | `--migrate --check` | lo eseguo in CI | esce con 1 se la migrazione cambierebbe qualcosa |

### US-13 — Come manutentore, le forme brevi nascono dal corpus (E6)
- **Priority:** Must

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | una cartella di file `.sloth` | eseguo il minatore | classifica i sottoalberi ripetuti per `token × occorrenze` e riporta gli argomenti espliciti mediani |
| AC-02 | Happy path | un idioma sopra la soglia di D-28 | leggo `idiomi.md` | ha una RFC o un rifiuto motivato |
| AC-03 | Happy path | gli 11 moduli `std::*` | leggo `idiomi.md` | ognuno ha una scheda di audit |
| AC-04 | Something goes wrong | un file che non compila nel corpus | eseguo il minatore | lo nomina e continua con gli altri |

### US-14 — Come assistente AI, ho un contesto piccolo e vedo il costo (E1, E2)
- **Priority:** Should

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | `sloth docs --card` | lo eseguo | al massimo 3.000 token BPE, con ogni esempio compilato in CI (D-24) |
| AC-02 | Happy path | `sloth tokens` su un file | lo eseguo | token lessicali e BPE per file, parte e tabella |
| AC-03 | Something goes wrong | una Card che supera il limite | la CI gira | il job fallisce indicando il conteggio |

### US-15 — Come maker, ho meno builtin da ricordare
- **Priority:** Should

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | i builtin dopo il consolidamento | li conto | al massimo 184 visibili (D-21) |
| AC-02 | Happy path | un nome deprecato | lo compilo | funziona come alias con l'avviso `SLO-D0001` |
| AC-03 | Something goes wrong | una nuova primitiva che non elimina builtin e non rende almeno 5 volte | la propongo | la RFC viene respinta (D-21) |

### US-16 — Come maker, ho le vincite rapide già in una 1.x
- **Priority:** Should

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | `hull` su una lista di punti | lo compilo | solido convesso chiuso (presente nel repository) |
| AC-02 | Happy path | `sloth tokens` | lo eseguo | conteggio lessicale come `measure_baseline.py` (presente nel repository) |
| AC-03 | Happy path | sezioni con numero di punti diverso lungo un percorso | uso `loft` | si ricampionano da sole (presente nel repository) |
| AC-04 | Something goes wrong | meno di 4 punti, o tutti complanari, in `hull` | lo compilo | errore `E5310` |

### US-17 — Come assistente AI, ricevo suggerimenti verso la forma breve (E5)
- **Priority:** Should

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | una chiamata annidata di tre trasformazioni | eseguo `check` | un suggerimento `SLO-I0002` mostra la catena equivalente |
| AC-02 | Something goes wrong | il suggerimento produrrebbe un albero diverso | eseguo `check` | non viene emesso |

### US-18 — Come manutentore, la fase 0 parte dal minatore come script
- **Priority:** Must (fase 0)

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | cookbook, esempi e cartelle locali | eseguo `scripts/mine_idioms.py` | ottengo la classifica per costo |
| AC-02 | Something goes wrong | una cartella inesistente | lo eseguo | esce con codice diverso da 0 e la nomina |

### US-19 — Come maker, poso una figura dai landmark e scrivo liste per espressione (O7, A10)
- **Priority:** Could

| AC | Type | Given | When | Then |
|---|---|---|---|---|
| AC-01 | Happy path | `.pose(@gomito.R: rot(40))` | lo compilo | ruota l'articolazione senza elenco di segmenti (dopo i landmark di M3) |
| AC-02 | Happy path | `union(for i in 0..8 { sphere(1).at(i * 3) })` | lo compilo | equivale alla forma con `map` e `range` |
| AC-03 | Something goes wrong | un landmark inesistente | lo compilo | errore con l'elenco dei landmark |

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
| BR-01 | Ogni scorciatoia ha una forma espansa equivalente e un test di equivalenza sull'hash dell'IR | US-02..US-11 | Desktop | — |
| BR-02 | Nessuna scorciatoia sceglie il significato in silenzio: se è ambiguo, errore | US-02, US-10 | Desktop | D-18, D-20 |
| BR-03 | La versione del linguaggio sta nella prima riga; un compilatore 2.x legge anche `sloth 1.x;` con avviso | US-12 | Desktop | D-01 |
| BR-04 | Una leva entra nella 2.0 solo con una RFC accettata, esempi prima/dopo e misura dei token risparmiati | US-02..US-11, US-15, US-19 | Desktop | D-06 |
| BR-05 | La metrica sono i token lessicali di `measure_baseline.py`; i BPE si aggiungono con il tokenizer versionato | tutte | Desktop | D-22 |
| BR-06 | La geometria di riferimento è quella successiva a D-17 | US-01, US-12 | Desktop | D-17 |
| BR-07 | La catena è la forma canonica; le forme prefisse restano alias per un ciclo di rilascio | US-03 | Desktop | D-19 |
| BR-08 | Nel caso comune al massimo due argomenti espliciti per chiamata | US-06..US-09 | Desktop | D-31 |
| BR-09 | Rampe, selettori, sconfinamento automatico e `repeat` valgono allo stesso modo in tutti i moduli | US-06..US-09 | Desktop | D-29, D-30, D-31 |

## 8. Information Captured
N/A — nessun dato personale. Il corpus privato letto dal minatore non lascia la macchina.

## 9. Messages & Errors

| ID | Trigger (story) | Message the user sees | Where (web) | Where (mobile) |
|---|---|---|---|---|
| MSG-01 | US-12 | Questa scrittura richiede `sloth 2.0;`. Esegui `sloth fmt --migrate`. | Terminale e diagnostica | N/A — nessuna versione mobile |
| MSG-02 | US-12 AC-02 | Riga {n}: non migrabile in automatico ({motivo}). Modifica a mano così: {suggerimento}. | Terminale | N/A — nessuna versione mobile |
| MSG-03 | US-10 AC-03 | `sphere` è ambigua qui: indica se serve un solido o un campo. | Terminale e diagnostica | N/A — nessuna versione mobile |
| MSG-04 | US-02 AC-07 | `{nome}` non ha unità: scrivi `{valore}mm` dove è dichiarato, o annota il tipo. | Terminale e diagnostica | N/A — nessuna versione mobile |
| MSG-05 | US-02 AC-03 | `{nome}` è usato come lunghezza (riga {a}) e come angolo (riga {b}): aggiungi l'unità o usa due nomi. | Terminale e diagnostica | N/A — nessuna versione mobile |

## 10. Notifications
N/A — strumento locale senza notifiche.

## 11. Who Can Do What
N/A — strumento locale senza account né ruoli.

## 12. Dependencies & Assumptions
- **Depends on** — formattatore (`sloth-syntax`) e risolutore (`sloth-resolve`); registro dei builtin come fonte unica ([Fondamenta](fondamenta.md), US-04); file dei banchi e baseline ([Fondamenta](fondamenta.md), US-08); [meshing adattivo](alta-fedelta.md) per US-11; landmark di [Forme parametriche](forme-parametriche.md) per US-19 AC-01.
- **Assumptions** — le forme concise non rallentano la compilazione di più del 5%; le leve A1–A5 bastano anche se la RFC boccia A6.

## 13. Open Questions

Nessuna aperta.

- Q1, chiusa con D-20: la primitiva unica si fa in forma ristretta, senza tipo `Shape` (US-10 resta Could).
- Q2, chiusa con D-40: la rampa parte dall'estremo, non dal centro.
- Q3, chiusa con D-32: tokenizer `o200k_base`.

## 14. Definition of Ready & Done

**Ready for build**
- [x] Every story has acceptance criteria, including a "something goes wrong" case
- [x] Every screen has a design link, or is logged as an open question (N/A)
- [x] Business rules, messages, and notifications are written out (or `N/A — reason`)
- [x] Who-can-do-what is confirmed against the access model (N/A)
- [x] Personal/sensitive information is flagged in §8 (N/A)
- [x] No open question blocks the start of a Must story
- [x] Platform tagging and §6.3 complete (N/A, single platform)
- [ ] Reviewed with il manutentore

**Done**
- [ ] Behaviour matches every acceptance criterion
- [ ] User-facing wording matches §9
- [ ] **Exit criterion:** almeno 40% di token in meno sulla mediana di ogni dominio dei banchi (B-06 e B-08…B-13), del cookbook (oggi 55) e degli esempi (oggi 1.035), a geometria identica (salvo D-17), obiettivo esteso 50%; nessun banco peggiora; mediana degli argomenti espliciti ≤ 2; ogni modulo `std::*` ha la scheda di audit; `FRM-E4012` non esiste più; `sloth fmt --migrate` converte il 100% dei file 1.x; le trappole di A9 hanno una diagnostica.
