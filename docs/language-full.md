# Sloth: guida completa (2.0)

> Complemento di `language.md`: stessa numerazione (sezioni 4, 5, 6, 7, 8, 9, 11).
> Firme esatte e tipi di tutti i **245 builtin** in `docs/reference.md` (`sloth docs` oppure `sloth builtins --json`).

---

## 4. Istruzioni

| Sloth | Effetto |
| --- | --- |
| `let x = espr;` / `let x: T = espr;` | valore immutabile |
| `assert cond, "msg";` | se falsa: **errore** `SLO-E5201`, la valutazione si ferma |
| `expect cond, "msg";` | se falsa: **avviso** `SLO-W5201`, si prosegue |
| `assume "testo";` | registra l'ipotesi nel report, emette `SLO-I5001` |
| `inspect "etichetta", valore;` | aggiunge etichetta e valore al report |
| `print { campo: valore, … };` | impostazioni di stampa del pezzo |
| `instance nome = espr;` | solo in `assembly`: definisce `nome` e lo include nell'assieme |
| `place espr;` / `place espr, copies: N;` | solo in `plate`: mette il pezzo sul piatto, `N` copie (minimo 1) |

`assume`, `expect`, `assert` sono ammessi anche a primo livello.

```sloth ignore: frammento: usa i pezzi Base e Lid definiti altrove
assembly Closed {
    instance base = Base();
    instance lid = Lid();
    assert no_overlap(base, lid), "il coperchio non deve compenetrare la base";
    inspect "massa base", mass(base);
}

plate Print {
    place Base();
    place Pinion(), copies: 2;
}
```

L'assieme esporta l'unione dei solidi dichiarati con `instance`.

**`print`** (solo direttamente nel corpo di una `part`, altrimenti `SLO-E2040`; al massimo uno per `part`, altrimenti `SLO-E2041`). Campi: `orient` (`auto`, `as-modeled`, oppure un `Vec3` = direzione «su»; altro → `SLO-E4010`/`SLO-E4013`), `supports` (`"allow"`|`"forbid"`), `bodies` (`"single"`|`"multiple"`), `material` (testo), `layer`, `min_wall`, `max_bridge` (lunghezze), `overhang` (angolo), `max_colors` (intero). Un campo sconosciuto è ignorato con avviso `SLO-W5301`.

**`process { … }`** (blocco di file). Campi letti: `material`, `printer`, `quality`, `nozzle`, `layer`, `density`, `hole_comp`, `capability`, `sag`, `plate_gap`, `build_volume` (`Vec3`), `overhang` (angolo), `max_bridge`, `min_wall`, `max_colors` (intero), `supports` (`"forbid"` o altro), `bodies` (`"multiple"` o altro). Un campo sconosciuto → `SLO-W5301`, ignorato.
- `material` (senza maiuscole): `pla`, `petg`, `abs`, `asa`, `tpu`, `generic`; uno sconosciuto → `SLO-W5301` e ripiego su `pla`.
- Stampanti con volume noto: `bambu-a1-mini` 180³; `bambu-a1`, `bambu-p1p`, `bambu-p1s`, `bambu-p2s`, `bambu-x1c`, `bambu-x1e`, `generic-256` 256³; `bambu-h2d`, `bambu-h2c` 300×320×325; `generic-220` 220×220×250 mm. **Una stampante sconosciuta ricade su 256³ con avviso `W5301`.**

**`meta { … }`:** `title`, `intent`, `author`, `version` sono campi testuali salvati nel report.

---

## 5. Espressioni

- Liste `[a, b, c]` (`[x, y, z]` di lunghezze è un `Vec3`), record `{ chiave: valore }`, percorsi `a::b`, indici `v[0]`, campi `v.x`, `m3.tap_d`.
- Chiamate con argomenti posizionali e/o **con nome**. Sintassi a metodo: `post.move([0mm, 0mm, 1mm])` passa `post` come primo argomento.
- **Solidi:** `a + b` unione, `a - b` differenza (`sh.base + posts - vents - gland`). `a + b` richiede lo **stesso ruolo** (body+body o void+void; body+void → `SLO-E4201`, suggerisce `-`); `a - b` accetta qualunque ruolo a destra e il risultato ha il ruolo di `a`. Con `+` le ancore con nome (`with_anchor`) si perdono (`SLO-E5310`, token sconosciuto), mentre i token di `align` (`anchor(u, "top")`) sono ricalcolati dal bbox dell'unione; con `-` si conservano quelle di `a`. Non esistono `*` e `/` tra solidi.
- **`if cond { … } else { … }`** (anche `else if`): la condizione deve essere `Bool` (`SLO-E4010`); senza `else` il valore è `Unit`.
- **`match valore { pat => espr, ... }`**: i pattern sono letterali (`Int`, `Num`, quantità, testo, `Bool`, anche negativi), `_`, un nome che lega il valore, alternative `p1 | p2` (senza nomi) e una guardia `if cond`. I bracci si provano in ordine; il valore è quello del primo che combacia. Un corpo che inizia con `{` è un blocco: per un record scrivi `=> ({ a: 1 })`. Serve un braccio finale `_` (o un nome senza guardia), oppure sia `true` sia `false`, altrimenti `SLO-E4015`. `match` non è più parola riservata.
- **Spread di record** `{ ..base }` e `{ ..base, k: v }`: copia i campi di `base` (che deve essere un record, altrimenti `SLO-E4014`); i campi espliciti vincono e `base` non cambia. Lo spread può stare solo come primo elemento.
- **Lambda** `|x| espr`, `|x: T, y| { ... }`, `|| espr`: catturano le variabili locali; si passano a `map`, `filter`, `fold` o si legano con `let`.
- **`for x in lista { … }`** itera una lista, un intervallo, un percorso (sui suoi punti, in ordine) o un `Vec2`/`Vec3` (altro → `SLO-E4010`), con filtro opzionale `where cond` (un filtro non booleano vale «falso», senza errore). **Il valore del `for` è la lista dei valori del corpo**, uno per iterazione non filtrata; ogni iterazione ha il proprio ambito. Gli elementi di un `for` su un vettore portano la dimensione del vettore. Intervalli `a..b` e `a..=b` (estremi `Int`). Anche un blocco `{ … }` è un'espressione. **Più legami** (RFC A11): `for i, p in L` lega anche la posizione `i` (un `Int`, da 0); `for i in 0..3, j in 0..2 { … }` fa il prodotto, con lista **piatta** (il legame successivo può dipendere dal precedente, `j in 0..i`; il filtro `where` vede tutte le variabili). Su un percorso: `for i, p in resample(rail, 8) { sphere(1).at(by: p) }` posa un oggetto a passi equidistanti senza calcolare nulla a mano.

**Funzioni `fn` dell'utente.** Si chiamano con argomenti posizionali e/o con nome, con le **stesse regole dei builtin**:
- il k-esimo posizionale va al k-esimo parametro, i nominati non contano (`g(x: 1mm, 20mm)` assegna `20mm` al primo parametro libero);
- nome sconosciuto `SLO-E5311` (con «did you mean»), nome duplicato (anche un posizionale su un parametro già passato per nome) `SLO-E5312`, obbligatorio mancante `SLO-E5313`, posizionali in eccesso `SLO-E5315`;
- i default sono valutati nell'ambito del chiamante: non usare parametri precedenti nei default.

