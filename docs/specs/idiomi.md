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

## Stato al 15 dicembre 2026

Fatto (patch `sloth-fase0`):

- `hull([[x, y, z], ...])` accetta punti `Vec3<Length>` (`crates/sloth-eval/src/hull3.rs`): involucro convesso deterministico; punti interni o sulle facce scartati; meno di 4 punti o tutti complanari danno `E5310`; punti quasi coincidenti fusi (entro 1e-6 dell'estensione).
- `sloth tokens <file|dir>... [--items] [--top N] [--format text|json]`: stessa regola di `scripts/measure_baseline.py` (verificata identica su 72 file).
- `scripts/mine_idioms.py`: classifica le chiamate ripetute e gli helper locali per costo.

Non verificato:

- Suite completa del workspace, `clippy`, `rustfmt` e build con la toolchain 1.100 (provato solo con la 1.97).
- `docs/reference.md` ritoccato a mano: rigenerarlo con `python3 scripts/gen_language_ref.py`.
- `docs/language.md` elenca ancora `hull` senza i punti.

## Prossimo passo: sostituire `sfaccettato` (misurabile)

File che usano l'helper (token misurati con la regola ufficiale):

| File | Token | Chiamate a `sfaccettato` |
|---|---:|---:|
| `examples/logo.sloth` | 1.529 | 14 |
| `docs/cookbook/gallery_low_poly_penguin.sloth` | 2.526 | 26 |
| `docs/cookbook/mascot_sloth.sloth` | 1.528 | 14 |

L'helper attuale è `hull(map(punti, |p| move(sphere(d: 0.3mm, segments: 4), by: p)))`. Le sferette gonfiano il solido di circa 0,15 mm per lato rispetto all'hull dei punti nudi. **La geometria non resta identica**: la differenza attesa è piccola e va misurata, non assunta. Questo vale anche per i file `.expect` delle ricette, che vanno controllati.

Procedura per ogni file:

1. Prima: `sloth tokens <file> --items`; `sloth build <file> --out out_prima --lenient --allow-open-mesh --export stl`; leggere da `report.json` triangoli, `volume_mm3` e `is_closed_manifold` per parte.
2. Sostituire `sfaccettato(punti)` con `hull(punti)` e togliere la definizione dell'helper (se serve il gonfiore, compensarlo in modo esplicito, non con le sferette).
3. Dopo: stesse misure in `out_dopo`.
4. Accettare solo se: mesh ancora chiuse, token in calo, differenza di volume spiegata dal gonfiore (circa superficie × 0,15 mm) e ricette `.expect` ancora verdi (`cargo test -p sloth-cli --test cookbook`, se presente, o `cargo test --workspace`).
5. Registrare qui sotto la tabella prima/dopo.

Poi, nell'ordine: studiare per `move`/`paint` la forma più corta con `sloth tokens --items`; ripetere `mine_idioms.py` dopo ogni modifica (nessun idioma può peggiorare).

## Tabella prima/dopo (da compilare)

| File | Token prima | Token dopo | Triangoli prima | Triangoli dopo | Volume prima (mm³) | Volume dopo (mm³) | Chiuse |
|---|---:|---:|---:|---:|---:|---:|---|
| `examples/logo.sloth` | 1.529 | | | | | | |
| `docs/cookbook/gallery_low_poly_penguin.sloth` | 2.526 | | | | | | |
| `docs/cookbook/mascot_sloth.sloth` | 1.528 | | | | | | |