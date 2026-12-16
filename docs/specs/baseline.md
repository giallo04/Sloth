# Stato di partenza misurato

Misurato il 15 dicembre 2026 sul commit `93c52b2` più il rinomino di `mech_statue.sloth` (D-02), con Rust 1.100.0 (la stessa versione della CI) e il kernel `manifold`. Ogni numero si riproduce con i comandi in fondo. I traguardi della [Roadmap](../../Roadmap.md) misurano i propri criteri di uscita **contro questi valori**.

## Chiusura delle mesh

Comando: `python3 scripts/measure_baseline.py` (compila con `--lenient --allow-open-mesh --export stl`, così si misura la chiusura e non le regole di stampabilità).

| Misura | Valore |
|---|---|
| File compilati (esempi + ricette del cookbook) | 72 (11 + 61), tutti con codice di uscita 0 |
| Parti prodotte | 73 |
| Parti chiuse (`is_closed_manifold: true`) | 71 |
| **Parti aperte** | **2** |
| Triangoli totali | 1.329.668 |
| Tempo totale di compilazione | circa 69 s (il più lento: `bone_bracket.sloth`, 5,8 s) |

Le due parti aperte, entrambe con 9 bordi liberi e nessuno spigolo non-manifold, vengono oggi esportate con l'avviso `FRM-W9900` ("sicura per la stampa"):

| File | Parte | Triangoli | Bordi liberi |
|---|---|---|---|
| `examples/mech_statue.sloth` (la figura mostrata nel README) | `MechStatue` | 12.543 | 9 |
| `docs/cookbook/gallery_low_poly_penguin.sloth` | `PinguinoLowPoly` | 2.769 | 9 |

Sono i **casi di regressione iniziali di M1**: con D-03 nessuno dei due può più essere esportato finché non è corretto.

Dove nasce la tolleranza: `sloth-core` classifica una mesh con al massimo 32 bordi liberi e senza spigoli non-manifold come "sicura per la stampa" e la esporta con `FRM-W9900`. Il test `examples_gate` compila gli esempi con `allow_open_mesh: false`, ma passa lo stesso perché questa classificazione non è un errore.

## Concisione

| Misura | Valore |
|---|---|
| Token mediani per ricetta del cookbook (61 file) | 55 |
| Token mediani per esempio completo (11 file) | 1.035 |
| Ricetta più lunga | 2.526 token |
| Operazioni `move`/`paint`/`rotate`/`scale`/`mirror` scritte a catena di metodi | 56 |
| Le stesse scritte come chiamata di funzione | 279 |
| Letterale con unità sul vettore (`[1, 2, 3]mm`) | non accettato |

I token sono lessicali (identificatori, numeri, stringhe, punteggiatura; commenti esclusi) e li calcola lo stesso script. La metrica serve a confrontare prima e dopo, non a essere un conteggio dei token di un modello linguistico.

## Resa

Banchi della roadmap. Stato al 16 dicembre 2026: la baseline di resa è **incompleta** (la chiude M0, US-08). I token BPE non sono ancora misurati.

| Banco | Contenuto | Baseline 1.x (token lessicali) |
|---|---|---|
| B-01 | Sopracciglio | da recuperare dalla storia git |
| B-02 | Labbra | circa 4.200 (stima dal conteggio dei punti) |
| B-03 | Testa e collo | circa 15.000 (stima dal conteggio dei punti) |
| B-04 | Mano posabile | da scrivere e misurare |
| B-05 | Cappello con capelli | da scrivere e misurare |
| B-06 | Staffa con fori e filetto | da scrivere o scegliere |
| B-07 | Mascotte low-poly (`docs/cookbook/mascot_sloth.sloth`) | 1.476 (misurato dopo D-17) |
| B-08 | Scatola con coperchio e viti | da scrivere o scegliere |
| B-09 | Pannello forato esagonale | da scrivere o scegliere |
| B-10 | Pezzo tornito | da scrivere o scegliere |
| B-11 | Maniglia curva | da scrivere o scegliere |
| B-12 | Reticolo graduato | da scrivere o scegliere |
| B-13 | Assieme di tre parti | da scrivere o scegliere |

## Fedeltà organica

| Misura | Valore |
|---|---|
| Limite predefinito di celle per un campo | 8.000.000 |
| Testa di 80 × 90 × 110 mm a celle da 0,8 mm | 381.756 triangoli, STL di 19 MB, circa 5 s |
| La stessa testa a 0,4 mm | circa 14 milioni di celle: **oltre il limite** |
| La stessa testa a 0,2 mm | circa 110 milioni di celle: **oltre il limite** |
| Meshing | marching tetrahedra su griglia densa, nessun adattamento |
| Superfici a gabbia di controllo, pennelli, mappe di spostamento | assenti |

## Piattaforma e CI

| Elemento | Stato |
|---|---|
| Job `check` (fmt, clippy, test, release, doc, asset del README) | Linux |
| Job `cross-os` | Linux e Windows. Il commento nel file dice "ubuntu/macos/windows", ma **macOS non c'è** |
| Job `manifold` | ridondante: la feature è già attiva di default |
| Job `deny` | attivo; licenze `ISC` e `BSD-3-Clause` consentite in `deny.toml` (scelta di policy da confermare) |
| Esecuzione verde su GitHub | da confermare: la lettura dei log non è stata possibile da qui |
| Test locali con Rust 1.100.0 | 894 passati, 9 ignorati, 0 falliti (misura del 14 dicembre sul ramo di pulizia) |

## Interfaccia e documentazione

| Elemento | Stato |
|---|---|
| Sottocomandi della CLI | `build`, `check`, `estimate`, `preview`, `fmt`, `schema`, `builtins`, `docs`, `calibrate`, `version` |
| `sloth serve` | non esiste: lo studio è il binario separato `sloth-serve` |
| `sloth inspect`, `sloth fmt --migrate` | non esistono |
| Server per assistenti | `sloth-mcp`: `check`, `build`, `estimate`, `preview`, `docs`; senza stato di sessione |
| Parsing e testi di aiuto della CLI | scritti a mano, in due posti |
| Codici diagnostici | 106 distinti, tutti con il prefisso `FRM-` (resto del vecchio nome) |
| Crate del workspace | 18 |
| Specifica formale, suite di conformità, language server | assenti |

## Come riprodurre

```bash
cargo build --release -p sloth-cli
python3 scripts/measure_baseline.py --json target/baseline.json
```

Il contenuto di `target/baseline.json` è il riepilogo che questa pagina riporta; ogni traguardo aggiorna la tabella corrispondente quando chiude un criterio di uscita.
