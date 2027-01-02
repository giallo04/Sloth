# RFC A8: tabelle compatte `rows { ... }` in `sloth 2.0;`

**Stato:** accettata dal manutentore il 17 dicembre 2026 (BR-04, D-06); bozza del 17 dicembre. Implementata. Decisione collegata: D-45.

## Proposta

Solo nei file `sloth 2.0;`, `rows { ... }` scrive una lista di liste di numeri senza parentesi e senza virgole:

```sloth ignore: confronto 1.x/2.0 in un solo blocco
// 1.x e 2.0 con A1: 8 token lessicali per punto
hull([[4.68, -32.82, 41], [1.2, 0, 3], [0, 0, 0], [9, 0, 0]])

// 2.0 con A8: 4 token per punto
hull(rows { 4.68 -32.82 41; 1.2 0 3; 0 0 0; 9 0 0 })
```

## Regole

1. **Sintassi.** `rows` seguito da `{`, righe di celle separate da `;` (il `;` finale è facoltativo), poi `}`. Le righe possono andare a capo liberamente: conta solo il `;`.
2. **Celle.** Un numero (`41`, `4.68`), eventualmente negativo (`-32.82`) o con unità (`1cm`). Niente espressioni, nomi o operatori: nelle tabelle `4 -3` sono due celle, non una sottrazione. Per un valore calcolato si usa la lista `[...]`.
3. **Larghezza.** Tutte le righe hanno tanti valori quanti la prima. Una riga diversa è `E2012` con il numero della riga e i valori attesi (US-05 AC-03). Una tabella vuota o una cella non numerica sono ancora `E2012`.
4. **Significato.** `rows { 1 2; 3 4 }` è esattamente `[[1, 2], [3, 4]]`: la riscrittura avviene dopo il parsing e prima del risolutore, come A2/A3, quindi le unità implicite di A1 valgono nelle celle e l'`ir_hash` è quello della lista.
5. **Nome.** `rows` non è una parola chiave: è una tabella solo se seguita da `{` fuori dalle intestazioni di `if`/`for`/`where`. `rows` resta un nome valido per variabili e parametri.
6. **Dialetto.** In un file 1.x `rows { ... }` è `E2013`: scrivi `sloth 2.0;` o usa la lista.
7. **Formattatore.** `sloth fmt` conserva la tabella: fino a due righe sta su una riga, da tre in poi una riga per ogni `;`.
8. **Migrazione.** `sloth fmt --migrate` converte una lista di almeno due righe di numeri letterali con lo stesso numero (almeno due) di valori, senza commenti dentro; il programma riscritto deve dare lo stesso albero, altrimenti si lascia il testo di prima. Le liste con nomi o espressioni non cambiano.

## Costo accettato

Una seconda forma per le liste di numeri. La simmetria dichiarata una volta (A4 `sym`) e le tabelle con colonne denominate (B1 `body`) restano fuori da questa RFC.

## Alternative scartate

- Righe senza `;` separate da a capo: il lessico ignora gli a capo e i numeri negativi darebbero ambiguità con la sottrazione.
- Una parola chiave nuova: `rows` evita di riservare un nome e funziona dove la guida prevede già blocchi `nome(...) { ... }`.
- Celle con espressioni: reintrodurrebbe l'ambiguità di `4 -3`.

## Misura

Sul corpus di 72 file migrati con `sloth fmt --migrate` (binario dev della 1.97): da 24.584 token lessicali (dopo A1 e A2/A3) a 23.536, cioè −1.048 token (−4,3% rispetto a prima di A8). Le tabelle prodotte sono 51. La stima di partenza (circa 2.030 token, contando ogni vettore numerico) era un limite superiore: molti vettori sono singoli o contengono nomi. Geometria identica su tutti i 72 file (`check_equivalence.py`). BPE non misurato.
