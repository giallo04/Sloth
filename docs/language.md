# Forma: guida rapida (bozza v1.2)

> **Fonte:** solo codice e test attuali (AST, token, parser, evaluator, `forma-units`, diagnostici, CLI, esempi `arduino_enclosure.forma` e `control_box_kit.forma`). Il README e la spec precedente non sono usati.
> Le forme non confermate sono in fondo («Da verificare»). `control_box_kit.forma` è ancora in verifica (esce con codice 1): ne uso la **sintassi**, non la garanzia che compili.
> Novità rispetto alla v1.1: controllo di versione confermato; `screw_hole` usa `head:` (non `kind:`); default di `align` in `grid_pattern`; firme confermate di `ellipse`, `ngon`, `slot2d`, `round2`, `offset`, `trim`, `project`, `slice`, `rotate_about`, `attach`, `with_anchor`, `to_frame`, `counterbore`, `countersink`, `pocket`, `rib`; token di allineamento e ancore.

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

fn shell() -> { base: Solid, lid: Solid } {             // `-> Tipo` è obbligatorio; può essere un record
    box_with_lid(inner: [60mm, 40mm, 20mm], wall: wall)
}

part Knob(r_base: Length = 14mm, h: Length = 16mm) {    // `nome: Tipo`, default opzionale
    print { orient: "auto" };
    let blank = revolve(polygon([[0mm, 0mm], [r_base, 0mm], [r_base, h], [0mm, h]]));
    blank                                               // ultima espressione senza `;` = risultato
}
```

Elementi di primo livello: `use`, `meta`, `process`, `param`, `const`, `fn`, `part`, `assembly`, `plate`, oppure un'istruzione (`assume`, `expect`, `assert`, `let`…). `meta` e `process` sono liste `nome: valore` tra graffe e terminano con `;`. Una `part` può avere o no le parentesi (`part Base { … }`, `part Knob(r: Length = 14mm) { … }`) e si **richiama come una funzione**: `Base()`, `Knob()`.

Regole del parser (confermate):
- `param` richiede **tipo e default**: `param nome: Tipo = valore;`. `const` richiede `=`.
- `fn` richiede sempre `-> TipoDiRitorno`.
- `assert cond, "msg";` ed `expect cond, "msg";` richiedono la virgola e il messaggio; `inspect "etichetta", valore;` richiede la virgola.
- `let nome = espr;` oppure `let nome: Tipo = espr;`.

### Versione

La riga `forma MAJOR.MINOR;` è obbligatoria (senza: `FRM-E2001`, con suggerimento e fix automatico che inserisce `forma 1.0;`). Il compilatore supporta la versione `1.2`: è accettato `MAJOR = 1` con `MINOR` da 0 a 2 (`1.0`, `1.1`, `1.2`). `1.3` o `2.0` danno errore di «incompatible pragma version». Negli esempi si usa `forma 1.2;`.

## 2. Lessico

- Commenti `// …` e di documentazione `/// …` (prima di `param`, `part`…). Stringhe `"…"` su **una riga** (altrimenti `FRM-E1003`).
- Parole chiave (26): `forma use as meta process param const fn part assembly plate instance place print let if else for in where assert expect assume inspect true false`. `step` e `copies` sono contestuali e restano identificatori.
- Riservate (errore se usate come nome): `struct enum match while loop import export pub mut type return break continue yield`.
- Numeri: intero (`3`), decimale (`2.5`), **quantità** = numero attaccato all'unità, senza spazio: `12.5mm`, `45deg`, `80g`. Un numero nudo dove serve una grandezza fisica è `FRM-E4012` («add a unit»).
- **Unità riconosciute** (15, in `forma-units`): lunghezza `um mm cm m inch`, angolo `deg rad turn`, area `mm2 cm2`, volume `mm3 cm3 ml`, massa `g kg`. Un'unità sbagliata riceve un suggerimento (`mn` → `mm`, `degs` → `deg`, `MM` → `mm`): vale solo la forma canonica.
- Operatori: `+ - * / %`, `&& || !`, `== != < <= > >=`, `=`, `:`, `::`, `.`, `..`, `..=`, `->`.

