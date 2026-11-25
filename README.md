# Forma

Workspace Rust del compilatore Forma (spec v1.2). Stato dei moduli: `STATUS.md`.

Crate presenti: `forma-diag` (M-01), `forma-units` (M-01), `forma-syntax` (lexer, M-02).
Fixture dei diagnostici: `tests/diag/<codice>/{bad.forma,expected.json}` (rigenerare con `UPDATE_EXPECT=1 cargo test`).
