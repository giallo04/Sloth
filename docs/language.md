# Forma: guida rapida (v1.7)

> **Fonte:** solo codice e test attuali (parser, evaluator, type checker, `forma-units`, `forma-builtins`, diagnostici, CLI, esempi). Il README e la spec precedente non sono usati. Aggiornata al 29/11/2026 (sprint 8, M-36 fase 13b).
> I comportamenti non confermati o ancora imperfetti sono segnalati dove servono e raccolti in `language-full.md` (sezione 11).

## 0. Dieci regole per chi genera codice Forma

1. La prima istruzione è `forma 1.2;`.
2. Ogni grandezza fisica ha l'unità attaccata al numero: `10mm`, `45deg`. Un numero nudo dove serve una lunghezza è `FRM-E4012`.
3. Passare gli argomenti **con nome** (`cylinder(h: 5mm, d: 4mm)`): un nome sbagliato è un errore, un posizionale sbagliato no.
4. Il secondo argomento posizionale di `cylinder`, `capsule`, `ngon` e il primo di `sphere` sono **diametri**; il raggio solo con `r:`.
5. Il risultato di un blocco è l'ultima espressione **senza** `;`.
6. I solidi hanno un ruolo: `body` si somma (`+`), `void` (fori, tasche) si sottrae (`-`).
7. `fn` vuole `-> Tipo`; `param` vuole `: Tipo = default`; `assert`/`expect` vogliono `, "messaggio"`.
8. Le stringhe stanno su una sola riga.
9. `vec3(1, 2, 3)` senza unità non è una lunghezza: scrivere `vec3(1mm, 2mm, 3mm)` o `[1mm, 2mm, 3mm]`.
10. Per correggersi: `forma check --format json` restituisce `code`, `span`, `message`, `help` e `fixes`; `forma check --fix` applica quelli `machine`.

## 1. Forma di un file

```forma
forma 1.2;                                   // obbligatorio: `forma MAJOR.MINOR;`

use std::enclosure::*;
use std::fasteners::*;

meta { title: "Kit", intent: "Scatola con manopola", author: "me" };
process { printer: "bambu-a1", material: "pla", quality: "standard" };

/// Spessore delle pareti.
param wall: Length = 2.4mm in 1.6mm..=4mm step 0.2mm;   // intervallo e passo opzionali
const board = [70mm, 50mm];                             // il tipo si può omettere
const outer = [board.x + 2 * wall, board.y + 2 * wall]; // .x .y .z sulle liste

fn shell() -> { base: Solid, lid: Solid, lid_closed: Solid } {             // `-> Tipo` è obbligatorio; può essere un record
    box_with_lid(inner: [60mm, 40mm, 20mm], wall: wall)
}

part Knob(r_base: Length = 14mm, h: Length = 16mm) {    // `nome: Tipo`, default opzionale
    print { orient: "auto" };
    let blank = revolve(polygon([[0mm, 0mm], [r_base, 0mm], [r_base, h], [0mm, h]]));
    blank                                               // ultima espressione senza `;` = risultato
}
```

Elementi di primo livello: `use`, `meta`, `process`, `param`, `const`, `fn`, `part`, `assembly`, `plate`, oppure un'istruzione (`assume`, `expect`, `assert`, `let`, `inspect`). `meta` e `process` sono liste `nome: valore` tra graffe e terminano con `;`. Una `part` può avere o no le parentesi (`part Base { … }`) e si **richiama come una funzione**: `Base()`, `Knob()`.

Regole del parser:
- `param nome: Tipo = valore;` (tipo e default obbligatori); `const nome = valore;`.
- `fn nome(args) -> Tipo { … }`.
- `assert cond, "msg";`, `expect cond, "msg";`, `inspect "etichetta", valore;`.
- `let nome = espr;` oppure `let nome: Tipo = espr;`.

**Versione.** La riga è obbligatoria (senza: `FRM-E2001`, con fix automatico che inserisce `forma 1.2;`). Si accetta `MAJOR = 1` con `MINOR` da 0 a 2; `1.3` o `2.0` danno `FRM-E2001` «incompatible pragma version» (con `help`). Le versioni `1.0`, `1.1`, `1.2` hanno la stessa semantica.

## 2. Lessico e unità