## 3. Tipi

`Bool`, `Int`, `Num`, `Str`, `Length`, `Angle`, `Area`, `Volume`, `Mass`, `Dim` (misura con tolleranza), `Fit`, `Shape2` (profilo 2D), `Solid` (ruolo `body` o `void`), `Frame`, `BBox`, `Range`, `Vec2`, `Vec3`, `List<T>` (es. `List<Vec2>`), record `{ nome: Tipo, … }`.
`Vec2` e `Vec3` si scrivono con o senza argomento di tipo (`Vec2` oppure `Vec2<Length>`).
Sommare lunghezze e angoli non compila. Il letterale intero `0` vale zero in qualunque unità. `Int` si converte in `Num`.

## 4. Istruzioni

| Forma | Effetto (dal codice) |
| --- | --- |
| `let x = espr;` / `let x: T = espr;` | valore immutabile |
| `assert cond, "msg";` | se falsa: **errore** `FRM-E5201`, la valutazione si ferma |
| `expect cond, "msg";` | se falsa: **avviso** `FRM-W5201`, si prosegue |
| `assume "testo";` | registra l'ipotesi nel report e emette `FRM-I5001` |
| `inspect "etichetta", valore;` | aggiunge etichetta e valore al report |
| `print { campo: valore, … };` | impostazioni di stampa del pezzo (vedi sotto) |
| `instance nome = espr;` | solo in `assembly`: definisce `nome` e lo include nell'assieme |
| `place espr;` / `place espr, copies: N;` | solo in `plate`: mette il pezzo sul piatto, `N` copie (minimo 1) |

`assume`, `expect` e `assert` sono ammessi anche a primo livello.

**`print`:** campi ammessi e valori: `orient` (`auto`, `as-modeled` oppure un `Vec3` che indica la direzione «su»; altrimenti `FRM-E4010`/`FRM-E4013`), `supports` (`"allow"` | `"forbid"`), `bodies` (`"single"` | `"multiple"`), `material` (testo), `layer`, `min_wall`, `max_bridge` (lunghezze), `overhang` (angolo). Un campo sconosciuto è **ignorato con avviso** `FRM-W5301`.

**`process { … }` (blocco di file):** il codice legge `material` (sceglie il profilo base; il confronto ignora maiuscole/minuscole), `printer`, `quality`. Stampanti riconosciute (elenco parziale): `bambu-a1-mini` (volume 180×180×180 mm); `bambu-a1`, `bambu-p1p`, `bambu-p1s`, `bambu-p2s`, `bambu-x1c`, `bambu-x1e`, `generic-256` (256×256×256 mm). **Una stampante o un materiale sconosciuti ricadono sui valori generici, senza errore.**

**`meta { … }`:** nel codice non risulta alcun riferimento ai campi `title`, `intent`, `author`: sono trattati come campi liberi, non letti.

**`assembly` e `plate`:**

```forma
assembly Closed {
    instance base = Base();
    instance lid = shell().lid;
    assert no_overlap(base, lid), "il coperchio non deve compenetrare la base";
    inspect "massa base", mass(base);
}

plate Print {
    place Base();
    place Pinion(), copies: 2;
}
```

L'assieme esporta l'unione dei solidi dichiarati con `instance`.

## 5. Espressioni

