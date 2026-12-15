# Registro degli idiomi

Dove si concentra il costo in token del corpus (esempi e ricette), misurato con `scripts/mine_idioms.py`. È il punto di partenza del metodo "per idiomi" della M2: si riscrive per primo ciò che costa di più e si ripete spesso.

Rigenerare: `python3 scripts/mine_idioms.py --top 25` (anche su cartelle proprie: `python3 scripts/mine_idioms.py mia_statua/`; i dati restano in locale). Il conteggio dei token segue la stessa regola di `scripts/measure_baseline.py` e di `sloth tokens`.

## Misura di partenza (15 dicembre 2026)

```text
72 file, 27946 token; chiamate ripetute (>= 2), per costo totale

funzione                 chiamate  tok.tot tok/ch.  arg  % corpus  note
hull                           74     4327      62    1    15.5%  
sfaccettato                    52     3629      66    1    13.0%  helper locale
move                          108     3233      29    2    11.6%  
paint                         136     3126      22    2    11.2%  
union                          42     2519      41    1     9.0%  
oct                           106     1886      18    7     6.7%  helper locale
field_to_solid                 23     1195      38    2     4.3%  
pnt                           106     1136      10    3     4.1%  helper locale
smooth_union                   32     1115      21    3     4.0%  
trap_oct                       53      956      18    7     3.4%  helper locale
blk                            42      729      17    6     2.6%  helper locale
tf_block                       25      628      25    5     2.2%  helper locale

helper locali ricorrenti (candidati a builtin o a idioma di std):
  sfaccettato: 52 chiamate in 3 file, 3629 token
  oct: 106 chiamate in 1 file, 1886 token
  pnt: 106 chiamate in 1 file, 1136 token
  trap_oct: 53 chiamate in 1 file, 956 token
  blk: 42 chiamate in 1 file, 729 token
  tf_block: 25 chiamate in 1 file, 628 token
  blk_rot: 17 chiamate in 1 file, 450 token
  cfr_fill: 15 chiamate in 1 file, 326 token
  sezione_meta: 16 chiamate in 1 file, 292 token
  u: 57 chiamate in 1 file, 266 token
```

## Letture

- **`hull` pesa il 15,5% del corpus** e, con `union`, `move` e `paint`, supera la metà del costo. Sono le operazioni da scrivere in forma più corta.
- **`sfaccettato`, `oct`, `trap_oct`, `blk`, `pnt`** sono helper locali ricorrenti: ogni file se li riscrive per costruire volumi convessi da punti o da nodi. È la prova che manca un modo diretto di dire "il volume convesso di questi punti".
- **Prima correzione applicata:** `hull([[x, y, z], ...])` accetta una lista di punti `Vec3<Length>` e restituisce il solido convesso (CHANGELOG 1.2.0). I punti interni o sulle facce vengono scartati da soli, quindi non servono più i cubetti-nodo. Gli esempi esistenti non sono stati riscritti: la geometria resta identica finché non lo si decide per file.

## Prossimi passi (misurabili)

1. Riscrivere con `hull` da punti i tre file che usano `sfaccettato` e confrontare triangoli, volume e token con `sloth tokens` prima e dopo.
2. Studiare per `move`/`paint` (forma `.at(...)`/`.color(...)` o argomenti posizionali) il guadagno atteso con `sloth tokens --items`.
3. Ripetere la misura dopo ogni modifica: nessun idioma può peggiorare.