- Commenti `// …` e di documentazione `/// …` (prima di `param`, `part`…). Stringhe `"…"` su una riga (altrimenti `FRM-E1003`).
- Parole chiave: `forma use as meta process param const fn part assembly plate instance place print let if else for in where assert expect assume inspect true false`. `step` e `copies` sono contestuali e restano identificatori.
- Riservate (errore se usate come nome): `struct enum match while loop import export pub mut type return break continue yield`. Una parola chiave usata come nome (es. `plate`) dà `FRM-E2001 expected identifier`. I nomi dei builtin si possono usare come nomi di variabile, parametro o costante (`let scale = 2;`): in posizione di chiamata `scale(...)` e' sempre la funzione. Una `fn`, `part`, `assembly` o `plate` con il nome di un builtin da' `FRM-E3005`.
- Numeri: intero (`3`), decimale (`2.5`), **quantità** = numero attaccato all'unità senza spazio (`12.5mm`, `45deg`, `80g`).
- **Unità** (15): lunghezza `um mm cm m inch`; angolo `deg rad turn`; area `mm2 cm2`; volume `mm3 cm3 ml`; massa `g kg`. Vale solo la forma canonica: `mn`, `MM`, `degs` danno un errore con suggerimento.
- Operatori: `+ - * / %`, `&& || !`, `== != < <= > >=`, `=`, `:`, `::`, `.`, `..`, `..=`, `->`.

## 3. Tipi

`Bool`, `Int`, `Num`, `Str`, `Length`, `Angle`, `Area`, `Volume`, `Mass`, `Dim` (misura con tolleranza), `Fit`, `Shape2` (profilo 2D), `Solid` (ruolo `body` o `void`), `Frame`, `BBox`, `Range`, `Vec2`, `Vec3`, `List<T>` (es. `List<Vec2>`), record `{ nome: Tipo, … }`. `Vec2`/`Vec3` si scrivono con o senza argomento di tipo (`Vec3` o `Vec3<Length>`).

- Sommare lunghezze e angoli non compila. Il letterale intero `0` vale zero in qualunque unità. `Int` si converte in `Num`; `Num` e `Length / Length` sono lo stesso tipo.
- **I vettori portano la dimensione fisica.** `[1mm, 2mm]` è `Vec2<Length>`; `[1, 2]` è `Vec2<Num>`. Il letterale con quantità di dimensioni diverse (`[1mm, 2deg]`) dà `FRM-E4001`; `Int`/`Num` (per esempio lo zero nudo) si mescolano con le quantità.

## 6. Ruoli `body` e `void`

Le primitive danno solidi `body` (si sommano). Gli utensili `hole`, `slot`, `pocket`, `counterbore`, `countersink`, `screw_hole`, `nut_trap`, `heat_insert_hole`, `cutter` danno solidi `void`: si **sottraggono** (`ear - screw_hole("M3", depth: 3mm)`) o si applicano con `drill` / `cut_at`.

## 10. Errori frequenti

| Sintomo | Causa | Correzione |
| --- | --- | --- |
| `FRM-E4012` | numero senza unità (`box([10, 10, 5])`) | scrivere `10mm` |
| `FRM-E2001 expected identifier` | parola chiave o riservata usata come nome (es. `plate`) | cambiare nome |
| `FRM-E2001` versione | manca la riga di versione, è incompleta o ha `MINOR > 2` | `forma 1.2;` come prima istruzione (`check --fix` la inserisce) |
| `FRM-E2001 expected …` su `assert`/`expect`/`inspect`/`fn` | manca `, "messaggio"` o `-> Tipo` | completare la sintassi (sezione 1) |
| `FRM-E1003` | stringa su più righe | chiuderla sulla stessa riga |
| `FRM-E5201` | `assert` fallita | correggere il modello o la condizione |
| `FRM-E5311` | nome di argomento sbagliato (`kind:` invece di `head:` in `screw_hole`) | usare il nome suggerito |
| `FRM-E5315` | più posizionali di quanti ne preveda la firma | togliere l'argomento o passarlo col nome |
| `FRM-E5313` | obbligatorio mancante, oppure `d`/`r` insieme o assenti | passare l'argomento (`language-full.md`, sezione 7) |
| `FRM-E4010` su un argomento | tipo sbagliato (testo al posto di lunghezza, ecc.) | passare il tipo atteso (lunghezza con unità, testo tra virgolette) |
| cilindro grande il doppio | `cylinder(10mm, 5mm)` letto come diametro | usare `r: 5mm` o `d: 5mm` |
| `FRM-E4201` | `body + void` | usare `-` per sottrarre l'utensile |
| `FRM-E9900` | mesh non chiusa col kernel `fallback` | non usare `--kernel fallback`: il default `auto` o `--kernel manifold` |
| `FRM-E3002` su un builtin che esiste (`screw_hole`, `box_with_lid`) | manca l'import del modulo | `use std::fasteners::*;` o `use std::enclosure::*;` (`language-full.md`, sezione 7) |

## Dove cercare il resto

- language-full.md: istruzioni (4), espressioni e operatori (5), libreria (7), diagnostici (8), CLI (9), limiti noti (11).
- `reference.md`: tutti i builtin con firma e descrizione (generata dal registro).
- `forma docs [--topic ...]` e `forma builtins --json`: stessa reference da riga di comando.
