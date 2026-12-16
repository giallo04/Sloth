# Registro degli idiomi

Dove si concentra il costo in token del corpus (esempi e ricette), misurato con `scripts/mine_idioms.py`. È il punto di partenza del metodo "per idiomi" della M2: si riscrive per primo ciò che costa di più e si ripete spesso.

Rigenerare: `python3 scripts/mine_idioms.py --top 25` (anche su cartelle proprie: `python3 scripts/mine_idioms.py mia_statua/`; i dati restano in locale). Il conteggio dei token segue la stessa regola di `scripts/measure_baseline.py` e di `sloth tokens`.

## Misura di partenza (15 dicembre 2026)

Storica: presa prima di D-17 e con il minatore che contava anche le definizioni `fn nome(...)` come chiamate (corretto in seguito).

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

- **`hull` è la voce più costosa** e, con `union`, `move` e `paint`, copre il **40,1%** del corpus di partenza contando una sola volta le chiamate annidate (le percentuali della tabella si sovrappongono e non si sommano).
- **`sfaccettato`, `oct`, `trap_oct`, `blk`, `pnt`** sono helper locali ricorrenti per costruire volumi convessi da punti o da nodi.
- **Il costo di `sfaccettato` era negli argomenti, non nell'helper:** `sfaccettato(x)` e `hull(x)` valgono gli stessi token. Toglierlo ha risparmiato solo le tre definizioni (156 token, 0,6% del corpus).

## Stato al 15 dicembre 2026

Fatto:

- `hull([[x, y, z], ...])` da punti `Vec3<Length>` (`crates/sloth-eval/src/hull3.rs`), `sloth tokens`, `scripts/mine_idioms.py`.
- Minatore: le definizioni `fn` non contano più come chiamate.
- Guida LLM (`docs/LLM/prompt.txt`, idioma 4): vertici diretti al posto dei cubetti-nodo.
- `sfaccettato` sostituito con `hull(punti)` in tre file (D-17).
- `docs/reference.md` rigenerato dal registro (nessuna differenza); `docs/language.md` cita `hull` sui punti.

Non verificato:

- `cargo test --workspace`, `clippy`, `rustfmt`, toolchain 1.100 (provato con la 1.97, build release senza LTO).
- Stampa o passaggio in uno slicer dei tre modelli modificati: le punte non sono più arrotondate dalle sferette.

### Idioma 4 della guida: stesso solido di prova, due sezioni ottagonali

| Versione | Token (file completo) | Triangoli | Volume (mm³) | Bbox | Chiusa |
|---|---:|---:|---:|---|---|
| Cubetti-nodo (1,6 mm) | 332 | 46 | 85.420 | 135,6 × 103,6 × 6,3 | sì |
| Punti, con `u()` | 209 (−37%) | 28 | 85.039 (−0,45%) | identico | sì |

Senza `u()`, con misure in mm, la versione a punti vale 173 token. Il volume differisce perché i cubetti allargano anche gli smussi.

### Sostituzione di `sfaccettato`: prima e dopo

| File | Token prima | Token dopo | Triangoli prima | Triangoli dopo | Volume prima (mm³) | Volume dopo (mm³) | Chiuse |
|---|---:|---:|---:|---:|---:|---:|---|
| `examples/logo.sloth` | 1.529 | 1.477 | 2.958 | 1.460 | 56.789 | 55.114 (−2,9%) | sì → sì |
| `docs/cookbook/gallery_low_poly_penguin.sloth` | 2.526 | 2.474 | 2.769 | 1.518 | 23.002 | 22.292 (−3,1%) | **no → sì** |
| `docs/cookbook/mascot_sloth.sloth` | 1.528 | 1.476 | 2.958 | 1.460 | 56.789 | 55.114 (−2,9%) | sì → sì |

La perdita di volume corrisponde a uno scostamento medio di 0,11-0,14 mm sulla superficie, coerente con sferette di raggio 0,15 mm a 4 segmenti. Componenti connesse invariate (1, 2, 1). Anteprime PNG di logo e pinguino confrontate a vista: indistinguibili in scala.

Corpus intero: 27.946 → 27.790 token; 71 → 72 parti chiuse su 73; triangoli 1.329.668 → 1.325.421; mediane invariate (55 e 1.035).

Il pinguino si chiude perché cambia la geometria in ingresso, **non perché il difetto del motore sia corretto**. Il caso che lo riproduce è conservato in `tests/regressions/open_mesh/pinguino_nodi.sloth` per M1.

## Prossimo passo

RFC (M2, BR-04) per le unità implicite (A1, D-18), `[14, -2.5, 16.5]` in `sloth 2.0;`. Sostituisce la proposta precedente dell'unità sul vettore, `[14, -2.5, 16.5]mm`, per la quale erano stimati 987 token in meno (3,5% del corpus di partenza); per le unità implicite il risparmio è da misurare. Le sole abbreviazioni non bastano per il −40% di M2: conviene misurare subito dopo catene e operazioni a intento (`move`/`paint`, fori, `repeat`).

Le schede di audit degli 11 moduli `std::*` ([M2](linguaggio-conciso.md), US-13) sono da scrivere.