- Liste `[a, b, c]` (un `[x, y, z]` di lunghezze è un `Vec3`), record `{ chiave: valore }`, percorsi `a::b`, indici `v[0]`, campi `v.x`, `m3.tap_d`.
- Chiamate con argomenti posizionali e/o **con nome**: `cylinder(h: 5mm, d: 4mm)`. Sintassi a metodo: `post.move([0mm, 0mm, 1mm])` passa `post` come primo argomento.
- Solidi: `a + b` unione, `a - b` differenza (`sh.base + posts - vents - gland`).
- `if cond { … } else { … }` (anche `else if`): la condizione deve essere `Bool` (altrimenti `FRM-E4010`); senza `else` il valore è `Unit`. `for x in lista { … }` itera una lista, con filtro opzionale `where cond`. Intervalli `a..b` e `a..=b`. Anche un blocco `{ … }` è un'espressione.
- **`for` su `Vec2`/`Vec3`:** gli elementi arrivano **sempre come `Length`**, anche se il vettore contiene numeri puri.
- Operatori binari disponibili: `+ - * / %`, `&& ||`, `== != < <= > >=`; unari `-` e `!`.

## 6. Ruoli `body` e `void`

Le primitive danno solidi `body` (si sommano). Gli utensili `hole`, `slot`, `pocket`, `counterbore`, `countersink`, `screw_hole`, `nut_trap`, `heat_insert_hole`, `cutter` danno solidi `void`: si **sottraggono** (`ear - screw_hole("M3", depth: 3mm)`) o si applicano con `drill` / `cut_at`.

## 7. Funzioni di libreria

> **Attenzione, confermato dal codice:**
> 1. Un argomento **con nome sconosciuto non dà errore: viene ignorato in silenzio** (i builtin leggono solo i nomi che si aspettano). Esempi: `box_with_lid(corner_r: 4mm)` non fa nulla; `screw_hole(…, kind: "countersunk")` non fa nulla (il nome giusto è `head`). Anche gli argomenti posizionali in eccesso e i duplicati non danno errore (vince il primo).
> 2. Molti parametri **opzionali con tipo sbagliato tornano al default senza errore** (si legge il valore, e se non ha il tipo atteso si usa il default). Esempio: un `lip_h` non numerico in `box_with_lid` vale 3 mm.
> 3. Un argomento posizionale vale solo alla posizione prevista e solo se non ha nome; la posizione conta nella lista completa degli argomenti, quindi mescolare nominati e posizionali può lasciare scoperti i posizionali successivi. In caso di dubbio **usare sempre i nomi**.
> 4. Gli errori dei builtin sono stringhe libere: alcune iniziano con un codice (`E4010`, `E4013`, `E4030`, `E5110`, `E5310`), altre no.
>
> Usare solo i nomi elencati qui sotto.

### Confermate da codice o da esempi che compilano

**Matematica:** `abs sign min max clamp sqrt pow sin cos tan asin acos atan atan2 floor ceil round round_to lerp`, costanti `PI`, `TAU`. **Liste:** `range`, `linspace`, `len`, `sum`, `reverse`, `slice(lista, a, b)` (sottolista; indici fuori intervallo → `E5110`); **altro:** `str`, `rand(seed, indice)` (deterministico, in [0, 1)). **Vettori:** `vec2 vec3 dot cross norm normalize distance angle_between`. Nota: `dot`, `norm`, `distance` restituiscono `Num`, non una grandezza con unità (limite noto, M-27).

**Solidi:** `box(5mm)` o `box([x, y, z], align: "bottom")` · `cylinder(h:, d:)` · `sphere(d:)` · `torus(major_r:, minor_r:)` · `capsule(h:, d:)` · `polyhedron(vertici, triangoli)` · `rounded_box(size, r:)` · `chamfer_box(size, c:)`.

**Allineamento (`align`).** Stringa di token separati da `-`: `center`; asse X `left` | `right`; asse Y `front` | `back`; asse Z `bottom` | `top`. Un token ripetuto sullo stesso asse o sconosciuto dà errore. Default: **`"bottom"`** per i solidi (base a z = 0, centrato in XY). `align` è posizionale in `box` (posizione 1) e `torus` (posizione 2); negli altri solidi si passa col nome.