```sloth
sloth 1.2;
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
- `*` e `/`: numeri e quantità (la dimensione è il prodotto o il quoziente: `Length * Length` è `Area`, `Length / Length` è `Num`) e **`Vec2`/`Vec3` per scalare o per quantità** (`Vec3<Length> * Length` è `Vec3<Area>`). Divisione o resto per zero → `SLO-E5102`.
- `%`: solo numeri e quantità, **dello stesso tipo** (`SLO-E4001`).
- `==`, `!=`: `Bool`, `Str` e grandezze (tolleranza relativa 1e-9; a runtime la dimensione non conta, ma il type checker dà `SLO-E4001` se i tipi differiscono, `Int`/`Num` esclusi); fra altri tipi (solidi, liste…) il risultato è «falso» senza errore.
- `<`, `<=`, `>`, `>=`: solo grandezze dello stesso tipo. `&&`, `||`: `Bool`, a corto circuito (`SLO-E4010`).
- Unari: `-` su `Int`, `Num`, quantità, `Vec2`, `Vec3`; `!` solo su `Bool` (altro → `SLO-E4010`).
- Operandi incompatibili → `SLO-E4001`; esponente di dimensione fuori intervallo → `SLO-E4003`.
- `Vec + Vec` e `Vec - Vec` con dimensioni diverse danno `SLO-E4001` anche a runtime (un vettore adimensionale come `[0, 0]` cede all'altro); stesso controllo per `+` e `-` fra grandezze.

---

## 6. Dichiarazioni di primo livello

| Sloth | Effetto |
| --- | --- |
| `sloth 1.2;` | versione del linguaggio (obbligatoria, prima riga utile) |
| `use std::modulo::*;` / `use "file.sloth";` | importa i builtin di un modulo / le `fn` e `const` di un file (percorso relativo al file che contiene lo `use`) |
| `meta { title: "...", intent: "...", author: "...", version: "..." };` | metadati testuali, finiscono nel report |
| `process { printer: "bambu-a1", material: "pla", quality: "standard", nozzle: 0.4mm, layer: 0.2mm, ... };` | profilo di stampa globale |
| `param nome: Tipo = default in min..=max step s;` | parametro modificabile con `--set nome=valore`; `in` e `step` sono facoltativi |
| `const nome: Tipo = espr;` | costante di primo livello, anche derivata da `param` |
| `fn nome(a: T, b: T) -> R { ... }` | funzione pura; **la ricorsione non è ammessa** (`E3101`), usare `for` o `map` |
| `part Nome(params) { ... }` | oggetto esportato come `Nome.stl`; l'ultima espressione è il solido |
| `assembly Nome { instance x = ...; }` | assieme di istanze con `assert`/`inspect` |
| `plate Nome { place Parte(), copies: N; }` | piatto di stampa: il packer dispone le copie sul letto |

Campi di `process`: `printer`, `material`, `quality`, `nozzle`, `layer`, `density`, `hole_comp`, `capability`, `sag`, `plate_gap`, `build_volume`, `overhang`, `max_bridge`, `min_wall`, `max_colors`, `supports`, `bodies`. `max_colors: N` attiva la regola DFAM `P0011` (più di `N` colori distinti = troppi cambi filamento/AMS); lo stesso campo vale in `print { max_colors: N }` per una singola parte, e in `sloth.toml` come `[dfam] max_colors = N`. Il valore del sorgente vince su `sloth.toml`.

Campi di `param` utili: il tipo (`Length`, `Angle`, `Int`, `Num`, `Bool`, `Str`) decide quali valori `--set` accetta; un numero nudo è letto come mm o gradi.

---

### Unità implicite in `sloth 2.0;` (in sviluppo)

In un file che inizia con `sloth 2.0;` un numero senza suffisso usato come lunghezza o angolo vale `mm` o `deg`. `unit cm;`, subito dopo la versione, cambia l'unità di lunghezza (accettati `mm` e `cm`, altrimenti `SLO-E2006`). I file 1.x non cambiano.

- Il tipo di `let`, `const` e `param` viene dagli usi nello stesso file: con `let r = 5; sphere(r: r)`, `r` è 5 mm. Senza usi dimensionali resta un numero puro.
- Somme, confronti, `min`, `max`, `clamp` e rami di `if` e `match` condividono la grandezza: in `w * 0.5 + 2`, con `w` lunghezza, `2` è una lunghezza. `*` e `/` non la fissano.
- Lo stesso nome usato come grandezze diverse è un errore (`SLO-E4016`). L'inferenza non attraversa `use`: una `const` di libreria senza usi nel suo file va scritta con il suffisso (`SLO-E4017`).
- `--set nome=3` su un `param` di tipo `Length` o `Angle` vale nell'unità implicita del file.
- `sloth fmt --migrate <file>` porta un file 1.x a 2.0 togliendo i suffissi `mm` e `deg` ricostruibili; se non può, dà `SLO-E2007`.

### Posizione e colore in breve in `sloth 2.0;` (in sviluppo)

Solo nei file `sloth 2.0;`, tre scorciatoie scrivono la stessa geometria con meno token. Le forme 1.x restano valide.

- `.at(x, y, z)` è `.move(by: [x, y, z])`. Gli assi omessi valgono zero: `.at(14)`, `.at(1, 2)`, `.at(z: 5)`. Una lista sola passa così com'è (`.at([1, 2, 3])`); per un vettore già calcolato scrivi `.at(by: p)`. Un solo argomento che non è una lista è sempre l'asse x.
- `.rot(x:, y:, z:)` è `.rotate(by: [x, y, z])` (gli assi omessi valgono zero): `.rot(x: 30).rot(z: 15)` si applica nell'ordine scritto; accetta anche una lista di 3 angoli o `by:`.
- `s.hole(d:, at:, depth?:)` e `s.hole("M3", at:, depth?:, head?:, insert?:)` (riscritto in `hole_at`) sottraggono fori dall'alto (`-Z` dal massimo Z) ai punti `[x, y]` in `at:` (es. `rows { -12 0; 8 0 }`); senza `depth:` il foro è passante e sconfina automaticamente.
- `soft(k) { ... }` rende lisce (raggio `k`) le booleane `+` e `-` su `Field` e `Solid` all'interno del blocco; `hard { ... }` ripristina le booleane nette.
- Conversione implicita `Field -> Solid`: dove è atteso un `Solid` (`part`, `: Solid`, parametri `Solid`, booleane miste `Solid + Field`), un `Field` è estratto automaticamente (il contrario richiede `field_from_solid`; `field_to_solid` resta per opzioni `cell:`/`quality:`).
- Deformazioni senza cerimonia (O6): `twist`, `taper`, `bend`, `shear` e `wave` in `sloth 2.0;` usano il centro del riquadro (`center: "auto"`) e l'intera estensione lungo `axis` (`over:` opzionale) quando omessi: es. `box(6, 6, 20).twist(90)`.
- `sym x { ... }` (o `y`, `z`) in `sloth 2.0;` unisce il blocco al proprio specchio rispetto al piano `x = 0` (riscritto in `symmetric(..., axis: "x")`).
- Selettori semantici (O2) e `.shell` (O4) in `sloth 2.0;`: `s.fillet(1, edges: vertical)` (`vertical`/`convex`/`concave`), `s.chamfer(.5, faces: top)` (`top`/`bottom`/`left`/`right`/`front`/`back`) e `s.shell(2, open: top)` (riscritto in `.hollow(2, open: "top")`).
- Relazione `.on(...)` (O3) in `sloth 2.0;`: `b.on(a.top)` (anche `bottom`, `left`, `right`, `front`, `back`, `center`, o `b.on(a)`) si riscrive in `b.place_on(a, to: "top")`.
- `box(x, y, z)` in `sloth 2.0;` equivale a `box([x, y, z])`; `.taper([1, s])` e `.twist([0, a])` accettano la forma a rampa `[start, end]`.
- Gradiente `.color([c1, c2], along: z)` (riscritto in `gradient`) e incisione/rilievo su faccia `.engrave("A1", on: top, depth: .8)` / `.emboss(shape2, on: front)` in `sloth 2.0;`.
- Raccordo a raggio variabile `s.fillet([.5, 2], along: z)` in `sloth 2.0;` (riscritto in `variable_fillet`; `from`/`to` impliciti dal riquadro).
- `.color(c)` è `.paint(color: c)` e vale anche al posto di `material`.
- `#8a6242` e `#8a6242cc` sono colori letterali, come `hex("#8a6242")`. Servono 6 o 8 cifre.
- Esempio: `sphere(r: 2.8).at(14, -2.5, 16.5).color(#8a6242)`.
- `sloth fmt` conserva le forme brevi; `sloth fmt --migrate` le usa dove il programma resta lo stesso.

### Tabelle compatte in `sloth 2.0;` (in sviluppo)

`rows { ... }` scrive una lista di liste di numeri senza parentesi né virgole: `hull(rows { 4.68 -32.82 41; 1.2 0 3; 0 0 0; 9 0 0 })` è `hull([[4.68, -32.82, 41], [1.2, 0, 3], [0, 0, 0], [9, 0, 0]])`, con meno della metà dei token per punto.

