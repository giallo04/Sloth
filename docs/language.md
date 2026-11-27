# Forma: guida rapida (bozza v1.6)

> **Fonte:** solo codice e test attuali (AST, token, parser, evaluator, `forma-units`, diagnostici, CLI, esempi `arduino_enclosure.forma` e `control_box_kit.forma`). Il README e la spec precedente non sono usati.
> Le forme non confermate sono in fondo. `control_box_kit.forma` compila senza errori solo con `--kernel manifold`: con `--kernel fallback` il BSP lascia spigoli aperti su mesh dense (`FRM-E9900`). Aggiornato al 27/11/2026 (sprint 8).
> Novità rispetto alla v1.4: tutti gli operatori (`%`, confronti, unari), `drill` completo (profondità di default = passante), ordine delle rotazioni, `target`, campi di `Frame`/`Vec2`/`Vec3`. Non ci sono più punti aperti sui builtin; i limiti residui sono in fondo.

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

Elementi di primo livello: `use`, `meta`, `process`, `param`, `const`, `fn`, `part`, `assembly`, `plate`, oppure un'istruzione (`assume`, `expect`, `assert`, `let`…). `meta` e `process` sono liste `nome: valore` tra graffe e terminano con `;`. Una `part` può avere o no le parentesi (`part Base { … }`, `part Knob(r: Length = 14mm) { … }`) e si **richiama come una funzione**: `Base()`, `Knob()`.

Regole del parser (confermate):
- `param` richiede **tipo e default**: `param nome: Tipo = valore;`. `const` richiede `=`.
- `fn` richiede sempre `-> TipoDiRitorno`.
- `assert cond, "msg";` ed `expect cond, "msg";` richiedono la virgola e il messaggio; `inspect "etichetta", valore;` richiede la virgola.
- `let nome = espr;` oppure `let nome: Tipo = espr;`.

### Versione

La riga `forma MAJOR.MINOR;` è obbligatoria (senza: `FRM-E2001`, con suggerimento e fix automatico che inserisce `forma 1.2;`). Il compilatore supporta la versione `1.2`: è accettato `MAJOR = 1` con `MINOR` da 0 a 2 (`1.0`, `1.1`, `1.2`). `1.3` o `2.0` danno `FRM-E2001` «incompatible pragma version» (senza `help`). Negli esempi si usa `forma 1.2;`.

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

**`print`:** campi ammessi e valori: `orient` (`auto`, `as-modeled` oppure un `Vec3` che indica la direzione «su»; altrimenti `FRM-E4010`/`FRM-E4013`), `supports` (`"allow"` | `"forbid"`), `bodies` (`"single"` | `"multiple"`), `material` (testo), `layer`, `min_wall`, `max_bridge` (lunghezze), `overhang` (angolo). Un campo sconosciuto è **ignorato con avviso** `FRM-W5301`. `print` è ammesso solo direttamente nel corpo di una `part` (altrimenti `FRM-E2040`) e **al massimo uno per `part`** (altrimenti `FRM-E2041`).

