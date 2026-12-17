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
| D-07 | `--allow-open-mesh` resta l'unico modo di esportare una mesh difettosa e copre tutti i difetti di D-05. Nessun file difettoso esce senza questo flag, nemmeno con `--lenient`. | Decisa | Coerenza con M1; delegata, 16 dic 2026 | M1 (BR-03) |
| D-08 | `sloth 1.x` riceve correzioni di sicurezza e di errori per 12 mesi dopo la 2.0. Nessuna nuova funzione. | Decisa | D-01; delegata, 16 dic 2026 | M6 |
| D-09 | Il bersaglio resta la stampa 3D. UV, texture, rig e animazione sono fuori dalla 2.0 e si valutano con una RFC dopo M3. | Decisa | Roadmap, decisione 2; delegata, 16 dic 2026 | M3, M6 |
| D-10 | Manifold in WebAssembly resta il motore di riferimento. Il comportamento osservabile è definito dalla suite di conformità e non dal motore, così un secondo motore è possibile. | Decisa | Roadmap, decisione 3; delegata, 16 dic 2026 | M3, M6 |
| D-11 | Prima della 2.0.0-rc si cerca l'anteriorità del marchio "Sloth" (TMview, UIBM, USPTO; classi 9 e 42). Se c'è conflitto, la rinomina avviene prima della 2.0. Il parere legale resta un'azione obbligatoria prima del rilascio 2.0: una scelta tecnica non lo sostituisce. | Decisa | Roadmap, decisione 4; delegata, 16 dic 2026 | M6 |
| D-12 | Specifica del linguaggio e suite di conformità sotto licenza `Apache-2.0`; l'implementazione resta `AGPL-3.0-only` o commerciale. Ha effetto dalla prima pubblicazione della specifica (M6); conviene includerla nel parere legale di D-11. | Decisa | M6; delegata, 16 dic 2026 | M6 |
| D-13 | Da `sculta` (GPL-3.0) si prendono solo le idee, mai il codice né i testi. Ogni funzione ispirata a `sculta` si descrive dal comportamento, con il contributo riscritto da zero. | Decisa | Roadmap | M4 |
| D-14 | Il prefisso dei codici diagnostici passa da `FRM-` (resto del vecchio nome) a `SLO-` nella 2.0. Nella 1.x i vecchi codici restano validi; la 2.0 li accetta come alias per un ciclo di rilascio. | Decisa | Baseline: 106 codici `FRM-`; delegata, 16 dic 2026 | M0, M6 |
| D-15 | La documentazione principale è in inglese; l'italiano è una traduzione mantenuta a parte con un controllo di allineamento in CI. | Decisa | Roadmap (M6); delegata, 16 dic 2026 | M6 |
| D-16 | L'estrazione dei campi (`field_*`) passa a meshing adattivo; la griglia densa resta come modalità `--mesher grid` per riprodurre i risultati 1.x. | Decisa | M3; delegata, 16 dic 2026 | M3 |
| D-17 | Eccezione alla geometria identica di M2: in `logo.sloth`, `mascot_sloth.sloth` e `gallery_low_poly_penguin.sloth` l'helper `sfaccettato` (sferette da 0,3 mm) è sostituito da `hull(punti)` senza compensare il gonfiore. Volume tra −2,9% e −3,1%, superficie spostata di circa 0,11-0,14 mm. | Eseguita | Manutentore, 15 dic 2026 | M1, M2 (US-01) |
| D-18 | Le unità sono implicite per file (`mm`, `deg`); i tipi dimensionali restano sempre verificati. Il tipo di `let`, `const` e `param` viene dagli usi nello stesso file; usi in conflitto sono un errore; l'inferenza non attraversa `use`; la migrazione toglie solo i suffissi ridondanti. Regole complete nella [RFC A1](rfc-a1-unita-implicite.md), accettata. | Decisa | Manutentore, 16 dic 2026 | M2 |
| D-19 | La forma canonica è la catena a punti; le forme prefisse restano alias per un ciclo di rilascio. | Decisa | Roadmap, decisione 6; delegata, 16 dic 2026 | M2 |
| D-20 | Nessun tipo `Shape`. Ogni primitiva ha un solo nome: restituisce `Field` dove la posizione richiede un `Field`, altrimenti `Solid`. Un `let` senza annotazione è `Solid` (per un campo: `: Field`). La conversione da `Field` a `Solid` è implicita dove serve un solido; il contrario mai. | Decisa | Roadmap, decisione 7; delegata, 16 dic 2026 | M2 |
| D-21 | Regola anti-gonfiaggio: una nuova primitiva elimina almeno un builtin o dimostra una resa di almeno 5 volte. Per la 2.0 al massimo 184 builtin visibili (il consolidamento misurato); 160 resta un obiettivo non bloccante. | Decisa | Roadmap, decisione 8; delegata, 16 dic 2026 | M2, M3, M5 |
| D-22 | La resa si misura con token lessicali e BPE e con i banchi B-01…B-13 in CI. | Decisa | Roadmap, decisione 9; delegata, 16 dic 2026 | M0–M5 |
| D-23 | `body`, `sil` e `along` sono nel nucleo; i kit anatomici sono in `std::anatomy`, scritti in Sloth. | Decisa | Roadmap, decisione 10; delegata, 16 dic 2026 | M3, M5 |
| D-24 | La Language Card è ≤ 3.000 token, generata dalla grammatica e compilata in CI. | Decisa | Roadmap, decisione 11; delegata, 16 dic 2026 | M2, M4 |
| D-25 | Default coerenti: primitive centrate, argomento tondo unico, `ellipse` a raggi, migrazione automatica. | Decisa | Roadmap, decisione 12; delegata, 16 dic 2026 | M2 |
| D-26 | Le immagini di riferimento non entrano nel repository senza licenza; `ref` punta a file locali. | Decisa | Roadmap, decisione 13; delegata, 16 dic 2026 | M4 |
| D-27 | `sloth fit` è deterministico, con seme e budget dichiarati, ed è una funzione Could. | Decisa | Roadmap, decisione 14; delegata, 16 dic 2026 | M4 |
| D-28 | Le forme brevi nascono dal corpus: minatore di idiomi, registro `docs/specs/idiomi.md`, scheda di audit per ognuno degli 11 moduli `std::*`. | Decisa | Roadmap, decisione 15; delegata, 16 dic 2026 | M2 |
| D-29 | Ogni parametro che varia lungo un asse o un percorso accetta una rampa `[a, b]`: modo unico, niente coppie `x`/`x_end`. | Decisa | Roadmap, decisione 16; delegata, 16 dic 2026 | M2 |
| D-30 | Selettori semantici e relazioni (`top`, `vertical`, `.on(x.top)`) al posto di campi e frame costruiti a mano. | Decisa | Roadmap, decisione 17; delegata, 16 dic 2026 | M2 |
| D-31 | Nel caso comune al massimo due argomenti espliciti per chiamata; i tagli sconfinano da soli; `repeat` sostituisce le dieci funzioni di pattern. | Decisa | Roadmap, decisione 18; delegata, 16 dic 2026 | M2 |
| D-32 | Il tokenizer BPE di riferimento è `o200k_base` (MIT), con il vocabolario versionato in `scripts/tokenizer/`. Serve a confrontare prima e dopo, non a contare i token di un modello specifico. | Decisa | D-22; delegata, 16 dic 2026 | M0, M2 |
| D-33 | La CI esegue macOS, con Linux e Windows, a ogni push e richiesta di modifica: il repository è pubblico e i runner standard sono gratuiti. Se diventa privato, macOS gira solo su `main` e nelle release. | Decisa | Delegata, 16 dic 2026 (Fondamenta, Q1) | M0 |
| D-34 | θ = 0 sul lato frontale (direzione −Y, come la vista `front`), crescente in senso antiorario visto dal lato positivo dell'asse, in gradi. Per un asse Y lo zero è +Z; per un asse X è −Y. | Decisa | Delegata, 16 dic 2026 (Forme parametriche, Q2) | M3 |
| D-35 | Una riga `z: poly [[x, y], ...]` di `body` dà il contorno completo nel riferimento locale della sezione: almeno 3 punti, antiorario, senza auto-intersezioni, altrimenti errore con la riga. Si ricampiona per lunghezza d'arco a partire da θ = 0. | Decisa | Delegata, 16 dic 2026 (Forme parametriche, Q4) | M3 |
| D-36 | Il riferimento per il volto è una testa sintetica esportata da una versione ufficiale e non modificata di MakeHuman (esportazione CC0), salvata con versione e parametri. Nessuna scansione di persone. | Decisa | Delegata, 16 dic 2026 (Forme parametriche, Q1) | M3 |
| D-37 | Lo studio ha un solo pannello laterale con le schede "Diagnostica" e "Ispeziona": elenco per parte, clic per inquadrare ed evidenziare, stessi dati JSON della CLI. La mappa di distanza è un livello attivabile nel viewport, con scala in mm. | Decisa | Delegata, 16 dic 2026 (Mesh chiuse, Q4; Forme, Q3; Strumenti, Q1) | M1, M3, M4 |
| D-38 | I moduli `std` scritti in Sloth stanno in `std/*.sloth`, sono incorporati nel binario e si importano con `use std::<modulo>::*;`. Non leggono disco né rete; la CI li compila e vieta nomi doppi con i builtin. | Decisa | Delegata, 16 dic 2026 (Kit semantici, Q1) | M5 |
| D-39 | Le release si firmano con Sigstore senza chiavi di lunga durata (identità OIDC della pipeline), con checksum e SBOM CycloneDX. | Decisa | Delegata, 16 dic 2026 (Standard 2.0, Q2) | M6 |
| D-40 | Una rampa `[a, b]` va dal minimo al massimo del soggetto lungo l'asse, o dall'inizio alla fine di un percorso. La migrazione converte solo se la geometria resta identica. | Decisa | Delegata, 16 dic 2026 (Linguaggio conciso, Q2) | M2 |
| D-41 | La linea di base del benchmark usa il modello `claude-sonnet-5-5`, 5 ripetizioni per compito e seme 1 per l'harness. Cambiare modello richiede di rifare le misure di 1.x e 2.0 insieme. | Decisa | Delegata, 16 dic 2026 (Strumenti, Q2) | M4 |
| D-42 | Le licenze `ISC` e `BSD-3-Clause` sono consentite in `deny.toml`: sono permissive e richiedono di conservare le note di attribuzione. | Decisa | Delegata, 16 dic 2026 (Baseline) | M0 |
| D-43 | Unità implicite (A1): l'inferenza riscrive l'AST prima di risolutore e type checker; segue lambda, `armature`, `pose` e `warp`; un `--set` senza unità vale nell'unità implicita del file del `param`. | Proposta | RFC A1, BR-02 | M2 |
| D-44 | `.at(...)`, `.color(...)` e `#colore` (A2, A3) sono riscritture sintattiche dopo il parsing e prima del risolutore, per file `sloth 2.0;`: nessun builtin nuovo, stesso `ir_hash` della forma 1.x. `.at` completa gli assi omessi con 0; un solo argomento non lista è l'asse x, per un vettore si scrive `by:`. Il formattatore conserva le forme brevi; `fmt --migrate` le usa solo se verificate. Regole nella [RFC A2/A3](rfc-a2-a3-posizione-colore.md). | Proposta | RFC A2/A3, BR-02, D-19, D-21 | M2 |
| D-45 | Tabelle compatte (A8): `rows { 1 2 3; 4 5 6 }` è una lista di liste di numeri, riscritta dopo il parsing come A2/A3. Celle solo numeriche (con segno e unità), righe della stessa larghezza, `rows` contestuale e non riservata. `fmt --migrate` converte le liste letterali con verifica. Regole nella [RFC A8](rfc-a8-tabelle-compatte.md). | Proposta | RFC A8, BR-02, D-44 | M2 |

## Come si cambia una decisione

1. Si apre una modifica a questo file con il motivo e gli effetti sulle specifiche collegate.
2. Il manutentore la approva (D-06).
3. Nello stesso cambiamento si aggiornano le regole `BR-xx` che citano la decisione.