**Profili 2D → 3D**
- `rect([w, h], align: "center", r:)`: `align` posizionale (posizione 1); per i profili 2D l'asse Y accetta `front`/`bottom` e `back`/`top`, quindi `align: "left-front"` è valido. Default `"center"`.
- `circle(d:)` o `circle(r:)`.
- `ellipse([a, b])`: **`a` e `b` sono le dimensioni totali** (diametri), i raggi sono la metà. Forma alternativa `ellipse(rx, ry)`: qui sono **raggi**. Opzionale `segments:` (intero, minimo 4). Raggi ≤ 0 → `E5310`.
- `ngon(n, d:)` o `ngon(n, r:)`: `n ≥ 3`, primo vertice sull'asse +X. Con `circumscribed: true` il raggio indicato è quello del cerchio **inscritto** (il vertice è a `r / cos(π/n)`), altrimenti è quello del cerchio dei vertici. Default `false`.
- `polygon(punti, holes)`: `holes` è `List<List<Vec2<Length>>>`.
- `slot2d(length, width, align: "center")`: `length` e `width` posizionali. Il lato maggiore decide l'orientamento (se `length ≥ width` è lungo X, altrimenti lungo Y); se sono uguali dà un cerchio.
- `round2(profilo, r)`: arrotonda gli spigoli con doppio offset; `r > 0`, errore se troppo grande per la forma.
- `offset(profilo, delta, join: "miter"|"bevel"|"round")`: **solo 2D** oggi (`join` posizionale in posizione 2, default `"miter"`; con `"miter"` esiste `miter_limit:` solo con nome, default 0.1; `join` sconosciuto → `E4013`). `delta = 0` restituisce il profilo invariato.
- `intersection([forma, forma])`.
- `extrude(profilo, h:, twist:, scale:)`: `h > 0`; `twist` (angolo) e `scale` (`Num` oppure `Vec2`, fattori > 0, applicato alla faccia superiore) si passano solo col nome. Il profilo è il parametro `profile`.
- `revolve(forma)`.

**Operazioni:** `union([…])`, `intersection([…])`, `hull([…])`, `move(s, by:)` o `s.move([…])`, `rotate([ax, ay, az])`, `symmetric(s, "x")`, `cutter(s)`.
- `rotate_about(s, angle, axis, pivot)`: `angle` e `axis` (`Vec3`) obbligatori, `pivot` opzionale (default origine).
- `scale(profilo, by)`: su `Shape2` `by` è `Num`, `Vec2` o `Vec3` (si usano x e y); i fattori devono essere > 0.
- `mirror(profilo, normal)`: su `Shape2` `normal` è un vettore oppure `"x"` / `"y"` (altro → `E5310`).
- `trim(s, plane, keep: "above"|"below")` con `plane: Frame` (tiene il lato verso cui punta lo z del frame con `"above"`, default). In alternativa `trim(s, normal: Vec3, offset:)`: si **rimuove** il lato verso cui punta la normale e si tiene l'altro (in questa forma `keep` non ha effetto). Esempio: `trim(box, normal: [0, 0, 1])` dimezza il box tenendo la metà inferiore.
- `project(s, plane: Frame)`: ombra del solido come `Shape2` (default piano mondo).
- `slice(s, z: quota)`: sezione di un solido come `Shape2`.

**Frame:** `frame(origin:, x:, z:)`, `shift(frame, by:)`.
- `anchor(s, nome)`: `s` e `nome` possono essere posizionali o con nome. `nome` usa gli stessi token di `align` (`top`, `left-front`, …): con **un solo** asse diverso da `center` dà una faccia (frame orientato), con due o tre assi un punto (spigolo o vertice). Le ancore personalizzate hanno la precedenza su quelle del bounding box; un token sconosciuto dà errore.
- `with_anchor(s, name, at: Frame)`: errore se l'ancora esiste già.
- `to_frame(s, at: Frame)`: porta `s` nel frame.
- `attach(child, to: Frame, from: Frame|"nome", offset)`: `from` è un frame oppure il nome di un'ancora (default `"bottom"`).

