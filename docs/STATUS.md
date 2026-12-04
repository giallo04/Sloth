
- [ ] Nuova voce

### 10b. Copertura registro -> guida (sessione 7, senza test Rust)

- `forma builtins --json` restituisce `{ "builtins": [...] }` con **238** voci. Per modulo: `std::ops` 105, `std::core` 46, `std::features` 19, `std::shapes` 18, `std::geom2` 13, `std::measure` 10, `std::spatial` 9, `std::pattern` 7, `std::tolerance` 6, `std::fasteners` 4, `std::enclosure` 1.
- Ogni nome del registro compare in `docs/language-full.md` (ricerca per parola intera): **0 mancanti**. Riconciliazione 234/238 chiusa.
- Nomi chiamati `x(` nella guida ma assenti dal registro: `g`, `nome`, `post` (probabili segnaposto), `shell` (falso positivo: `fn` d'esempio); `volume_of_region` era un errore reale della guida (non e' un builtin, solo un metodo interno di `Mesh`): rimosso dalla guida.
- Il test Rust `m65_guide_coverage.rs` resta da scrivere; lo script PowerShell equivale a una verifica una tantum.

### 10c. G-3 e G-4 (sessione 7)

- `docs/language.md`: aggiunti **indice per intento** (G-3) e **tabella delle trappole** (G-4), in inglese, con firme ed esempi dal registro. Le righe sulle trappole non ricavate dal JSON sono da confermare con `forma check`.
- Corretti `volume_of_region` (righe 191 e 331 della guida) e l'esempio `assembly` con `shell().lid`.