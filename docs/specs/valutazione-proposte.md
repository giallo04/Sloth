# Valutazione delle proposte (17 dicembre 2026)

Decisioni finali su ogni proposta attuata o in attesa, con la regola della M2: si tiene ciò che riduce il costo dove pesa di più (soglia di D-28), senza nomi nuovi che non ne tolgano altri (D-21).

> **Nota di aggiornamento:** questa tabella fotografa la valutazione del 17 dicembre 2026. Dopo di essa `decisioni.md` registra come implementati A4 (D-51), A5 (D-48), A6 (D-49), A9, O2 (D-52), O3 (D-53), O4 (D-46, D-52, D-55) e O6 (D-50), oltre a parti di O1 (D-54, D-55, D-56). Le righe "Rinviata" e "serve RFC" qui sotto vanno lette come stato alla data della valutazione.

**Solo A11 è implementata in questa revisione.** Tutto il resto è una decisione sulla carta: nessun codice, nessuna misura nuova.

| Proposta | Stato prima | Decisione | Motivo |
|---|---|---|---|
| A1 unità implicite | attuata | **Confermata** | −8% stimato, geometria identica |
| A2/A3 `.at`, `.color`, `#colore` | attuate | **Confermate** | 92 `.at(`, 130 `.color(` nella copia migrata |
| A8 `rows { }` | attuata | **Confermata, con riserva** | −15,0% lessicale ma solo −8,6% BPE: per il costo in token di un modello conta il BPE |
| A10 liste per espressione | in attesa | **Chiusa** | il `for` è già un'espressione; la parte che mancava (indice, prodotto, percorso) è A11 |
| **A11 cicli indicizzati** | nuova | **Accettata e implementata** | [RFC A11](rfc-a11-cicli.md), D-47 |
| A4 `sym x { }` | in attesa | **Rinviata** | 5 usi e 101 token nel corpus: sotto la soglia di D-28. Da riaprire con i banchi di M3 (`body`) |
| A5 `soft(k) { }` | in attesa | **Accettata come direzione, serve RFC** | 32 chiamate di `smooth_union`, 1.115 token |
| A6 campo→solido implicito | in attesa | **Accettata come direzione, serve RFC** | 23 chiamate di `field_to_solid`, 1.195 token; vale D-20 (nessun tipo `Shape`) |
| A7 risoluzione automatica | in attesa | **Dopo F1** | invariata |
| A9 `.rot(x:, y:, z:)` | in attesa | **Accettata, stessa tecnica di A2** | 26 `rotate`, 607 token; riscrittura sintattica, nessun builtin |
| O1 rampe, O2 selettori, O3 relazioni | in attesa | **Confermate** | non toccate da A11 |
| O4 fori a intento | bozza | **Approvata nella forma stretta** | solo dall'alto, `at:` sempre lista di punti. Vale il rischio dichiarato: cambia `ir_hash` |
| O5 `repeat` | in attesa | **Respinta** | −1,2% su B-09; A11 copre lineare, griglia e percorso |
| O6, O8 | in attesa | **Confermate** | invariate |
| O7 posa da landmark | Could | **Rinviata** | dipende da `body` (M3) |

## Cosa non è stato verificato

- Il criterio di uscita di M2 (−40% sulla mediana di ogni dominio) **non è raggiunto**: l'ultima misura (17 dicembre) dà −18,3% sugli esempi e −12,7% sul cookbook, e questa revisione non la cambia.
- `cargo test --workspace`, `clippy` e `rustfmt` non sono stati eseguiti qui; sono stati eseguiti solo i test del crate `sloth-syntax` (26 verdi) e la compilazione release.
- `scripts/check_equivalence.py` non è stato rieseguito sul corpus (nessun `.sloth` del corpus è cambiato).