**Fori e parti** (nomi dei parametri confermati dal codice o dagli esempi):
- `hole(d:, depth:)`
- `slot(w:, l:, depth:, comp:)`: foro oblungo lungo X, `l ≥ w`, `w` può essere una `Dim`; `comp` opzionale (default `true`)
- `pocket(size: …, depth:)` oppure `pocket(profilo2d, depth:)`: tasca centrata in XY, nessuna compensazione foro; `size` può essere `Vec2`, `Vec3`, `Length` (tasca quadrata) o un profilo
- `counterbore(d:, depth:, head_d:, head_depth:)`
- `countersink(d:, depth:, head_d:, angle:)`: `angle` default 90deg
- `screw_hole("M3", depth:, clearance: "normal", head: "none"|"counterbore"|"countersink")`: `size` e `depth` posizionali; `clearance` è `"close"|"normal"|"loose"`; `clearance` e `head` si passano **solo col nome**. **Non esiste un parametro `kind`.**
- `nut_trap("M3", depth:)`, `heat_insert_hole("M3", depth:)` (`depth` opzionale per questi due)
- `drill(s, at:, d:, depth:, fit:)`, `cut_at(s, utensile, at:)`
- `standoff(h:, d:, hole_d:, hole_depth:)`
- `rib(length, height, thickness, taper = 0mm)`: nervatura lungo X, base a `z = 0`, centrata in XY; `taper` accorcia ciascuna estremità in cima (`taper ≥ 0` e `< length / 2`)
- `hollow(s, wall:, open: "none"|"top"|"bottom")`: scala rispetto al bounding box, la parete è corretta solo per forme prismatiche
- `grid_pattern(s, nx:, ny:, dx:, dy:, align:)`: **default `"corner"`**; solo il valore `"center"` centra la griglia, qualunque altro valore equivale a `"corner"`
- `linear_pattern(s, count:, step:)` (`count ≥ 1`), `polar_pattern(s, count:)`
- `fastener("M3")` → record con `.d`, `.tap_d`, …
- `box_with_lid(inner:, wall: 2.4mm, lid_t: =wall, lip_h: 3mm, screw: "M3", insert: false)` → record con `.base`, `.lid`, `.lid_closed` (`lid` è in posa di stampa, `lid_closed` è capovolto e chiuso sulla base). `inner` (`Vec3`) e `wall` sono posizionali; `lid_t`, `lip_h`, `screw`, `insert` solo col nome. **Gli unici nomi letti sono questi:** `corner_r`, `lip_height` e `fit` (usati in `control_box_kit.forma`) sono ignorati. Condizioni di validità: tutte le misure > 0; `inner.z > lip_h + 3.5mm`; `inner.x` e `inner.y` abbastanza grandi per le quattro torrette (più di `2 × (diametro foro + 3.2mm)`) e per il labbro; altrimenti errore.

**Misure:** `volume area mass center_of_mass min_distance overlap_volume no_overlap contains component_count`, `bbox(s).size`, `bbox(s).center` (un altro campo dà `FRM-E4040`).
**Tolleranze:** `tol(6mm, plus: 0.05mm)`, `fit_gap("slide")`, `hole_comp()`, `process_capability()`, `in_tol(v, t)`, `target(t)`.

### Presenti in `probe_builtins.forma`, firme ancora da confermare
`scale` e `mirror` applicati a un **solido** (le firme sui profili sono confermate sopra), `slice` con parametri diversi da `z`. Per la sonda: controlla solo l'assenza di `FRM-E9910`, quindi i suoi nomi non provano nulla (per `slot` usa `length:`/`width:` mentre il codice legge `w` e `l`; per `rib` usa `base:`/`thick:` mentre il codice legge `length`, `height`, `thickness`).

### Non implementate oggi
`mesh` (`FRM-E9910`); `text`, `text2d`, `text_cut` sono fuori scope.

## 8. Diagnostici

