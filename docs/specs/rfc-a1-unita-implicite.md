# RFC A1: unità implicite in `sloth 2.0;`

**Stato:** accettata il 16 dicembre 2026 (D-18, delega del manutentore). Implementata; accettazione confermata dal manutentore il 17 dicembre 2026. Misure su una copia migrata del corpus: mediana cookbook da 55 a 50 token, esempi da 1035 a 918, `ir_hash` invariato sugli 83 file che compilano.

## Proposta
- In un file `sloth 2.0;` un numero senza suffisso che rappresenta una lunghezza o un angolo vale `mm` o `deg`.
- `unit cm;` in testa al file cambia l'unità di lunghezza implicita (US-02 AC-02).
- I tipi dimensionali restano verificati: lunghezza più angolo resta un errore (US-02 AC-04).
- Il suffisso esplicito resta valido. I file 1.x non cambiano significato.

## Regole di inferenza
1. **Posizione con tipo dichiarato** (argomento di builtin, parametro `fn` o `part`, elemento di vettore tipizzato): il letterale prende l'unità.
2. **Somme e sottrazioni:** il letterale sommato o sottratto a una lunghezza o a un angolo prende la stessa grandezza. In `w * 0.5 + 2`, con `w` lunghezza, `2` è 2 mm (2 cm con `unit cm;`) e `0.5` resta un fattore.
3. **`let`, `const` e `param`:** il tipo viene dagli usi nello stesso file (in un `param` anche gli estremi dell'intervallo prendono l'unità). Con `let r = 5; sphere(r: r)`, `r` è 5 mm. Senza usi dimensionali il valore resta adimensionale.
4. **Usi in conflitto:** un nome usato sia come lunghezza sia come angolo è un errore (US-02 AC-03).
5. **Confini di file:** ogni file ha il suo `unit`, e l'inferenza non attraversa `use`. Il tipo di una `const` esportata dipende solo dal file che la dichiara.
6. **Confronti e funzioni omogenee:** confronti, `min`, `max`, `clamp` e i rami di un `if` seguono la regola delle somme (`min_wall(s) >= 1` vale 1 mm).
7. **Espressioni di soli numeri puri:** in una posizione tipizzata l'unità si applica al risultato (`sphere(r: 10 / 2)` ha raggio 5 mm).
8. **Moltiplicazione e divisione** non fissano l'unità: in `w / n`, `n` resta adimensionale.
9. **Propagazione:** con `let a = 5; let b = a; sphere(r: b)` anche `a` è una lunghezza. Un nome usato anche dove serve un numero puro (estremo di un intervallo, indice) è un conflitto.

## Esempi prima e dopo
```sloth ignore: confronto 1.x/2.0 in un solo blocco
// 1.x
let r = 5mm;
sphere(r: r).move(by: [14mm, 0mm, 2mm])

// 2.0
let r = 5;
sphere(r: r).move(by: [14, 0, 2])
```

```sloth ignore: due file (lib.sloth e main.sloth) in un solo blocco
// lib.sloth
const R = 5;          // nessun uso dimensionale qui: resta adimensionale

// main.sloth
use "lib.sloth";
sphere(r: R)          // errore: scrivi 5mm (o annota il tipo) in lib.sloth
```

## Migrazione
`sloth fmt --migrate` toglie i suffissi `mm` e `deg` ridondanti, cioè solo dove il significato non cambia. Restano quelli che servono a fissare il tipo (per esempio una `const` di libreria senza usi nel suo file) e le altre unità, come `cm`.

## Costo accettato
Il significato di un `let` può dipendere da righe lontane, e il risolutore deve raccogliere tutti gli usi prima di assegnare il tipo. Un uso in conflitto produce un errore, non una scelta silenziosa (BR-02).

## Alternative scartate
- Assegnare l'unità solo nelle posizioni tipizzate, con `let x = 5; x + 2mm` errore (bozza precedente).
- Far vincere il primo uso: l'ordine delle righe cambierebbe il significato.
- Lasciare che lo stesso nome valga `mm` o `deg` a seconda dell'uso.
- Far decidere il tipo di una `const` a chi la importa, o darle comunque l'unità della libreria.
- Rendere facoltative le unità anche in 1.x: cambierebbe la diagnostica di file esistenti.

## Misura (stima testuale, non compilata)
Sessione precedente, su 27.790 token lessicali, prima della fase 0 e con la regola della bozza precedente: 2.353 suffissi (8,5%), di cui 2.203 in posizione dimensionale e 150 dentro espressioni. Togliere i 2.203 vale circa −8,0% lessicale e −5,5% BPE; mediana cookbook da 55 a 50, esempi da 1.035 a 918. Lo script di stima non è nel repo e i numeri non sono stati rimisurati.

Da sola A1 non raggiunge il −40% di M2.
