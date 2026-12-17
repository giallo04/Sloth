# RFC O4 (prima parte): fori a intento in `sloth 2.0;`

**Stato:** bozza del 17 dicembre 2026, in attesa di revisione del manutentore (BR-04, D-06). Decisione collegata: D-46 (Proposta). Nessun codice scritto. Tasche, gusci e incisioni restano a una RFC successiva.

## Proposta

```sloth
// oggi (2.0)
let drill = hole(d: 5.5, depth: t + 2).at(z: t + 1);
foot + wall + stud - drill.at(-12) - drill.at(8)

// proposta
(foot + wall + stud).hole(d: 5.5, at: rows { -12 0; 8 0 })
```

## Regole

1. **Forme.** `s.hole(d:, at:, depth?:)` e `s.hole("M3", at:, depth?:, head?:, insert?:)` restituiscono `s` meno i fori. I builtin 1.x restano.
2. **Posizioni.** `at:` è sempre una lista di punti `[x, y]` (letterale, `rows` o nome). Una lista piatta come `[-12, 8]` è un errore: potrebbe essere un punto o due ascisse (BR-02).
3. **Faccia.** In questa prima parte solo dall'alto, lungo −Z, a partire dal massimo z del riquadro di `s`. `on:` è rinviato.
4. **Profondità.** Senza `depth` il foro attraversa tutto il riquadro di `s` e sconfina da solo da entrambi i lati. Con `depth` la si misura dal massimo z, con lo sconfinamento solo verso l'alto.
5. **Viti.** La taglia resta una stringa: `M3` senza virgolette costa gli stessi token e richiederebbe una nuova risoluzione dei nomi.
6. **Errori.** `depth` mancante con `insert:`, se non ricavabile dalla tabella delle viti, è un errore che lo nomina (US-08 AC-04).

## Costo accettato e rischi

- Non è una riscrittura solo sintattica come A2, A3 e A8: la profondità passante dipende dal riquadro, quindi serve un metodo valutato a runtime.
- "Passante" taglia tutta la colonna sotto il foro, anche parti di `s` che stanno più in basso.
- Passare un file esistente a `.hole` può cambiare l'`ir_hash` e, dove oggi l'utensile parte sopra la faccia (B-08: `h + 0.5`), anche la profondità di 0,5 mm. `fmt --migrate` non converte i fori.
- BR-01: con `depth` il test confronta l'`ir_hash` con la forma espansa; senza `depth` confronta volume, riquadro e chiusura.

## Misura (stima, non eseguibile)

Banchi 2.0 riscritti a mano con la forma proposta e contati con la regola lessicale. La forma non compila ancora, quindi geometria e BPE non sono verificati.

| Banco | 1.x | 2.0 oggi | Con `.hole` | Rispetto a 1.x |
|---|---:|---:|---:|---:|
| B-06 | 181 | 122 | 103 | −43% |
| B-08 | 350 | 287 | 241 | −31% |
| B-13 | 265 | 218 | 170 | −36% |

Con B-06 a 103 la mediana meccanica passa da 184 a 103 (−44%). Testo e assiemi migliorano ma non arrivano a −40%. Nel corpus i fori compaiono in un solo file: le mediane di esempi e cookbook non cambiano in modo apprezzabile.

## Alternative scartate

- Partire da `repeat` (O5): su B-09 la stima è da 83 a 82 token.
- `at:` con lista di ascisse: più corta, ma ambigua.
