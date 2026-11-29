# Forma: guida rapida (v1.7)

> **Fonte:** solo codice e test attuali (parser, evaluator, type checker, `forma-units`, `forma-builtins`, diagnostici, CLI, esempi). Il README e la spec precedente non sono usati. Aggiornata al 29/11/2026 (sprint 8, M-36 fase 13b).
> I comportamenti non confermati o ancora imperfetti sono segnalati dove servono e raccolti nella sezione 11.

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
- Riservate (errore se usate come nome): `struct enum match while loop import export pub mut type return break continue yield`. Una parola chiave usata come nome (es. `plate`) dà `FRM-E2001 expected identifier`. Anche i nomi dei builtin sono riservati: usarli come nome di `let`, `param`, `const`, `fn`, `part` o di parametro dà `FRM-E3005 cannot redefine prelude symbol` (es. `helix`, `arc`, `path`, `spline`: scrivere `helix_angle`, `arc_r`, ...).
- Numeri: intero (`3`), decimale (`2.5`), **quantità** = numero attaccato all'unità senza spazio (`12.5mm`, `45deg`, `80g`).
- **Unità** (15): lunghezza `um mm cm m inch`; angolo `deg rad turn`; area `mm2 cm2`; volume `mm3 cm3 ml`; massa `g kg`. Vale solo la forma canonica: `mn`, `MM`, `degs` danno un errore con suggerimento.
- Operatori: `+ - * / %`, `&& || !`, `== != < <= > >=`, `=`, `:`, `::`, `.`, `..`, `..=`, `->`.

## 3. Tipi

`Bool`, `Int`, `Num`, `Str`, `Length`, `Angle`, `Area`, `Volume`, `Mass`, `Dim` (misura con tolleranza), `Fit`, `Shape2` (profilo 2D), `Solid` (ruolo `body` o `void`), `Frame`, `BBox`, `Range`, `Vec2`, `Vec3`, `List<T>` (es. `List<Vec2>`), record `{ nome: Tipo, … }`. `Vec2`/`Vec3` si scrivono con o senza argomento di tipo (`Vec3` o `Vec3<Length>`).

- Sommare lunghezze e angoli non compila. Il letterale intero `0` vale zero in qualunque unità. `Int` si converte in `Num`; `Num` e `Length / Length` sono lo stesso tipo.
- **I vettori portano la dimensione fisica.** `[1mm, 2mm]` è `Vec2<Length>`; `[1, 2]` è `Vec2<Num>`. Il letterale con quantità di dimensioni diverse (`[1mm, 2deg]`) dà `FRM-E4001`; `Int`/`Num` (per esempio lo zero nudo) si mescolano con le quantità.

## 4. Istruzioni

| Forma | Effetto |
| --- | --- |
| `let x = espr;` / `let x: T = espr;` | valore immutabile |
| `assert cond, "msg";` | se falsa: **errore** `FRM-E5201`, la valutazione si ferma |
| `expect cond, "msg";` | se falsa: **avviso** `FRM-W5201`, si prosegue |
| `assume "testo";` | registra l'ipotesi nel report, emette `FRM-I5001` |
| `inspect "etichetta", valore;` | aggiunge etichetta e valore al report |
| `print { campo: valore, … };` | impostazioni di stampa del pezzo |
| `instance nome = espr;` | solo in `assembly`: definisce `nome` e lo include nell'assieme |
| `place espr;` / `place espr, copies: N;` | solo in `plate`: mette il pezzo sul piatto, `N` copie (minimo 1) |

`assume`, `expect`, `assert` sono ammessi anche a primo livello.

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

**`print`** (solo direttamente nel corpo di una `part`, altrimenti `FRM-E2040`; al massimo uno per `part`, altrimenti `FRM-E2041`). Campi: `orient` (`auto`, `as-modeled`, oppure un `Vec3` = direzione «su»; altro → `FRM-E4010`/`FRM-E4013`), `supports` (`"allow"`|`"forbid"`), `bodies` (`"single"`|`"multiple"`), `material` (testo), `layer`, `min_wall`, `max_bridge` (lunghezze), `overhang` (angolo). Un campo sconosciuto è ignorato con avviso `FRM-W5301`.

**`process { … }`** (blocco di file). Campi letti: `material`, `printer`, `quality`, `nozzle`, `layer`, `density`, `hole_comp`, `capability`, `sag`, `plate_gap`, `build_volume` (`Vec3`), `overhang` (angolo), `max_bridge`, `min_wall`, `supports` (`"forbid"` o altro), `bodies` (`"multiple"` o altro). Un campo sconosciuto → `FRM-W5301`, ignorato.
- `material` (senza maiuscole): `pla`, `petg`, `abs`, `asa`, `tpu`, `generic`; uno sconosciuto → `FRM-W5301` e ripiego su `pla`.
- Stampanti con volume noto: `bambu-a1-mini` 180³; `bambu-a1`, `bambu-p1p`, `bambu-p1s`, `bambu-p2s`, `bambu-x1c`, `bambu-x1e`, `generic-256` 256³; `bambu-h2d`, `bambu-h2c` 300×320×325; `generic-220` 220×220×250 mm. **Una stampante sconosciuta ricade su 256³ con avviso `W5301`.**

**`meta { … }`:** `title`, `intent`, `author` sono campi liberi, mai letti dal codice.

## 5. Espressioni

- Liste `[a, b, c]` (`[x, y, z]` di lunghezze è un `Vec3`), record `{ chiave: valore }`, percorsi `a::b`, indici `v[0]`, campi `v.x`, `m3.tap_d`.
- Chiamate con argomenti posizionali e/o **con nome**. Sintassi a metodo: `post.move([0mm, 0mm, 1mm])` passa `post` come primo argomento.
- **Solidi:** `a + b` unione, `a - b` differenza (`sh.base + posts - vents - gland`). `a + b` richiede lo **stesso ruolo** (body+body o void+void; body+void → `FRM-E4201`, suggerisce `-`); `a - b` accetta qualunque ruolo a destra e il risultato ha il ruolo di `a`. Con `+` si perdono le ancore, con `-` si conservano quelle di `a`. Non esistono `*` e `/` tra solidi.
- **`if cond { … } else { … }`** (anche `else if`): la condizione deve essere `Bool` (`FRM-E4010`); senza `else` il valore è `Unit`.
- **`for x in lista { … }`** itera una lista, un intervallo o un `Vec2`/`Vec3` (altro → `FRM-E4010`), con filtro opzionale `where cond` (un filtro non booleano vale «falso», senza errore). **Il valore del `for` è la lista dei valori del corpo**, uno per iterazione non filtrata; ogni iterazione ha il proprio ambito. Gli elementi di un `for` su un vettore portano la dimensione del vettore. Intervalli `a..b` e `a..=b` (estremi `Int`). Anche un blocco `{ … }` è un'espressione.

**Funzioni `fn` dell'utente.** Si chiamano con argomenti posizionali e/o con nome, con le **stesse regole dei builtin**:
- il k-esimo posizionale va al k-esimo parametro, i nominati non contano (`g(x: 1mm, 20mm)` assegna `20mm` al primo parametro libero);
- nome sconosciuto `FRM-E5311` (con «did you mean»), nome duplicato (anche un posizionale su un parametro già passato per nome) `FRM-E5312`, obbligatorio mancante `FRM-E5313`, posizionali in eccesso `FRM-E5315`;
- i default sono valutati nell'ambito del chiamante: non usare parametri precedenti nei default.

```forma
forma 1.2;
use std::fasteners::*;

fn post(h: Length, d: Length = 4mm) -> Solid {
    cylinder(h: h, d: d)
}

part Demo {
    post(10mm) - screw_hole("M3", depth: 3mm)
}
```