**`process { … }` (blocco di file):** campi letti: `material`, `printer`, `quality`, `nozzle`, `layer`, `density`, `hole_comp`, `capability`, `sag`, `plate_gap`, `build_volume` (`Vec3`), `overhang` (angolo), `max_bridge`, `min_wall`, `supports` (`"forbid"` o altro), `bodies` (`"multiple"` o altro). **Un campo sconosciuto dà l'avviso `FRM-W5301` ed è ignorato.** `material` seleziona il profilo base (confronto senza maiuscole): `pla`, `petg`, `abs`, `asa`, `tpu`, `generic`; **un materiale sconosciuto dà `FRM-W5301` e ricade su `pla`**. Stampanti con volume noto: `bambu-a1-mini` (180×180×180 mm); `bambu-a1`, `bambu-p1p`, `bambu-p1s`, `bambu-p2s`, `bambu-x1c`, `bambu-x1e`, `generic-256` (256³); `bambu-h2d`, `bambu-h2c` (300×320×325); `generic-220` (220×220×250). **Una stampante sconosciuta ricade su 256³ senza alcun avviso.**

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
- Solidi: `a + b` unione, `a - b` differenza (`sh.base + posts - vents - gland`). `a + b` richiede lo **stesso ruolo** (body+body o void+void; body+void → `FRM-E4201`, con suggerimento di usare `-`); `a - b` accetta qualunque ruolo a destra e il risultato ha il ruolo di `a`. Con `+` il risultato perde le ancore, con `-` conserva quelle di `a`. Non esiste `*` o `/` tra solidi.
- `if cond { … } else { … }` (anche `else if`): la condizione deve essere `Bool` (altrimenti `FRM-E4010`); senza `else` il valore è `Unit`. `for x in lista { … }` itera una lista o un intervallo (altro → `FRM-E4010`), con filtro opzionale `where cond` (un filtro non booleano vale «falso», senza errore). **Il valore del `for` è la lista dei valori del corpo, uno per iterazione non filtrata**; ogni iterazione ha il proprio ambito. Intervalli `a..b` e `a..=b`. Anche un blocco `{ … }` è un'espressione.
- **`for` su `Vec2`/`Vec3`:** gli elementi arrivano **sempre come `Length`**, anche se il vettore contiene numeri puri.
- Operatori (letti in evaluator e type checker).
  - `+`: numeri e quantità **della stessa dimensione** (`Int` e `Num` si mescolano), concatenazione di `Str`, unione di `Shape2`, `Vec2`/`Vec3` componente per componente, concatenazione di liste. `-`: come `+` senza stringhe e liste, più la differenza fra `Shape2`.
  - `*` e `/`: numeri e quantità (la dimensione risultante è il prodotto o il quoziente: `Length * Length` è `Area`, `Length / Length` è `Num`) e **`Vec2`/`Vec3` per scalare o per grandezza** (la dimensione del vettore si combina: `Vec3<Length> * Length` e' `Vec3<Area>`). Divisione o resto per zero → `FRM-E5102`.
  - `%`: solo numeri e quantità, con operandi **dello stesso tipo** (altrimenti `FRM-E4001`).
  - `==`, `!=`: confronto fra `Bool`, fra `Str` e fra grandezze (tolleranza relativa 1e-9, a runtime la dimensione non conta); fra altri tipi (solidi, liste, …) il risultato è «falso» senza errore. Il type checker però segnala `FRM-E4001` se i tipi differiscono (`Int` e `Num` esclusi).
  - `<`, `<=`, `>`, `>=`: solo grandezze, stesso tipo su entrambi i lati.
  - `&&`, `||`: richiedono `Bool` (`FRM-E4010`) e valutano a corto circuito.
  - Unari: `-` su `Int`, `Num`, quantità, `Vec2`, `Vec3` (altro → `FRM-E4010`); `!` solo su `Bool`.
  - Operandi incompatibili → `FRM-E4001`; esponente di dimensione fuori intervallo → `FRM-E4003`; un intervallo `a..b` richiede estremi `Int`.
  - `Vec2` e `Vec3` supportano moltiplicazione e divisione per scalare o per grandezza, sia nel type checker sia a runtime. Il letterale `[a, b]` con grandezze di dimensioni diverse (`[1mm, 2deg]`) dà `FRM-E4001`; `Int`/`Num` (per esempio lo zero nudo) si mescolano con le grandezze.

## 6. Ruoli `body` e `void`

Le primitive danno solidi `body` (si sommano). Gli utensili `hole`, `slot`, `pocket`, `counterbore`, `countersink`, `screw_hole`, `nut_trap`, `heat_insert_hole`, `cutter` danno solidi `void`: si **sottraggono** (`ear - screw_hole("M3", depth: 3mm)`) o si applicano con `drill` / `cut_at`.

## 7. Funzioni di libreria

> **Attenzione, confermato dal codice:**
> 1. Un argomento **con nome sconosciuto** o **duplicato** dà errore: `FRM-E5311` (con suggerimento «did you mean») e `FRM-E5312`. Il controllo si basa sui nomi che il builtin ha effettivamente letto. Restano **non rilevati** gli argomenti posizionali in eccesso.
> 2. Molti parametri **opzionali con tipo sbagliato tornano al default senza errore** (si legge il valore e, se non ha il tipo atteso, si usa il default). Esempio: un `lip_h` non numerico in `box_with_lid` vale 3 mm. Eccezione: `fit` (vedi sotto) dà errore se non è testo o lunghezza.
> 3. Un argomento posizionale vale solo alla posizione prevista e solo se non ha nome; la posizione conta nella lista completa degli argomenti, quindi mescolare nominati e posizionali può lasciare scoperti i posizionali successivi. In caso di dubbio **usare sempre i nomi**.
> 4. Gli errori dei builtin sono stringhe libere. Se il testo inizia con un codice (`E4010`, `E4013`, `E4030`, `E4050`, `E5110`, `E5310`) quello è il codice del diagnostico; senza codice: `FRM-E5313` se inizia con «missing» (argomento mancante), `FRM-E5314` per argomento non numerico o non valido, altrimenti `FRM-E5310`. I valori fuori intervallo restano `FRM-E5310`: leggere sempre il messaggio.
>
> Usare solo i nomi elencati qui sotto.

### Confermate da codice o da esempi che compilano

**Matematica:** `abs sign min max clamp sqrt pow sin cos tan asin acos atan atan2 floor ceil round round_to lerp`, costanti `PI`, `TAU`. **Liste:** `range`, `linspace`, `len`, `sum`, `reverse`, `slice(lista, a, b)` (sottolista; indici fuori intervallo → `E5110`); **altro:** `str`, `rand(seed, indice)` (deterministico, in [0, 1)). **Vettori:** `vec2 vec3 dot cross norm normalize distance angle_between`. I vettori portano la dimensione fisica: `dot` dà il prodotto delle dimensioni (due `Vec3<Length>` → `Area`), `norm` e `distance` la dimensione del vettore (`Length`), `normalize` è adimensionale. `vec2`/`vec3` con soli numeri puri danno vettori adimensionali: dove serve una lunghezza servono le unità (`vec3(10mm, 20mm, 30mm)`; `vec3(1, 2, 3)` è un errore di tipo).

**Solidi:** `box(size, align:)` con `size` = `Vec3` oppure `Length` (cubo); `cylinder(h, d)` con `d` o `r` (solo col nome `d2`/`r2` per il cono, altrimenti cilindro; `r2 = 0` dà un cono; `h > 0`, `r > 0`); `sphere(d)` o `sphere(r:)`; `torus(major_r, minor_r)` con `0 < minor_r < major_r`; `capsule(h, d)` con `h ≥ 2r`; `polyhedron(vertici, triangoli)`; `rounded_box(size, r:)`; `chamfer_box(size, c:)`. **Il secondo argomento posizionale di `cylinder` e `capsule` e il primo di `sphere` sono diametri: il raggio si passa solo col nome `r:`.** Passare insieme `d` e `r` è un errore. `cylinder`, `sphere`, `capsule` e `ellipse` accettano `segments:` (solo col nome, opzionale; di norma lo decide la tolleranza `sag`; minimo 3 per `cylinder`, 6 per `sphere`, 4 per `ellipse`). Dimensioni ≤ 0 → errore.

**Allineamento (`align`).** Stringa di token separati da `-`: `center`; asse X `left` | `right`; asse Y `front` | `back`; asse Z `bottom` | `top`. Un token ripetuto sullo stesso asse o sconosciuto dà errore. Default: **`"bottom"`** per i solidi (base a z = 0, centrato in XY). `align` è posizionale in `box` (posizione 1) e `torus` (posizione 2); negli altri solidi si passa col nome.

**Profili 2D → 3D**
- `rect([w, h], align: "center", r:)`: `align` posizionale (posizione 1); per i profili 2D l'asse Y accetta `front`/`bottom` e `back`/`top`, quindi `align: "left-front"` è valido. Default `"center"`.
- `circle(d:)` o `circle(r:)`.
- `ellipse([a, b])`: **`a` e `b` sono le dimensioni totali** (diametri), i raggi sono la metà. Forma alternativa `ellipse(rx, ry)`: qui sono **raggi**. Opzionale `segments:` (intero, minimo 4). Raggi ≤ 0 → `E5310`.
- `ngon(n, d:)` o `ngon(n, r:)`: `n ≥ 3`, primo vertice sull'asse +X. **Posizionalmente il secondo argomento è il diametro** (`ngon(6, 10mm)` ha diametro 10); il raggio solo con `r:`; `d` e `r` insieme → `E4050`. Con `circumscribed: true` il raggio indicato è quello del cerchio **inscritto** (il vertice è a `r / cos(π/n)`), altrimenti è quello dei vertici. Default `false`.
- `polygon(punti, holes)`: `holes` è `List<List<Vec2<Length>>>`.
- `slot2d(length, width, align: "center")`: `length` e `width` posizionali. Il lato maggiore decide l'orientamento (se `length ≥ width` è lungo X, altrimenti lungo Y); se sono uguali dà un cerchio.
- `round2(profilo, r)`: arrotonda gli spigoli con doppio offset; `r > 0`, errore se troppo grande per la forma.
- `offset(profilo, delta, join: "miter"|"bevel"|"round")`: **solo 2D** oggi (`join` posizionale in posizione 2, default `"miter"`; con `"miter"` esiste `miter_limit:` solo con nome, default 0.1; `join` sconosciuto → `E4013`). `delta = 0` restituisce il profilo invariato.
- `intersection([forma, forma])`.
- `extrude(profilo, h:, twist:, scale:)`: `h > 0`; `twist` (angolo) e `scale` (`Num` oppure `Vec2`, fattori > 0, applicato alla faccia superiore) si passano solo col nome. Il profilo è il parametro `profile`.
- `revolve(forma)`.

**Operazioni:** `union(lista)`, `intersection(lista)`, `hull(lista)`: l'argomento (`l`) è una **lista non vuota** di solidi (per `union` e `intersection` anche di profili; `hull` di profili dà `E4010`); il risultato non conserva ancore né impostazioni `print`. `move(s, by:)` o `s.move([…])`; `rotate(s, by:)` (su un solido `by` è un `Vec3` di tre angoli attorno a x, y, z; la matrice è Rz·Ry·Rx, cioè si ruota prima attorno a X, poi Y, poi Z); `symmetric(s, axis:)` con `axis` `"x"`, `"y"` o `"z"` (default `"x"`): unisce `s` con la sua copia specchiata; `cutter(s)`: rende `s` un utensile `void`. Su un profilo `move` accetta `Vec2` (o `Vec3`: si usano x e y) e `rotate` un `Angle` (o `Vec3`: si usa z).
- `rotate_about(s, angle, axis, pivot)`: `angle` e `axis` (`Vec3`) obbligatori, `pivot` opzionale (default origine).
- `scale(s, by)`: su un solido `by` è `Num` o `Vec3`; su un profilo `Num`, `Vec2` o `Vec3` (si usano x e y); i fattori devono essere > 0 (per riflettere usare `mirror`).
- `mirror(s, normal)`: su un solido `normal` è un `Vec3` (normale del piano di riflessione); su un profilo è un vettore oppure `"x"` / `"y"` (altro → `E5310`); normale nulla → errore.
- `trim(s, plane, keep: "above"|"below")` con `plane: Frame` (con `"above"`, default, tiene il lato verso cui punta lo z del frame). In alternativa `trim(s, normal: Vec3, offset:)`: senza `keep` si **rimuove** il lato verso cui punta la normale e si tiene l'altro; con `keep: "above"` esplicito si tiene invece il lato della normale. Esempio: `trim(box, normal: [0, 0, 1])` tiene la metà inferiore.
- `project(s, plane: Frame)`: ombra del solido come `Shape2` (default piano mondo).
- `slice(s, z: quota)` oppure `slice(s, plane: Frame)`: sezione di un solido come `Shape2`; il secondo argomento può essere posizionale (quota o frame). Senza `z` né `plane` → `E4010`.

**Frame:** `frame(origin, x, z)`: tutti opzionali (default origine, `[1,0,0]`, `[0,0,1]`; un valore non vettoriale è sostituito in silenzio dal default); `shift(f, by: Vec3)`.
- `anchor(s, nome)`: `s` e `nome` possono essere posizionali o con nome. `nome` usa gli stessi token di `align` (`top`, `left-front`, …): con **un solo** asse diverso da `center` dà una faccia (frame orientato), con due o tre assi un punto (spigolo o vertice). Le ancore personalizzate hanno la precedenza su quelle del bounding box; un token sconosciuto dà errore.
- `with_anchor(s, name, at: Frame)`: errore se l'ancora esiste già.
- `to_frame(s, at: Frame)`: porta `s` nel frame.
- `attach(child, to: Frame, from: Frame|"nome", offset)`: `from` è un frame oppure il nome di un'ancora (default `"bottom"`).

**Fori e parti** (nomi dei parametri confermati dal codice o dagli esempi):
- `hole(d, depth, fit:, comp:)`: `d` è una `Length` o una `Dim` (si usa il valore obiettivo); `comp` default `true`
- `slot(w:, l:, depth:, fit:, comp:)`: foro oblungo lungo X, `l ≥ w`, `w` può essere una `Dim`; `comp` opzionale (default `true`)
- `pocket(size: …, depth:)` oppure `pocket(profilo2d, depth:)`: tasca centrata in XY, nessuna compensazione foro; `size` può essere `Vec2`, `Vec3`, `Length` (tasca quadrata) o un profilo
- `counterbore(d, depth, head_d, head_depth, fit:, comp:)`
- `countersink(d, depth, head_d, angle, fit:, comp:)`: `angle` (posizione 3) default 90deg
- **`fit`** (solo col nome; letto da `slot`, `counterbore`, `countersink`, `nut_trap`, `heat_insert_hole`): nome di accoppiamento (come in `fit_gap`) oppure `Length`; default 0; un valore di altro tipo → errore `invalid fit argument`.
- `screw_hole("M3", depth:, clearance: "normal", head: "none"|"counterbore"|"countersink")`: `size` e `depth` posizionali; `clearance` è `"close"|"normal"|"loose"`; `clearance` e `head` si passano **solo col nome**. **Non esiste un parametro `kind`.**
- `nut_trap(size, depth, fit:, comp:)`, `heat_insert_hole(size, depth, fit:, comp:)`: `size` è la vite (`"M3"`); `depth` opzionale (default: altezza dado + 0,4 mm; profondità inserto + 1 mm); `nut_trap` è esagonale con vertici su ±X
- `drill(target, at, d, depth, fit:, comp:)`: `at` è un `Frame` o una lista di `Frame`; `d` è una `Length` o una `Dim`; il foro entra nel solido lungo **−z del frame** (lo z del frame punta fuori dalla faccia, come per `anchor(s, "top")`). `depth` è una lunghezza oppure `"through"`; **se manca, il foro è passante** (diagonale del bounding box + 1 mm). Un'altra stringa → errore. `cut_at(target, cutter, at)`: `cutter` deve essere `void` (altrimenti errore), `at` come sopra; il risultato è un `body` che conserva le ancore di `target`.
- `standoff(h, d, hole_d, hole_depth, fit:)`: `d` è il diametro esterno; `hole_d` (default 0 = nessun foro) e `hole_depth` (default `h`) sono opzionali e, se non numerici, valgono il default
- `rib(length, height, thickness, taper = 0mm)`: nervatura lungo X, base a `z = 0`, centrata in XY; `taper` accorcia ciascuna estremità in cima (`taper ≥ 0` e `< length / 2`)
- `hollow(s, wall:, open: "none"|"top"|"bottom")`: scala rispetto al bounding box, la parete è corretta solo per forme prismatiche
- `grid_pattern(s, nx:, ny:, dx:, dy:, align:)`: default `"corner"`; `align` accetta solo `"corner"` e `"center"` (altro → `FRM-E4013`)
- `linear_pattern(s, count, step)`: `count ≥ 1`, `step` è un `Vec3` obbligatorio; `polar_pattern(s, count, angle)`: `count ≥ 1`, `angle` opzionale (default giro completo)
- `fastener("M3")` → record con `.d`, `.tap_d`, …
- `box_with_lid(inner:, wall: 2.4mm, lid_t: =wall, lip_h: 3mm, screw: "M3", insert: false)` → record con `.base`, `.lid`, `.lid_closed` (`lid` è in posa di stampa, `lid_closed` è capovolto e chiuso sulla base). `inner` (`Vec3`) e `wall` sono posizionali; `lid_t`, `lip_h`, `screw`, `insert` solo col nome. **Gli unici nomi letti sono questi:** `corner_r`, `lip_height` e `fit` (usati in `control_box_kit.forma`) sono ignorati. Condizioni di validità: tutte le misure > 0; `inner.z > lip_h + 3.5mm`; `inner.x` e `inner.y` abbastanza grandi per le quattro torrette (più di `2 × (diametro foro + 3.2mm)`) e per il labbro; altrimenti errore.

**Misure:** `volume area mass center_of_mass min_distance overlap_volume no_overlap contains component_count`. `bbox(s)` ha i campi `.min`, `.max`, `.size`, `.center` (tutti `Vec3`; altro → `FRM-E4040`). Una `Dim` ha i campi `.nominal`, `.plus`, `.minus`, `.lo`, `.hi`, `.target`. Un campo inesistente di un record dà `FRM-E4040`. **Un `Frame` non ha campi accessibili**: `.origin` e simili danno `FRM-E4040`. `Vec2` e `Vec3` hanno `.x`, `.y` (e `.z`), **sempre di tipo `Length`** anche se contengono numeri puri.
**Tolleranze:** `tol(nominale, plus, minus)` (posizioni 1 e 2, default 0) oppure `tol(nominale, pm:)` (simmetrica, solo col nome); valori negativi → errore (che compare come `FRM-E5310`); negli esempi `tol(6mm, plus: 0.05mm)`; `fit_gap(kind)` (lunghezza); `hole_comp()`; `process_capability()`; `in_tol(value, d)` (Bool, `d` deve essere una `Dim`); `target(d)` (valore obiettivo di una `Dim`, come `Length`; un numero qualunque viene restituito come `Length`).

### Sulla sonda `probe_builtins.forma`
La sonda controlla solo l'assenza di `FRM-E9910`, quindi i suoi nomi non provano nulla (per `slot` usa `length:`/`width:` mentre il codice legge `w` e `l`; per `rib` usa `base:`/`thick:` mentre il codice legge `length`, `height`, `thickness`).

### Importazione

`mesh(path, scale: 1, unit: "mm")` importa un solido chiuso da STL (binario o ASCII) o OBJ. `path` e' relativo alla cartella del file `.forma` e non puo' contenere `..` (`FRM-E5320`). `unit` e' `"mm"`, `"um"`, `"cm"`, `"m"` o `"inch"`; `scale` e' un numero > 0. Il formato e' riconosciuto dal contenuto (`FRM-E5321`). La mesh deve essere chiusa e con facce coerenti, altrimenti `FRM-E5322`; le normali capovolte vengono raddrizzate. Troppi triangoli: `FRM-E5323` (`--limit max_triangles=N`).

### Non implementate oggi
`text`, `text2d`, `text_cut` non esistono (fuori scope: nome non definito).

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

Il campo `help` arriva dal catalogo dei codici anche nel JSON (`Diagnostic::new` lo riempie; i call site possono sovrascriverlo). `FRM-E9900` = mesh non chiusa (prova `--kernel manifold`); `FRM-E9901` = mesh chiusa ma con normali verso l'interno (oggi non raggiungibile da codice utente valido). I rilievi DFAM `FRM-P0001`-`P0010` portano un `help` proprio con i valori misurati.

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
| `FRM-E9910` | funzione dichiarata ma non implementata | oggi nessuna |
| `FRM-E2001 expected …` su `assert`/`expect`/`inspect`/`fn` | manca `, "messaggio"` o `-> Tipo` | completare la sintassi (sezione 1) |
| argomento con nome sbagliato | `kind:` invece di `head:` in `screw_hole` | `FRM-E5311` indica il nome sconosciuto e propone quello più vicino |
| nessun errore, ma il valore è quello di default | argomento opzionale con tipo sbagliato | passare il tipo atteso (lunghezza con unità, testo tra virgolette) |