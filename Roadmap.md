# Sloth: Roadmap verso la 2.0

Aggiornata al 16 dicembre 2026. Ogni traguardo si chiude solo quando il suo **criterio di uscita** è misurato in CI, non quando il codice è scritto.

Documenti collegati: lo [stato di partenza misurato](docs/specs/baseline.md), il [registro delle decisioni](docs/specs/decisioni.md) e le [specifiche per traguardo](docs/specs/README.md). Le specifiche sono allineate a questa versione (vedi [Impatto sulle specifiche](#impatto-sulle-specifiche)); quelle nuove o riscritte sono bozze da rivedere.

> **Stato delle proposte.** Tutta la sintassi 2.0 mostrata qui è una **proposta, non ancora valida**. Ogni leva entra nella 2.0 con una RFC accettata, esempi prima/dopo e misura dei token risparmiati (D-06). Le cifre marcate "stima" vanno misurate in M0.

## In breve

La 1.x permette a un LLM di modellare. La 2.0 deve fargli scrivere **poco e bene**.

Un LLM spreca token e sbaglia quando deve *trascrivere numeri* (coordinate stimate a occhio, migliaia di punti). Rende al massimo quando deve *dichiarare intenzioni*: una larghezza, un arco, uno spessore, "sopra la fronte, a sinistra". Tutta la 2.0 sposta il lavoro dal primo caso al secondo.

Il sopracciglio è solo il sintomo più visibile. Lo stesso spreco compare in **ogni modulo `std::*`** (fori, raccordi, pattern, incisioni, deformazioni, colore, assiemi), solo meno appariscente. La 2.0 non si progetta quindi caso per caso, ma sugli **idiomi ricorrenti** e con un metodo uguale per tutte le operazioni (vedi [Dal caso singolo a tutte le operazioni](#dal-caso-singolo-a-tutte-le-operazioni)).

| # | Leva | Da (1.x) | A (2.0) | Effetto atteso |
|---|---|---|---|---|
| 1 | Unità implicite | `[14mm, -2.5mm, 16.5mm]` | `[14, -2.5, 16.5]` | meno token, niente più `E4012` |
| 2 | Una sola forma di scrittura | `paint(move(field_sphere(r: 2.8mm), by: p), color: c)` | `sphere(2.8).at(p).color(c)` | circa −40% di token lessicali sul caso tipico |
| 3 | Solido e campo unificati | `field_*`, `smooth_*`, `field_to_solid` | `sphere`, `soft(2) { a + b }` | da 244 a ≤ 184 builtin visibili |
| 4 | Risoluzione automatica | `cell:` e `quality:` ovunque | scelta dal compilatore, con budget dichiarato | niente parametri di griglia nel codice |
| 5 | Simmetria dichiarativa | dati scritti due volte | `sym x { ... }` | −50% sui dati simmetrici |
| 6 | **Rampe universali** | coppie di parametri (`r`/`r_end`, `thickness_end`, `grade_*`, `over`) | `[a, b]` ovunque un valore varia | −30% e meno parametri da ricordare |
| 7 | **Selettori e relazioni** | `edges(s, dir: "z")`, `frame([...])`, `anchor` | `vertical`, `top`, `.on(x.top)` | −50% e nessun campo da costruire |
| 8 | **Operazioni a intento** | `base - move(hole(d: 4mm, depth: wall + 1mm), by: [0mm, 0mm, -0.5mm])` | `base.hole(d: 4)` | −75% sul foro; tagli che sconfinano da soli |
| 9 | **Un solo `repeat`** | dieci funzioni di pattern | `s.repeat(6, around: z)` | un builtin al posto di dieci |
| 10 | Forme da sezioni e silhouette | tabelle di migliaia di punti | `body(...) { righe }`, `sil(front:, side:)` | testa e collo da ≈15.000 a ≤ 250 token (stima); alberi torniti e vasi nello stesso modo |
| 11 | **`along`**: profilo lungo un percorso, parametri che variano | `sweep`, `pipe`, `field_tube`, coordinate a mano | `along(path, w: [4, 6, 2.5], h: .9)` | sopracciglio, cavo, maniglia, guarnizione, ciocca con un solo costrutto |
| 12 | **`on:` su qualsiasi superficie** | frame e coordinate assolute | `.engrave(..., on: top)`, `along(..., on: testa)` | facce piane e forme organiche con la stessa sintassi |
| 13 | Coordinate di superficie e landmark | `[17.4, -35.2, 104.9]` | `(θ, z)`, `@eye.L`, `(u, v)` | posizioni che seguono la forma |
| 14 | Ciclo chiuso con la foto | l'LLM non vede l'errore | `trace`, `compare`, `fit`, `ref` | correzione guidata da misure |
| 15 | Contesto minimo e **minatore di idiomi** | `prompt.txt` di 82 KB, scorciatoie decise a intuito | Language Card ≤ 3.000 token, `sloth idioms` | le scorciatoie nascono dai dati |
| 16 | Kit semantici | si ricostruisce tutto da zero | `std::anatomy`, `std::mech` | una riga per organo o per organo meccanico |

## Dove vanno i token oggi

Misurato sul modulo testa della statua (file allegato; la linea palpebrale `pts_liner` è troncata e non è contata):

| Tabella | Anelli × punti | Punti |
|---|---|---|
| `pts_head` | 53 × 15 | 795 |
| `pts_neck` | 25 × 19 | 475 |
| `pts_lip_up` | 29 × 6 | 174 |
| `pts_lip_lo` | 29 × 6 | 174 |
| `pts_nose` | 10 × 7 | 70 |
| `pts_ala` | 5 × 14 | 70 |
| `pts_jaw_cut` | 2 × 14 | 28 |
| **Totale** | | **1.786 punti, circa 5.400 coordinate** |

Un punto come `[4.68mm,-32.82mm,41mm],` vale 12 token lessicali: il solo modulo pesa **dell'ordine di 20.000 token lessicali** (stima; i token BPE di un modello sono di più, perché ogni numero decimale si spezza). Le cause, tutte nel linguaggio e non nell'autore:

1. **Per un dettaglio fine esiste solo la tabella di punti.** Non c'è una primitiva per un sopracciglio, un labbro, una palpebra: l'LLM trascrive anelli di coordinate.
2. **Ogni numero porta l'unità.** `mm` ripetuto 5.400 volte non aggiunge informazione.
3. **La simmetria è nei dati, non nel linguaggio.** I due labbri elencano 29 anelli ciascuno; 14 sono copie speculari (48% del totale).
4. **Non si può dire "sopra la superficie di X".** Ogni dettaglio si posiziona in coordinate assolute ricavate a occhio dalla foto.
5. **Due mondi paralleli** (`Solid` e `Field`) e parametri di griglia (`cell`, `quality`) ovunque.
6. **Nessun ciclo di verifica con il riferimento:** l'errore si vede solo a render finito.
7. **Contesto enorme:** il prompt per gli LLM è di 82 KB (`docs/LLM/prompt.txt`).
8. **Trappole che costano tentativi:** `cylinder(10mm, 5mm)` è un diametro, `box` poggia su z = 0, `ellipse` ha due forme, `rotate` ha un ordine fisso.

## Dal caso singolo a tutte le operazioni

Il sopracciglio dimostra la causa, non esaurisce il problema. Un caso singolo suggerisce un'ipotesi; **il corpus decide**. Qui sotto la stessa misura su operazioni di moduli diversi, tutte prese dalla guida rapida (`docs/language.md`).

### Misura su 14 idiomi

Token lessicali con un lessicatore semplice (identificatori, numeri, stringhe, punteggiatura; le unità `mm` e `deg` contate a parte). Le forme 2.0 sono proposte e non ancora valide; il conteggio si ripete in M0 con `measure_baseline.py`.

| Operazione | 1.x | 2.0 (proposta) | Token |
|---|---|---|---|
| Raccordo dei soli spigoli verticali | `fillet(s, r: 1mm, edges: edges(s, dir: "z"))` | `s.fillet(1, edges: vertical)` | 20 → 10 |
| Raccordo a raggio variabile | `variable_fillet(s, 0.5mm, 2mm, from: 0mm, to: 10mm)` | `s.fillet([.5, 2], along: z)` | 20 → 14 |
| Pattern polare | `polar_pattern(move(cylinder(h: 5mm, d: 3mm), by: [10mm, 0mm, 0mm]), 6)` | `cylinder(5, d: 3).at(10).repeat(6, around: z)` | 33 → 22 |
| Pattern a griglia | `grid_pattern(s, nx: 4, ny: 3, dx: 10mm, dy: 8mm)` | `s.repeat(4, 3, step: [10, 8])` | 22 → 16 |
| Incisione su una faccia | `engrave(box(20mm), circle(d: 8mm), frame: frame([0mm, 0mm, 20mm]), depth: 0.8mm, cell: 0.5mm)` | `box(20).engrave(circle(d: 8), on: top, depth: .8)` | 42 → 22 |
| Scanalatura lungo un percorso | `panel_cut(box(20mm), path([[-10mm, 0mm, 20mm], [10mm, 0mm, 20mm]]), width: 1mm, depth: 0.6mm, cell: 0.5mm)` | `box(20).groove([[-10, 0], [10, 0]], on: top, w: 1, depth: .6)` | 50 → 33 |
| Torsione | `twist(box([6mm, 6mm, 20mm]), angle: 90deg, over: 20mm, center: [3mm, 3mm, 0mm])` | `box(6, 6, 20).twist(90)` | 39 → 13 |
| Reticolo | `lattice(box(20mm), period: 8mm, thickness: 1.5mm)` | `box(20).lattice(8, wall: 1.5)` | 18 → 13 |
| Fusione liscia | `field_to_solid(smooth_union(a, b, k: 3mm), cell: 0.5mm)` | `soft(3) { a + b }` | 19 → 9 |
| Colore | `paint(box(size: 10mm), color: rgb(0, 128, 255))` | `box(10).color(#0080ff)` | 21 → 9 |
| Posizione su una faccia | `attach(box(5mm), anchor(box(10mm), "top"))` | `box(5).on(box(10).top)` | 19 → 14 |
| Foro passante | `base - move(hole(d: 4mm, depth: wall + 1mm), by: [0mm, 0mm, -0.5mm])` | `base.hole(d: 4)` | 32 → 8 |
| Foro per vite M3 | `body - move(screw_hole("M3", depth: 3mm), by: [5mm, 5mm, 0mm])` | `body.hole(M3, at: [5, 5], depth: 3)` | 27 → 18 |
| Sfera con posizione e colore | `field_sphere(r: 2.8mm).move(by: [14mm, -2.5mm, 16.5mm]).paint(color: skin)` | `sphere(2.8).at(14, -2.5, 16.5).color(skin)` | 30 → 18 |

**Totale 392 → 219 token (−44%), mediana −37%.** Due conseguenze:

- Le sole abbreviazioni (unità, catena, nomi dei parametri) valgono circa **−26…−33%**. I guadagni grandi (**−50…−75%**) vengono dal **cancellare costrutti**: lo sconfinamento dei tagli scritto a mano (foro passante, −75%), `center` e `over` impliciti (torsione, −67%), le conversioni campo/solido (−53%), i campi-selettore (−50%), i frame (incisione, −48%).
- L'obiettivo di M2 è quindi **−40% misurato per dominio** (esteso −50%), e si raggiunge togliendo costrutti, non accorciando nomi.

### Sei sprechi che ritornano in ogni modulo

| Spreco | Dove compare | Rimedio |
|---|---|---|
| Valori che variano scritti come coppie di parametri | `variable_fillet`, `pipe(r:, r_end:)`, `lattice(thickness_end:, grade_*)`, `taper`, `twist`, `gradient` | rampe `[a, b]` (O1) |
| Selezionare geometria costruendo campi | `edges(s, dir:)`, `faces(...)`, `anchor`, `frame([...])` | parole-selettore (O2) |
| Posizione come coordinate o frame | `move(..., by: [...])`, `attach`, `place_on`, `mate_*` | relazioni (O3) |
| Cerimonia tecnica | `cell`, `quality`, `depth: wall + 1mm` con `move(-0.5mm)`, `field_to_solid`, `center`, `over` | default e sconfinamento automatici (A7, O4, O6) |
| Dati trascritti invece di parametri | tabelle di punti | `body`, `sil`, `along` (B) |
| Una ripetizione, dieci funzioni | `linear_pattern`, `polar_pattern`, `grid_pattern`, `hex_pattern`, `path_pattern`, `spherical_pattern`, `surface_pattern`, `scatter`, `scatter_surface`, `instances` | `repeat` (O5) |

### Il metodo, uguale per ogni operazione

1. **Scala dei tre livelli per ogni operazione.** Intento (una riga), parametri (poche righe), dati (la via d'uscita). Un'operazione che ha solo il livello dei dati è una lacuna del linguaggio. Esempio sui fori: `.hole(M3, at: corners(6))`, poi `.hole(d: 3.4, depth: 8, at: [x, y])`, poi sottrarre un `cylinder` spostato a mano.
2. **Minatore di idiomi.** `sloth idioms <cartella>` individua i sottoalberi ripetuti (clone detection sull'AST) in un corpus e li ordina per `token × occorrenze`. Gira in locale sul cookbook, sugli esempi e su cartelle dell'utente (i moduli di una statua, per dire): il corpus privato non lascia la macchina. Regola (D-28): un idioma con almeno 20 occorrenze, o presente in almeno 5 file, e costo di almeno 15 token riceve una RFC con forma breve oppure un rifiuto motivato nel registro `docs/specs/idiomi.md`.
3. **Scheda di audit per ogni modulo `std::*`.** Sono 11 (`core`, `enclosure`, `fasteners`, `features`, `geom2`, `measure`, `ops`, `pattern`, `shapes`, `spatial`, `tolerance`). Ogni scheda riporta idiomi trovati, forma breve, token prima e dopo, builtin eliminati e argomenti espliciti mediani per chiamata. Nessun modulo è "fatto" senza scheda.
4. **Budget di argomenti.** Nel caso comune ogni chiamata si scrive con al massimo due argomenti espliciti; il resto è derivato dal contesto (D-31).

## Punto di partenza (verificato sul codice)

| Area | Stato attuale |
|---|---|
| Chiusura mesh | Una mesh con al massimo 32 bordi aperti e nessuno spigolo non-manifold viene **esportata** con un semplice avviso. Misurato su 72 file (11 esempi e 61 ricette): 71 parti chiuse su 73, **2 aperte** (`mech_statue`, `gallery_low_poly_penguin`, 9 bordi liberi ciascuna). Dopo D-17 le parti chiuse sono 72 su 73 |
| Campi organici | Estrazione deterministica a marching tetrahedra su griglia di celle; limite predefinito di 8 milioni di celle |
| Dettaglio | Testa di 80 × 90 × 110 mm: a celle da 0,8 mm produce 381.756 triangoli (STL di 19 MB, circa 5 s). A 0,4 mm servono circa 14 milioni di celle, a 0,2 mm circa 110 milioni: entrambi oltre il limite predefinito |
| Concisione | Token mediani: 55 per ricetta del cookbook, 1.035 per esempio completo. La sintassi a metodi esiste già (56 catene contro 279 chiamate annidate negli esempi). `[10, 10, 10]mm` non è accettato |
| Superficie del linguaggio | 244 builtin alla stesura (245 al 18 dic 2026, con `hole_at`: D-59), molti alias (`cap`/`fill_hole`, `cut_plane`/`clip`, `pinch`/`crease`, `groove_along`/`panel_cut`) |
| Forme organiche di dettaglio | Solo composizione di primitive e campi, oppure tabelle di punti scritte a mano nel progetto dell'utente (`grid_solid`, `full_rings`) |
| Contesto per LLM | `docs/LLM/prompt.txt` di 82.459 byte, scritto a mano |
| Studio web | `sloth-serve` è un binario separato; il sottocomando `sloth serve` lo avvia (M0 US-03, 17 dic 2026) |
| CLI | Parsing e testi di aiuto scritti a mano, quindi soggetti a divergere |
| CI | Matrice Linux, macOS e Windows (D-33); toolchain letta da `rust-toolchain.toml`; job `docs-consistency` e `kit-example`. Era: matrice senza macOS e job `manifold` ridondante |
| Diagnostica | 106 codici distinti con il prefisso `FRM-`, resto del vecchio nome |

## Principi

1. **Corretto prima che ricco.** Nessuna nuova funzione geometrica entra senza test di chiusura.
2. **Un'unica fonte di verità** per registro dei builtin, aiuto della CLI, reference, grammatica e Language Card.
3. **Deterministico** su Linux, Windows e macOS.
4. **Compatibilità esplicita:** i cambi di sintassi passano da una nuova versione del linguaggio con migrazione automatica.
5. **Semantica prima delle coordinate.** Ogni numero scritto deve avere un significato (una larghezza, un angolo, uno spessore), non essere un punto trascritto.
6. **Un solo modo di scrivere una cosa.** Più forme equivalenti costano token, tentativi e coerenza.
7. **Il ciclo è chiuso.** Chi scrive (persona o LLM) deve poter misurare la distanza dal riferimento, non intuirla.
8. **Ogni aggiunta si paga.** Una nuova primitiva elimina almeno un builtin o dimostra una resa di almeno 5 volte (D-21).
9. **Il token è una risorsa misurata**, come il tempo e la memoria.
10. **Si generalizza dai dati, non dal caso singolo.** Una forma breve entra se il corpus mostra un idioma ricorrente e costoso (minatore di idiomi), e vale per tutte le operazioni dello stesso tipo.

## Come si misura: la resa

Il criterio non è "il linguaggio ha più funzioni" ma **quanta geometria corretta esce per token scritto**.

- **Token lessicali** (identificatori, numeri, stringhe, punteggiatura, commenti esclusi): la metrica già in `scripts/measure_baseline.py`.
- **Token BPE** con un tokenizer di riferimento versionato nel repository, per avvicinarsi al costo reale per un modello. Comando: `sloth tokens` (M2).
- **Fedeltà**: distanza di Chamfer e di Hausdorff dalla geometria di riferimento (la versione 1.x del banco, oppure una scansione con licenza libera).

I **banchi di resa** sono file reali, con baseline misurata prima di cambiare il linguaggio. Coprono **domini diversi** (organico, meccanica, pattern, testo, reticoli, assiemi), perché il linguaggio non deve diventare bravo solo a fare volti. I valori 1.x sono misurati: dettagli e limiti in [`baseline.md`](docs/specs/baseline.md#resa). I file sono elencati in `bench/banchi.json`.

| Banco | Contenuto | Baseline 1.x | Obiettivo 2.0 |
|---|---|---|---|
| B-01 | Sopracciglio dettagliato (spessore e altezza variabili, aderente alla fronte) | 2.176 token lessicali, 2.932 BPE | ≤ 60 token lessicali con `along`; ≤ 25 con il kit |
| B-02 | Labbro superiore e inferiore | 4.468 token lessicali, 5.770 BPE | ≤ 120 con `body`; ≤ 30 con il kit |
| B-03 | Testa e collo | 14.744 token lessicali, 18.623 BPE | ≤ 250 token; fedeltà soglia fissata dopo il primo risultato |
| B-04 | Mano posabile (palmo e cinque dita) | 539 token lessicali, 565 BPE | ≤ 120 |
| B-05 | Cappello con capelli da turnaround a tre viste | 582 token lessicali, 577 BPE | ≤ 250; IoU di silhouette ≥ 0,95 su tre viste |
| B-06 | Staffa meccanica con due fori e un filetto | 181 token lessicali, 190 BPE | −40% rispetto a 1.x |
| B-07 | Mascotte low-poly del cookbook | 1.476 token lessicali, 2.078 BPE | −50% |
| B-08 | Scatola con coperchio, quattro viti M3 agli angoli, etichetta incisa | 350 token lessicali, 359 BPE | −50%; ≤ 40 token con `std::mech` |
| B-09 | Pannello forato con pattern esagonale e bordo raccordato | 97 token lessicali, 107 BPE | −50%; ≤ 30 con `std::mech` |
| B-10 | Pezzo tornito (albero con gradini, gole e smussi) | 184 token lessicali, 197 BPE | −60% con `body` |
| B-11 | Maniglia curva a sezione variabile con fori di fissaggio | 330 token lessicali, 418 BPE | −60% con `along` |
| B-12 | Reticolo graduato dentro un volume con pareti | 107 token lessicali, 129 BPE | −50% con le rampe |
| B-13 | Assieme di tre parti con giochi e viti | 265 token lessicali, 279 BPE | −50% con le relazioni |

Le soglie di fedeltà si fissano dopo il primo risultato di ogni banco e poi si stringono soltanto. **Regola di uscita per dominio:** la mediana di ogni dominio raggiunge il proprio obiettivo e nessun banco peggiora.

## Il progetto della 2.0

### A. Sintassi: meno cerimonia, stesso significato (M2)

**A1. Unità implicite.** Il pragma `sloth 2.0;` fissa `mm` e `deg` come unità di file (`unit cm;` per cambiarle). Un numero nudo diventa `Length` o `Angle` **dove il tipo atteso è noto** (argomenti dei builtin, componenti di un vettore posizione). Le dimensioni fisiche restano verificate: non si somma una lunghezza a un angolo. Il tipo di un `let` viene dagli usi nello stesso file (`let x = 5; x + 2mm` vale 7 mm); se gli usi sono in conflitto, il compilatore non indovina: errore. Le unità esplicite (`2cm`) restano valide.

**A2. Forma canonica a catena, con modificatori in linea.** La catena si scrive da sinistra a destra, senza parentesi da richiudere: è anche la forma più naturale da generare. Il formattatore converte tutto in questa forma; le forme prefisse (`move(s, by:)`) restano accettate come alias per un ciclo di rilascio.

```sloth ignore: proposta o confronto 1.x/2.0, non ancora sorgente valido
// 1.x
let hand = field_sphere(r: 2.8mm).move(by: [14mm, -2.5mm, 16.5mm]).paint(color: skin);

// 2.0
let hand = sphere(2.8).at(14, -2.5, 16.5).color(skin);
```

Conteggio lessicale a mano: 34 token contro 21 (−38%). Gli assi omessi valgono zero (`.at(x: 14)`).

**A3. Colori letterali.** `#8a6242` al posto di `hex("#8a6242")`. `.color(c)` sostituisce `paint` e `material`.

**A4. Simmetria dichiarativa.** Il blocco `sym x { ... }` unisce ciò che contiene al proprio specchio rispetto a `x = 0`. I dati simmetrici si scrivono una volta sola (vedi B1).

```sloth ignore: proposta o confronto 1.x/2.0, non ancora sorgente valido
sym x { sphere(5.5).at(18, -30, 100).color(#3fb8c4) }   // occhio destro e sinistro
```

Il colore per lato (`.color(L: a, R: b)`) è una proposta Could.

**A5. Fusione liscia come ambito.** Dentro `soft(k) { ... }` gli operatori `+`, `-`, `&` diventano unione, differenza e intersezione lisce con raggio `k`; `hard { ... }` ripristina il comportamento netto. Sostituisce `smooth_union`, `smooth_difference`, `smooth_intersection` e `blend`.

```sloth ignore: proposta o confronto 1.x/2.0, non ancora sorgente valido
soft(2) { testa + torso + braccia }      // oggi: field_to_solid(smooth_union([...], k: 2mm))
```

**A6. Una sola primitiva per nome.** `sphere` restituisce un campo dove la posizione richiede un `Field`, altrimenti un solido; la conversione da campo a solido è implicita, il contrario mai. Nessun tipo `Shape` unificato (D-20).

**A7. Risoluzione automatica.** Niente `cell:` né `quality:` nel codice comune. Il compilatore ricava la cella dalla più piccola caratteristica dichiarata (larghezza di un `along`, raggio di una sfera) e dal budget di file:

```sloth ignore: proposta o confronto 1.x/2.0, non ancora sorgente valido
budget 3M;       // triangoli massimi; se non bastano, errore con stima e rimedio
```

`cell:` resta come sostituzione per esperti. Dipende dal meshing adattivo (F1).

**A8. Tabelle numeriche compatte.** Righe a spazi, senza parentesi e senza unità ripetute, con la simmetria dichiarata una volta. È la via d'uscita per i dati che non si possono parametrizzare.

```sloth
// 1.x: [4.68mm,-32.82mm,41mm],           12 token lessicali per punto
// 2.0: 4.68 -32.82 41 ;                   4 token lessicali per punto (−65%, in BPE il risparmio è minore: da misurare)
```

**A9. Default coerenti, trappole eliminate.** Con migrazione automatica:

| Trappola 1.x | 2.0 |
|---|---|
| `box`, `sphere`, `cylinder` poggiano su z = 0 (`align: "bottom"`) | centrati di default; `.ground()` per appoggiare (D-25) |
| `cylinder(10mm, 5mm)`: il secondo argomento è un **diametro** | `r` sempre per nome o posizionale unico per tutte le primitive tonde; mai ambiguo |
| `ellipse([a, b])` totali contro `ellipse(rx, ry)` raggi | solo raggi |
| `rotate(by: [rx, ry, rz])` con ordine fisso Rz·Ry·Rx | `.rot(x: 30)`, `.rot(z: 15)` a catena, nell'ordine scritto |
| `smooth_*` vuole campi, `blend` vuole solidi | `soft` per tutto |
| `hole` richiede `depth` | passante se omesso |
| `quality:` e `cell:` insieme | non si scrivono più nel codice comune |

**A10. Liste per espressione** (Could): `union(for i in 0..8 { sphere(1).at(i * 3) })` al posto di `map(range(8), |i| ...)`.

### O. Operazioni a intento, per tutti i moduli (M2)

Qui il caso del sopracciglio si generalizza: ogni operazione guadagna la forma breve che oggi manca. Le forme sono proposte; ognuna ha una RFC (D-06).

**O1. Rampe universali.** Dove un valore ha senso che vari lungo un asse o un percorso, il parametro accetta una lista: `[a, b]` (equidistanti lungo l'asse naturale dell'operazione: asse del solido o lunghezza d'arco del percorso) oppure con nodi `[a, b@.4, c]`. `along: z` sceglie l'asse. Sostituisce le coppie di parametri:

| 1.x | 2.0 |
|---|---|
| `variable_fillet(s, 0.5mm, 2mm, from: 0mm, to: 10mm)` | `s.fillet([.5, 2], along: z)` |
| `pipe(path, r: 3mm, r_end: 0.8mm)` e `field_tube(path, radii: [...])` | `tube(path, r: [3, .8])` |
| `lattice(s, period: 8mm, thickness: 1.5mm, thickness_end: 0.5mm, grade_axis: "z", grade_from: 0mm, grade_to: 20mm)` | `s.lattice(8, wall: [1.5, .5], along: z)` |
| `taper(s, 0.6, over: 20mm)` | `s.taper([1, .6])` |
| `twist(s, angle: 90deg, over: 20mm)` | `s.twist(90)` (equivale a `[0, 90]` sull'intera estensione) |
| `gradient(s, from: c1, to: c2, axis: "z")` | `s.color([c1, c2], along: z)` |

La lista diventa rampa per tipo atteso, come i numeri nudi diventano lunghezze (A1). La rampa parte dall'estremo, non dal centro (D-40).

**O2. Selettori semantici.** Parole al posto dei campi costruiti a mano: `top`, `bottom`, `left`, `right`, `front`, `back`, `vertical`, `horizontal`, `outer`, `inner`, `convex`, `concave`, `@nome`, combinabili con `&`, `|` e `-`. Internamente restano i campi `edges()` e `faces()` di oggi: costo di motore nullo.

```sloth ignore: proposta o confronto 1.x/2.0, non ancora sorgente valido
s.fillet(1, edges: vertical & outer)        // 1.x: fillet(s, r: 1mm, edges: edges(s, dir: "z", ...))
s.chamfer(.5, faces: top)
```

**O3. Relazioni al posto di coordinate.** `b.on(a.top)`, `.beside(a, gap: 2)`, `.flush(a.left)`, `.centered(on: a)`. Unifica `attach`, `place_on`, `mate_coaxial`, `mate_coplanar` e i frame scritti a mano. Le coordinate restano disponibili. Un assieme si descrive quasi senza numeri, e l'LLM smette di stimare posizioni a occhio, la stessa causa del volto.

**O4. Operazioni a intento: fori, tasche, gusci, incisioni.**
- Un taglio **sconfina da solo** oltre la superficie, così sparisce il trucco `depth: wall + 1mm` con `move(-0.5mm)` che serve oggi a evitare facce coincidenti.
- `hole(d: 4)` è passante se non si dà la profondità; `at:` accetta `[x, y]` sulla faccia superiore o una faccia (`on: front`).
- Le posizioni ricorrenti hanno nome: `corners(inset: 6)`, `grid(4, 3)`, `ring(6, r: 10)`, `along(path, 5)`.
- Le viti si scrivono per nome: `.hole(M3, at: corners(6), depth: 3)`; `heat_insert_hole`, `nut_trap`, `counterbore` e `countersink` diventano opzioni (`head: counter`, `insert: true`).
- `.shell(2, open: top)` al posto di `hollow(s, 2mm, open: "top")`; `.engrave(shape o "testo", on: top, depth: .8)` e `.emboss(...)` ricavano da soli il frame dalla faccia.

**O5. Un solo `repeat`.** Un'unica funzione per tutte le ripetizioni, con il layout scelto da un argomento:

```sloth ignore: proposta o confronto 1.x/2.0, non ancora sorgente valido
s.repeat(6, around: z)               // polare
s.repeat(4, 3, step: [10, 8])        // griglia
s.repeat(5, along: path)             // lungo un percorso
s.repeat(40, on: superficie, seed: 1)  // sulla superficie, deterministico
s.repeat(12, on: sphere(30))         // su una sfera di Fibonacci
```

Sostituisce `linear_pattern`, `polar_pattern`, `grid_pattern`, `hex_pattern`, `path_pattern`, `spherical_pattern`, `surface_pattern`, `scatter`, `scatter_surface` e `instances`. L'unione liscia delle copie si ottiene da `soft`.

**O6. Deformazioni senza cerimonia.** `twist`, `taper`, `bend`, `shear`, `wave`, `draft` mantengono il verbo, accettano rampe (O1), hanno centro e intervallo impliciti (centro del riquadro, intera estensione) e si compongono in catena. `ffd` e `warp` non cambiano.

**O7. Posa senza scheletro scritto a mano** (Could). Oggi `armature` e `pose` richiedono un elenco di segmenti e una trasformazione per osso. Le articolazioni si prendono dai landmark o dalla spina di un `body`: `.pose(@gomito.R: rot(40), @spalla.L: rot(y: -20))`.

**O8. Default derivati dal contesto.** Raggio del raccordo, profondità dei fori, risoluzione, frame delle facce, estremi di una scanalatura: se si possono ricavare dalla geometria o dal processo di stampa non si scrivono. Misura: **al massimo due argomenti espliciti per chiamata** nel caso comune (mediana sul corpus), controllata dal minatore di idiomi.

### B. Forme parametriche generali (M3)

I casi anatomici sono applicazioni; le primitive sono generali e valgono per volti, oggetti meccanici e tutto ciò che sta in mezzo.

| Primitiva | Volti e figure | Meccanica e oggetti |
|---|---|---|
| `body` | testa, collo, arto | albero tornito con gradini, vaso, bottiglia, fusoliera, impugnatura |
| `sil` | busto da turnaround, cappello | carena, scocca, sagoma da due viste |
| `along` | sopracciglio, ciocca, vena | cavo, maniglia curva, guarnizione, cordone di saldatura, nervatura curva, molla |
| `on:` | dettagli del viso | testo, loghi, pulsanti, prese d'aria su qualsiasi faccia |
| `fold`, `bump`, `groove` | rughe, zigomi | cuciture, tacche, impronte |

Tre livelli di astrazione. Il linguaggio deve rendere **sufficienti i primi due nel 95% dei casi**; la tabella di punti resta come via d'uscita.

| Livello | Cosa si scrive | Esempio |
|---|---|---|
| L3 semantico | Un organo con parametri dal significato anatomico | `lips(testa, w: 32, up: 3.1, lo: 4.0, cupid: .5)` |
| L2 parametrico | Poche sezioni, silhouette o tratti | `body`, `sil`, `along` |
| L1 dati | Una tabella di punti | `grid(...) { ... }` con la sintassi di A8 |

**B1. `body`: solido da sezioni parametriche.** Ogni riga è una sezione lungo un asse; le colonne descrivono una superellisse invece di elencare 15 punti. L'interpolazione tra le righe è cubica monotona (non lineare a tratti); un `!` a fine riga segna uno spigolo vivo.

Colonne (nello stesso ordine di `section()`: asse `z` dà `(x, y)`, asse `x` dà `(y, z)`, asse `y` dà `(z, x)`):

| Colonna | Significato | Default |
|---|---|---|
| `w` | dimensione totale lungo il primo asse della sezione | obbligatoria |
| `d` | dimensione totale lungo il secondo asse | uguale a `w` (sezione circolare) |
| `cw`, `cd` | spostamento del centro lungo i due assi | 0 |
| `n` | squadratura (2 = ellisse, 4 = quasi rettangolo) | 2 |
| `rot` | rotazione della sezione | 0 |

Esempio: la testa dell'allegato (795 punti, circa 2.400 coordinate) con 8 sezioni. I valori di `w`, `d`, `cd` sono ricavati dagli anelli reali di `pts_head` (massimi e minimi per quota); `n` è una stima. L'aderenza alla geometria 1.x è **da misurare** (banco B-03): dove otto sezioni non bastano se ne aggiungono, oppure si passa a una sezione `poly`.

```sloth ignore: proposta o confronto 1.x/2.0, non ancora sorgente valido
sloth 2.0;

let testa = body(z, sym: x, cols: [w, d, cd, n]) {
     41:    36.0  41.0  -12.5  2.2
     56:    57.2  51.2  -12.9  2.3
     70:    58.6  55.1   -7.3  2.4
     90:    61.3  71.6    0.7  2.5
    101:    63.2  74.0    3.0  2.5
    120:    63.2  75.4    2.2  2.4
    132.7:  58.1  66.2    2.7  2.3
    149.8:   6.8   9.5    3.3  2.0
}
```

Lo stesso costrutto descrive un **pezzo tornito**: righe alla stessa quota con valori diversi fanno un gradino, `!` uno spigolo vivo. Un albero con tre diametri sono sei righe e una colonna:

```sloth ignore: proposta o confronto 1.x/2.0, non ancora sorgente valido
let albero = body(z, cols: [w]) {
     0:  12
    20:  12
    20:   8          // gradino
    45:   8
    47:  10  !       // spallamento
    60:  10
}
```

Altre opzioni: `spine: path` (asse curvo, con trasporto parallelo del riferimento), `caps: [round, flat]`, `facets: 10` per lo **stile a piani sfaccettati** (sezioni a poligono con pochi lati, volutamente poligonali; è lo stile della foto di riferimento della statua). Sezioni con un numero di punti diverso si ricampionano da sole; `loft` non è più vincolato a +Z.

**B2. `sil`: solido da silhouette.** Due o tre profili ortografici (fronte, fianco, dall'alto) e una squadratura. È il modo più economico di partire da un turnaround: le silhouette si leggono dalla foto (vedi D2).

```sloth ignore: proposta o confronto 1.x/2.0, non ancora sorgente valido
let cappello = sil(
    front: [[0, 0], [48, 0], [52, 18], [40, 34], [0, 40]],    // metà destra (x, z), simmetrica
    side:  [[-30, 0], [34, 0], [30, 30], [0, 44], [-26, 28]], // (y, z)
    n: 2.4)
```

**B3. `along`: qualunque profilo lungo qualunque percorso, con parametri che variano.** Generalizza `sweep`, `pipe`, `field_tube`, `skin_path` e `loft` con guida. Il percorso si dà con pochi punti (curva liscia automatica); ogni parametro è una rampa (O1). Con `on:` il tratto segue una superficie (C1), piana o organica. `stroke` è un alias per il caso del tratto sottile.

```sloth ignore: proposta o confronto 1.x/2.0, non ancora sorgente valido
// sopracciglio: 4 punti (θ, z) sulla testa, larghezza e altezza variabili
let sopracciglio = along([[12, 104], [24, 108], [38, 106], [50, 100]], on: testa,
                         w: [4, 6, 2.5], h: .9, color: #2b1b12);
sym x { sopracciglio }

// maniglia: sezione ovale che si assottiglia lungo un arco di tre punti
let maniglia = along([[0, 0, 0], [40, 0, 30], [80, 0, 0]], shape: ellipse, w: [14, 10], h: [9, 7]);
```

54 e 52 token lessicali (conteggio con lessicatore; valori illustrativi). Con il kit (G) il sopracciglio è `brow(testa, arch: .6, w: 5, tilt: 8)`: 16 token. Altre applicazioni con lo stesso costrutto: cavi, guarnizioni, cordoni di saldatura, nervature curve, molle, ciocche.

**B4. Rilievi, pieghe e incisioni conformi.** `fold(a, b, depth:, w:)` (piega o ruga tra due punti, al posto di `crease` con maschere), `bump(at, r, h)` e `dent` (zigomi, fossette, impronte), `groove(path, w:, depth:)` (incisioni e cuciture, al posto di `panel_cut`), `relief(shape2d, h:)` (al posto di `emboss`, `engrave` e `stamp` con frame a mano). `on:` accetta qualsiasi superficie: una faccia scelta con un selettore (`on: top`, O2), un corpo organico con le sue coordinate (C1). Tutti seguono la normale della superficie.

**B5. Pennelli.** Operazioni localizzate a una riga: `.pull(@zigomo.L, 2, r: 9)`, `.pinch(...)`, `.smooth(...)`, `.inflate(...)`. L'ordine di applicazione è quello scritto ed è riportato nel report.

**B6. Generatori.** Per le ripetizioni che nessuno deve scrivere a mano: `hair(from: @attaccatura, flow: [...], locks: 24, w: [6, 1], len: 40, curl: .3, seed: 1)`, `locks`, `scales`, `folds` (pieghe di tessuto). Deterministici: il seme è obbligatorio.

**B7. Gabbie di controllo** (`patch`, suddivisione con pieghe, `loft` tra sezioni orientate) restano nel piano ma passano dopo B1–B5: servono per ciò che le sezioni non descrivono.

### C. Superficie e posizionamento (M3)

**C1. Coordinate di superficie.** Una `body` è indirizzabile per costruzione con `(θ, t)`: angolo attorno all'asse e posizione lungo l'asse. Nessun ray casting, nessuna stima in coordinate assolute. La convenzione dell'angolo è fissata da D-34 (θ = 0 sul lato frontale). Le facce di un solido scelte con un selettore (O2) si indirizzano con `(u, v)` locali: `on: top` più `at: (10, 5)`.

**C2. Landmark.** Punti nominati che seguono la forma anche dopo le deformazioni: `testa.mark("occhio.L", at: (30, 100))`, usati come `@occhio.L`. `canon(testa)` ne calcola un insieme di partenza dalle proporzioni (linea degli occhi, base del naso, linea della bocca), tutti sovrascrivibili.

**C3. `snap`.** `.snap(to: testa)` porta una primitiva sul punto più vicino della superficie, allineandone la normale.

### D. Ciclo chiuso con il riferimento (M4)

**D1. `ref`.** Dichiara le immagini di riferimento, con la calibrazione (due punti e una misura reale) e la vista:

```sloth ignore: proposta o confronto 1.x/2.0, non ancora sorgente valido
ref front "foto/fronte.png" height: 220;
ref side  "foto/fianco.png" height: 220;
```

Lo studio le sovrappone al modello; i comandi seguenti le usano. Le immagini non entrano nel repository senza licenza (D-26).

**D2. `sloth trace`.** Estrae una silhouette dalla foto con un algoritmo deterministico (nessun modello di apprendimento) e la semplifica a N punti, producendo direttamente i parametri di `sil`: `sloth trace foto/fronte.png --points 12`.

**D3. `sloth compare`.** Rende il modello con la stessa camera della foto e riporta IoU di silhouette, distanza media dei bordi, differenza per regioni di colore, una mappa di calore in PNG e un JSON con indicazioni locali ("il modello sporge di 2,1 mm in avanti a z = 70"). Strumento MCP `compare`.

**D4. `sloth fit`.** Ottimizza i parametri marcati (`param w = 36 in 30..44`) per minimizzare l'errore di silhouette, senza gradiente, con seme fisso e budget di valutazioni dichiarato. È la leva di ricerca: priorità Could, da validare su B-03 prima di promettere altro.

**D5. Selezione nello studio.** Un clic sul modello copia le coordinate, il landmark più vicino e `(θ, t)`: una misura al posto di una stima.

**D6. Modifiche locali, non riscritture.** Ogni parametro e ogni riga di tabella ha un indirizzo stabile (`testa.rows[90].w`); lo strumento MCP `patch` cambia un valore senza rigenerare il file.

### E. Contesto e strumenti per l'LLM (M2 e M4)

**E1. Language Card.** `sloth docs --card`: la sintassi completa e i builtin comuni in **≤ 3.000 token**, generata dalla grammatica e dal registro, con ogni esempio compilato in CI. Sostituisce `docs/LLM/prompt.txt`. Il resto si chiede a richiesta con `sloth docs <argomento>`.

**E2. Costo visibile.** `sloth tokens` conta token lessicali e BPE per file, parte e tabella. `sloth check --stats` segnala le tabelle pesanti, e un suggerimento `SLO-I0003` dice: "`pts_head` pesa circa 9.000 token: valuta `body`".

**E3. `sloth compress`.** Riscrive le tabelle di punti esistenti in `body` o `along` ottimizzando i parametri e riporta l'errore (es. "795 punti, 14 sezioni, errore massimo 0,31 mm"). Se l'errore supera la soglia non modifica nulla. Mai automatico: è il percorso per portare i moduli statua esistenti.

**E4. MCP con stato.** Sessioni incrementali (`edit`, `patch`, `undo`), più `compare`, `trace`, `inspect`, `tokens`.

**E5. Diagnostica verso la forma breve.** `SLO-I0002` suggerisce la catena equivalente; ogni errore porta la correzione già scritta (già vero per i fix sicuri di 1.x).

**E6. Minatore di idiomi.** `sloth idioms <cartella>`: clone detection sull'AST, classifica per `token × occorrenze`, stampa le forme brevi candidate e gli argomenti espliciti mediani per chiamata. Deterministico e locale. Prima come script, poi sottocomando; alimenta il registro `docs/specs/idiomi.md` (D-28).

### F. Motore (M1 e M3)

**F1. Meshing adattivo** (octree o banda stretta, spigoli vivi conservati). Resta il prerequisito di ogni dettaglio fine: un sopracciglio spesso 0,9 mm non si estrae su una griglia densa da 0,2 mm (110 milioni di celle). `--mesher grid` riproduce i risultati 1.x (D-16).

**F2. Mesh sempre chiuse** (M1, invariato). Ogni nuova forma nasce con il test di chiusura.

**F3. Costo esplicito.** Tempo, memoria e triangoli sono errori con stima e rimedio, mai troncamenti.

### G. Kit semantici (M5)

Tre kit, scritti **in Sloth** (sono anche il miglior corpus di esempi): `std::anatomy` (`eye`, `brow`, `nose`, `lips`, `ear`, `hand`, `hair`), `std::mech` (scatole con coperchio e viti agli angoli, supporti, cerniere, incastri a scatto, ganci, pannelli forati) e `std::character` (busto, abiti, accessori). Sopra O, B e C: i parametri hanno un significato (anatomico o meccanico), le proporzioni di partenza vengono dal canone o dal processo di stampa (sovrascrivibili) e ogni elemento usa landmark e relazioni. I kit arrivano **dopo** che le primitive del nucleo hanno dimostrato la resa sui banchi B-01…B-03: non si costruisce sopra ciò che non è misurato.

```sloth ignore: usa il modulo proposto std::anatomy, non ancora presente
sloth 2.0;
use std::anatomy::*;

part Volto() {
    let testa = body(z, sym: x, cols: [w, d, cd, n]) { /* righe come in B1 */ };
    soft(1.5) {
        testa + nose(testa, len: 26, w: 12, tip: 4)
              + lips(testa, w: 32, up: 3.1, lo: 4.0, cupid: .5)
    }.color(#d8ab84)
    + sym x {
        brow(testa, arch: .6, w: 5, tilt: 8).color(#2b1b12)
        eye(testa, r: 5.5).color(#3fb8c4)
    }
}
```

## Prototipare prima di toccare il compilatore

Prima di aprire le RFC di B e C si valida la forma dell'API **in 1.x**, senza modifiche al compilatore:

- `body` come libreria di `fn`: genera gli anelli con `cos`/`sin` da cinque parametri invece di leggerli da una tabella, e li passa a `grid_solid` come oggi.
- `along` con `field_tube` (raggi per punto) più `closest_point` per aderire alla superficie.
- Prova sul modulo testa della statua (banco B-03) e sul sopracciglio (B-01): se la resa non è dimostrata, la RFC non parte.

Costo basso, e il progetto della statua ne beneficia subito, senza attendere la 2.0.

## Traguardi

L'ordine è di dipendenza. Taglia relativa: S, M, L, XL.

### M0. Fondamenta (S)

Specifica: [`docs/specs/fondamenta.md`](docs/specs/fondamenta.md).

- [x] Formattazione, licenze consentite e dipendenza ritirata che bloccavano la CI.
- [x] Rimozione di file obsoleti ed esempi rotti; documentazione allineata ai binari.
- [ ] CI verde confermata su GitHub, incluso il job Windows; branch `main` protetto.
- [x] Ripristinare macOS nella matrice (D-33: a ogni push e richiesta di modifica). Da confermare con una esecuzione verde su GitHub.
- [x] Sostituire il job `manifold`, ridondante perché la feature è attiva di default: resta `kit-example`, che compila `control_box_kit.sloth` in release.
- [ ] Collegare `sloth serve` alla CLI.
- [ ] Generare parsing e aiuto della CLI da un'unica definizione.
- [x] Aggiungere `sloth-serve` al diagramma dei crate (sorgente `docs/diagrams/crates.puml`; gli SVG vanno rigenerati con `scripts/render_diagrams.ps1`).
- [ ] Controllo in CI che `docs/reference.md` sia rigenerato e che gli esempi nei documenti compilino. Fatto a metà: il job `docs-consistency` (`scripts/check_docs.py`) controlla link, decisioni, totali delle specifiche, guida incorporata, versioni e intestazioni SPDX; manca la rigenerazione di `reference.md`.
- [x] **Misurare la baseline di resa** (banchi B-01…B-13): `scripts/measure_baseline.py` conta anche i token BPE e legge dalla storia git gli esempi rimossi, compreso il vecchio sopracciglio. I banchi scritti per l'occasione sono da rivedere.

**Uscita:** pipeline verde per 20 esecuzioni consecutive su tre sistemi operativi; baseline di resa pubblicata in `baseline.md`.

### M1. Mesh sempre chiuse (L)

Specifica: [`docs/specs/mesh-chiuse.md`](docs/specs/mesh-chiuse.md).

- Eliminare la tolleranza dei 32 bordi aperti (D-03): l'esportazione di una mesh difettosa resta possibile solo con `--allow-open-mesh` (D-07).
- Individuare e correggere le cause dei bordi aperti (estrazione dei campi, unione con booleane, `lattice`, deformazioni), partendo dal file ancora aperto (`examples/mech_statue.sloth`), dal caso di regressione `tests/regressions/open_mesh/pinguino_nodi.sloth` (vedi D-17) e dagli esempi rimossi, recuperabili dalla storia git. Altri due casi, emersi dai banchi: `tests/regressions/open_mesh/cappello_ciocche.sloth` e `reticolo_parete.sloth`.
- Controllare anche auto-intersezioni, orientamento e triangoli degeneri.
- Test a proprietà e fuzzing su alberi di operazioni generati automaticamente.
- Esportazione atomica: o tutti i file di una build, o nessuno (D-04). Le auto-intersezioni bloccano come i bordi aperti (D-05).

**Uscita:** 0 parti aperte su 73 (oggi 1) in modalità rigorosa; almeno 100.000 modelli generati senza una sola mesh difettosa esportata.

### M2. Sintassi 2.0 e operazioni a intento (M)

Specifica: [`docs/specs/linguaggio-conciso.md`](docs/specs/linguaggio-conciso.md). La 2.0 può rompere la compatibilità (D-01).

- [ ] **Fase 0, senza cambiare il linguaggio:** riscrivere guida ed esempi con metodi e liste; prima versione del minatore di idiomi come script in `scripts/` (E6), eseguita su cookbook, esempi e cartelle locali.
- [ ] **Registro degli idiomi** (`docs/specs/idiomi.md`): ogni idioma sopra soglia (D-28) ha una RFC o un rifiuto motivato.
- [x] **Audit dei moduli `std::*`:** una scheda per ciascuno degli 11 moduli in [`idiomi.md`](docs/specs/idiomi.md#schede-di-audit-dei-moduli-std) (forme brevi approvate come direzione).
- [x] Vincita rapida: `hull(punti)` direttamente da una lista di punti (D-17).
- [x] Vincita rapida: `sloth tokens` con conteggio lessicale (i token BPE li conta `measure_baseline.py`; nel comando restano da fare).
- [ ] Vincite rapide rimaste, in una 1.x minore: `loft` lungo un percorso e con ricampionamento automatico.
- [ ] A1 unità implicite. A2 catena canonica con `at`/`color` in linea. A3 `#colore`. A4 `sym`. A5 `soft`. A8 tabelle compatte. A9 default coerenti.
- [ ] **O1 rampe, O2 selettori, O3 relazioni, O4 fori, tasche, gusci e incisioni a intento, O5 `repeat`, O6 deformazioni, O8 default derivati** (O7 è Could).
- [ ] A6 primitiva unica per nome, senza tipo `Shape` (D-20; RFC prima di implementare).
- [ ] A7 risoluzione automatica (dopo F1).
- [ ] Consolidamento dei builtin (vedi sotto) e prefisso `SLO-` (D-14).
- [ ] `sloth fmt --migrate` e dichiarazione `sloth 2.0;`.
- [ ] E1 Language Card e E2 `sloth tokens` / `check --stats`.

**Uscita:** almeno **40% di token in meno** sulla mediana di **ogni dominio** dei banchi (B-06 e B-08…B-13), del cookbook (oggi 55) e degli esempi (oggi 1.035), a geometria identica (stesso hash o distanza entro tolleranza, salvo D-17); obiettivo esteso 50%. Nessun banco peggiora; la mediana degli argomenti espliciti per chiamata è ≤ 2; ogni modulo `std::*` ha la sua scheda di audit; `FRM-E4012` non esiste più; `sloth fmt --migrate` converte il 100% dei file 1.x; le trappole di A9 hanno una diagnostica che propone la forma corretta.

### M3. Forme parametriche e superfici (XL)

Specifiche: [`docs/specs/forme-parametriche.md`](docs/specs/forme-parametriche.md) e, per il passo 1, [`docs/specs/alta-fedelta.md`](docs/specs/alta-fedelta.md). Un volto al livello di Michelangelo non si ottiene componendo primitive: servono forme controllabili con pochi numeri e un meshing che concentri il dettaglio dove serve. A gradini misurabili.

1. **Meshing adattivo** con spigoli vivi conservati (F1). Prerequisito di tutto il resto.
2. **`body` e `sil`** (B1, B2), con `facets`, `spine`, sezione `poly` e ricampionamento automatico.
3. **Coordinate di superficie, landmark e `snap`** (C1–C3), poi **`along`, `fold`, `bump`, `groove`, `relief`** (B3, B4).
4. **Pennelli** (B5) e **gabbie di controllo** (B7), per ciò che le sezioni non descrivono.
5. **Generatori** (B6): capelli, tessuti, scaglie.
6. **Mappe di spostamento e mesh di base** (`mesh()` esiste già), come ultimo livello di dettaglio.

| Banco | Misura |
|---|---|
| B-03 testa e collo | ≤ 250 token; distanza di Chamfer e di Hausdorff dalla geometria 1.x entro la soglia fissata dopo il primo risultato; chiuso |
| B-01 sopracciglio | ≤ 60 token lessicali; spessore massimo e minimo come dichiarati (±0,05 mm) |
| B-02 labbra | ≤ 120 token; chiuse |
| Volto con dettaglio fine (palpebre, labbra, capelli) | Distanza da una scansione di riferimento con licenza libera, più revisione di un modellatore |

**Uscita:** la testa di baseline a celle equivalenti a 0,2 mm si compila in ≤ 60 s e 2 GB; B-01, B-02 e B-03 raggiungono i token obiettivo con le soglie di fedeltà fatte rispettare in CI; 0 parti aperte.

### M4. Ciclo chiuso e strumenti per persone e agenti (L)

Specifica: [`docs/specs/strumenti-ispezione-agenti.md`](docs/specs/strumenti-ispezione-agenti.md).

Idee ispirate a [sculta](https://github.com/wrong-nebula/sculta). Sculta è GPL-3.0: si prendono le **idee**, mai il codice (D-13), per non compromettere la licenza commerciale di Sloth.

- [ ] D1 `ref`, D2 `sloth trace`, D3 `sloth compare`, D5 selezione nello studio, D6 `patch`.
- [ ] E3 `sloth compress`; E4 MCP con sessioni transazionali.
- [ ] `sloth inspect`: fori, piani, simmetrie, spessore minimo; selettori semantici con nomi stabili (bordo superiore, bordo esterno).
- [ ] Lint di assemblaggio: grafo dei contatti (intersezione, contatto, gioco, separati).
- [ ] Grammatica per generazione vincolata (GBNF) generata dal parser.
- [ ] D4 `sloth fit` (Could; solo se la validazione su B-03 è positiva).
- [ ] Distribuzione WASM/npm: studio di fattibilità. Import glTF, export STEP, disegni SVG: valutare dopo M3.

**Uscita:** un benchmark pubblico e riproducibile di almeno 30 compiti, con **foto-a-modello** e **correzioni locali**, che misura tasso di successo, token, numero di iterazioni e distanza dal riferimento, a confronto con la 1.x; miglioramento misurato su tutte e quattro. L'esecuzione usa semi e più ripetizioni: si riporta la distribuzione, non una singola prova.

### M5. Kit semantici (M)

Specifica: [`docs/specs/kit-semantici.md`](docs/specs/kit-semantici.md).

- [ ] `std::anatomy`: `eye`, `brow`, `nose`, `lips`, `ear`, `hand`, `hair`, con `canon()` e landmark.
- [ ] `std::mech`: scatole con coperchio e viti agli angoli, supporti, cerniere, incastri a scatto, ganci, pannelli forati.
- [ ] `std::character`: busto, abiti, accessori.
- [ ] Ogni kit è scritto in Sloth, compilato dalla CI e misurato sui banchi.

**Uscita:** B-01, B-02, B-04 e B-05 agli obiettivi "con il kit" (≤ 25 e ≤ 30 token per organo; mano ≤ 120; cappello ≤ 250 con IoU ≥ 0,95); B-08 ≤ 40 e B-09 ≤ 30 token con `std::mech`.

### M6. Standard 2.0 (L)

Specifica: [`docs/specs/standard-2-0.md`](docs/specs/standard-2-0.md) (era M5).

- Specifica formale del linguaggio (grammatica, tipi, semantica) e suite di conformità; grammatica, Language Card e GBNF generate dalla stessa fonte.
- Politica di versionamento, deprecazione e compatibilità.
- Language server ed estensione per editor.
- Documentazione principale in inglese, traduzioni separate (D-15).
- Release firmate, SBOM, binari per le tre piattaforme, budget di prestazioni in CI.
- Modello di governance e processo di proposta (RFC).

**Uscita:** un'implementazione o uno strumento terzo supera la suite di conformità usando solo la specifica.

## Ordine e dipendenze

```
M0 ──► M1 ──┐
 │          ├──► M3 ──► M4 ──┐
 └──► M2 ───┘     │          ├──► M6
                  └──► M5 ───┘
```

- M2 e M1 procedono in parallelo. Il meshing adattivo (M3, passo 1) parte appena chiude M1, senza aspettare M2.
- M3 usa `sym`, `soft` e le unità implicite di M2, ma i prototipi 1.x non aspettano nessuno.
- M4 usa la grammatica di M2 e le forme di M3; M5 solo le forme di M3.

## Rilasci intermedi

Il valore arriva prima della 2.0:

| Rilascio | Contenuto | Rompe la compatibilità |
|---|---|---|
| 1.3 | M0, M1, vincite rapide di M2 (`hull(punti)`, `loft` migliorato, `sloth tokens`), minatore di idiomi come script, Language Card sperimentale | No |
| 2.0-alpha.1 | A1–A5, A8, A9, O1–O6, O8, `sloth idioms`, `fmt --migrate` | Sì, con migrazione |
| 2.0-alpha.2 | Meshing adattivo, `body`, `sil` | No (solo aggiunte) |
| 2.0-alpha.3 | Superficie, landmark, `along`, `fold`, `bump` | No |
| 2.0-beta | `ref`, `trace`, `compare`, `compress`, MCP con sessioni, benchmark pubblico | No |
| 2.0-rc | Kit semantici, suite di conformità | No |
| 2.0 | Specifica, release firmate, governance | |

## Consolidamento dei builtin

Obiettivo: da 244 a **≤ 184 builtin visibili** (D-21), con gli altri accettati come alias deprecati (`SLO-D0001`). Scendere a 160 resta auspicabile ma non blocca la 2.0.

| Gruppo | 1.x | 2.0 |
|---|---|---|
| Solidi e campi | `sphere`/`field_sphere`, `box`/`field_box`, `cylinder`/`field_cylinder`, `capsule`/`field_capsule`, `torus`/`field_torus`, `field_ellipsoid`, `field_cone` | primitive uniche (`sphere(r: [a, b, c])` per l'ellissoide) |
| Fusione liscia | `smooth_union`, `smooth_difference`, `smooth_intersection`, `blend` | `soft(k) { ... }` |
| Tubi | `pipe`, `field_tube`, `skin_path`, `field_capsule` | `tube(path, r: [...])`; `skeleton` per i grafi di nodi |
| Piani di taglio | `clip`, `cut_plane`, `trim`, `split` | `cut(piano, keep:)` |
| Pieghe e rilievi | `crease`, `pinch`, `inflate`, `panel_cut`, `groove_along`, `emboss`, `engrave`, `stamp` | `fold`, `bump`, `dent`, `groove`, `relief` |
| Colore | `paint`, `material`, `paint_where`, `paint_decal`, `paint_by_normal`, `paint_cavity`, `paint_curvature`, `paint_noise`, `paint_worley`, `gradient`, `hex`, `rgb` | `.color(c)`, `.color(c, where: regione)`, `.color(c, by: normal \| curvatura \| rumore)`, `#hex`; `oklch` e `mix` restano |
| Riparazione | `cap`, `fill_hole`, `repair_mesh` | `repair()` |
| Orientamento | `rotate`, `rotate_about`, `rotate_to`, `look_at` | `.rot(...)`, `.aim(target)` |
| Pattern | `linear_pattern`, `polar_pattern`, `grid_pattern`, `hex_pattern`, `path_pattern`, `spherical_pattern`, `surface_pattern`, `scatter`, `scatter_surface`, `instances` | `repeat` |
| Selettori e posizionamento | `edges`, `faces`, `anchor`, `place_on`, `attach`, `mate_coaxial`, `mate_coplanar`, `frame`, `shift`, `to_frame` | parole-selettore (`top`, `vertical`, `outer`), `.on`, `.beside`, `.flush` |
| Parametri che variano | `variable_fillet`, `pipe` con `r_end`, `lattice` con `thickness_end` e `grade_*`, `gradient` | rampe `[a, b]` negli stessi builtin |
| Fori e tasche | `hole`, `drill`, `cut_at`, `screw_hole`, `heat_insert_hole`, `nut_trap`, `counterbore`, `countersink`, `slot`, `pocket`, `cutter` | `.hole(...)`, `.pocket(...)`, `.slot(...)`, con sconfinamento automatico |

I builtin di misura, tolleranze, fissaggi e involucri non cambiano.

## Migrazione

- `sloth fmt --migrate` converte in automatico: chiamate prefisse in catene, `field_*` e `smooth_*` nelle forme unificate, `hex("...")` in `#...`, prefisso `FRM-` in `SLO-`, forme deprecate nei nuovi nomi. I default cambiati (A9) vengono resi espliciti dove serve a conservare la geometria (`.ground()`, `align:`).
- `--compact` (facoltativo) toglie le unità ridondanti.
- I costrutti non migrabili lasciano il file intatto e producono riga, motivo e modifica manuale suggerita. `--migrate --check` esce con 1 se la migrazione cambierebbe qualcosa (utile in CI).
- Le tabelle di punti **non** si convertono da sole: è il compito di `sloth compress` (E3), sempre su richiesta e con l'errore riportato.
- `sloth 1.x` resta supportato per 12 mesi dopo la 2.0 con sole correzioni (D-08).

## Rischi

| Rischio | Contromisura |
|---|---|
| La fedeltà artistica è un problema di ricerca | Gradini misurabili in M3; prototipo in 1.x prima delle RFC; rivalutare dopo il primo banco |
| Progettare sul caso singolo (i volti) e peggiorare il resto | Minatore di idiomi sul corpus, scheda di audit per ogni modulo `std::*`, banchi di dominio B-06…B-13 con uscita per dominio, regola anti-gonfiaggio (D-21) |
| Il guadagno delle sole abbreviazioni è limitato (−26…−33% misurato su 14 idiomi) | Puntare a cancellare costrutti (sconfinamento dei tagli, frame, campi-selettore, conversioni), non a accorciare i nomi; obiettivo M2 fissato a −40% per dominio |
| Le scorciatoie nascondono troppo e rendono l'errore opaco | Ogni forma breve ha l'espansione equivalente e il test di equivalenza sull'hash (BR-01 di M2); `sloth check --expand` mostra la forma lunga |
| `body` non descrive forme concave o non stellate (orecchie, narici) | Sezione `poly`, booleane e `along`; le gabbie di controllo (B7) restano nel piano |
| Le unità implicite introducono errori silenziosi (10 letto come mm invece di cm) | Pragma `unit` esplicito in testa, tipi sempre verificati, errore sui casi ambigui, `--strict-units` |
| La primitiva unica confonde solidi e campi | Il tipo dipende solo dalla posizione e dall'annotazione; senza contesto è un solido (D-20) |
| `fit` e `trace` non riproducibili | Algoritmi senza apprendimento, semi fissi, budget di valutazioni dichiarato, soglie in CI |
| Benchmark con LLM instabili | Più ripetizioni, semi, riportare la distribuzione; versioni dei modelli registrate |
| Language Card troppo corta: informazione persa | `sloth docs <argomento>` a richiesta; ogni esempio della card compilato in CI |
| Foto di riferimento di persone reali o di personaggi di terzi | Nessuna immagine nel repository senza licenza e fonte registrata (D-26); `ref` punta a file locali; revisione di ogni nuovo esempio prima di pubblicarlo (D-02) |
| Nome "Sloth" in conflitto con marchi esistenti | Verifica e parere legale prima della 2.0 (D-11) |
| Un solo manutentore | Specifica, test di conformità e revisione obbligatoria |
| Modifiche di sintassi che rompono i file esistenti | Versione del linguaggio e migrazione automatica |

## Debito ereditato

Dal vecchio registro di sviluppo, rimosso (resta nella storia git). Da riverificare prima di lavorarci: messaggi generici per operazioni tra numeri e solidi, alcuni errori della CLI non emessi come diagnostica strutturata, casi limite dell'unione 2D in `revolve`, `sweep` e `loft`.

## Decisioni

Registro completo in [`docs/specs/decisioni.md`](docs/specs/decisioni.md). D-01…D-17 erano già registrate; D-18…D-31 arrivano da questa roadmap; dal 16 dicembre 2026 sono decise (delega del manutentore), e D-33…D-42 chiudono le questioni aperte delle specifiche.

| # | Decisione | Stato |
|---|---|---|
| 1 | La 2.0 può rompere la compatibilità con `sloth 1.x` (D-01), con migrazione automatica e 12 mesi di supporto 1.x (D-08) | Decisa |
| 2 | Il bersaglio resta la stampa 3D; UV, texture e rig fuori dalla 2.0 (D-09) | Decisa |
| 3 | Manifold in WebAssembly resta il motore di riferimento, con comportamento definito dalla suite di conformità (D-10) | Decisa |
| 4 | Verifica del marchio "Sloth" prima della 2.0 (D-11) | Decisa |
| 5 | Le unità sono implicite per file (`mm`, `deg`); i tipi dimensionali restano sempre verificati (D-18) | Decisa |
| 6 | La forma canonica è la catena a punti; le forme prefisse restano alias per un ciclo di rilascio (D-19) | Decisa |
| 7 | Una sola primitiva per nome, con il tipo dato dalla posizione; nessun tipo `Shape` (D-20) | Decisa |
| 8 | Regola anti-gonfiaggio: una nuova primitiva elimina almeno un builtin o rende almeno 5 volte; al massimo 184 builtin visibili (D-21) | Decisa |
| 9 | La resa si misura con token lessicali e BPE e con i banchi B-01…B-13 in CI (D-22) | Decisa |
| 10 | `body`, `sil` e `along` sono nel nucleo; i kit anatomici sono in `std::anatomy`, scritti in Sloth (D-23) | Decisa |
| 11 | La Language Card è ≤ 3.000 token, generata dalla grammatica e compilata in CI (D-24) | Decisa |
| 12 | Default coerenti: primitive centrate, argomento tondo unico, `ellipse` a raggi, migrazione automatica (D-25) | Decisa |
| 13 | Le immagini di riferimento non entrano nel repository senza licenza; `ref` punta a file locali (D-26) | Decisa |
| 14 | `sloth fit` è deterministico, con seme e budget dichiarati, ed è una funzione Could (D-27) | Decisa |
| 15 | Le forme brevi nascono dal corpus: minatore di idiomi, registro `docs/specs/idiomi.md`, scheda di audit per ognuno degli 11 moduli `std::*` (D-28) | Decisa |
| 16 | Ogni parametro che varia lungo un asse o un percorso accetta una rampa `[a, b]`: modo unico, niente coppie `x`/`x_end` (D-29) | Decisa |
| 17 | Selettori semantici e relazioni (`top`, `vertical`, `.on(x.top)`) al posto di campi e frame costruiti a mano (D-30) | Decisa |
| 18 | Nel caso comune al massimo due argomenti espliciti per chiamata; i tagli sconfinano da soli; `repeat` sostituisce le dieci funzioni di pattern (D-31) | Decisa |

## Impatto sulle specifiche

| File | Azione |
|---|---|
| `docs/specs/README.md` | Fatto: traguardi M0–M6, ordine e dipendenze |
| `docs/specs/baseline.md` | Fatto: sezione "Resa" con le misure di tutti i banchi |
| `docs/specs/decisioni.md` | Fatto: aggiunte D-18…D-31 |
| `docs/specs/linguaggio-conciso.md` | Fatto: riscritta (bozza da rivedere) |
| `docs/specs/idiomi.md` | Fatto: registro sopra soglia e schede di audit degli 11 moduli (proposte) |
| `docs/specs/alta-fedelta.md` | Fatto: contiene solo il passo 1 |
| `docs/specs/forme-parametriche.md` | Fatto: nuova (bozza da rivedere) |
| `docs/specs/strumenti-ispezione-agenti.md` | Fatto: estesa |
| `docs/specs/kit-semantici.md` | Fatto: nuova (bozza da rivedere) |
| `docs/specs/standard-2-0.md` | Fatto: traguardo rinominato in M6 |