- Le righe finiscono con `;` (l'ultimo è facoltativo) e hanno tutte lo stesso numero di valori, altrimenti `SLO-E2012` con la riga e i valori attesi.
- Le celle sono numeri, anche negativi o con unità (`-2`, `1cm`): niente nomi né operatori, perché `4 -3` sono due celle. Per un valore calcolato usa la lista `[...]`.
- Le unità implicite valgono nelle celle come in una lista. `rows` resta un nome valido per variabili e parametri.
- In un file 1.x è `SLO-E2013`. `sloth fmt --migrate` converte le liste letterali di numeri.

## 6b. Campi (Field, SDF)

Un `Field` è una funzione di distanza con segno: la superficie è dove vale 0, l'interno è negativo. Si costruisce, si combina e si trasforma come un solido, poi si estrae con `field_to_solid`.

| Gruppo | Builtin |
| --- | --- |
| Primitive | `field_sphere(r:)` (o `d:`), `field_box(size:, round:)`, `field_cylinder`, `field_torus(major:, minor:, axis:)`, `field_capsule(a:, b:, r:)`, `field_cone(a:, b:, r1:, r2:)`, `field_ellipsoid(radii:)`, `field_plane`, `field_tube`, `field_skeleton`, `metaball`, `skin_path` |
| Rumore | `field_noise(scale:, amp:, bias:, seed:)`, `field_worley(scale:, r:, seed:)`: **illimitati**, vanno intersecati o sottratti con un campo limitato |
| Booleane e tagli | `union`, `intersection`, `-`, `clip` / `cut_plane(target, normal:, offset:, keep:)`, e le versioni morbide `smooth_union(a, b, k:)`, `smooth_intersection`, `smooth_difference`; `blend(a, b, r:)` per due solidi |
| Trasformazioni | `move`, `rotate`, `scale`, `mirror`, `symmetric(f, axis:, offset:)`, e le deformazioni `twist`, `taper`, `bend`, `shear`, `wave`, `curve_deform`, `ffd`, `warp`, `pose` |
| Scultura | `inflate(f, mask:, amount:, falloff:)`, `crease(f, mask:, depth:, width:)` (`pinch` è un alias), `displace(s, amp:, scale:, seed:)`, `lattice(s, kind:, period:, thickness:)` |
| Conversione | `field_from_solid(s)`, `field_to_solid(f, quality: "draft"\|"normal"\|"fine", detail:, adaptive_curvature:)` oppure `cell: 0.5mm` (mai `quality` e `cell` insieme) |

Regole da ricordare:
- `quality` e `cell` fissano la griglia di estrazione: la superficie è accurata a circa una cella; sotto la cella i dettagli spariscono (`W`/`E5330` se la griglia supera `max_cells`).
- Molte operazioni sono polimorfe: accettano `Solid` o `Field` e restituiscono lo stesso tipo (un `Solid` viene riestratto con `quality`/`cell`).
- `smooth_*` ha raggio di raccordo `k`; con `k` troppo grande i pezzi si fondono in una massa.
- `field_cone(a, b, r1, r2)` richiede `a != b` e `|a-b| > |r1-r2|` (altrimenti `E5332`).
- Un campo ha la stessa orientazione di un solido: davanti `-y`, alto `+z` per convenzione dei personaggi di esempio.

```sloth
part Blob() {
    let a = field_sphere(r: 8mm);
    let b = field_sphere(r: 6mm).move(by: [8mm, 0mm, 0mm]);
    field_to_solid(smooth_union(a, b, k: 3mm), quality: "normal")
}
```

### Deformazioni: `twist`, `taper`, `bend`, `shear`, `wave`

Tutte accettano `Solid` o `Field`, con asse (`axis:`) e centro (`center:`) opzionali.

- `twist(s, angle:, over:, axis:, center:)`: ruota ogni sezione di `angle` per ogni `over` di lunghezza lungo `axis`.
- `taper(s, scale_end:, over:, axis:, center:)`: scala le sezioni linearmente lungo l'asse (`scale_end` < 1 restringe in cima).
- `bend(s, angle:, over:, axis:, toward:, center:)`: piega l'asse su un arco di `angle` su lunghezza `over` verso `toward`.
- `shear(s, angle:, axis:, along:, center:)`: taglio lungo `along` proporzionale alla quota di `axis`.
- `wave(s, amp:, period:, axis:, along:, center:)`: ondulazione sinusoidale della superficie.

I parametri esatti e le unità sono nel registro (`sloth docs --topic ops`); una quantità senza unità è un errore `E4012`.

### FFD, `warp` e posa a scheletro (M-32)

Tre deformazioni generali, valide per `Solid` e `Field` (un solido viene riestratto con `quality:`/`cell:`).

- `ffd(s, grid:, bounds:)`: `grid` è una lista annidata `[x][y][z]` di `Vec3` (spostamento di ogni punto di controllo, 2..32 punti per asse, x più lento, z più veloce); `bounds` è un `BBox` o `[min, max]` (default: il bbox di `s`). Interpolazione trilineare, costante fuori dal box; spostamenti tutti nulli = identità.
- `warp(s, f, grid:, bounds:)`: `f` è una lambda `|p| -> Vec3` che riceve il punto (mm) e restituisce lo **spostamento** (lunghezze). Viene campionata su un reticolo (`grid` intero, o `[nx, ny, nz]`, default 5 per asse) e interpolata: il risultato è deterministico ma dettagliato solo quanto il reticolo.
- `armature(bones)` + `pose(s, arm, pose, falloff:)`: `bones` è una lista di record `{a: Vec3, b: Vec3, name?: Str}` oppure una catena di almeno due punti; al massimo 256 ossa, nomi unici. `pose` è una lista con una trasformazione per osso oppure un record `nome -> trasformazione` (le ossa non nominate restano a riposo). Una trasformazione è `{rotate?: Vec3 di angoli, move?: Vec3, pivot?: Vec3}`: rotazione `Rz*Ry*Rx` attorno a `pivot` (default: l'inizio dell'osso), poi traslazione. Ogni punto segue le ossa vicine con peso funzione della **sola distanza** dal segmento; `falloff` è il raggio di influenza (default: lunghezza media delle ossa).

```sloth
part Arm() {
    let arm = armature([
        {a: [0mm, 0mm, 0mm], b: [0mm, 0mm, 20mm], name: "upper"},
        {a: [0mm, 0mm, 20mm], b: [0mm, 0mm, 40mm], name: "lower"},
    ]);
    pose(cylinder(h: 40mm, d: 8mm), arm, {lower: {rotate: [0deg, 60deg, 0deg]}}, falloff: 8mm, cell: 0.8mm)
}
```

Errori: `E4010` tipo errato, `E4012` numero senza unità, `E5311` campo sconosciuto, `E5312` nome d'osso duplicato, `E5313` argomento mancante, `E5332` valore non valido (griglia fuori da 2..32, `falloff <= 0`, lista di pose di lunghezza errata, osso inesistente).

---

## 6c. Colore

Il colore è un attributo della superficie: non cambia la geometria né lo STL. Si esporta con `--export 3mf|obj|ply|glb`; con il solo STL esce `W5344`.

- Costruttori: `rgb(r, g, b, a?)` (0-255), `hex("#RRGGBB")` / `hex("#RRGGBBAA")`, `oklch(l:, c:, h:)`, `mix(a, b, t, space: "srgb"|"oklab")`, `palette([...])`.
- `paint(s, color:)` e `material(s, color:, name:)` colorano un `Solid` o un `Field`; l'ultimo `paint` vince. Su un campo, ogni triangolo prende il colore della foglia dominante.
- Procedurali: `gradient(s, from:, to:, axis:)`, `paint_noise`, `paint_worley` (con `scale` e `seed`), `paint_by_normal(s, dir:, angle:)`, `paint_curvature(s, convex:, threshold:)`, `paint_cavity(s, threshold:)`.
- Regionali: `paint_where(f, region:, color:)` colora dove il campo `region <= 0` (occhi, bocca, guance); `paint_decal(s, shape:, frame:, depth:, color:)` proietta un `Shape2` lungo un `Frame`.
- Il report elenca i colori (`PartReport.colors`); la regola `P0011` limita il numero di colori distinti (vedi `max_colors`).

---

## 6d. Frame, ancore e assemblaggi

- `anchor(s, "top")` restituisce un `Frame` per una faccia o un punto nominato; `with_anchor(s, "nome", frame)` ne aggiunge uno.
- `attach(child, to: Frame, from:, offset:, spin:)` posiziona un figlio su un frame del genitore (`from` default `"bottom"`); `mate_coaxial(s, from, to, offset:)` allinea gli assi, `mate_coplanar(s, from, to, gap:, flip:)` appoggia due facce (affacciate di default).
- Verifiche: `no_overlap(a, b)`, `overlap_volume(a, b)`, `min_distance(a, b)`, `distance_between(a, b)`, `intersects(a, b)`, `contains(outer, inner)`, `check_interferences([..], tolerance:)` (restituisce record `{a, b, volume}`).
- In un `assembly`, `instance x = espr;` include `x` nell'assieme; `assert`/`inspect` documentano i vincoli. Un `plate` serve per la stampa, un `assembly` per il controllo.
- Con più regioni (colori o nomi) il kernel Manifold propaga le regioni attraverso le booleane.

```sloth
part Plug() {
    let base = box([30mm, 30mm, 6mm]);
    let peg = cylinder(h: 10mm, d: 8mm);
    base + mate_coaxial(peg, anchor(peg, "bottom"), anchor(base, "top"), offset: 0mm)
}
```

---

## 6e. Percorso di una build e export

`sloth build` produce `Nome.stl` per ogni `part`, `report.json` e, con `--export`, `3mf` (colore per triangolo, un solo file per piatto con un oggetto per copia e le posizioni del packer), `obj`/`mtl`, `ply`, `glb` (glTF binario con un materiale per colore) e `png` (anteprima 2x2). `sloth preview` rende solo le anteprime con viste (`--view`), sezione (`--cutaway z=5mm`), `--zoom`, `--size` e `--turntable N`.

---

## 7. Funzioni di libreria

### Come si legge un argomento (valido per ogni builtin)

1. **Verifica anticipata.** Ogni chiamata è confrontata con la firma del registro **prima di essere eseguita**; gli errori hanno la precedenza su quelli del builtin:
   - nome sconosciuto → `SLO-E5311` (con «did you mean»);
   - nome duplicato, anche un posizionale su un parametro già passato per nome → `SLO-E5312`;
   - argomento obbligatorio mancante, oppure vincolo «uno fra» senza nessun argomento (`d` oppure `r`: nessuno dei due) → `SLO-E5313`; con più di uno (entrambi) → `SLO-E5314`;
   - posizionali in eccesso → `SLO-E5315`.

   Il controllo riguarda nomi, numero e **tipo** degli argomenti (`SLO-E4010`); per `Length` e `Angle` si controlla anche la dimensione (`SLO-E4010`; numero nudo diverso da zero `SLO-E4012`). Si disattiva, solo per diagnosi, con `SLOTH_BIND_ENFORCE=0`.
2. **Un argomento di tipo sbagliato è un errore** `SLO-E4010` (`lip_h: "4"`, `align: 5`, `segments: 2.5mm`). I parametri dichiarati `Any` (per esempio `fit`, `depth` di `drill`) accettano più tipi e li controlla il builtin.
3. **Posizionali:** si contano in ordine fra i soli posizionali, ignorando i nominati: `box(align: "center", [1mm, 2mm, 3mm])` assegna il vettore a `size`. In caso di dubbio usare i nomi.
4. **Errori durante l'esecuzione** (valori fuori intervallo, ecc.): stringhe libere. Se il testo inizia con un codice (`E4010`, `E4013`, `E4030`, `E5110`, `E5310`) quello è il codice; senza codice: `SLO-E5313` se inizia con «missing», `SLO-E5314` per argomento non numerico o non valido, altrimenti `SLO-E5310`. **Leggere sempre il messaggio.**

> **Nota sul registro:** il linguaggio espone **245 builtin** verificati. Per le firme complete e sempre aggiornate, consultare `docs/reference.md`, `sloth docs [--topic core|shapes|ops|features|geom2|pattern|measure|spatial|tolerance|fasteners|enclosure]` oppure `sloth builtins --json`.

**Moduli.** Quasi tutto è nel prelude e non richiede `use`. Servono: `use std::fasteners::*;` per `fastener`, `screw_hole`, `nut_trap`, `heat_insert_hole`; `use std::enclosure::*;` per `box_with_lid`. Senza l'import: `SLO-E3002` «undefined function» su un nome che esiste.

**Import di file (`use "file.sloth";`).** Un file può includerne altri con `use "percorso.sloth";` a primo livello; il percorso è relativo al file che contiene lo `use`. Il file importato viene incluso così com'è nella posizione dello `use`: tutte le sue `fn` e `const` diventano visibili. Regole: una libreria contiene solo `fn`, `const`, `use` e al massimo il pragma `sloth X.Y;` (altro: `SLO-E3412`); ogni file è incluso una sola volta, anche se importato da più file; i cicli danno `SLO-E3411`; un file mancante o illeggibile `SLO-E3410`; le forme `as`, lista di nomi e `::*` non sono supportate sui file (`SLO-E3413`). Un errore dentro una libreria è riportato con il nome e la riga della libreria.

### Matematica, liste, vettori

- **Matematica:** `abs`, `sign`, `min`, `max`, `clamp`, `sqrt`, `pow`, `sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `atan2`, `floor`, `ceil`, `round`, `round_to`, `lerp`, costanti `PI`, `TAU`. Avvertenze: `floor`, `ceil`, `round` perdono l'unità (`floor(2.5mm)` dà `2`); `min`/`max` non controllano che `a` e `b` abbiano la stessa dimensione; `pow(x, n)` richiede `n` intero; `sin`/`cos`/`tan` leggono un numero grezzo.
- **Liste e trasformazioni funzionali:** `range(stop)` / `range(start, stop, step)` (`start = 0` e `step = 1` di default solo senza unità; con unità `step` è obbligatorio, `E5120`), `linspace`, `len`, `sum`, `reverse`, `slice(l, from, to)` (indici fuori intervallo → `E5110`), `map(l, f)`, `filter(l, f)`, `fold(l, init, f)`, `enumerate(l)`, `flatten(l)`, `concat(a, b)`, `sort(l, desc:)`, `zip(a, b)`. **Altro:** `str`, `rand(seed, index)` (deterministico, in `[0, 1)`).
- **Vettori e coordinate:** `vec2`, `vec3`, `polar(r, angle)`, `cylindrical(r, angle, z)`, `dot`, `cross`, `norm`, `normalize`, `distance`, `angle_between`. `dot` dà il prodotto delle dimensioni (due `Vec3<Length>` → `Area`), `norm` e `distance` la dimensione del vettore (`Length`), `normalize` è adimensionale. `vec2`/`vec3` con soli numeri puri danno vettori adimensionali. `cross` dà sempre `Vec3<Length>`, qualunque sia l'ingresso.
- **Campi:** `Vec2`/`Vec3` hanno `.x`, `.y` (e `.z`) con la dimensione del vettore.

### Solidi

`box(size, align:)` con `size` = `Vec3` o `Length` (cubo) · `cylinder(h, d)` con `d` o `r` (`d2`/`r2` solo col nome per il cono; `r2 = 0` dà un cono; `h > 0`, `r > 0`) · `sphere(d)` o `sphere(r:)` · `torus(major_r, minor_r)` con `0 < minor_r < major_r` · `capsule(h, d)` con `h ≥ 2r` · `polyhedron(vertici, triangoli)` (≥ 4 vertici e ≥ 4 facce; facce con più di 3 indici triangolate a ventaglio; normali invertite raddrizzate) · `rounded_box(size, r, align, segments:)` · `chamfer_box(size, c:)`.

**Diametro posizionale, raggio solo col nome.** `d` e `r` insieme → `SLO-E5314`; nessuno dei due → `SLO-E5313`. `cylinder`, `sphere`, `capsule`, `ellipse` accettano `segments:` (solo col nome; di norma decide la tolleranza `sag`; minimo 3 per `cylinder`, 6 per `sphere` e `rounded_box`, 4 per `ellipse`). Dimensioni ≤ 0 → errore.

**`align`.** Token separati da `-`: `center`; asse X `left`|`right`; asse Y `front`|`back`; asse Z `bottom`|`top`. Token ripetuto sullo stesso asse o sconosciuto → errore. Default per i solidi **`"bottom"`** (base a z = 0, centrato in XY). Posizionale in `box` (posizione 1) e `torus` (posizione 2); negli altri solo col nome.

### Profili 2D, testo, SVG e conversione in 3D

- `rect([w, h], align: "center", r:)`: `align` posizionale (posizione 1); per i profili 2D l'asse Y accetta anche `front`/`bottom` e `back`/`top` (`"left-front"` è valido).
- `circle(d:)` o `circle(r:)`.
- `ellipse([a, b])`: **dimensioni totali** (diametri). `ellipse(rx, ry)`: **raggi**. Raggi ≤ 0 → `E5310`.
- `ngon(n, d:)` o `ngon(n, r:)`: `n ≥ 3`, primo vertice sull'asse +X; posizionalmente il secondo argomento è il diametro. Con `circumscribed: true` il raggio indicato è quello del cerchio **inscritto** (default `false`: raggio dei vertici).
- `polygon(punti, holes)`: `holes` è `List<List<Vec2<Length>>>`.
- `slot2d(length, width, align: "center")`: il lato maggiore decide l'orientamento (`length ≥ width` → lungo X); uguali → cerchio.
- `text2d(text, size:, stroke:, spacing:, align:)`: renderizza testo con font vettoriale deterministico in un `Shape2` pronto per `extrude`, `emboss` o `engrave`.
- `svg_path(d, scale:, flip_y:, segments:)`: analizza una stringa SVG path (`M/L/H/V/C/S/Q/Z`, assoluti e relativi) in un `Path2`.
- **Modifiche e pattern 2D:** `round2(profilo, r)` e `fillet2d(shape, r, segments:)` (raccordi sugli angoli); `chamfer2d(shape, c)` (smussi sugli angoli); `minkowski2d(a, b)` (somma di Minkowski 2D); `hatch(shape, spacing:, angle:, width:, cross:)` (tratteggio lineare o incrociato ritagliato sul profilo); `voronoi2d(bounds, points:, count:, seed:, wall:, cells:)` (rete di Voronoi ritagliata su `bounds`).
- `offset(profilo, delta, join: "miter"|"bevel"|"round")`: **2D** (`Shape2`); su un `Solid` equivale a `grow` (delta > 0) o `shrink` (delta < 0), con `quality`/`cell` e senza `join` (`E5314`); su un `Path2` equivale a `offset_path`.
- **Da 2D a 3D:**
  - `extrude(profilo, h:, twist:, scale:)`: `h > 0`; `twist` (angolo) e `scale` (`Num` o `Vec2` > 0, faccia superiore) solo col nome.
  - `revolve(sloth, angle:, segments:)`: rivoluzione attorno a Z (`angle` non numerico vale `360deg` senza errore).
  - **Profili con parti che si toccano in un punto** (per esempio `a + b` con due quadrati a contatto d'angolo): `extrude` estrude ogni parte e unisce i solidi. `revolve` e `sweep` ingrandiscono ogni parte di 0,005 mm (deviazione dal modello nominale, molto sotto `sag`) e uniscono i solidi; `loft` ingrandisce di 0,005 mm l'intero profilo di ogni sezione. Senza il margine il contatto darebbe uno spigolo non-manifold (`E9902`).
  - `patch(source, thickness:, u_steps:, v_steps:)`: costruisce un solido chiuso ispessito da 4 curve `Path3` di bordo (superficie di Coons) oppure da una griglia 2D di punti di controllo 3D (superficie di Bézier).
  - `thread(d:, pitch:, length:, depth:, internal:, lead_in:, segments:)`: genera una filettatura elicoidale trapezoidale ISO parametrica (vite esterna o utensile interno con `internal: true`).

### Operazioni, spigoli, facce, superfici e mesh

- **Booleane e inviluppo:** `union(lista)`, `intersection(lista)`, `hull(lista)` (lista non vuota di solidi, di `Shape2` o di punti `Vec3<Length>`; per i solidi il risultato non conserva ancore né `print`). `hull([[x, y, z], ...])` costruisce direttamente il solido convesso di una nuvola di punti (almeno 4, non complanari): i punti interni o sulle facce vengono scartati, quindi per una forma sfaccettata bastano i vertici, senza cubetti o sferette-nodo (che gonfiano il solido). Non esiste `xor`: in 3D usare `extrude(a - b, h: h) + extrude(b - a, h: h)`. `cutter(s)` rende `s` un utensile `void`.
- **Trasformazioni:** `move(s, by:)`, `rotate(s, by:, pivot:, center:)` (`Rz·Ry·Rx`), `rotate_about(s, angle, axis, pivot:)`, `scale(s, by:, pivot:, center:)`, `mirror(s, normal, offset:)`, `symmetric(s, axis:, offset:)`.
- **Selettori di spigoli e facce:**
  - `edges(s, angle:, dir:, kind:, r:, above:, below:, pos_axis:, within_min:, within_max:)`: seleziona gli spigoli vivi (`angle` minimo tra normali) come `Field` di capsule di raggio `r`; filtrabile per direzione (`"any"|"x"|"y"|"z"`), tipo (`"any"|"convex"|"concave"`) e bounding box (`within_min`/`within_max`).
  - `faces(s, dir:, angle:, r:)`: seleziona le facce la cui normale è entro `angle` da `dir` (`"x"|"y"|"z"|"-x"|"-y"|"-z"`) come `Field`.
- **Raccordi, smussi e sformo:**
  - `fillet(s, r:, kind: "convex"|"concave"|"both", edges:, faces:, quality:|cell:)`: raccorda gli spigoli di un solido (o solo quelli selezionati da `edges:`/`faces:`).
  - `variable_fillet(s, r_start:, r_end:, from:, to:, axis:, edges:, quality:|cell:)`: raccordo a raggio variabile linearmente tra `from` e `to`.
  - `chamfer(s, c:, edges:, faces:, quality:|cell:)`: smusso piatto sugli spigoli vivi.
  - `draft(s, angle:, axis:, pivot:, quality:|cell:)`: applica angolo di sformo alle pareti lungo `axis` (`abs(angle) < 79deg`).
- **Incisioni, rilievi e heightmap:**
  - `emboss(target, shape, frame:, depth:, quality:|cell:)` e `engrave(target, shape, frame:, depth:, quality:|cell:)`: proiettano un `Shape2` lungo `frame` su un `Solid` o `Field` alzando un rilievo o scavando un'incisione.
  - `panel_cut(target, path, width:, depth:, bevel:, quality:|cell:)` (alias `groove_along`): scava una scanalatura smussata lungo un `Path3`.
  - `heightmap(source, width:, height:, depth:, base:, invert:)`: costruisce una piastra solida chiusa da un file PNG/PGM o da una matrice numerica 2D (`0..1`).
  - `stamp(target, source, frame:, width:, height:, depth:, tiling:, invert:, quality:|cell:)`: proietta una heightmap su un `Solid` o `Field`.
- **Tagli, sezioni e proiezioni:**
  - `trim(s, plane, keep: "above"|"below")` oppure `trim(s, normal: Vec3, offset:)`: taglia un solido con un piano.
  - `split(s, offset:, axis:, side: "above"|"below", anchors:)`: conserva una metà del solido tagliata dal piano `axis = offset`.
  - `section(s, offset:, axis:)` / `slice(s, z:|plane:)`: sezione trasversale di un solido come `Shape2`.
  - `project(s, plane: Frame)`: ombra del solido su un piano come `Shape2`.
- **Operazioni su mesh e riparazione:**
  - `refine(s, max_edge:)`: suddivide i triangoli con lati più lunghi di `max_edge` (prepara alle deformazioni).
  - `smooth(s, iterations:, lambda:, method: "taubin"|"laplace", preserve_edges:, angle:)`: leviga la mesh senza restringerla (`taubin`).
  - `simplify(s, tolerance:)`: riduce i triangoli fondendo i vertici entro celle di lato `tolerance`.
  - `remesh(s, quality:|cell:)`: ricostruisce la superficie su griglia SDF uniforme.
  - `repair_mesh(s)`, `fill_hole(s)` (alias `cap(s)`): salda vertici duplicati, chiude bordi aperti e corregge le normali.
  - `bridge(s, face_a, face_b, r:, steps:, segments:)`: collega due selezioni di facce o punti 3D con un tubo continuo.
  - `wrap(s, offset:, quality:|cell:)`: termoretrae (shrinkwrap SDF chiuso) attorno a un solido.
  - `minkowski(a, b, quality:|cell:)`: somma di Minkowski 3D tra due solidi.
  - `separate_components(s)`: divide un solido nella `List<Solid>` delle sue componenti disconnesse.

### Frame e ancore

- `frame(origin, x, z)`: tutti opzionali (default origine, `[1,0,0]`, `[0,0,1]`); un valore non vettoriale è sostituito in silenzio dal default. `shift(f, by: Vec3)`.
- `anchor(s, nome)`: `nome` usa i token di `align`; con **un solo** asse diverso da `center` dà una faccia (frame orientato), con due o tre assi un punto. Le ancore personalizzate hanno la precedenza; token sconosciuto → errore.
- `with_anchor(s, name, at: Frame)` (errore se l'ancora esiste); `anchors(s)` (lista ordinata dei nomi delle ancore personalizzate); `has_anchor(s, name)` (`Bool`, true per ancore personalizzate o token di `align` validi); `to_frame(s, at: Frame)`; `attach(child, to: Frame, from: Frame|"nome", offset:, spin:)` (`from` default `"bottom"`); `place_on(child, target, from:, to:, offset:, spin:)` (collega direttamente due solidi o campi tramite le rispettive ancore, default `from: "bottom"`, `to: "top"`); `ground(s, z: 0mm)` (appoggia il minimo Z del bounding box a `z`); `rotate_to(s, from, to, about: [0mm, 0mm, 0mm])` (rotazione minima che allinea la direzione `from` a `to`); `look_at(s, target, forward: [0, 1, 0], up: [0, 0, 1])` (orienta attorno al centro del bbox verso `target`).

### Fori, gusci e pattern

- `hole(d, depth, fit:, comp:)`: `d` è `Length` o `Dim` (si usa il valore obiettivo); `comp` default `true`.
- `slot(w:, l:, depth:, fit:, comp:)`: oblungo lungo X, `l ≥ w`.
- `pocket(size: …, depth:)` o `pocket(profilo2d, depth:)`: centrata in XY, senza compensazione; `size` è `Vec2`, `Vec3`, `Length` (quadrata) o un profilo.
- `counterbore(d, depth, head_d, head_depth, fit:, comp:)`; `countersink(d, depth, head_d, angle, fit:, comp:)` (`angle` posizione 3, default `90deg`).
- **`fit`** (solo col nome; letto da `slot`, `counterbore`, `countersink`, `nut_trap`, `heat_insert_hole`): nome di accoppiamento (come in `fit_gap`) o `Length`; default 0; altro → errore `invalid fit argument`.
- `screw_hole("M3", depth:, clearance: "normal", head: "none"|"counterbore"|"countersink")`: `size` e `depth` posizionali; `clearance` (`"close"|"normal"|"loose"`) e `head` solo col nome. **Non esiste `kind`.**
- `nut_trap(size, depth, fit:, comp:)`, `heat_insert_hole(size, depth, fit:, comp:)`: `size` è la vite (`"M3"`); `depth` opzionale (dado + 0,4 mm; inserto + 1 mm); `nut_trap` esagonale con vertici su ±X.
- `drill(target, at, d, depth, fit:, comp:)`: `at` è un `Frame` o una lista; il foro entra lungo **−z del frame** (lo z punta fuori dalla faccia, come `anchor(s, "top")`). `depth` è una lunghezza o `"through"`; **senza `depth` il foro è passante** (diagonale del bbox + 1 mm) senza avviso. `cut_at(target, cutter, at)`: `cutter` deve essere `void`; il risultato è un `body` che conserva le ancore di `target`.
- `standoff(h, d, hole_d, hole_depth, fit:)`: `d` è il diametro esterno; `hole_d` (default 0 = nessun foro) e `hole_depth` (default `h`) se non numerici valgono il default.
- `rib(length, height, thickness, taper = 0mm)`: nervatura lungo X, base a z = 0, centrata in XY; `0 ≤ taper < length / 2`.
- `hollow(s, wall:, open: "none"|"top"|"bottom", method: "bbox"|"offset", quality:|cell:)`: il metodo predefinito (`"bbox"`) scala rispetto al bounding box (parete uniforme solo per forme prismatiche); `method: "offset"` usa una parete uniforme su qualunque sloth (non supporta `open:`).
- `thicken(s, t:, side: "outer"|"inner"|"both", quality:|cell:)`: **solo la fascia** di spessore `t` lungo la superficie (default `"outer"`: lo strato aggiunto fuori; `"inner"`: il guscio interno; `"both"`: fascia centrata sulla superficie). `quality` oppure `cell`, mai entrambi; `side` sconosciuto → `E4013`, `t <= 0` → `E5332`.
- **Pattern:**
  - `linear_pattern(s, count, step)` (`count ≥ 1`, `step` `Vec3` obbligatorio);
  - `grid_pattern(s, nx:, ny:, dx:, dy:, align: "corner"|"center")`;
  - `hex_pattern(target, nx:, ny:, spacing:, align:, k:)`: griglia esagonale a nido d'ape;
  - `polar_pattern(s, count, angle:, axis:)` (`angle` default giro completo);
  - `spherical_pattern(target, count, r:, align_normal:, k:)`: distribuzione su sfera di Fibonacci;
  - `path_pattern(f, path, count:, step:, align:, up:, scale_range:, jitter:, seed:, k:)`: copie lungo un percorso;
  - `scatter(f, count, min, max, seed, yaw:, k:)`: copie casuali deterministiche in un box;
  - `scatter_surface(target, count, seed:, align_normal:, min_dist:)` → `List<Frame>` (campionamento Poisson-disk sulla superficie) e `surface_pattern(target, item, count, ...)` (posiziona `item` sui frame campionati);
  - `instances(target, frames, k:)`: posiziona copie di `target` su una lista esplicita di `Frame`.
- `fastener("M3")` → record con `.d`, `.tap_d`, …
- `box_with_lid(inner:, wall: 2.4mm, lid_t: =wall, lip_h: 3mm, screw: "M3", insert: false)` → record `.base`, `.lid` (in posa di stampa), `.lid_closed` (capovolto, chiuso sulla base). `inner` e `wall` posizionali; `lid_t`, `lip_h`, `screw`, `insert` solo col nome. Validità: misure > 0; `inner.z > lip_h + 3.5mm`; `inner.x`, `inner.y` > `2 × (diametro foro + 3.2mm)` e abbastanza grandi per il labbro.

### Misure, analisi spaziale e tolleranze

- **Misure e verifica fisica:** `volume`, `area`, `mass` (volume in cm³ × densità di `process`), `center_of_mass`, `inertia_tensor(s, density:)`, `balance_check(s, support_plane:)`, `min_wall(s)`, `section_area(s, z:)`, `component_count(s)`. `volume` rifiuta i `Shape2`, `area` li accetta.
- **Analisi spaziale e collisioni:** `min_distance(a, b)`, `distance_between(a, b)`, `overlap_volume(a, b)`, `no_overlap(a, b)`, `intersects(a, b)`, `contains(outer, inner)`, `check_interferences(solids, tolerance:)`, `closest_point(target, p)`, `ray_cast(target, origin, dir)`, `project_path(target, path2, frame)`.
- **Campi:** `bbox(s)` → `.min`, `.max`, `.size`, `.center` (`Vec3`; altro → `SLO-E4040`). `Dim` → `.nominal`, `.plus`, `.minus`, `.lo`, `.hi`, `.target`. Un campo inesistente di un record → `SLO-E4040`. **Un `Frame` non ha campi accessibili** (`.origin` → `SLO-E4040`).
- **Tolleranze:** `tol(nominale, plus, minus)` (posizioni 1 e 2, default 0) o `tol(nominale, pm:)` (simmetrica, solo col nome); valori negativi → errore (esce come `SLO-E5310`); `fit_gap(kind)` (`"none"|"press"|"snug"|"slide"|"loose"|"free"`); `hole_comp()`; `process_capability()`; `in_tol(value, d)` (`d` deve essere una `Dim`); `target(d)` (valore obiettivo, come `Length`).

### Percorsi (M-28)

Un percorso è una polilinea campionata (tipo `Path2` o `Path3`). Si trasforma in solido con `sweep` e `pipe` (sezione seguente, con `loft`).

- `path(points, closed:)`: `points` è una lista di `Vec2<Length>` oppure di `Vec3<Length>` (non misti); almeno 2 punti (3 se `closed: true`), niente punti consecutivi coincidenti. Un numero senza unità in un punto è `SLO-E4012` già in `check` (con fix automatico `mm`).
- `spline(points, closed:, segments:)`: Catmull-Rom uniforme che passa per i punti; `segments` = campioni per tratto (default 8, da 1 a 256).
- `arc(r, angle, start:, segments:)`: arco di cerchio in 2D, `r > 0`, `angle` non nullo e al massimo un giro; di norma il numero di segmenti lo decide la tolleranza `sag`.
- `helix(r, pitch, turns, segments:)`: elica in 3D attorno a Z, parte da `[r, 0, 0]`; `segments` = campioni per giro (da 3).
- `offset_path(path, delta, join: "miter"|"bevel"|"round", up:, segments:)`: `Path2` o `Path3`; `delta > 0` sposta a sinistra rispetto alla direzione di percorrenza (su un poligono antiorario chiuso restringe). `join` sceglie `"miter"` (default, spigolo vivo; svolta che torna indietro → `SLO-E5310`), `"bevel"` (smusso) o `"round"` (raccordo con `segments`). Su `Path3`, `up` fissa la normale del piano (rilevata automaticamente se omessa).
- **Manipolazione e campionamento percorsi:** `path_length(path)` (lunghezza totale), `point_at(path, t)` e `tangent_at(path, t)` (punto e tangente unitaria a parametro normalizzato `t` in `[0, 1]`), `resample(path, count)` (ricampiona in `count` punti equidistanti), `trim_path(path, start, end)` (estrae il sotto-percorso tra `start` e `end` in `[0, 1]`), `split_path(path, t)` (divide in due percorsi aperti al parametro `t`).

```sloth
sloth 1.2;

part Spiral {
    let guide = spline([[0mm, 0mm], [10mm, 5mm], [20mm, 0mm]], segments: 12);
    let corner_arc = arc(10mm, 90deg);
    let coil = helix(5mm, 3mm, 2);
    let inner = offset_path(path([[0mm, 0mm], [10mm, 0mm]]), 2mm);
    box([10mm, 10mm, 5mm])
}
```

### Sweep, pipe e loft (M-29)

- `sweep(profile, path, twist:, scale:, guide:)`: porta un profilo `Shape2` lungo un percorso (`Path2` o `Path3`), aperto o chiuso. Il profilo sta nel piano normale alla tangente iniziale: la sua x va sulla proiezione dell'asse X (dell'asse Y se il percorso parte quasi lungo X); un percorso rettilineo lungo +Z equivale a `extrude`. Il frame ruota il minimo indispensabile (nessuna torsione spuria). `twist` (angolo) e `scale` (`Num` o `Vec2`, > 0) valgono alla fine del percorso e crescono linearmente con la lunghezza. Con `guide:` (percorso aperto) il profilo viene scalato per seguire la rotaia.
- `pipe(path, d:, r:, rx:, ry:, segments:, r_end:, rx_end:, ry_end:, quality:, cell:)`: `sweep` di un cerchio o ellisse (`d` o `r` o `rx`/`ry`), con raggio opzionalmente rastremato fino a `r_end` (su percorsi aperti); accetta anche percorsi chiusi.
- `loft(sections, h:, at:, interp:, samples:, steps:, guide:)`: raccorda sezioni `Shape2` (anche spostate nel piano XY) lungo +Z. Le quote si danno con `h` (altezza totale, sezioni equidistanti) **oppure** con `at` (una quota per sezione, strettamente crescenti), mai insieme. Le sezioni possono avere un numero di vertici diverso: il builtin le ricampiona (i vertici originali restano) e allinea i punti di partenza. Con i buchi, ogni sezione deve avere lo stesso numero di buchi (abbinati per area decrescente); più contorni esterni non sono ammessi. `interp`: `"linear"` (default) o `"smooth"` (Catmull-Rom fra le sezioni, `steps` strati per tratto, da 1 a 64, default 8); `samples` = punti per contorno (da 3 a 4096, non meno dei vertici delle sezioni; default automatico). Due sezioni uguali equivalgono a `extrude`.

```sloth
sloth 1.2;

part Vase {
    loft([circle(d: 40mm), circle(d: 24mm), circle(d: 32mm)], h: 60mm, interp: "smooth")
}
```

- Percorso chiuso (`path(..., closed: true)`, `spline(..., closed: true)`): il risultato è un anello senza tappi (toro); il punto finale non va duplicato. `twist` deve essere un multiplo di `360deg` e `scale` deve valere 1, altrimenti `SLO-E5310`. Il frame è corretto in modo che l'ultima sezione combaci con la prima.
- Errori: curva troppo stretta per la dimensione del profilo (il risultato si auto-intersecherebbe) → `SLO-E5310`; un argomento che non è un percorso → `SLO-E4010`.

```sloth
sloth 1.2;

part Handle {
    sweep(circle(d: 6mm), spline([[0mm, 0mm, 0mm], [10mm, 0mm, 10mm], [20mm, 0mm, 10mm], [30mm, 0mm, 0mm]], segments: 16))
}

part Coil {
    pipe(helix(8mm, 6mm, 3), d: 2mm)
}
```

### Importazione

`mesh(path, scale: 1, unit: "mm")` importa un solido chiuso da STL (binario o ASCII) o OBJ (formato riconosciuto dal contenuto, `SLO-E5321`). `path` è relativo alla cartella del file `.sloth`; percorsi assoluti, `..` e symlink che escono → `SLO-E5320`. `unit`: `"mm"|"um"|"cm"|"m"|"inch"`; `scale` numero > 0. La mesh deve essere chiusa e con facce coerenti (`SLO-E5322`); le normali capovolte sono raddrizzate; troppi triangoli → `SLO-E5323` (`--limit max_triangles=N`); file oltre 512 MiB rifiutato. I triangoli degeneri sono scartati senza avviso.

*(Nota: i formati CAD parametrici come STEP/IGES sono fuori scope; il kernel opera su mesh triangolari e campi SDF.)*

---

## 8. Diagnostici

Ogni diagnostico ha un codice stabile `SLO-Exxxx` (`W` avvisi, `I` info). Con `--format json`:

```json
{ "code": "SLO-E1003", "severity": "error", "message": "unterminated string",
  "span": { "file": "bad.sloth", "start": {"line": 2, "col": 9, "offset": 19}, "end": {…} },
  "labels": [], "help": "strings are single-line; close with `\"`",
  "fixes": [ { "description": "append `\"` at end of line", "applicability": "machine",
               "edits": [ { "file": "bad.sloth", "start": {"offset": 24}, "end": {"offset": 24}, "replacement": "\"" } ] } ],
  "data": {}, "stack": [] }
```

Il riepilogo è `{ errors, warnings, infos }`. I `fixes` con `applicability: "machine"` sono sicuri e li applica `sloth check --fix`; quelli `suggestion` richiedono giudizio. Il campo `help` arriva dal catalogo dei codici anche nel JSON.

| Codice | Significato |
| --- | --- |
| `E1003` | stringa non terminata (su più righe) |
| `D0001` | deprecated 1.x name used in `sloth 2.0;`: it still works, write the form shown in the message |
| `E2016` | `repeat` needs exactly one layout |
| `E2001` | errore di sintassi generico: versione mancante o incompatibile, identificatore atteso |
| `E2006` | `unit` fuori posto o diverso da `mm` e `cm` |
| `E2007` | file non migrabile in automatico con `fmt --migrate` |
| `E2008` | colore `#...` non valido (servono `#RRGGBB` o `#RRGGBBAA`) o scritto in un file 1.x |
| `E2009` | `.at` con argomenti non validi (da 1 a 3 valori, oppure `x:`/`y:`/`z:`, una lista o `by:`) |
| `E2012` | tabella `rows { ... }` non valida (righe di larghezza diversa, cella non numerica, tabella vuota) |
| `E2013` | `rows { ... }` in un file 1.x: serve `sloth 2.0;` |
| `E4016` | lo stesso nome usato come grandezze diverse (`sloth 2.0;`) |
| `E4017` | numero senza unità dichiarato in un altro file (`sloth 2.0;`) |
| `E2040` / `E2041` | `print` fuori dal corpo di una `part` / più di uno per `part` |
| `E4001` | operandi o tipi incompatibili |
| `E4003` | esponente di dimensione fuori intervallo |
| `E4010` | tipo non valido per l'operazione o l'argomento |
| `E4014` | `{ ..base }` con una base che non è un record |
| `E4015` | `match` non esaustivo: manca un braccio finale `_` |
| `E4012` | numero senza unità |
| `E4013` | valore enumerato non valido (`join`, `align`, `orient`, …) |
| `E4040` | campo inesistente |
| `E4201` | `+` fra `body` e `void` |
| `E5102` | divisione o resto per zero |
| `E5110` | indici di `slice` su lista fuori intervallo |
| `E5201` / `W5201` | `assert` fallita / `expect` fallita |
| `W5301` | campo di `print`/`process` o materiale sconosciuto |
| `E5310` | errore del builtin senza codice proprio: leggere il messaggio |
| `E5311` · `E5312` · `E5313` · `E5314` · `E5315` | nome sconosciuto · duplicato · mancante (o nessuno di un «uno fra») · valore o combinazione non valida (anche più argomenti di un «uno fra») · posizionali in eccesso |
| `E5320`–`E5323` | `mesh`: percorso, formato, mesh non valida, troppo grande |
| `E9001`–`E9004` | limiti di valutazione superati (`--limit k=v`) |
| `E5330` · `E5332` | campi (SDF): griglia oltre `max_cells` · parametro non valido (raggio, `k`, `cell`, `by`, `wall`, `period`, `thickness`, `amp`, `scale`) |
| `E9901` | la mesh finale ha spigoli aperti (bordi liberi): nessun file esportato; isola la parte con `--only` e controlla facce o spigoli che si toccano soltanto; `--allow-open-mesh` la esporta solo per ispezionarla (codice `SLO-E9901`) |
| `E9902` | spigoli non-manifold (uno spigolo condiviso da più di due facce): nessun file esportato (`SLO-E9902`) |
| `E9903` | auto-intersezioni: triangoli non adiacenti si attraversano; nessun file esportato (`SLO-E9903`) |
| `E9904` | triangoli degeneri (area sotto 1e-9 mm²): nessun file esportato (`SLO-E9904`) |
| `E9905` | orientamento delle facce incoerente o invertito (normali verso l'interno): nessun file esportato (`SLO-E9905`) |
| `E9906` | la parte non ha prodotto geometria: nessun file, nemmeno con `--allow-open-mesh` (`SLO-E9906`) |
| `W9900` | mesh difettosa esportata per `--allow-open-mesh`: controllala prima di stampare; `--lenient` da solo non esporta mai (`SLO-W9900`) |
| `E9910` | builtin dichiarato ma non implementato (oggi nessuno) |
| `P0001`–`P0011` | rilievi DFAM, con `help` proprio e i valori misurati |

### 8.1 Catalogo dei codici

Elenco completo dei codici con la guida (`help`) del catalogo. Il test `m36_diag_docs.rs` fallisce se un codice del catalogo non compare in questa guida.

| Codice | Guida |
| --- | --- |
| `E1001` | carattere non valido nel sorgente |
| `E1002` | letterale numerico non valido |
| `E1004` | unità di misura sconosciuta |
| `E1005` | commento a blocco non terminato |
| `E1006` | sequenza di escape non valida in una stringa |
| `E1007` | carattere di controllo o di fine riga non ammesso |
| `E1008` | identificatore non valido |
| `E2001` | a keyword or reserved word cannot be used as a name: rename it; also check the `sloth 1.2;` header and the `, "msg"` / `-> Type` parts |
| `E2002` | expected `;`: terminate the statement with a semicolon |
| `E2003` | unclosed delimiter: add the matching closing `)`, `]` or `}` |
| `E2004` | reserved keyword used as a name: rename the identifier |
| `E2005` | identifier longer than 64 characters: shorten it |
| `E2006` | `unit` goes right after `sloth 2.0;` and accepts only `mm` or `cm` |
| `E2007` | this file cannot be migrated automatically: keep the unit suffixes and write `sloth 2.0;` by hand |
| `E2008` | invalid color literal: write `#RRGGBB` or `#RRGGBBAA` in a `sloth 2.0;` file |
| `E2009` | `.at` takes 1 to 3 values (`.at(x, y, z)`), `x:`/`y:`/`z:`, a list or `by:` |
| `E2012` | invalid `rows { ... }` table: rows of numbers with the same count, separated by `;` |
| `E2013` | `rows { ... }` needs `sloth 2.0;`: write it first or use a list of lists |
| `E2014` | `.rot` takes `x:`/`y:`/`z:`, a 3-element list, or `by:` |
| `E2015` | `sym <axis> { ... }` requires `sloth 2.0;` and axis `x`, `y` or `z` |
| `E2010` | non-associative operators (e.g. comparisons) cannot be chained: add parentheses |
| `E2011` | wrap a record literal used in an `if`/`for`/`where` condition in parentheses: `({ ... })` |
| `E2020` | value discarded by `;`: bind it with `let` or return it as the last expression without `;` |
| `E2030` | this block must end with a value expression, without `;` |
| `E2031` | `assembly` and `plate` blocks end with statements (`instance`, `place`, `assert`...), not with a value: remove the final expression |
| `E2040` | `print { ... }` is allowed only directly in the body of a `part` |
| `E2041` | at most one `print { ... }` per `part`: merge the fields |
| `E2042` | `instance` is only allowed inside `assembly`; in a `plate` use `place` |
| `E2060` | nesting depth limit (64) exceeded: split the expression into `let` bindings or functions |
| `E3001` | undefined name: check the spelling, or declare it with `let`, `const` or `param`, or import it with `use std::...::*;` |
| `E3002` | function not defined: check the name and the `use std::...::*;` lines |
| `E3003` | duplicate top-level name: rename one of the two items |
| `E3004` | duplicate name in the same scope: rename it or remove the repeated `let` |
| `E3005` | this name belongs to the standard library prelude: choose another name |
| `E3006` | two exportable items differ only in letter case: use clearly different names |
| `E3101` | recursion is not allowed in Sloth: rewrite with `for` or a non-recursive function |
| `E3403` | unknown standard library module: check the name in `use std::<module>::*;` |
| `E3410` | check the path in `use "..."`: it is relative to the file that contains the `use`, and the file must exist and be readable |
| `E3411` | the imported files include each other: remove one `use "..."` so that no file imports itself, directly or through other files |
| `E3412` | an imported library may only contain `fn`, `const` and `use`: move `part`, `assembly`, `plate`, `param`, `meta`, `process` and statements into the main file |
| `E3413` | write `use "path.sloth";`: every `fn` and `const` of the file becomes available; `as`, name lists and `::*` are not supported for files |
| `E4001` | incompatible operand types or dimensions (e.g. Length + Angle, 5mm == 5): add the unit or convert |
| `E4003` | dimension exponent out of range after the operation |
| `E4004` | `sqrt` needs even dimension exponents (e.g. an Area gives a Length); `sqrt` of a Length is not allowed |
| `E4010` | wrong argument or operand type: check the signature of the function |
| `E4013` | invalid value for an enumerated argument (e.g. align, join, orient) |
| `E4014` | `{ ..base }` needs a record as the base: bind a record first (`let base = { a: 1mm };`) and spread that |
| `E4015` | the `match` may not cover every value: add a final arm `_ => ...` (or a name without guard); for booleans, handle both `true` and `false` |
| `E4016` | one name is used with two different quantities: add the unit where it is used or use two names |
| `E4017` | a number without unit declared in another file: add `mm` or `deg` where it is declared, or annotate its type |
| `E4020` | unknown fastener size: use one of the sizes listed in the message, e.g. "M3" |
| `E4030` | required argument missing (e.g. size, or `d`/`r`) |
| `E4040` | unknown field: Frame has no accessible fields, BBox has min/max/size/center |
| `E4051` | `tol` takes either `pm` or `plus`/`minus`, not both |
| `E4052` | `tol` tolerances (`pm`, `plus`, `minus`) must not be negative |
| `E4090` | an empty list needs a type annotation, e.g. `let xs: List<Length> = [];` |
| `E4201` | `+` needs the same role (body+body or void+void): subtract voids with `-` |
| `E4202` | a `part` must return a body: do not return a void cutter, subtract it from a body instead |
| `E4203` | `union`/`hull` cannot mix `body` and `void` solids: subtract voids with `-` or make them all the same role |
| `E5102` | division or remainder by zero |
| `E5103` | `sqrt` of a negative number |
| `E5110` | index out of range in `slice(list, a, b)` |
| `E5111` | `sum` of an empty list: make sure the list has at least one element |
| `E5120` | `range` step must not be zero |
| `E5201` | an `assert` failed: fix the model or the condition |
| `E5302` | this `process` field expects a string: put the value in quotes, e.g. `material: "pla"` |
| `E5310` | builtin error: read the message; check values (> 0, ranges) and the signature |
| `E5311` | unknown named argument (it used to be ignored silently): use the names from the guide, e.g. `head:` not `kind:` |
| `E5312` | duplicate named argument: pass each name once |
| `E5313` | missing required argument: check the signature |
| `E5314` | invalid argument value or combination: read the message (for example `wall` too large for `hollow(open:)`, or `join` on a solid) |
| `E5315` | too many positional arguments: pass the extra ones by name or remove them |
| `E5320` | mesh file not readable or path not allowed: use a path relative to the .sloth file, without `..` |
| `E5321` | unrecognized mesh format: `mesh` reads binary STL, ASCII STL and OBJ |
| `E5322` | invalid mesh: it must be a closed solid with consistent face orientation; repair it in the modelling tool |
| `E5323` | mesh too large: reduce the triangles or raise the limit with `--limit max_triangles=N` |
| `E5330` | field grid too large: use `quality: "draft"` or a larger `cell`, or raise the limit with `--limit max_cells=N` (`[limits]` in sloth.toml) |
| `E5332` | invalid field parameter: radii, `k`, `cell`, `by`, `wall`, `period` and `thickness` must be finite and greater than 0 (`amp` may be 0); `move` takes a `Vec3` of lengths |
| `E5340` | invalid color value: `rgb` channels must be integers in 0..=255, and `paint` needs a solid and a color with alpha > 0 |
| `E5341` | invalid hex color: use "#RRGGBB" or "#RRGGBBAA" (hex digits only, with the leading #) |
| `E5342` | invalid `mix` or `palette` argument: `t` must be in 0..=1, and a palette needs a non-empty list of colors |
| `E5343` | invalid `oklch` argument: `l` must be in 0..=1 and `c` must be finite and >= 0 |
| `E5402` | parameter value out of its declared range: pick a value inside `in lo..=hi` |
| `E5404` | invalid `--set` value: use `--set name=value`, with a unit for quantities (e.g. `wall=2.4mm`) |
| `E6104` | self-intersecting polygon: reorder the points so edges do not cross |
| `E6105` | the geometry kernel failed on this part: build it alone with `--only <part>` to isolate it; the message carries the kernel error |
| `E6106` | geometry kernel unavailable: use `--kernel auto` or `manifold` (the build must include the `manifold` feature) |
| `E7001` | STL encoding failed for this part: build it alone with `--only <part>` and check its geometry; the message carries the encoder error |
| `E7002` | the source file could not be read (missing, not a file, or not readable) |
| `E7003` | the output could not be written: check that the directory exists, is writable and has free space; the message carries the I/O error |
| `E8001` | invalid command-line option or environment value (e.g. `SLOTH_KERNEL` must be `auto` or `manifold`) |
| `E9001` | evaluation step limit exceeded: simplify the model or raise `max_steps` (`--limit`, `[limits]` in sloth.toml) |
| `E9002` | loop iteration limit exceeded: reduce the iterations or raise `max_loop_iterations` (`--limit`, `[limits]` in sloth.toml) |
| `E9003` | triangle limit exceeded for a part or for the plate: simplify the model, place fewer parts or raise `max_triangles` (`--limit`, `[limits]` in sloth.toml) |
| `E9004` | evaluation time limit exceeded: simplify the model or raise `timeout_ms` (`--limit`, `[limits]` in sloth.toml) |
| `E9901` | the final mesh has open (free) edges, so it is not a closed solid: no file is exported; build the part alone with `--only <part>` and check faces or edges that only touch; `--allow-open-mesh` exports it only to inspect it (code `SLO-E9901`) |
| `E9902` | the final mesh has non-manifold edges (shared by more than two faces): no file is exported (`SLO-E9902`) |
| `E9903` | the final mesh intersects itself (non-adjacent triangles cross): no file is exported (`SLO-E9903`) |
| `E9904` | the final mesh has degenerate triangles (area below 1e-9 mm²): no file is exported (`SLO-E9904`) |
| `E9905` | face orientation is inconsistent or inverted (normals point inward): no file is exported; if it comes from a plain builtin call it is a compiler bug, report it (`SLO-E9905`) |
| `E9906` | the part produced no geometry: no file, not even with `--allow-open-mesh` (`SLO-E9906`) |
| `I5001` | assumption recorded in the report: nothing to fix |
| `P0001` | rilievo DFAM (guida e valori misurati nel diagnostico) |
| `P0002` | rilievo DFAM (guida e valori misurati nel diagnostico) |
| `P0003` | rilievo DFAM (guida e valori misurati nel diagnostico) |
| `P0004` | rilievo DFAM (guida e valori misurati nel diagnostico) |
| `P0005` | rilievo DFAM (guida e valori misurati nel diagnostico) |
| `P0006` | rilievo DFAM (guida e valori misurati nel diagnostico) |
| `P0007` | rilievo DFAM (guida e valori misurati nel diagnostico) |
| `P0008` | rilievo DFAM (guida e valori misurati nel diagnostico) |
| `P0009` | rilievo DFAM (guida e valori misurati nel diagnostico) |
| `P0010` | rilievo DFAM (guida e valori misurati nel diagnostico) |
| `P0011` | rilievo DFAM (guida e valori misurati nel diagnostico) |
| `W5201` | an `expect` failed: evaluation continues; fix the model or the condition |
| `W5301` | unknown field in `process`/`print`: ignored; check the allowed field names |
| `W5344` | the part has colors but STL cannot store them: export with `--export 3mf` to keep them |
| `W9900` | a defective mesh was exported because of `--allow-open-mesh`: check it before printing; `--lenient` never enables this export (`SLO-W9900`) |
| `W9903` | disconnected fragments smaller than one grid cell (volume < cell^3) were dropped from a field solid; use a finer `cell` or `quality` if they were intended |

---

## 9. Riga di comando

```text
sloth build <file> [--out dir] [--set nome=valore] [--only A,B] [--kernel auto|manifold]
                   [--jobs N] [--limit k=v] [--format text|json] [--lang it|en] [--deny-warnings]
                   [--dfam P0008=warning]... [--lenient] [--allow-open-mesh] [--export stl,3mf,obj,ply,glb,png]
                   [--stats] [--dry-run]
sloth check <file> [--fix] [--format text|json] [--lang it|en] [--deny-warnings]
sloth estimate <file> [--set N=V] [--limit N=V] [--format text|json] [--lang it|en]   (= build --dry-run)
sloth preview <file> [--part A,B] [--view iso,front,back,left,right,top,bottom] [--cutaway x|y|z=<mm>]
                     [--zoom f] [--size px] [--turntable N] [--set k=v]... [--out dir]
sloth fmt   <file> [--check] [--format text|json] [--lang it|en]
sloth calibrate [--printer id] [--out file.sloth]        (fori, perni, ponti, sbalzi)
sloth docs [--topic modulo] [--format md|json] [--bundle min|full]
sloth builtins [--json] · sloth schema diagnostic|report · sloth version · sloth help
sloth-mcp                                                 (server MCP su stdio)
```

`sloth-mcp` espone i tool `check`, `build`, `estimate`, `preview`, `docs` e le risorse `sloth://llms-min.txt` / `sloth://llms-full.txt`; dopo 3 `check`/`build` falliti consecutivi chiede di fermarsi e interpellare l'utente. Il binario `sloth` si trova con `SLOTH_BIN`, accanto a `sloth-mcp` o nel PATH.

`--limit` accetta `max_steps`, `max_loop_iterations`, `max_triangles`, `timeout_ms`. `--kernel` si può impostare anche con `SLOTH_KERNEL` o `[kernel]` in `sloth.toml`. **Il kernel predefinito `auto` coincide con `manifold` (compilato di default); non c'è ripiego BSP: un errore del backend è `E6105`. Costruisce senza errori anche `control_box_kit.sloth`.**

---

## 11. Limiti noti (comportamenti da conoscere)

- `hollow` con `method: "bbox"` (default) scala rispetto al bbox: parete uniforme solo per forme prismatiche; usare `method: "offset"` per pareti uniformi su forme curve (senza `open:`).
- `union`/`intersection`/`hull` perdono ancore e `print`; `a + b` sui solidi perde le ancore con nome (quelle di `align` sono ricalcolate dal bbox).
- `drill` senza `depth` fora in modo passante senza avviso; `frame` ignora in silenzio i valori non vettoriali.
- `ellipse([a, b])` usa dimensioni totali, `ellipse(rx, ry)` raggi.
- Il type checker controlla solo alcuni argomenti dei builtin; il resto lo verifica l'evaluator a runtime.
- Il tipo di `.x`/`.y`/`.z` nel type checker dopo M-27 non è stato riletto in dettaglio.
- Le firme matematiche/liste e gli errori delle funzioni utente (`call_user_fn`) non sono stati riletti sul codice.
- La sonda `probe_builtins.sloth` usa nomi di parametro sbagliati (per `slot`: `length`/`width` invece di `w`/`l`): controlla solo l'assenza di `E9910` e non prova nulla sui nomi.
## Ripetizione in `sloth 2.0;` (`repeat`)

Un solo layout per chiamata: `s.repeat(6, around: z)`, `s.repeat(4, step: [10, 0, 0])`,
`s.repeat(4, 3, step: [12, 12])` (con `hex: true` il passo e' un solo numero),
`s.repeat(8, along: path)`, `s.repeat(40, on: surface, seed: 1)` (`seed:` obbligatorio),
`s.repeat(20, on: sphere(r: 10))` (Fibonacci), `s.repeat(at: frames)`,
`s.repeat(9, within: [a, b], seed: 2)`.
