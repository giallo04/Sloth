# Forma

Forma e' un linguaggio per descrivere oggetti 3D stampabili. Dal sorgente `.forma` produce STL (e 3MF, OBJ, PLY, PNG), controlla la stampabilita' (DFAM) e segnala gli errori con codici e suggerimenti pensati anche per un LLM. Il risultato e' deterministico: stesso sorgente, stessi byte.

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
- Export: `stl`, `3mf`, `obj`, `ply`, `png`.
- Controlli DFAM con severita' configurabile (`--dfam CODICE=severita`, `--lenient`).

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
- `forma docs` e `forma builtins --json`: la stessa informazione dalla riga di comando.
- `forma check --json` e `forma check --fix`: diagnostici leggibili da una macchina, con correzioni meccaniche.

## Configurazione

`forma.toml` accetta le sezioni `[dfam]`, `[limits]` ed `[export]` (per esempio `formats = "3mf,obj"`). I flag della riga di comando hanno la precedenza.

## Test

```
cargo fmt --all --check
cargo clippy --workspace
cargo test --workspace --no-fail-fast
```

## Repository e licenza

- Repository: TODO (`OWNER` da sostituire).
- Licenza: TODO (oggi `DA_DEFINIRE`).