**Operatori**
- `+`: numeri e quantità **della stessa dimensione** (`Int` e `Num` si mescolano), concatenazione di `Str`, unione di `Shape2`, `Vec2`/`Vec3` componente per componente, concatenazione di liste. `-`: come `+` senza stringhe e liste, più la differenza fra `Shape2`.
- `*` e `/`: numeri e quantità (la dimensione è il prodotto o il quoziente: `Length * Length` è `Area`, `Length / Length` è `Num`) e **`Vec2`/`Vec3` per scalare o per quantità** (`Vec3<Length> * Length` è `Vec3<Area>`). Divisione o resto per zero → `FRM-E5102`.
- `%`: solo numeri e quantità, **dello stesso tipo** (`FRM-E4001`).
- `==`, `!=`: `Bool`, `Str` e grandezze (tolleranza relativa 1e-9; a runtime la dimensione non conta, ma il type checker dà `FRM-E4001` se i tipi differiscono, `Int`/`Num` esclusi); fra altri tipi (solidi, liste…) il risultato è «falso» senza errore.
- `<`, `<=`, `>`, `>=`: solo grandezze dello stesso tipo. `&&`, `||`: `Bool`, a corto circuito (`FRM-E4010`).
- Unari: `-` su `Int`, `Num`, quantità, `Vec2`, `Vec3`; `!` solo su `Bool` (altro → `FRM-E4010`).
- Operandi incompatibili → `FRM-E4001`; esponente di dimensione fuori intervallo → `FRM-E4003`.
- `Vec + Vec` e `Vec - Vec` con dimensioni diverse danno `FRM-E4001` anche a runtime (un vettore adimensionale come `[0, 0]` cede all'altro); stesso controllo per `+` e `-` fra grandezze.

## 6. Ruoli `body` e `void`

Le primitive danno solidi `body` (si sommano). Gli utensili `hole`, `slot`, `pocket`, `counterbore`, `countersink`, `screw_hole`, `nut_trap`, `heat_insert_hole`, `cutter` danno solidi `void`: si **sottraggono** (`ear - screw_hole("M3", depth: 3mm)`) o si applicano con `drill` / `cut_at`.

## 7. Funzioni di libreria

### Come si legge un argomento (valido per ogni builtin)

1. **Verifica anticipata.** Ogni chiamata è confrontata con la firma del registro **prima di essere eseguita**; gli errori hanno la precedenza su quelli del builtin:
   - nome sconosciuto → `FRM-E5311` (con «did you mean»);
   - nome duplicato, anche un posizionale su un parametro già passato per nome → `FRM-E5312`;
   - argomento obbligatorio mancante, oppure vincolo «uno fra» violato (`d` oppure `r`: né entrambi né nessuno) → `FRM-E5313`;
   - posizionali in eccesso → `FRM-E5315`.

   Il controllo riguarda nomi, numero e **tipo** degli argomenti (`FRM-E4010`); per `Length` e `Angle` si controlla anche la dimensione (`FRM-E4010`; numero nudo diverso da zero `FRM-E4012`). Si disattiva, solo per diagnosi, con `FORMA_BIND_ENFORCE=0`.
2. **Un argomento di tipo sbagliato è un errore** `FRM-E4010` (`lip_h: "4"`, `align: 5`, `segments: 2.5mm`). I parametri dichiarati `Any` (per esempio `fit`, `depth` di `drill`) accettano più tipi e li controlla il builtin.
3. **Posizionali:** si contano in ordine fra i soli posizionali, ignorando i nominati: `box(align: "center", [1mm, 2mm, 3mm])` assegna il vettore a `size`. In caso di dubbio usare i nomi.
4. **Errori durante l'esecuzione** (valori fuori intervallo, ecc.): stringhe libere. Se il testo inizia con un codice (`E4010`, `E4013`, `E4030`, `E5110`, `E5310`) quello è il codice; senza codice: `FRM-E5313` se inizia con «missing», `FRM-E5314` per argomento non numerico o non valido, altrimenti `FRM-E5310`. **Leggere sempre il messaggio.**

Usare solo i nomi elencati qui sotto. Reference completa e sempre aggiornata, generata dal registro: `forma docs [--topic core|shapes|ops|features|pattern|measure|tolerance|fasteners|enclosure]` oppure `forma builtins --json`.

**Moduli.** Quasi tutto è nel prelude e non richiede `use`. Servono: `use std::fasteners::*;` per `fastener`, `screw_hole`, `nut_trap`, `heat_insert_hole`; `use std::enclosure::*;` per `box_with_lid`. Senza l'import: `FRM-E3002` «undefined function» su un nome che esiste.

### Matematica, liste, vettori

- **Matematica:** `abs sign min max clamp sqrt pow sin cos tan asin acos atan atan2 floor ceil round round_to lerp`, costanti `PI`, `TAU`. Avvertenze: `floor`, `ceil`, `round` perdono l'unità (`floor(2.5mm)` dà `2`); `min`/`max` non controllano che `a` e `b` abbiano la stessa dimensione; `pow(x, n)` richiede `n` intero; `sin`/`cos`/`tan` leggono un numero grezzo.
- **Liste:** `range(stop)`, `range(start, stop)`, `range(start, stop, step)` (`start = 0` e `step = 1` di default solo senza unita' ; con unita' `step` e' obbligatorio, `E5120`), `linspace`, `len`, `sum`, `reverse`, `slice(l, from, to)` (nomi dei parametri dal registro) (indici fuori intervallo → `E5110`). **Altro:** `str`, `rand(seed, indice)` (deterministico, in [0, 1)).
- **Vettori:** `vec2 vec3 dot cross norm normalize distance angle_between`. `dot` dà il prodotto delle dimensioni (due `Vec3<Length>` → `Area`), `norm` e `distance` la dimensione del vettore (`Length`), `normalize` è adimensionale. `vec2`/`vec3` con soli numeri puri danno vettori adimensionali. `cross` dà sempre `Vec3<Length>`, qualunque sia l'ingresso.
- **Campi:** `Vec2`/`Vec3` hanno `.x`, `.y` (e `.z`) con la dimensione del vettore.

### Solidi

`box(size, align:)` con `size` = `Vec3` o `Length` (cubo) · `cylinder(h, d)` con `d` o `r` (`d2`/`r2` solo col nome per il cono; `r2 = 0` dà un cono; `h > 0`, `r > 0`) · `sphere(d)` o `sphere(r:)` · `torus(major_r, minor_r)` con `0 < minor_r < major_r` · `capsule(h, d)` con `h ≥ 2r` · `polyhedron(vertici, triangoli)` (≥ 4 vertici e ≥ 4 facce; facce con più di 3 indici triangolate a ventaglio; normali invertite raddrizzate) · `rounded_box(size, r, align, segments:)` · `chamfer_box(size, c:)`.

**Diametro posizionale, raggio solo col nome.** `d` e `r` insieme, o nessuno dei due → `FRM-E5313`. `cylinder`, `sphere`, `capsule`, `ellipse` accettano `segments:` (solo col nome; di norma decide la tolleranza `sag`; minimo 3 per `cylinder`, 6 per `sphere` e `rounded_box`, 4 per `ellipse`). Dimensioni ≤ 0 → errore.

**`align`.** Token separati da `-`: `center`; asse X `left`|`right`; asse Y `front`|`back`; asse Z `bottom`|`top`. Token ripetuto sullo stesso asse o sconosciuto → errore. Default per i solidi **`"bottom"`** (base a z = 0, centrato in XY). Posizionale in `box` (posizione 1) e `torus` (posizione 2); negli altri solo col nome.

### Profili 2D → 3D

- `rect([w, h], align: "center", r:)`: `align` posizionale (posizione 1); per i profili 2D l'asse Y accetta anche `front`/`bottom` e `back`/`top` (`"left-front"` è valido).
- `circle(d:)` o `circle(r:)`.
- `ellipse([a, b])`: **dimensioni totali** (diametri). `ellipse(rx, ry)`: **raggi**. Raggi ≤ 0 → `E5310`.
- `ngon(n, d:)` o `ngon(n, r:)`: `n ≥ 3`, primo vertice sull'asse +X; posizionalmente il secondo argomento è il diametro. Con `circumscribed: true` il raggio indicato è quello del cerchio **inscritto** (default `false`: raggio dei vertici).
- `polygon(punti, holes)`: `holes` è `List<List<Vec2<Length>>>`.
- `slot2d(length, width, align: "center")`: il lato maggiore decide l'orientamento (`length ≥ width` → lungo X); uguali → cerchio.
- `round2(profilo, r)`: arrotonda gli spigoli (`r > 0`; errore se troppo grande).
- `offset(profilo, delta, join: "miter"|"bevel"|"round")`: **2D** (`Shape2`); su un `Solid` equivale a `grow` (delta > 0) o `shrink` (delta < 0), con `quality`/`cell` e senza `join` (`E5314`); su un `Path2` equivale a `offset_path` (`join` posizione 2, default `"miter"`; `miter_limit:` solo col nome, default 0.1; `join` sconosciuto → `E4013`; `delta = 0` restituisce il profilo).
- `extrude(profilo, h:, twist:, scale:)`: `h > 0`; `twist` (angolo) e `scale` (`Num` o `Vec2` > 0, faccia superiore) solo col nome.
- `revolve(forma)`: `angle` non numerico vale 360deg senza errore.

### Operazioni e trasformazioni

- `union(lista)`, `intersection(lista)`, `hull(lista)`: l'argomento è una **lista non vuota** di solidi (`union` e `intersection` anche di profili; `hull` di profili → `E4010`). Il risultato non conserva ancore né `print`.
- `move(s, by:)` o `s.move([…])`; `rotate(s, by:)`: su un solido `by` è un `Vec3` di tre angoli attorno a x, y, z (matrice Rz·Ry·Rx: prima X, poi Y, poi Z). Su un profilo `move` accetta `Vec2` (o `Vec3`: x e y), `rotate` un `Angle` (o `Vec3`: z).
- `rotate_about(s, angle, axis, pivot)`: `angle` e `axis` (`Vec3`) obbligatori, `pivot` default origine.
- `scale(s, by)`: solido `Num` o `Vec3`; profilo `Num`, `Vec2` o `Vec3` (x e y); fattori > 0 (per riflettere: `mirror`).
- `mirror(s, normal)`: solido: `normal` è un `Vec3`; profilo: vettore o `"x"`/`"y"` (altro → `E5310`); normale nulla → errore.
- `symmetric(s, axis:)`, `axis` `"x"`|`"y"`|`"z"` (default `"x"`): unisce `s` con la copia specchiata. Le ancore di `s` **non** sono specchiate e `print` è azzerato.
- `cutter(s)`: rende `s` un utensile `void`.
- `trim(s, plane, keep: "above"|"below")` con `plane: Frame` (con `"above"`, default, si tiene il lato verso cui punta lo z del frame). In alternativa `trim(s, normal: Vec3, offset:)`: senza `keep` si **rimuove** il lato verso cui punta la normale; con `keep: "above"` esplicito si tiene il lato della normale. `trim(box, normal: [0, 0, 1])` tiene la metà inferiore.
- `project(s, plane: Frame)`: ombra del solido come `Shape2` (default piano mondo).
- `slice(s, z: quota)` o `slice(s, plane: Frame)`: sezione di un solido come `Shape2` (il secondo argomento può essere posizionale). Senza `z` né `plane` → `E4010`.

### Frame e ancore

- `frame(origin, x, z)`: tutti opzionali (default origine, `[1,0,0]`, `[0,0,1]`); un valore non vettoriale è sostituito in silenzio dal default. `shift(f, by: Vec3)`.
- `anchor(s, nome)`: `nome` usa i token di `align`; con **un solo** asse diverso da `center` dà una faccia (frame orientato), con due o tre assi un punto. Le ancore personalizzate hanno la precedenza; token sconosciuto → errore.
- `with_anchor(s, name, at: Frame)` (errore se l'ancora esiste); `to_frame(s, at: Frame)`; `attach(child, to: Frame, from: Frame|"nome", offset)` (`from` default `"bottom"`).

### Fori e parti

- `hole(d, depth, fit:, comp:)`: `d` è `Length` o `Dim` (si usa il valore obiettivo); `comp` default `true`.
- `slot(w:, l:, depth:, fit:, comp:)`: oblungo lungo X, `l ≥ w`.
- `pocket(size: …, depth:)` o `pocket(profilo2d, depth:)`: centrata in XY, senza compensazione; `size` è `Vec2`, `Vec3`, `Length` (quadrata) o un profilo.
- `counterbore(d, depth, head_d, head_depth, fit:, comp:)`; `countersink(d, depth, head_d, angle, fit:, comp:)` (`angle` posizione 3, default 90deg).
- **`fit`** (solo col nome; letto da `slot`, `counterbore`, `countersink`, `nut_trap`, `heat_insert_hole`): nome di accoppiamento (come in `fit_gap`) o `Length`; default 0; altro → errore `invalid fit argument`.
- `screw_hole("M3", depth:, clearance: "normal", head: "none"|"counterbore"|"countersink")`: `size` e `depth` posizionali; `clearance` (`"close"|"normal"|"loose"`) e `head` solo col nome. **Non esiste `kind`.**
- `nut_trap(size, depth, fit:, comp:)`, `heat_insert_hole(size, depth, fit:, comp:)`: `size` è la vite (`"M3"`); `depth` opzionale (dado + 0,4 mm; inserto + 1 mm); `nut_trap` esagonale con vertici su ±X.
- `drill(target, at, d, depth, fit:, comp:)`: `at` è un `Frame` o una lista; il foro entra lungo **−z del frame** (lo z punta fuori dalla faccia, come `anchor(s, "top")`). `depth` è una lunghezza o `"through"`; **senza `depth` il foro è passante** (diagonale del bbox + 1 mm) senza avviso. `cut_at(target, cutter, at)`: `cutter` deve essere `void`; il risultato è un `body` che conserva le ancore di `target`.
- `standoff(h, d, hole_d, hole_depth, fit:)`: `d` è il diametro esterno; `hole_d` (default 0 = nessun foro) e `hole_depth` (default `h`) se non numerici valgono il default.
- `rib(length, height, thickness, taper = 0mm)`: nervatura lungo X, base a z = 0, centrata in XY; `0 ≤ taper < length / 2`.
- `hollow(s, wall:, open: "none"|"top"|"bottom")`: scala rispetto al bbox; la parete è corretta solo per forme prismatiche.
- `thicken(s, t:, side: "outer"|"inner"|"both", quality:|cell:)`: **solo la fascia** di spessore `t` lungo la superficie (default `"outer"`: lo strato aggiunto fuori, cioè `grow` meno il solido; `"inner"`: il guscio interno; `"both"`: la fascia centrata sulla superficie, mezzo spessore per lato). `quality` oppure `cell`, mai entrambi; `side` sconosciuto → `E4013`, `t <= 0` → `E5332`.
- `grid_pattern(s, nx:, ny:, dx:, dy:, align:)`: `align` `"corner"` (default) o `"center"`, altro → `FRM-E4013`. `linear_pattern(s, count, step)` (`count ≥ 1`, `step` `Vec3` obbligatorio); `polar_pattern(s, count, angle)` (`angle` default giro completo).
- `fastener("M3")` → record con `.d`, `.tap_d`, …
- `box_with_lid(inner:, wall: 2.4mm, lid_t: =wall, lip_h: 3mm, screw: "M3", insert: false)` → record `.base`, `.lid` (in posa di stampa), `.lid_closed` (capovolto, chiuso sulla base). `inner` e `wall` posizionali; `lid_t`, `lip_h`, `screw`, `insert` solo col nome. Validità: misure > 0; `inner.z > lip_h + 3.5mm`; `inner.x`, `inner.y` > `2 × (diametro foro + 3.2mm)` e abbastanza grandi per il labbro.

### Misure e tolleranze

- **Misure:** `volume area mass center_of_mass min_distance overlap_volume no_overlap contains component_count`. `volume` rifiuta i `Shape2`, `area` li accetta. `mass` = volume in cm³ × densità di `process`. Ogni chiamata valuta la mesh.
- **Campi:** `bbox(s)` → `.min`, `.max`, `.size`, `.center` (`Vec3`; altro → `FRM-E4040`). `Dim` → `.nominal`, `.plus`, `.minus`, `.lo`, `.hi`, `.target`. Un campo inesistente di un record → `FRM-E4040`. **Un `Frame` non ha campi accessibili** (`.origin` → `FRM-E4040`).
- **Tolleranze:** `tol(nominale, plus, minus)` (posizioni 1 e 2, default 0) o `tol(nominale, pm:)` (simmetrica, solo col nome); valori negativi → errore (esce come `FRM-E5310`); `fit_gap(kind)` (lunghezza); `hole_comp()`; `process_capability()`; `in_tol(value, d)` (`d` deve essere una `Dim`); `target(d)` (valore obiettivo, come `Length`).

### Percorsi (M-28)

Un percorso e' una polilinea campionata (tipo `Path2` o `Path3`). Si trasforma in solido con `sweep` e `pipe` (sezione seguente, con `loft`).

- `path(points, closed:)`: `points` e' una lista di `Vec2<Length>` oppure di `Vec3<Length>` (non misti); almeno 2 punti (3 se `closed: true`), niente punti consecutivi coincidenti. Un numero senza unita' in un punto e' `FRM-E4012` gia' in `check` (con fix automatico `mm`).
- `spline(points, closed:, segments:)`: Catmull-Rom uniforme che passa per i punti; `segments` = campioni per tratto (default 8, da 1 a 256).
- `arc(r, angle, start:, segments:)`: arco di cerchio in 2D, `r > 0`, `angle` non nullo e al massimo un giro; di norma il numero di segmenti lo decide la tolleranza `sag`.
- `helix(r, pitch, turns, segments:)`: elica in 3D attorno a Z, parte da `[r, 0, 0]`; `segments` = campioni per giro (da 3).
- `offset_path(path, delta)`: solo `Path2`; `delta > 0` sposta a sinistra rispetto alla direzione di percorrenza (su un poligono antiorario chiuso restringe). Giunzione a spigolo vivo; una svolta che torna indietro -> `FRM-E5310`.

```forma
forma 1.2;

part Spiral {
    let guide = spline([[0mm, 0mm], [10mm, 5mm], [20mm, 0mm]], segments: 12);
    let corner_arc = arc(10mm, 90deg);
    let coil = helix(5mm, 3mm, 2);
    let inner = offset_path(path([[0mm, 0mm], [10mm, 0mm]]), 2mm);
    box([10mm, 10mm, 5mm])
}
```

### Sweep e pipe (M-29)

- `sweep(profile, path, twist:, scale:)`: porta un profilo `Shape2` lungo un percorso (`Path2` o `Path3`), aperto o chiuso. Il profilo sta nel piano normale alla tangente iniziale: la sua x va sulla proiezione dell'asse X (dell'asse Y se il percorso parte quasi lungo X); un percorso rettilineo lungo +Z equivale a `extrude`. Il frame ruota il minimo indispensabile (nessuna torsione spuria). `twist` (angolo) e `scale` (`Num` o `Vec2`, > 0) valgono alla fine del percorso e crescono linearmente con la lunghezza.
- `pipe(path, d:, segments:)` oppure `pipe(path, r:)`: `sweep` di un cerchio (`d` o `r`, mai insieme); accetta anche percorsi chiusi.
- `loft(sections, h:, at:, interp:, samples:, steps:)`: raccorda sezioni `Shape2` (anche spostate nel piano XY) lungo +Z. Le quote si danno con `h` (altezza totale, sezioni equidistanti) **oppure** con `at` (una quota per sezione, strettamente crescenti), mai insieme. Le sezioni possono avere un numero di vertici diverso: il builtin le ricampiona (i vertici originali restano) e allinea i punti di partenza. Con i buchi, ogni sezione deve avere lo stesso numero di buchi (abbinati per area decrescente); piu' contorni esterni non sono ammessi. `interp`: `"linear"` (default) o `"smooth"` (Catmull-Rom fra le sezioni, `steps` strati per tratto, da 1 a 64, default 8); `samples` = punti per contorno (da 3 a 4096, non meno dei vertici delle sezioni; default automatico). Due sezioni uguali equivalgono a `extrude`.

```forma
forma 1.2;

part Vase {
    loft([circle(d: 40mm), circle(d: 24mm), circle(d: 32mm)], h: 60mm, interp: "smooth")
}
```
- Percorso chiuso (`path(..., closed: true)`, `spline(..., closed: true)`): il risultato e' un anello senza tappi (toro); il punto finale non va duplicato. `twist` deve essere un multiplo di 360deg e `scale` deve valere 1, altrimenti `FRM-E5310`. Il frame e' corretto in modo che l'ultima sezione combaci con la prima.
- Errori: curva troppo stretta per la dimensione del profilo (il risultato si auto-intersecherebbe) -> `FRM-E5310`; un argomento che non e' un percorso -> `FRM-E4010`.

```forma
forma 1.2;

part Handle {
    sweep(circle(d: 6mm), spline([[0mm, 0mm, 0mm], [10mm, 0mm, 10mm], [20mm, 0mm, 10mm], [30mm, 0mm, 0mm]], segments: 16))
}

part Coil {
    pipe(helix(8mm, 6mm, 3), d: 2mm)
}
```

### Importazione

`mesh(path, scale: 1, unit: "mm")` importa un solido chiuso da STL (binario o ASCII) o OBJ (formato riconosciuto dal contenuto, `FRM-E5321`). `path` è relativo alla cartella del file `.forma`; percorsi assoluti, `..` e symlink che escono → `FRM-E5320`. `unit`: `"mm"|"um"|"cm"|"m"|"inch"`; `scale` numero > 0. La mesh deve essere chiusa e con facce coerenti (`FRM-E5322`); le normali capovolte sono raddrizzate; troppi triangoli → `FRM-E5323` (`--limit max_triangles=N`); file oltre 512 MiB rifiutato. I triangoli degeneri sono scartati senza avviso.

`text`, `text2d`, `text_cut` non esistono (fuori scope: nome non definito).

## 8. Diagnostici

Ogni diagnostico ha un codice stabile `FRM-Exxxx` (`W` avvisi, `I` info). Con `--format json`:

```json
{ "code": "FRM-E1003", "severity": "error", "message": "unterminated string",
  "span": { "file": "bad.forma", "start": {"line": 2, "col": 9, "offset": 19}, "end": {…} },
  "labels": [], "help": "strings are single-line; close with `\"`",
  "fixes": [ { "description": "append `\"` at end of line", "applicability": "machine",
               "edits": [ { "file": "bad.forma", "start": {"offset": 24}, "end": {"offset": 24}, "replacement": "\"" } ] } ],
  "data": {}, "stack": [] }
```

Il riepilogo è `{ errors, warnings, infos }`. I `fixes` con `applicability: "machine"` sono sicuri e li applica `forma check --fix`; quelli `suggestion` richiedono giudizio. Il campo `help` arriva dal catalogo dei codici anche nel JSON.

| Codice | Significato |
| --- | --- |
| `E1003` | stringa non terminata (su più righe) |
| `E2001` | errore di sintassi generico: versione mancante o incompatibile, identificatore atteso |
| `E2040` / `E2041` | `print` fuori dal corpo di una `part` / più di uno per `part` |
| `E4001` | operandi o tipi incompatibili |
| `E4003` | esponente di dimensione fuori intervallo |
| `E4010` | tipo non valido per l'operazione o l'argomento |
| `E4012` | numero senza unità |
| `E4013` | valore enumerato non valido (`join`, `align`, `orient`, …) |
| `E4040` | campo inesistente |
| `E4201` | `+` fra `body` e `void` |
| `E5102` | divisione o resto per zero |
| `E5110` | indici di `slice` su lista fuori intervallo |
| `E5201` / `W5201` | `assert` fallita / `expect` fallita |
| `W5301` | campo di `print`/`process` o materiale sconosciuto |
| `E5310` | errore del builtin senza codice proprio: leggere il messaggio |
| `E5311` · `E5312` · `E5313` · `E5314` · `E5315` | nome sconosciuto · duplicato · mancante o «uno fra» violato · valore non valido · posizionali in eccesso |
| `E5320`–`E5323` | `mesh`: percorso, formato, mesh non valida, troppo grande |
| `E9001`–`E9004` | limiti di valutazione superati (`--limit k=v`) |
| `E5330` · `E5332` | campi (SDF): griglia oltre `max_cells` · parametro non valido (raggio, `k`, `cell`, `by`, `wall`, `period`, `thickness`, `amp`, `scale`) |
| `E9900` | mesh non chiusa: prova `--kernel manifold` |
| `W9900` | pochi spigoli di bordo aperti (al massimo 32, nessuno non-manifold): sicura per lo slicing |
| `W9902` | mesh non chiusa esportata per `--allow-open-mesh`: va bene per il render, non per lo slicing |
| `E9901` | mesh chiusa ma con normali verso l'interno (oggi non raggiungibile da codice valido) |
| `E9910` | builtin dichiarato ma non implementato (oggi nessuno) |
| `P0001`–`P0010` | rilievi DFAM, con `help` proprio e i valori misurati |

## 9. Riga di comando

```
forma build <file> [--out dir] [--set nome=valore] [--only A,B] [--kernel auto|manifold|fallback]
                   [--jobs N] [--limit k=v] [--format text|json] [--lang it|en] [--deny-warnings]
                   [--dfam P0008=warning]... [--lenient] [--allow-open-mesh]
forma check <file> [--fix] [--format text|json] [--lang it|en] [--deny-warnings]
forma fmt   <file> [--check] [--lang it|en]
forma schema diagnostic|report · forma version · forma help
```

`--limit` accetta `max_steps`, `max_loop_iterations`, `max_triangles`, `timeout_ms`. `--kernel` si può impostare anche con `FORMA_KERNEL` o `[kernel]` in `forma.toml`. **Il kernel predefinito `auto` usa Manifold (compilato di default) con ripiego BSP per singola operazione, e costruisce senza errori anche `control_box_kit.forma`. Il kernel `fallback` (BSP) lascia spigoli aperti su mesh dense (`E9900`): usarlo solo per diagnosi.**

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
| `FRM-E5313` | obbligatorio mancante, oppure `d`/`r` insieme o assenti | passare l'argomento (sezione 7) |
| `FRM-E4010` su un argomento | tipo sbagliato (testo al posto di lunghezza, ecc.) | passare il tipo atteso (lunghezza con unità, testo tra virgolette) |
| cilindro grande il doppio | `cylinder(10mm, 5mm)` letto come diametro | usare `r: 5mm` o `d: 5mm` |
| `FRM-E4201` | `body + void` | usare `-` per sottrarre l'utensile |
| `FRM-E9900` | mesh non chiusa col kernel `fallback` | non usare `--kernel fallback`: il default `auto` o `--kernel manifold` |
| `FRM-E3002` su un builtin che esiste (`screw_hole`, `box_with_lid`) | manca l'import del modulo | `use std::fasteners::*;` o `use std::enclosure::*;` (sezione 7) |

## 11. Limiti noti (comportamenti da conoscere)

- `hollow` scala rispetto al bbox: parete uniforme solo per forme prismatiche.
- `union`/`intersection`/`hull` perdono ancore e `print`; `a + b` sui solidi perde le ancore.
- `drill` senza `depth` fora in modo passante senza avviso; `frame` ignora in silenzio i valori non vettoriali.
- `ellipse([a, b])` usa dimensioni totali, `ellipse(rx, ry)` raggi.
- Il type checker controlla solo alcuni argomenti dei builtin; il resto lo verifica l'evaluator a runtime.
- Il tipo di `.x`/`.y`/`.z` nel type checker dopo M-27 non è stato riletto in dettaglio.
- Le firme matematiche/liste e gli errori delle funzioni utente (`call_user_fn`) non sono stati riletti sul codice.
- La sonda `probe_builtins.forma` usa nomi di parametro sbagliati (per `slot`: `length`/`width` invece di `w`/`l`): controlla solo l'assenza di `E9910` e non prova nulla sui nomi.

## 12. Reference dei builtin (generata)

Generata da `forma builtins --json` con `scripts\gen-language-ref.ps1`: **non modificare a mano**. Il registro ha 166 builtin. Per esempi e per modulo: `forma docs [--topic ...]`.

### std::core

```text
abs(x: Any) -> Any
    Absolute value of a number or quantity.
acos(x: Num) -> Angle
    Arc cosine; returns an Angle.
angle_between(a: Any, b: Any) -> Angle
    Angle between two vectors.
asin(x: Num) -> Angle
    Arc sine; returns an Angle.
atan(x: Num) -> Angle
    Arc tangent; returns an Angle.
atan2(y: Any, x: Any) -> Angle
    Angle of the point (x, y) from the +X axis.
ceil(x: Any) -> Int
    Round up to an integer (drops the unit).
clamp(x: Any, lo: Any, hi: Any) -> Any
    Limit a value to the range lo..hi.
cos(a: Angle) -> Num
    Cosine of an angle (the argument needs `deg` or `rad`).
cross(a: Vec3, b: Vec3) -> Vec3
    Cross product of two 3D vectors.
distance(a: Any, b: Any) -> Any
    Distance between two points.
dot(a: Any, b: Any) -> Any
    Dot product of two vectors.
floor(x: Any) -> Int
    Round down to an integer (drops the unit).
len(x: Any) -> Int
    Number of elements of a list.
lerp(a: Any, b: Any, t: Num) -> Any
    Linear interpolation between a and b at t in 0..1.
linspace(start: Any, stop: Any, count: Int) -> List
    List of count evenly spaced values from start to stop (inclusive).
max(a: Any, b: Any) -> Any
    Larger of two values of the same dimension.
min(a: Any, b: Any) -> Any
    Smaller of two values of the same dimension.
norm(v: Any) -> Any
    Length of a vector.
normalize(v: Any) -> Any
    Unit vector with the same direction (dimensionless).
pow(x: Any, n: Int) -> Any
    Raise x to an integer power n.
rand(seed: Int, index: Int) -> Num
    Deterministic pseudo-random number in [0, 1) from a seed and an index.
range(start: Any, stop?: Any, step?: Any) -> List
    List from start up to (excluding) stop. `range(stop)` and `range(start, stop)` default to start = 0 and step = 1 (unitless values only; with a unit, step is required).
reverse(l: List) -> List
    List in reverse order.
round(x: Any) -> Int
    Round to the nearest integer (drops the unit).
round_to(x: Any, step: Any) -> Any
    Round a value to a multiple of step.
section(s: Solid, offset: Length; axis?: Str) -> Shape2
    Cross-section of a solid at the plane axis = offset, as a Shape2. 2D coordinates: z gives (x, y), x gives (y, z), y gives (z, x).
sign(x: Any) -> Int
    Sign of a number: -1, 0 or 1.
sin(a: Angle) -> Num
    Sine of an angle (the argument needs `deg` or `rad`).
slice(l: List, from: Int, to: Int) -> List
    Sub-list from index from (inclusive) to index to (exclusive). On a solid it cuts a Shape2 section.
sqrt(x: Any) -> Any
    Square root.
str(x: Any) -> Str
    Convert a value to text.
sum(l: List) -> Any
    Sum of the elements of a list.
tan(a: Angle) -> Num
    Tangent of an angle (the argument needs `deg` or `rad`).
vec2(x: Any, y: Any) -> Vec2
    Build a 2D vector.
vec3(x: Any, y: Any, z: Any) -> Vec3
    Build a 3D vector.
```

### std::enclosure

```text
box_with_lid(inner: Vec3, wall?: Length; lid_t?: Length, lip_h?: Length, screw?: Str, insert?: Bool) -> Record
    Enclosure with lid; returns a record with .base, .lid and .lid_closed.
```

### std::fasteners

```text
fastener(size: Str) -> Record
    Dimensions of a metric fastener as a record (.d, .tap_d, ...).
heat_insert_hole(size: Str, depth?: Length; fit?: Any, comp?: Bool) -> Solid
    Hole sized for a heat-set insert.
nut_trap(size: Str, depth?: Length; fit?: Any, comp?: Bool) -> Solid
    Hexagonal pocket that holds a nut.
screw_hole(size: Str, depth: Length; clearance?: Str, head?: Str) -> Solid
    Screw clearance hole, optionally with a counterbore or countersink head.
```

### std::features

```text
chamfer_box(size: Any, c: Length, align?: Str) -> Solid
    Box with chamfered edges of size c.
counterbore(d: Any, depth: Length, head_d: Length, head_depth: Length; fit?: Any, comp?: Bool) -> Solid
    Hole with a cylindrical recess for a screw head.
countersink(d: Any, depth: Length, head_d: Length, angle?: Angle; fit?: Any, comp?: Bool) -> Solid
    Hole with a conical recess for a flat screw head.
cut_at(target: Solid, cutter: Solid, at: Any) -> Solid
    Subtract a void cutter from a target at a frame.
drill(target: Solid, at: Any, d: Any, depth?: Any; fit?: Any, comp?: Bool) -> Solid
    Subtract a hole from a target at a frame; the hole goes along -z of the frame.
hole(d: Any, depth: Length; fit?: Any, comp?: Bool) -> Solid
    Cylindrical void tool of diameter d and given depth.
hollow(s: Solid, wall: Length, open?: Str; method?: Str, quality?: Str, cell?: Length) -> Solid
    Hollow out a solid with the given wall; open selects an open face (bbox method, prismatic shapes). method: "offset" gives a uniform wall for any shape (open is not supported); quality or cell set the grid.
pocket(size: Any, depth: Length) -> Solid
    Rectangular or profile-shaped void tool of given depth.
rib(length: Length, height: Length, thickness: Length, taper?: Length) -> Solid
    Stiffening rib along X with optional taper.
rounded_box(size: Any, r: Length, align?: Str; segments?: Int) -> Solid
    Box with rounded edges of radius r.
slot(w: Any, l: Length, depth: Length; fit?: Any, comp?: Bool) -> Solid
    Oblong void tool of width w and length l.
standoff(h: Length, d: Length, hole_d?: Length, hole_depth?: Length; fit?: Any) -> Solid
    Cylindrical standoff with an optional screw hole.
```

### std::measure

```text
area(s: Solid) -> Area
    Area of a profile or surface area of a solid.
center_of_mass(s: Solid) -> Vec3
    Center of mass of a solid.
component_count(s: Solid) -> Int
    Number of disjoint connected components of a solid.
contains(outer: Solid, inner: Any) -> Any
    True when the outer solid contains the inner one.
mass(s: Solid) -> Mass
    Mass of a solid from the process density.
min_distance(a: Solid, b: Solid) -> Any
    Smallest distance between two solids.
no_overlap(a: Solid, b: Solid) -> Bool
    True when two solids do not intersect.
overlap_volume(a: Solid, b: Solid) -> Any
    Volume shared by two solids.
volume(s: Solid) -> Volume
    Volume of a solid.
```

### std::ops

```text
anchor(s: Solid, name: Str) -> Frame
    Named anchor of a solid as a Frame (face or point, e.g. "top").
attach(child: Solid, to: Frame, from?: Any, offset?: Any, spin?: Angle) -> Solid
    Attach a child solid to a frame of a parent (from selects the child anchor).
bbox(s: Solid) -> BBox
    Bounding box with .min, .max, .size and .center.
bend(s: Solid, angle: Angle, over: Length; axis?: Str, toward?: Str, center?: Any, quality?: Str, cell?: Length) -> Solid
    Bends a solid along axis (default z) into an arc of angle per over of length, curving toward the toward axis (default x, or y when axis is x). The arc centre is at distance over/angle; the solid must stay inside it (E5332 otherwise). center is a Vec3 or the text auto (bounding-box centre); the default is the origin. Grid-limited: quality (draft|normal|fine) or cell, never both.
blend(a: Solid, b: Solid, r: Length; quality?: Str, cell?: Length) -> Solid
    Smooth union of two solids; r is the blend distance (k of smooth_union). Sharp edges are rounded to the grid cell: quality (draft|normal|fine) or cell, never both.
chamfer(s: Solid, c: Length; edges?: Field, faces?: Field, quality?: Str, cell?: Length) -> Solid
    Cuts a flat bevel of size c on the convex sharp edges (all edges of at least 30deg, or those given with `edges:`, or lying on the faces given with `faces:`). Computed in the field domain, so corners are approximate.
cutter(s: Solid) -> Solid
    Turn a solid into a void tool to be subtracted.
displace(s: Solid, amp: Length, scale: Length, seed: Int; quality?: Str, cell?: Length) -> Solid
    Roughen a solid with value noise: amp is the amplitude, scale the feature size, seed is required and makes the result reproducible.
draft(s: Solid, angle: Angle; axis?: Str, pivot?: Length, quality?: Str, cell?: Length) -> Solid
    Draft angle on the walls: offsets the surface by tan(angle) * (t - pivot) along axis (default z), so vertical walls lean by angle. pivot defaults to the lowest point of the solid; abs(angle) < 79deg. Grid-limited: quality (draft|normal|fine) or cell, never both.
edges(s: Solid; angle?: Angle, dir?: Str, kind?: Str, r?: Length, above?: Length, below?: Length, pos_axis?: Str, within_min?: Vec3, within_max?: Vec3) -> Field
    Selects the sharp edges of a solid (angle between face normals at least `angle`) as a Field of capsules of radius r. Pass it to fillet or chamfer with `edges:`. dir: any, x, y or z keeps edges parallel to an axis; kind: any, convex or concave; within_min/within_max (Vec3, each optional) keep only edges entirely inside that box.
extrude(profile: Shape2, h: Length; twist?: Angle, scale?: Any) -> Solid
    Extrude a profile along +Z by h, optionally with twist and scale.
f_bend(field: Field, angle: Angle, over: Length; axis?: Str, toward?: Str, center?: Any) -> Field
    Field version of bend.
f_mirror(field: Field; axis?: Str, offset?: Length) -> Field
    Mirrors a field across the plane axis = offset: the half at or above offset is kept and reflected onto the other side. The field must reach above offset.
f_repeat(field: Field, period: Length, count: Int; axis?: Str) -> Field
    Finite repetition of a field along one axis: count copies spaced by period, the first one in place (a negative period goes the other way). Chain calls for a grid. The result is valid for sign and meshing, not an exact distance.
f_shear(field: Field, angle: Angle; axis?: Str, along?: Str, center?: Any) -> Field
    Field version of shear.
f_taper(field: Field, scale_end: Any, over: Length; axis?: Str, center?: Any) -> Field
    Field version of taper.
f_twist(field: Field, angle: Angle, over: Length; axis?: Str, center?: Any) -> Field
    Field version of twist. Valid for sign and meshing, not an exact distance.
f_wave(field: Field, amp: Length, period: Length; axis?: Str, along?: Str, center?: Any) -> Field
    Field version of wave.
faces(s: Solid; dir?: Str, angle?: Angle, r?: Length) -> Field
    Selects the faces of a solid whose normal is within `angle` of `dir` (x, y, z, -x, -y or -z) as a Field, thickened by r. Combine with field_intersect or field_subtract.
field_box(size: Any; round?: Length) -> Field
    Implicit box field (SDF) centered at the origin; round rounds the edges (at most half the smallest side). Move it with move(f, by: Vec3).
field_capsule(a: Any, b: Any, d?: Length; r?: Length) -> Field
    Implicit capsule field: the segment from a to b thickened by r (or d).
field_cylinder(h: Length, d?: Length; r?: Length, axis?: Str) -> Field
    Implicit cylinder field centered at the origin, height h along axis (x|y|z, default z). Give d or r (never both).
field_from_solid(s: Solid) -> Field
    Signed distance field of a closed solid; combine it with smooth_union and turn it back into a solid with field_to_solid.
field_intersect(a: Field, b: Field) -> Field
    Exact intersection of two fields (maximum). One operand may be an unbounded field_plane.
field_noise(scale: Length, seed: Int; amp?: Length, bias?: Length) -> Field
    Unbounded value-noise field: amp * noise(p / scale) - bias, seed is required. The surface sits where noise = bias / amp, so amp only matters with a non-zero bias. Intersect or subtract it with a bounded field before field_to_solid.
field_plane(normal: Any; offset?: Length) -> Field
    Half-space field: negative on the side opposite to normal, at distance offset from the origin. Unbounded: combine it with a bounded field through field_intersect (or field_subtract) before field_to_solid. Only the direction of normal matters.
field_sphere(d?: Length; r?: Length) -> Field
    Implicit sphere field (SDF); turn it into a solid with field_to_solid. Give d or r (never both).
field_subtract(a: Field, b: Field) -> Field
    Exact difference a minus b of two fields.
field_to_solid(f: Field; quality?: Str, cell?: Length) -> Solid
    Extract the solid of a field. quality (draft|normal|fine) sets the grid from the field bbox; cell sets it explicitly (never both).
field_torus(major: Length, minor: Length; axis?: Str) -> Field
    Implicit torus field around axis (x|y|z, default z); major is the ring radius, minor the tube radius (minor < major).
field_union(a: Field, b: Field) -> Field
    Exact union of two fields (minimum). For a rounded join use smooth_union.
field_worley(scale: Length, seed: Int, r: Length) -> Field
    Unbounded cellular field: spheres of radius r around one random point per cell of size scale (seed is required, nearest point searched in the 27 neighbouring cells). Subtract it from a bounded field for a porous body.
fillet(s: Solid, r: Length; kind?: Str, edges?: Field, faces?: Field, quality?: Str, cell?: Length) -> Solid
    Round every edge of a solid with radius r (global, grid-limited, two or four field passes): kind convex (default) rounds outer edges, concave fills inner ones, both does both; details thinner than 2r vanish in convex. With `faces:` (a `faces(...)` field) only the sharp edges lying on those faces are rounded; not together with `edges:`. quality or cell, never both.
frame(origin?: Vec3, x?: Vec3, z?: Vec3) -> Frame
    Coordinate frame from an origin and optional x and z directions.
grow(s: Solid, by: Length; quality?: Str, cell?: Length) -> Solid
    Expand a solid by `by` in every direction (rounded corners, grid-limited); quality (draft|normal|fine) or cell, never both.
hex(s: Str) -> Color
    Color from a "#RRGGBB" or "#RRGGBBAA" string.
hull(l: List) -> Solid
    Convex hull of a non-empty list of solids.
intersection(l: ShapeList) -> Any
    Intersection of a non-empty list of solids or profiles.
lattice(s: Solid, period: Length, thickness: Length; kind?: Str, thickness_end?: Length, grade_axis?: Str, grade_from?: Length, grade_to?: Length, quality?: Str, cell?: Length) -> Solid
    Fill a solid with a TPMS lattice: kind is "gyroid" (default), "schwarz-p" or "diamond"; period is the cell size, thickness the approximate wall (exact on average, thinner or thicker locally); quality or cell set the grid (use a grid finer than thickness).
loft(sections: List, h?: Length; at?: LengthList, interp?: Str, samples?: Int, steps?: Int) -> Solid
    Blend 2D sections along +Z; give the total height h or one level per section with at.
material(s: Solid, color: Color; name?: Str) -> Solid
    Like paint; `name` labels the material (not used by the exporters yet).
mirror(s: Solid, normal: Vec3; offset?: Length) -> Solid
    Mirror a solid across the plane with the given normal; the plane goes through the origin unless offset (a distance along the normal) is given. Anchors are mirrored too.
mix(a: Color, b: Color, t: Num; space?: Str) -> Color
    Interpolates two colors (t in 0..=1, rounded to 8 bits). space: srgb (default, per channel) or oklab (perceptual).
move(s: Solid, by: Vec3) -> Any
    Translate a solid (by: Vec3) or a profile (by: Vec2).
offset(shape: Shape2, delta: Length, join?: Str) -> Shape2
    Grow or shrink by delta. A 2D profile takes join (miter, bevel or round); a solid behaves like grow (delta > 0) or shrink (delta < 0) and takes quality or cell, no join; a 2D path behaves like offset_path.
oklch(l: Num, c: Num, h: Angle, a?: Int) -> Color
    Color from OKLCH: lightness l in 0..=1, chroma c >= 0, hue h as an angle (alpha a defaults to 255). Out-of-gamut colors lose chroma until they fit sRGB.
paint(s: Solid, color: Color) -> Solid
    Colors a solid; the geometry (and the STL) does not change. The last paint wins.
palette(colors: List) -> List
    Checks a non-empty list of colors and returns it; index it with p[i].
pipe(path: Any, d?: Length; r?: Length, segments?: Int) -> Solid
    Sweep a circle along an open or closed path (d or r).
project(s: Solid, plane?: Frame) -> Shape2
    Shadow of a solid on a plane as a 2D profile.
refine(s: Solid, max_edge: Length) -> Solid
    Subdivides the mesh edges longer than max_edge (exact midpoints, conforming, deterministic). The shape does not change: it prepares a solid for coordinate deformations. Triangle count grows roughly with (size / max_edge)^2.
remesh(s: Solid; quality?: Str, cell?: Length) -> Solid
    Rebuilds the surface on a regular grid (signed-distance field and back): uniform triangles, small details lost. quality (draft|normal|fine) or cell, never both.
revolve(profile: Shape2, angle?: Angle; segments?: Int) -> Solid
    Revolve a profile around the Z axis (default full turn).
rgb(r: Int, g: Int, b: Int, a?: Int) -> Color
    Color from integer channels 0-255 (alpha `a` defaults to 255).
rotate(s: Solid, by: Vec3) -> Any
    Rotate a solid by three angles about x, y, z (or a profile by one angle).
rotate_about(s: Solid, angle: Angle, axis: Vec3, pivot?: Vec3) -> Solid
    Rotate a solid by angle about an axis through an optional pivot.
round2(shape: Shape2, r: Length) -> Shape2
    Round the corners of a 2D profile with radius r.
scale(s: Solid, by: Any) -> Solid
    Scale a solid or profile by a positive factor or vector.
shear(s: Solid, angle: Angle; axis?: Str, along?: Str, center?: Any, quality?: Str, cell?: Length) -> Solid
    Shears a solid: points move along the along axis by tan(angle) per unit of the axis coordinate (default axis z, along x), zero at the centre. Volume is preserved. center is a Vec3 or the text auto (bounding-box centre); the default is the origin. Grid-limited: quality (draft|normal|fine) or cell, never both.
shift(f: Frame, by: Vec3) -> Frame
    Move a frame by a vector.
shrink(s: Solid, by: Length; quality?: Str, cell?: Length) -> Solid
    Shrink a solid by `by` in every direction (inverse of grow); quality or cell, never both.
simplify(s: Solid, tolerance: Length) -> Solid
    Reduces the triangle count by merging the vertices that fall in the same cell of a grid of side tolerance (each cluster becomes its average). Fails with E5332 when the result would no longer be a valid solid: use a smaller tolerance.
smooth(s: Solid; iterations?: Int, lambda?: Any, method?: Str) -> Solid
    Moves the vertices of the mesh toward the average of their neighbours: iterations passes (default 10) with weight lambda in (0, 1] (default 0.5). method taubin (default) alternates a compensating step so the solid does not shrink; laplace shrinks it. Topology and colours are kept; sharp edges round off. Refine first for a smooth result on coarse meshes.
smooth_difference(a: Field, b: Field, k: Length) -> Field
    Smooth difference a minus b of two fields; k is the blend radius. The result is never larger than field_subtract.
smooth_intersection(a: Field, b: Field, k: Length) -> Field
    Smooth intersection of two fields; k is the blend radius. The result is never larger than field_intersect.
smooth_union(a: Field, b: Field, k: Length) -> Field
    Smooth union of two fields; k is the blend radius. Move a field with move(f, by: Vec3).
split(s: Solid, offset: Length; axis?: Str, side?: Str) -> Solid
    Keeps one half of a solid, cut by the plane axis = offset: the part above it (side: "above", default) or below it. A plane beyond the kept side returns the solid unchanged; beyond the other side is an error. Anchors are not recomputed.
sweep(profile: Shape2, path: Any; twist?: Angle, scale?: Any) -> Solid
    Sweep a 2D profile along a path, optionally twisting and scaling. A closed path gives a ring without end caps: twist must then be a multiple of 360deg and scale 1.
symmetric(s: Solid, axis?: Str; offset?: Length) -> Solid
    Union of a solid with its mirror image across the x, y or z plane (through the origin, or at distance offset along that axis).
taper(s: Solid, scale_end: Any, over: Length; axis?: Str, center?: Any, quality?: Str, cell?: Length) -> Solid
    Scales the cross-section linearly along axis (default z): scale 1 at the centre, scale_end (> 0, a plain number) at distance over. center is a Vec3 or the text auto (bounding-box centre); the default is the origin. Grid-limited: quality (draft|normal|fine) or cell, never both.
thicken(s: Solid, t: Length; side?: Str, quality?: Str, cell?: Length) -> Solid
    Band of thickness `t` along the surface of a solid: side "outer" (default) is only the layer added outside it (grow minus the solid), "inner" is the inner shell, "both" is a band centred on the surface; quality or cell, never both.
to_frame(s: Solid, at: Frame) -> Solid
    Place a solid into a coordinate frame.
trim(s: Solid, plane?: Frame, keep?: Str; normal?: Vec3, offset?: Length) -> Solid
    Cut a solid with a plane (a Frame, or a normal with an offset).
twist(s: Solid, angle: Angle, over: Length; axis?: Str, center?: Any, quality?: Str, cell?: Length) -> Solid
    Twists a solid about an axis: the cross-section rotates by angle for every over of length along axis (default z), measured from the centre. center is a Vec3 or the text auto (bounding-box centre); the default is the origin. Grid-limited: quality (draft|normal|fine) or cell, never both.
union(l: ShapeList) -> Any
    Union of a non-empty list of solids or profiles.
wave(s: Solid, amp: Length, period: Length; axis?: Str, along?: Str, center?: Any, quality?: Str, cell?: Length) -> Solid
    Ripples a solid: points move along the along axis by amp * sin(2 pi t / period), with t the coordinate along axis (default z, along x) measured from the centre. center is a Vec3 or the text auto (bounding-box centre); the default is the origin. Grid-limited: quality (draft|normal|fine) or cell, never both.
with_anchor(s: Solid, name: Str, at: Frame) -> Solid
    Add a custom named anchor to a solid.
```

### std::pattern

```text
grid_pattern(s: Solid, nx: Int, ny: Int, dx: Length, dy: Length, align?: Str) -> Solid
    Repeat a solid on an nx by ny grid with spacing dx, dy.
linear_pattern(s: Solid, count: Int, step: Vec3) -> Solid
    Repeat a solid count times with a step vector.
polar_pattern(s: Solid, count: Int, angle?: Angle, axis?: Any) -> Solid
    Repeat a solid count times around an axis.
```

### std::shapes

```text
arc(r: Length, angle: Angle; start?: Angle, segments?: Int) -> Any
    2D circular arc of radius r spanning angle.
box(size: Any, align?: Str) -> Solid
    Axis-aligned box; size is a Vec3 or a Length (cube). Default align is bottom.
capsule(h: Length, d?: Length; r?: Length, segments?: Int, align?: Str) -> Solid
    Cylinder with hemispherical caps; total height h >= 2r.
circle(d?: Length; r?: Length, segments?: Int) -> Shape2
    Circle profile; give d or r (never both).
cylinder(h: Length, d?: Length; r?: Length, d2?: Length, r2?: Length, segments?: Int, align?: Str) -> Solid
    Cylinder or cone along Z; give d or r (never both); d2/r2 set the top for a cone.
ellipse(size?: Vec2, ry?: Length; rx?: Length, segments?: Int) -> Shape2
    Ellipse profile: ellipse([a, b]) takes total sizes, ellipse(rx, ry) takes radii.
helix(r: Length, pitch: Length, turns: Num; segments?: Int) -> Any
    3D helix around Z, starting at [r, 0, 0].
mesh(path: Str, scale?: Num, unit?: Str) -> Solid
    Import a closed STL or OBJ file (path relative to the .forma file) as a solid.
ngon(n: Int, d?: Length; r?: Length, circumscribed?: Bool) -> Shape2
    Regular polygon with n >= 3 sides; give d or r (never both).
offset_path(path: Any, delta: Length) -> Any
    Offset a 2D path sideways by delta (positive = left of travel).
path(points: List; closed?: Bool) -> Any
    Polyline path from Vec2 or Vec3 points.
polygon(points: Any, holes?: Any) -> Shape2
    Polygon profile from a list of Vec2 points, with optional holes.
polyhedron(points: List, faces: List) -> Solid
    Closed solid from vertices and triangle (or polygon) faces given as index lists.
rect(size: Any, align?: Str; r?: Length) -> Shape2
    Rectangle profile; size is a Vec2 or a Length; r rounds the corners.
slot2d(length: Length, width: Length, align?: Str) -> Shape2
    Stadium-shaped 2D slot; the longer side decides the orientation.
sphere(d?: Length; r?: Length, segments?: Int, align?: Str) -> Solid
    Sphere; give d or r (never both).
spline(points: List; closed?: Bool, segments?: Int) -> Any
    Smooth Catmull-Rom path through the given points.
torus(major_r: Length, minor_r: Length, align?: Str) -> Solid
    Torus with 0 < minor_r < major_r.
```

### std::tolerance

```text
fit_gap(kind: Str) -> Length
    Clearance gap of a named fit (none, press, snug, slide, loose, free).
hole_comp() -> Length
    Hole compensation of the current process.
in_tol(value: Length, d: Any) -> Bool
    True when a value lies within the tolerance of a Dim.
process_capability() -> Length
    Process capability of the current process.
target(d: Any) -> Length
    Target value of a Dim as a Length.
tol(nominal: Length, plus?: Length, minus?: Length; pm?: Length) -> Any
    Dimension with tolerance: tol(nominal, plus, minus) or tol(nominal, pm:).
```
