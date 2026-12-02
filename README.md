# Forma

Forma e' un linguaggio per descrivere oggetti 3D stampabili. Dal sorgente `.forma` produce STL (e 3MF, OBJ, PLY, GLB, PNG), controlla la stampabilita' (DFAM) e segnala gli errori con codici e suggerimenti pensati anche per un LLM. Il risultato e' deterministico: stesso sorgente, stessi byte.

![Explorer, personaggio a colori generato da Forma](docs/img/explorer.png)

*Anteprima PNG prodotta da `--export png`: quattro viste e legenda dei colori.*

## Stato

Progetto in sviluppo, non ancora rilasciato. Lo stato dei moduli e il debito noto sono in [`docs/STATUS.md`](docs/STATUS.md).

## Cosa sa fare

- Solidi e profili 2D: `box`, `cylinder`, `sphere`, `extrude`, `revolve`, `loft`, `sweep`, `pipe`, booleane, pattern, ancore, fasteners ed enclosure.
- Forme organiche con i campi (`Field`): primitive (`field_sphere`, `field_box`, `field_ellipsoid`, `field_cone`, ...), unioni lisce, `field_to_solid`, `lattice`, `displace`, deformazioni (`twist`, `taper`, `bend`, `shear`, `wave`).
- Tubi a raggio variabile: `pipe(path, r:, r_end:)`.
- Raccordi e smussi selettivi: `fillet`, `chamfer`, `edges`, `faces`.
- Colore: `paint`, `paint_where`, `material`, palette e miscele (`rgb`, `hex`, `oklch`, `mix`), anche sui campi.
- Deformazioni libere e posa: `ffd`, `warp` (da funzione utente), `armature`, `pose`.
- Mesh e topologia: `refine`, `smooth`, `simplify`, `repair_mesh`, `fill_hole`, `bridge`, `wrap`, `minkowski`, `separate_components`.
- Assemblaggi: `attach`, `mate_coaxial`, `mate_coplanar`, `check_interferences`, `no_overlap`.
- Export: `stl`, `3mf` (anche multi-oggetto sul piatto), `obj`, `ply`, `glb`, `png`.
- Anteprima: `forma preview` (viste, cutaway, zoom, turntable).
- Controlli DFAM con severita' configurabile (`--dfam CODICE=severita`, `--lenient`).

## Comandi

| Comando | Scopo |
| --- | --- |
| `forma build` | compila ed esporta le parti |
| `forma check [--fix]` | diagnostici senza geometria |
| `forma estimate` | stima celle e triangoli (`build --dry-run`) |
| `forma preview` | anteprime PNG (viste, cutaway, turntable) |
| `forma fmt` | formatta il sorgente |
| `forma calibrate` | genera un file di calibrazione (fori, perni, ponti, sbalzi) |
| `forma docs [--bundle min\|full]` | documentazione per LLM dal registro |
| `forma builtins --json`, `forma schema` | informazioni leggibili da macchina |

## Compilare

Serve la toolchain Rust indicata dal progetto.

```
cargo build --release
```

Il binario e' `forma` (crate `forma-cli`). In sviluppo: `cargo run -p forma-cli -- <comando>`.

## Esempio

```
forma 1.2;
// Coda che si assottiglia lungo una spline.
part Tail() {
    pipe(
        spline([[0mm, 0mm, 0mm], [8mm, 0mm, 10mm], [8mm, 8mm, 20mm], [0mm, 8mm, 30mm]]),
        r: 3mm,
        r_end: 0.8mm,
        cell: 0.5mm
    )
}
```

Questa ricetta e' `docs/cookbook/field_06_tapered_tube.forma` ed e' compilata dai test (`cookbook`). Altri esempi sono in [`examples/`](examples/) e [`docs/cookbook/`](docs/cookbook/).

## Documentazione

- [`docs/language.md`](docs/language.md): guida breve al linguaggio.
- [`docs/language-full.md`](docs/language-full.md): guida completa.
- [`docs/reference.md`](docs/reference.md): reference dei builtin, generata dal registro.
- `forma docs` e `forma builtins --json`: la stessa informazione dalla riga di comando; `forma docs --bundle min|full` per il contesto di un LLM.
- `forma check --json` e `forma check --fix`: diagnostici leggibili da una macchina, con correzioni meccaniche.

## Configurazione

`forma.toml` accetta le sezioni `[dfam]` (anche `max_colors`), `[limits]`, `[kernel]` ed `[export]` (per esempio `formats = "3mf,obj"`); un esempio e' in [`forma.toml`](forma.toml). I flag della riga di comando hanno la precedenza.

## Test

```
cargo fmt --all --check
cargo clippy --workspace
cargo test --workspace --no-fail-fast
```

## Repository e licenza

- Repository: TODO (`OWNER` da sostituire).
- Licenza: TODO (oggi `DA_DEFINIRE`).