Ogni errore ha un codice stabile `FRM-Exxxx` (`W` avvisi, `I` info). Con `--format json`:

```json
{ "code": "FRM-E1003", "severity": "error", "message": "unterminated string",
  "span": { "file": "bad.forma", "start": {"line": 2, "col": 9, "offset": 19}, "end": {…} },
  "labels": [], "help": "strings are single-line; close with `\"`",
  "fixes": [ { "description": "append `\"` at end of line", "applicability": "machine",
               "edits": [ { "file": "bad.forma", "start": {"offset": 24}, "end": {"offset": 24}, "replacement": "\"" } ] } ],
  "data": {}, "stack": [] }
```

Il riepilogo è `{ errors, warnings, infos }`. I `fixes` con `applicability: "machine"` sono sicuri e li applica `forma check --fix`; quelli `suggestion` richiedono giudizio.

## 9. Riga di comando

`forma build <file> [--out dir] [--set nome=valore] [--only A,B] [--kernel auto|manifold|fallback] [--jobs N] [--limit k=v] [--format text|json] [--lang it|en] [--deny-warnings]`
`forma check <file> [--fix] [--format text|json] [--lang it|en] [--deny-warnings]`
`forma fmt <file> [--check] [--lang it|en]`
`forma schema diagnostic|report` · `forma version` · `forma help`

## 10. Errori frequenti

| Sintomo | Causa | Correzione |
| --- | --- | --- |
| `FRM-E4012` | numero senza unità (`box([10, 10, 5])`) | scrivere `10mm` |
| `FRM-E2001 expected identifier` | parola chiave o riservata usata come nome (es. `plate`) | cambiare nome |
| `FRM-E2001 missing forma MAJOR.MINOR` / `expected version number` | manca la riga di versione o è incompleta | `forma 1.2;` come prima istruzione (`check --fix` la inserisce) |
| errore «incompatible pragma version» | versione con `MAJOR ≠ 1` o `MINOR > 2` | usare `forma 1.2;` |
| `FRM-E1003` | stringa su più righe | chiuderla sulla stessa riga |
| `FRM-E5201` | `assert` fallita | correggere il modello o la condizione |
| `FRM-E9910` | funzione dichiarata ma non implementata | oggi solo `mesh` |
| `FRM-E2001 expected …` su `assert`/`expect`/`inspect`/`fn` | manca `, "messaggio"` o `-> Tipo` | completare la sintassi (sezione 1) |
| nessun errore, ma l'effetto manca | argomento con nome sconosciuto (ignorato), per esempio `kind:` invece di `head:` in `screw_hole` | usare i nomi della sezione 7 |
| nessun errore, ma il valore è quello di default | argomento opzionale con tipo sbagliato | passare il tipo atteso (lunghezza con unità, testo tra virgolette) |

## Da verificare (non ancora confermato dal codice)

1. Valore prodotto da `for` (lista dei valori del corpo? ultimo valore?): il codice visto si interrompe prima del corpo del ciclo.
2. Se `*` e altri operatori valgono tra solidi e quantità; elenco dei tipi accettati da `+` e `-` sui solidi.
3. `scale` e `mirror` su solidi; `slice(s, …)` oltre al parametro `z`.
4. Nome del parametro di tolleranza letto da `resolve_fit_gap` (usato da `slot`, `counterbore`, `countersink`, `drill`, `pocket`): negli esempi compare `fit:`, il nome nel codice non è stato visto.
5. Campi ammessi in `process { … }` oltre a `material`, `printer`, `quality`, e che cosa succede con un campo sconosciuto; elenco completo delle stampanti riconosciute.
6. Se un blocco può contenere più di un `print { … }` (il parser conta le occorrenze).
7. Codice dell'errore di versione incompatibile.
8. Campi di `BBox` oltre a `size` e `center`; `.origin` su `Frame` dà `FRM-E4040`.
9. Se `d`/`r` di `ngon` ammettono la forma posizionale come diametro o come raggio (posizione 1).