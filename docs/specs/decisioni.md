# Registro delle decisioni

Ogni regola delle specifiche che richiede una scelta rimanda a una decisione di questo registro (`D-xx`). Stato: **Decisa** (presa dal manutentore o delegata e registrata), **Proposta** (scelta consigliata, in vigore finché il manutentore non la cambia, senza bloccare storie "Must"), **Eseguita** (decisa e già applicata nel repository).

Ultimo aggiornamento: 16 dicembre 2026.

| ID | Decisione | Stato | Fonte | Usata da |
|---|---|---|---|---|
| D-01 | `sloth 2.0` può rompere la compatibilità con `sloth 1.x`. Ogni rottura è elencata nella guida di migrazione e coperta da `sloth fmt --migrate`. | Decisa | Manutentore, 15 dic 2026 | M2, M6 |
| D-02 | L'esempio con un personaggio di terzi è stato rinominato in `examples/mech_statue.sloth` (parte `MechStatue`), con i riferimenti al marchio tolti da titolo, descrizione, commenti e identificatori. La geometria è invariata (STL identico, escluso il nome nell'intestazione). | Eseguita | Manutentore, 15 dic 2026 | Roadmap (rischi) |
| D-03 | Nessuna soglia di bordi aperti tollerati: l'esportazione di una parte con anche un solo bordo libero è bloccata. Sostituisce il limite attuale di 32. (Era Q2.) | Decisa | Delegata al giudizio tecnico, 15 dic 2026 | M1 (BR-01) |
| D-04 | Con più parti, se una sola è difettosa la build non produce file per nessuna parte (esportazione atomica). (Era Q3.) | Decisa | Delegata, 15 dic 2026 | M1 (BR-02) |
| D-05 | Le auto-intersezioni, i bordi non-manifold, i triangoli degeneri e l'orientamento incoerente bloccano l'esportazione come i bordi aperti. (Era Q5.) | Decisa | Delegata, 15 dic 2026 | M1 (BR-04) |
| D-06 | Il manutentore del progetto approva le specifiche e decide le questioni aperte finché non esiste un comitato (vedi M6). (Era Q1.) | Decisa | Roadmap | tutte |
| D-07 | `--allow-open-mesh` resta l'unico modo di esportare una mesh difettosa e copre tutti i difetti di D-05. Nessun file difettoso esce senza questo flag, nemmeno con `--lenient`. | Proposta | Coerenza con M1 | M1 (BR-03) |
| D-08 | `sloth 1.x` riceve correzioni di sicurezza e di errori per 12 mesi dopo la 2.0. Nessuna nuova funzione. | Proposta | D-01 | M6 |
| D-09 | Il bersaglio resta la stampa 3D. UV, texture, rig e animazione sono fuori dalla 2.0 e si valutano con una RFC dopo M3. | Proposta | Roadmap, decisione 2 | M3, M6 |
| D-10 | Manifold in WebAssembly resta il motore di riferimento. Il comportamento osservabile è definito dalla suite di conformità e non dal motore, così un secondo motore è possibile. | Proposta | Roadmap, decisione 3 | M3, M6 |
| D-11 | Prima della 2.0 si verifica il marchio "Sloth" (ricerca di anteriorità e di nomi in conflitto nelle classi software). Se c'è conflitto, la rinomina avviene prima della 2.0 e non dopo. Serve un parere legale: non è una decisione tecnica. | Proposta | Roadmap, decisione 4 | M6 |
| D-12 | Specifica del linguaggio e suite di conformità sotto licenza `Apache-2.0`; l'implementazione resta `AGPL-3.0-only` o commerciale. Permette implementazioni di terzi senza obbligo di copyleft. | Proposta | M6 | M6 |
| D-13 | Da `sculta` (GPL-3.0) si prendono solo le idee, mai il codice né i testi. Ogni funzione ispirata a `sculta` si descrive dal comportamento, con il contributo riscritto da zero. | Decisa | Roadmap | M4 |
| D-14 | Il prefisso dei codici diagnostici passa da `FRM-` (resto del vecchio nome) a `SLO-` nella 2.0. Nella 1.x i vecchi codici restano validi; la 2.0 li accetta come alias per un ciclo di rilascio. | Proposta | Baseline: 106 codici `FRM-` | M0, M6 |
| D-15 | La documentazione principale è in inglese; l'italiano è una traduzione mantenuta a parte con un controllo di allineamento in CI. | Proposta | Roadmap (M6) | M6 |
| D-16 | L'estrazione dei campi (`field_*`) passa a meshing adattivo; la griglia densa resta come modalità `--mesher grid` per riprodurre i risultati 1.x. | Proposta | M3 | M3 |
| D-17 | Eccezione alla geometria identica di M2: in `logo.sloth`, `mascot_sloth.sloth` e `gallery_low_poly_penguin.sloth` l'helper `sfaccettato` (sferette da 0,3 mm) è sostituito da `hull(punti)` senza compensare il gonfiore. Volume tra −2,9% e −3,1%, superficie spostata di circa 0,11-0,14 mm. | Eseguita | Manutentore, 15 dic 2026 | M1, M2 (US-01) |
| D-18 | Le unità sono implicite per file (`mm`, `deg`); i tipi dimensionali restano sempre verificati. | Proposta | Roadmap, decisione 5 | M2 |
| D-19 | La forma canonica è la catena a punti; le forme prefisse restano alias per un ciclo di rilascio. | Proposta | Roadmap, decisione 6 | M2 |
| D-20 | `Solid` e `Field` si unificano in `Shape`; la rappresentazione la sceglie il compilatore, mai in silenzio. | Proposta, soggetta a prototipo | Roadmap, decisione 7 | M2 |
| D-21 | Regola anti-gonfiaggio: una nuova primitiva elimina almeno un builtin o dimostra una resa di almeno 5 volte; obiettivo ≤ 160 builtin visibili. | Proposta | Roadmap, decisione 8 | M2, M3, M5 |
| D-22 | La resa si misura con token lessicali e BPE e con i banchi B-01…B-13 in CI. | Proposta | Roadmap, decisione 9 | M0–M5 |
| D-23 | `body`, `sil` e `along` sono nel nucleo; i kit anatomici sono in `std::anatomy`, scritti in Sloth. | Proposta | Roadmap, decisione 10 | M3, M5 |
| D-24 | La Language Card è ≤ 3.000 token, generata dalla grammatica e compilata in CI. | Proposta | Roadmap, decisione 11 | M2, M4 |
| D-25 | Default coerenti: primitive centrate, argomento tondo unico, `ellipse` a raggi, migrazione automatica. | Proposta | Roadmap, decisione 12 | M2 |
| D-26 | Le immagini di riferimento non entrano nel repository senza licenza; `ref` punta a file locali. | Proposta | Roadmap, decisione 13 | M4 |
| D-27 | `sloth fit` è deterministico, con seme e budget dichiarati, ed è una funzione Could. | Proposta | Roadmap, decisione 14 | M4 |
| D-28 | Le forme brevi nascono dal corpus: minatore di idiomi, registro `docs/specs/idiomi.md`, scheda di audit per ognuno degli 11 moduli `std::*`. | Proposta | Roadmap, decisione 15 | M2 |
| D-29 | Ogni parametro che varia lungo un asse o un percorso accetta una rampa `[a, b]`: modo unico, niente coppie `x`/`x_end`. | Proposta | Roadmap, decisione 16 | M2 |
| D-30 | Selettori semantici e relazioni (`top`, `vertical`, `.on(x.top)`) al posto di campi e frame costruiti a mano. | Proposta | Roadmap, decisione 17 | M2 |
| D-31 | Nel caso comune al massimo due argomenti espliciti per chiamata; i tagli sconfinano da soli; `repeat` sostituisce le dieci funzioni di pattern. | Proposta | Roadmap, decisione 18 | M2 |
| D-32 | Il tokenizer BPE di riferimento è `o200k_base` (MIT), con il vocabolario versionato in `scripts/tokenizer/`. Serve a confrontare prima e dopo, non a contare i token di un modello specifico. | Proposta | D-22 | M0, M2 |

## Come si cambia una decisione

1. Si apre una modifica a questo file con il motivo e gli effetti sulle specifiche collegate.
2. Il manutentore la approva (D-06).
3. Nello stesso cambiamento si aggiornano le regole `BR-xx` che citano la decisione.
