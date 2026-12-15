# Sloth: Roadmap verso la 2.0

Aggiornata al 14 dicembre 2026. Ogni traguardo si chiude solo quando il suo **criterio di uscita** è misurato in CI, non quando il codice è scritto.

## Obiettivo

Fare di Sloth un linguaggio di modellazione affidabile (ogni file esportato è un solido chiuso), conciso, capace di forme organiche complesse e con le garanzie di un prodotto aziendale: specifica stabile, compatibilità dichiarata, qualità misurata.

## Punto di partenza (verificato sul codice)

| Area | Stato attuale |
|---|---|
| Chiusura mesh | Una mesh con al massimo 32 bordi aperti e nessuno spigolo non-manifold viene **esportata** con un semplice avviso |
| Campi organici | Estrazione deterministica a marching tetrahedra su griglia di celle; limite predefinito di 8 milioni di celle |
| Dettaglio | Testa di 80 × 90 × 110 mm: a celle da 0,8 mm produce 381.756 triangoli (STL di 19 MB, circa 5 s). A 0,4 mm servono circa 14 milioni di celle, a 0,2 mm circa 110 milioni: entrambi oltre il limite predefinito |
| Concisione | La sintassi a metodi (`x.move(...).paint(...)`) e `smooth_union([...])` esistono già, ma gli esempi quasi non le usano. `[10, 10, 10]mm` non è accettato |
| Esempi rimossi | Cinque non si compilavano (`jotaro_ex/`, `bomb_devil_funko`), due erano banali o producevano mesh con bordi aperti |
| Studio web | `sloth-serve` è un binario separato; il sottocomando `sloth serve` non è collegato |
| CLI | Parsing e testi di aiuto scritti a mano, quindi soggetti a divergere |

## Principi

1. **Corretto prima che ricco.** Nessuna nuova funzione geometrica entra senza test di chiusura.
2. **Un'unica fonte di verità** per registro dei builtin, aiuto della CLI, reference e grammatica.
3. **Deterministico** su Linux, Windows e macOS.
4. **Compatibilità esplicita:** i cambi di sintassi passano da una nuova versione del linguaggio con migrazione automatica.

## Traguardi

L'ordine è di dipendenza. Taglia relativa: S, M, L, XL.

### M0. Fondamenta (S)

- [x] Formattazione, licenze consentite e dipendenza ritirata che bloccavano la CI.
- [x] Rimozione di file obsoleti ed esempi rotti; documentazione allineata ai binari.
- [ ] CI verde confermata su GitHub, incluso il job Windows; branch `main` protetto.
- [ ] Ripristinare macOS nella matrice (il determinismo dichiarato va provato).
- [ ] Sostituire il job `manifold`, ridondante perché la feature è attiva di default.
- [ ] Collegare `sloth serve` alla CLI.
- [ ] Generare parsing e aiuto della CLI da un'unica definizione.
- [ ] Aggiungere `sloth-serve` al diagramma dei crate.
- [ ] Controllo in CI che `docs/reference.md` sia rigenerato e che gli esempi nei documenti compilino.

**Uscita:** pipeline verde per 20 esecuzioni consecutive su tre sistemi operativi.

### M1. Mesh sempre chiuse (L)

Specifica: [`docs/specs/mesh-chiuse.md`](docs/specs/mesh-chiuse.md).

- Eliminare la tolleranza dei 32 bordi aperti: l'esportazione di una mesh aperta resta possibile solo su richiesta esplicita.
- Individuare e correggere le cause dei bordi aperti (estrazione dei campi, unione con booleane, `lattice`, deformazioni), partendo dagli esempi rimossi come casi di regressione (recuperabili dalla storia git).
- Controllare anche auto-intersezioni, orientamento e triangoli degeneri.
- Test a proprietà e fuzzing su alberi di operazioni generati automaticamente.
- Esportazione atomica: o tutti i file di una build, o nessuno.

**Uscita:** 100% di esempi e cookbook chiusi in modalità rigorosa; almeno 100.000 modelli generati senza una sola mesh aperta esportata.

### M2. Linguaggio conciso (M)

Primo passo, senza cambiare il linguaggio: riscrivere guida ed esempi con metodi e liste.

```sloth
// Oggi, forma comune negli esempi
let hand = paint(move(field_sphere(r: 2.8mm), by: [14mm, -2.5mm, 16.5mm]), color: skin);

// Oggi, già valido
let hand = field_sphere(r: 2.8mm).move(by: [14mm, -2.5mm, 16.5mm]).paint(color: skin);
```

Poi, proposte per `sloth 2.0` (**non ancora valide**, da approvare con una nota di progetto ciascuna):

| Proposta | Esempio |
|---|---|
| Unità sul vettore | `[14, -2.5, 16.5]mm` |
| Posizione e colore sulla primitiva | `sphere(r: 2.8mm, at: p, color: skin)` |
| Blocco di fusione | `blend(k: 2mm) { head; torso; limbs }` |
| Primitive uniche per solidi e campi | `sphere` al posto di `field_sphere`, deciso dal tipo atteso |
| Conversione automatica del campo restituito da `part` | niente `field_to_solid(...)` finale |

**Uscita:** almeno 30% di token in meno sulla mediana del cookbook, a geometria identica (stesso hash o distanza entro tolleranza); `sloth fmt` migra i file 1.x.

### M3. Alta fedeltà (XL)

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

Idee ispirate a [sculta](https://github.com/wrong-nebula/sculta). Sculta è GPL-3.0: si prendono le **idee**, mai il codice, per non compromettere la licenza commerciale di Sloth.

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
| Esempi basati su personaggi di terzi (Unicorn Gundam nel README) | Sostituire con modelli originali prima di un uso commerciale |
| Un solo manutentore | Specifica, test di conformità e revisione obbligatoria |
| Modifiche di sintassi che rompono i file esistenti | Versione del linguaggio e migrazione automatica |

## Debito ereditato

Dal vecchio registro di sviluppo, rimosso (resta nella storia git). Da riverificare prima di lavorarci: messaggi generici per operazioni tra numeri e solidi, alcuni errori della CLI non emessi come diagnostica strutturata, casi limite dell'unione 2D in `revolve`, `sweep` e `loft`.

## Decisioni da prendere

1. La 2.0 può rompere la compatibilità con `sloth 1.x`?
2. Il bersaglio resta la stampa 3D o si estende a grafica e animazione (UV, texture, rig)? M3 cambia molto.
3. Manifold in WebAssembly resta il motore di riferimento?
4. Quali nomi e loghi si possono usare pubblicamente (verifica del marchio "Sloth")?
