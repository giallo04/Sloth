# RFC A11: cicli indicizzati e a più legami

**Stato:** implementata il 17 dicembre 2026 (D-47). Nessun builtin nuovo. Vale anche nei file 1.x: nessun significato esistente cambia.

## Perché

Nel corpus quasi non ci sono cicli (29 righe `for`, 2 `range`), ma è un effetto dell'autore umano: l'LLM che scrive Sloth deve oggi calcolare a mano gli indici e le posizioni. La prova è semplice: `for e in enumerate(pts) { sphere(1 + e[0]).at(by: e[1]) }` **non compila** (`E4001`, l'indice di `enumerate` non è un numero puro), mentre `for i, p in pts { sphere(1 + i).at(by: p) }` sì. Il costo non è nei token ma negli errori e nei giri di correzione.

## Proposta

1. **Indice ed elemento:** `for i, x in L { ... }`. `i` è un `Int` da 0, `x` l'elemento.
2. **Prodotto:** `for i in A, j in B { ... }`. Il risultato è una lista **piatta**. Un legame può dipendere dai precedenti (`j in 0..i`); `where` vede tutte le variabili.
3. **I due si combinano:** `for k, a in xs, b in 0..2 { ... }`.
4. **Percorsi:** un `Path2` o `Path3` si itera sui suoi punti, in ordine. Con `resample(rail, n)` si ottengono `n` punti equidistanti per lunghezza d'arco: `for i, p in resample(rail, 8) { ... }` posa un oggetto lungo il percorso senza calcolare `t`.

## Regole

- Una `for` con un solo legame e senza indice è identica a prima (stesso albero, stesso risultato).
- Un percorso chiuso non ripete il primo punto.
- Gli elementi di un percorso sono `Vec2<Length>` o `Vec3<Length>`.
- Errori: dopo la variabile serve `in` (`E2001`, come oggi); un obiettivo che non è lista, intervallo, percorso o vettore resta `E4010`.
- `sloth fmt` conserva la forma scritta.

## Misura

Prova su tre coppie di programmi equivalenti (forma nuova e forma espansa), compilati con il binario release (Rust 1.100): geometria identica (stessi triangoli e volume) per il prodotto 3×2 (1.344 triangoli, 23,56 mm³) e per i punti lungo un percorso (1.240 triangoli, 11,46 mm³). Token lessicali: 70 contro 72 per il percorso. **Il guadagno in token è trascurabile; il valore è nell'eliminare il calcolo manuale.** Non misurato: BPE, effetto sul benchmark con un LLM (M4).

Test: `m2_a11_*` (6, in `crates/sloth-syntax/tests/for_binds.rs`).

## Alternative scartate

- Un builtin `repeat` con layout (O5): sul corpus guadagna l'1,2%, aggiunge un nome (D-21) e un secondo modo di ripetere. Il `for` già copre lineare, griglia e percorso.
- Una parola chiave `ring`/`grid`: ogni layout nuovo è un nome in più; il prodotto di due intervalli è `for i in .., j in ..`.
- `enumerate` e `zip` come unica via: l'indice ha una dimensione che fa fallire il tipo (vedi sopra).

## Costo accettato

Una virgola in più dopo `for`. Un `for` con tre legami può produrre molti elementi: vale il limite di triangoli di sempre (`E9003`).
