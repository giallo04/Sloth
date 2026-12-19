# RFC A2/A3: `.at(...)`, `.color(...)` e `#colore` in `sloth 2.0;`

**Stato:** accettata dal manutentore il 17 dicembre 2026 (BR-04, D-06); bozza del 16 dicembre. Implementata. Decisione collegata: D-44.

## Proposta

Solo nei file `sloth 2.0;`:

1. **`.at(x, y, z)`** è la forma breve di `.move(by: [x, y, z])`.
   - Da uno a tre argomenti posizionali: gli assi omessi valgono 0 (`.at(14)` è `[14, 0, 0]`).
   - Assi con nome, in qualsiasi sottoinsieme: `.at(z: 5)` è `[0, 0, 5]`. Non si mescolano posizionali e con nome.
   - Un solo argomento che è un letterale di lista passa così com'è: `.at([1, 2, 3])` è `move(by: [1, 2, 3])`.
   - Per passare un vettore già calcolato si scrive `.at(by: p)`, che equivale a `move(by: p)`. Un solo argomento posizionale che non è una lista è sempre l'asse x, mai un vettore (BR-02: nessuna scelta silenziosa).
2. **`.color(c)`** è la forma breve di `.paint(color: c)` e sostituisce anche `material`. Vale per solidi e campi, come `paint`.
3. **`#8a6242`** e **`#8a6242cc`** sono letterali di colore, equivalenti a `hex("#8a6242")` e `hex("#8a6242cc")`. Sono ammesse solo 6 o 8 cifre, come in `hex`. Altre lunghezze sono un errore che indica il formato atteso (US-03 AC-03).

Le forme 1.x (`move`, `paint`, `material`, `hex`) restano valide anche in 2.0 come alias per un ciclo di rilascio (D-19). Nessun nuovo builtin: `.at` e `.color` sono riscritture sintattiche, quindi non toccano il limite di D-21 e l'albero IR è per costruzione quello della forma espansa (BR-01).

## Esempi prima e dopo

```sloth ignore: confronto 1.x/2.0 in un solo blocco
// 1.x
sphere(r: 2.8mm).move(by: [14mm, -2.5mm, 16.5mm]).paint(color: hex("#8a6242"))

// 2.0 con A1 (già in repository)
sphere(r: 2.8).move(by: [14, -2.5, 16.5]).paint(color: hex("#8a6242"))

// 2.0 con A2 e A3
sphere(r: 2.8).at(14, -2.5, 16.5).color(#8a6242)
```

## Regole

1. **Quando.** Le riscritture avvengono solo se l'intestazione è `sloth 2.0;`. In un file 1.x `.at` e `.color` restano chiamate a metodo normali (nessun cambio di significato, BR-03). Un `#` in un file 1.x è un errore che dice di scrivere `sloth 2.0;`.
2. **Dove.** La riscrittura avviene dopo il parsing e prima del risolutore, nello stesso punto delle unità implicite (A1). Per questo `.at(14, -2.5)` riceve le unità da A1 come un vettore scritto a mano.
3. **Formattatore.** `sloth fmt` stampa l'albero non riscritto: `.at`, `.color` e `#...` restano come scritti.
4. **Nomi dell'utente.** Una `fn` o un `let` chiamati `at` o `color` non cambiano: la riscrittura riguarda solo la chiamata a metodo `.at(...)` / `.color(...)` il cui nome non è definito dall'utente nel file.
5. **Errori.**
   - `E2008`: letterale `#...` con lunghezza o cifre non valide.
   - `E2009`: `.at` con più di tre posizionali, con assi ripetuti o sconosciuti, con posizionali e nome insieme, o senza argomenti.
6. **Migrazione.** `sloth fmt --migrate`, solo dove l'`ir_hash` resta lo stesso:
   - `.move(by: [a, b, c])` diventa `.at(a, b, c)`, togliendo gli zeri finali; `[0, 0, z]` diventa `.at(z: z)`;
   - `.paint(color: c)`, `.paint(c)` e `.material(...)` diventano `.color(c)`;
   - `hex("#rrggbb")` con letterale valido diventa `#rrggbb`.
   - `move(by: p)` con `p` non letterale non cambia (`.at(by: p)` non farebbe risparmiare token). Le chiamate prefisse (`move(s, by: ...)`) non sono ancora convertite: restano a US-12.

## Costo accettato

Un secondo modo di scrivere `move` e `paint` per un ciclo di rilascio. Un argomento singolo non letterale di `.at` vale sempre x: chi ha un vettore in una variabile deve scrivere `by:`.

## Alternative scartate

- Aggiungere `at` e `color` come builtin: viola D-21 (nuovi nomi senza eliminarne) e raddoppia valutazione, documentazione e guida.
- Riscrivere nel parser: il formattatore perderebbe la forma breve e stamperebbe `move(by: [...])`.
- Riconoscere `.at(p)` con `p` vettore dal tipo: la riscrittura precede il type checker, e dal tipo dipenderebbe il significato (BR-02).
- Colori a 3 o 4 cifre (`#fa0`): `hex` non li accetta, e allargare `hex` è un'altra decisione.

## Misura (stima, non compilata)

Sul corpus di 72 file (27.705 token lessicali), contando per chiamata i token che spariscono:

| Forma | Occorrenze | Token tolti per occorrenza | Totale |
|---|---:|---:|---:|
| `move(by: [a, b, c])` in `.at(a, b, c)` | 105 | 4 (`by`, `:`, `[`, `]`) | circa 420 |
| `paint(color: c)` in `.color(c)` | 136 | 2 (`color`, `:`) | circa 270 |
| `hex("#...")` in `#...` | 47 | 3 | circa 140 |

Totale circa 830 token, cioè circa −3,0% lessicale. È una stima su occorrenze contate con `grep` e token contati a mano: va rimisurata con `sloth tokens` e `measure_baseline.py` dopo l'implementazione. Da sola A2/A3 non porta al −40% di M2.
