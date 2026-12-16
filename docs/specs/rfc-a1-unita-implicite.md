# RFC A1: unità implicite in `sloth 2.0;`

**Stato:** bozza, da approvare (M2, BR-04; D-18). Il compilatore non è stato toccato.

## Proposta
- In un file `sloth 2.0;` un numero senza suffisso, dove il tipo atteso è una lunghezza o un angolo, vale `mm` o `deg`.
- `unit cm;` in testa al file cambia l'unità di lunghezza implicita (US-02 AC-02).
- I tipi dimensionali restano verificati: lunghezza più angolo resta un errore (US-02 AC-04).
- Il suffisso esplicito resta valido. I file 1.x non cambiano significato.

## Regola di inferenza
L'unità si assegna solo al letterale che sta in una posizione con tipo dichiarato (argomento di builtin, parametro `fn` o `part`, elemento di vettore tipizzato). Un `let x = 5;` resta adimensionale: `x + 2mm` è un errore che propone `5mm` (US-02 AC-03).

## Alternative scartate
- Inferire il tipo di un `let` dal primo uso: il significato dipenderebbe da righe lontane.
- Rendere facoltative le unità anche in 1.x: cambierebbe la diagnostica di file esistenti.

## Misura (stima testuale, non compilata)
Sessione precedente, su 27.790 token lessicali, prima della fase 0: 2.353 suffissi (8,5%), di cui 2.203 in posizione dimensionale e 150 dentro espressioni. Togliere i 2.203 vale circa −8,0% lessicale e −5,5% BPE; mediana cookbook da 55 a 50, esempi da 1.035 a 918. Lo script di stima non è nel repo e i numeri non sono stati rimisurati dopo la fase 0.

Da sola A1 non raggiunge il −40% di M2.

## Domande aperte
- Le espressioni miste (`w * 0.5 + 2`): il letterale sommato a una lunghezza prende l'unità o è un errore?
- `unit` vale anche per i moduli importati? Proposta: no, ogni file ha la sua.
