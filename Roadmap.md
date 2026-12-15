# Sloth: Roadmap verso la 2.0

Aggiornata al 15 dicembre 2026. Ogni traguardo si chiude solo quando il suo **criterio di uscita** è misurato in CI, non quando il codice è scritto.

Documenti collegati: lo [stato di partenza misurato](docs/specs/baseline.md), il [registro delle decisioni](docs/specs/decisioni.md) e una [specifica per ogni traguardo](docs/specs/README.md) (44 storie, 129 criteri di accettazione).

## Obiettivo

Fare di Sloth un linguaggio di modellazione affidabile (ogni file esportato è un solido chiuso), conciso, capace di forme organiche complesse e con le garanzie di un prodotto aziendale: specifica stabile, compatibilità dichiarata, qualità misurata.

## Punto di partenza (verificato sul codice)

| Area | Stato attuale |
|---|---|
| Chiusura mesh | Una mesh con al massimo 32 bordi aperti e nessuno spigolo non-manifold viene **esportata** con un semplice avviso. Misurato su 72 file (11 esempi e 61 ricette): 71 parti chiuse su 73, **2 aperte** (`mech_statue`, `gallery_low_poly_penguin`, 9 bordi liberi ciascuna) |
| Campi organici | Estrazione deterministica a marching tetrahedra su griglia di celle; limite predefinito di 8 milioni di celle |
| Dettaglio | Testa di 80 × 90 × 110 mm: a celle da 0,8 mm produce 381.756 triangoli (STL di 19 MB, circa 5 s). A 0,4 mm servono circa 14 milioni di celle, a 0,2 mm circa 110 milioni: entrambi oltre il limite predefinito |
| Concisione | La sintassi a metodi (`x.move(...).paint(...)`) e `smooth_union([...])` esistono già, ma gli esempi quasi non le usano. `[10, 10, 10]mm` non è accettato |
| Esempi rimossi | Cinque non si compilavano (`jotaro_ex/`, `bomb_devil_funko`), due erano banali o producevano mesh con bordi aperti. Quello con un personaggio di terzi è stato rinominato `mech_statue` (geometria invariata) |
| Studio web | `sloth-serve` è un binario separato; il sottocomando `sloth serve` non è collegato |
| CLI | Parsing e testi di aiuto scritti a mano, quindi soggetti a divergere |
| CI | Matrice Linux e Windows (il commento dichiara anche macOS, che non c'è); il job `manifold` è ridondante |
| Diagnostica | 106 codici distinti con il prefisso `FRM-`, resto del vecchio nome |

## Principi

1. **Corretto prima che ricco.** Nessuna nuova funzione geometrica entra senza test di chiusura.
2. **Un'unica fonte di verità** per registro dei builtin, aiuto della CLI, reference e grammatica.
3. **Deterministico** su Linux, Windows e macOS.
4. **Compatibilità esplicita:** i cambi di sintassi passano da una nuova versione del linguaggio con migrazione automatica.

## Traguardi

L'ordine è di dipendenza. Taglia relativa: S, M, L, XL.

### M0. Fondamenta (S)

Specifica: [`docs/specs/fondamenta.md`](docs/specs/fondamenta.md).

- [x] Formattazione, licenze consentite e dipendenza ritirata che bloccavano la CI.
- [x] Rimozione di file obsoleti ed esempi rotti; documentazione allineata ai binari.
- [ ] CI verde confermata su GitHub, incluso il job Windows; branch `main` protetto.
- [ ] Ripristinare macOS nella matrice (il determinismo dichiarato va provato; su `main` e nelle release se il costo su ogni modifica non è accettabile).
- [ ] Sostituire il job `manifold`, ridondante perché la feature è attiva di default.
- [ ] Collegare `sloth serve` alla CLI.
- [ ] Generare parsing e aiuto della CLI da un'unica definizione.
- [ ] Aggiungere `sloth-serve` al diagramma dei crate.
- [ ] Controllo in CI che `docs/reference.md` sia rigenerato e che gli esempi nei documenti compilino.

**Uscita:** pipeline verde per 20 esecuzioni consecutive su tre sistemi operativi.

### M1. Mesh sempre chiuse (L)

Specifica: [`docs/specs/mesh-chiuse.md`](docs/specs/mesh-chiuse.md).

- Eliminare la tolleranza dei 32 bordi aperti (D-03): l'esportazione di una mesh difettosa resta possibile solo con `--allow-open-mesh` (D-07).
- Individuare e correggere le cause dei bordi aperti (estrazione dei campi, unione con booleane, `lattice`, deformazioni), partendo dai due file aperti noti (`examples/mech_statue.sloth`, `tests/regressions/open_mesh/pinguino_nodi.sloth`, vedi D-17) e dagli esempi rimossi, recuperabili dalla storia git.
- Controllare anche auto-intersezioni, orientamento e triangoli degeneri.
- Test a proprietà e fuzzing su alberi di operazioni generati automaticamente.
- Esportazione atomica: o tutti i file di una build, o nessuno (D-04). Le auto-intersezioni bloccano come i bordi aperti (D-05).

**Uscita:** 0 parti aperte su 73 (oggi 2) in modalità rigorosa; almeno 100.000 modelli generati senza una sola mesh difettosa esportata.

### M2. Linguaggio conciso (M)

Specifica: [`docs/specs/linguaggio-conciso.md`](docs/specs/linguaggio-conciso.md). La 2.0 può rompere la compatibilità (D-01).

Primo passo, senza cambiare il linguaggio: riscrivere guida ed esempi con metodi e liste.

```sloth
// Oggi, forma comune negli esempi
let hand = paint(move(field_sphere(r: 2.8mm), by: [14mm, -2.5mm, 16.5mm]), color: skin);

// Oggi, già valido
let hand = field_sphere(r: 2.8mm).move(by: [14mm, -2.5mm, 16.5mm]).paint(color: skin);
```

Poi, proposte per `sloth 2.0` (**non ancora valide**, da approvare con una RFC ciascuna):

| Proposta | Esempio |
|---|---|
| Unità sul vettore | `[14, -2.5, 16.5]mm` |
| Posizione e colore sulla primitiva | `sphere(r: 2.8mm, at: p, color: skin)` |
| Blocco di fusione | `blend(k: 2mm) { head; torso; limbs }` |
| Primitive uniche per solidi e campi | `sphere` al posto di `field_sphere`, deciso dal tipo atteso |
| Conversione automatica del campo restituito da `part` | niente `field_to_solid(...)` finale |

**Uscita:** almeno 30% di token in meno sulla mediana del cookbook (oggi 55) e degli esempi (oggi 1.035), a geometria identica (stesso hash o distanza entro tolleranza); `sloth fmt --migrate` converte il 100% dei file 1.x.

### M3. Alta fedeltà (XL)

Specifica: [`docs/specs/alta-fedelta.md`](docs/specs/alta-fedelta.md).

Un volto al livello di Michelangelo non è raggiungibile con la sola composizione di primitive: servono superfici controllabili e un meshing che concentri il dettaglio dove serve. L'obiettivo va raggiunto a gradini misurabili, non promesso.

1. **Meshing adattivo** (octree o banda stretta) con conservazione degli spigoli vivi, al posto della griglia densa. Prerequisito di tutto il resto.
2. **Superfici a gabbia di controllo:** suddivisione con pieghe, reti di curve, lofting tra sezioni orientate.
3. **Scultura dichiarativa:** pennelli localizzati (tira, gonfia, incidi, liscia) definiti da punti e curve, sopra gli attuali `inflate` e `crease`.
4. **Riferimenti anatomici:** punti e curve nominati su una superficie, con simmetria e asimmetria controllata.
5. **Livelli di dettaglio:** mappe di spostamento e importazione di mesh di base o scansioni (`mesh()` esiste già).

| Banco di prova | Misura |
|---|---|
| Busto stilizzato | Chiuso, budget di tempo e memoria rispettato |
| Volto neutro | Distanza di Hausdorff e di Chamfer da una scansione di riferimento con licenza libera |
| Volto con dettaglio fine (palpebre, labbra, capelli) | Come sopra, più revisione di un modellatore |

**Uscita:** soglie numeriche fissate dopo il primo banco di prova e poi fatte rispettare in CI.

### M4. Strumenti per persone e agenti (L)

Specifica: [`docs/specs/strumenti-ispezione-agenti.md`](docs/specs/strumenti-ispezione-agenti.md).

Idee ispirate a [sculta](https://github.com/wrong-nebula/sculta). Sculta è GPL-3.0: si prendono le **idee**, mai il codice (D-13), per non compromettere la licenza commerciale di Sloth.

| Capacità | In Sloth oggi | Da fare |
|---|---|---|
| Modalità rigorosa con annullamento | Parziale (`--allow-open-mesh`, tolleranza) | Coperta da M1 |
| Selettori semantici | `edges`, `faces` | Nomi stabili (bordo superiore, bordo esterno) |
| Ispezione di un solido | Misure singole | Comando `inspect`: fori, piani, simmetrie, spessore minimo |
| Lint di assemblaggio | `check_interferences` | Grafo dei contatti: intersezione, contatto, gioco, separati |
| Sessioni transazionali per agenti | No | Stato incrementale nel server MCP |
| Grammatica per generazione vincolata | No | GBNF generata dal parser |
| Distribuzione WASM / npm | No | Studio di fattibilità |
| Import glTF, export STEP, disegni SVG | No | Valutare dopo M3 |

**Uscita:** benchmark pubblico e riproducibile su un insieme di compiti (tasso di successo, token, tempo).

### M5. Standard 2.0 (L)

Specifica: [`docs/specs/standard-2-0.md`](docs/specs/standard-2-0.md).

- Specifica formale del linguaggio (grammatica, tipi, semantica) e suite di conformità.
- Politica di versionamento, deprecazione e compatibilità.
- Language server ed estensione per editor.
- Documentazione principale in inglese, traduzioni separate.
- Release firmate, SBOM, binari per le tre piattaforme, budget di prestazioni in CI.
- Modello di governance e processo di proposta (RFC).

**Uscita:** un'implementazione o uno strumento terzo supera la suite di conformità usando solo la specifica.

## Rischi

| Rischio | Contromisura |
|---|---|
| La fedeltà artistica è un problema di ricerca | Gradini misurabili in M3; rivalutare dopo il primo |
| Esempi basati su personaggi di terzi | Risolto per l'esempio del README: rinominato e ripulito dai riferimenti al marchio (D-02). Revisione di ogni nuovo esempio prima di pubblicarlo |
| Nome "Sloth" in conflitto con marchi esistenti | Verifica e parere legale prima della 2.0 (D-11) |
| Un solo manutentore | Specifica, test di conformità e revisione obbligatoria |
| Modifiche di sintassi che rompono i file esistenti | Versione del linguaggio e migrazione automatica |

## Debito ereditato

Dal vecchio registro di sviluppo, rimosso (resta nella storia git). Da riverificare prima di lavorarci: messaggi generici per operazioni tra numeri e solidi, alcuni errori della CLI non emessi come diagnostica strutturata, casi limite dell'unione 2D in `revolve`, `sweep` e `loft`.

## Decisioni

Registro completo in [`docs/specs/decisioni.md`](docs/specs/decisioni.md).

| # | Decisione | Stato |
|---|---|---|
| 1 | La 2.0 può rompere la compatibilità con `sloth 1.x` (D-01), con migrazione automatica e 12 mesi di supporto 1.x (D-08) | Decisa; D-08 proposta |
| 2 | Il bersaglio resta la stampa 3D; UV, texture e rig fuori dalla 2.0 (D-09) | Proposta |
| 3 | Manifold in WebAssembly resta il motore di riferimento, con comportamento definito dalla suite di conformità (D-10) | Proposta |
| 4 | Verifica del marchio "Sloth" prima della 2.0 (D-11) | Proposta |

Le proposte restano in vigore finché il manutentore non le cambia e non bloccano nessuna storia "Must" fino al traguardo che le usa.
