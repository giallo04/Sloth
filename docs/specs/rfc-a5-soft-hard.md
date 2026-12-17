# RFC A5: fusione liscia come ambito (`soft` e `hard`)

**Stato:** accettata e implementata il 17 dicembre 2026 (D-48). Nessun builtin nuovo. Valida in `sloth 2.0;` e `sloth 1.x;`: nessun significato esistente cambia.

## Perché

Nel corpus `smooth_union` compare 32 volte in 7 file (1.115 token) e richiede di passare esplicitamente `k:` a ogni chiamata. Scrivere `soft(2) { a + b - c }` al posto di `smooth_difference(smooth_union(a, b, k: 2mm), c, k: 2mm)` riduce i token e rende leggibili le composizioni organiche.

## Proposta

1. **`soft(k) { ... }`**: `k` è un `Length > 0`. Dentro il blocco gli operatori `+` e `-` su `Field` o `Solid` diventano unione e differenza lisce con raggio `k`.
2. **`hard { ... }`**: dentro un blocco `soft`, ripristina le booleane nette per le sotto-espressioni contenute.
3. **Tipi e unità**: `k` inferisce `mm` (o l'unità del file) nei file `sloth 2.0;`. Il tipo dell'espressione `soft`/`hard` è il tipo dell'espressione finale del blocco (`Field` o `Solid`).

## Alternative scartate

- Un operatore binario speciale `++` o `~+`: introduce nuovi operatori da ricordare e non permette di comporre intere gerarchie sotto un unico raggio.
