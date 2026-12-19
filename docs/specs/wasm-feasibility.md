<!-- SPDX-License-Identifier: AGPL-3.0-only -->
# Fattibilità WASM (M4 T7)

Misure reali, `rustc 1.97.1` (apt; Rust 1.100 non disponibile), target `wasm32-unknown-unknown`,
comando `cargo check --target wasm32-unknown-unknown -p <crate>`.

| Crate | Esito |
|---|---|
| `sloth-syntax` | OK |
| `sloth-ir` | OK |
| `sloth-kernel` | OK |
| `sloth-eval` | FALLISCE: dipende (non opzionale) da `sloth-kernel-manifold` -> `wasmtime` |
| `sloth-export` | FALLISCE (stessa catena) |
| `sloth-core` | FALLISCE (stessa catena, via `sloth-eval`) |

Errore: `wasmtime 51.0.1` non trova `runtime::vm::sys::mmap` per wasm32 (E0432/E0433/E0599).

## Conclusione

`sloth-core` oggi **non** compila per wasm32. La causa non e' il codice di `sloth-core`:
`sloth-eval/Cargo.toml` dichiara `sloth-kernel-manifold` come dipendenza obbligatoria, mentre
`sloth-core` ha gia' una feature `manifold` opzionale che non basta a escluderlo.

## Strada proposta (non applicata: non rompere le dipendenze)

1. Rendere `sloth-kernel-manifold` opzionale in `sloth-eval` dietro la stessa feature `manifold`.
2. Verificare `cargo check --target wasm32-unknown-unknown -p sloth-core --no-default-features`.
3. Se serve il kernel booleano nel browser, valutare un kernel alternativo senza wasmtime
   (un runtime wasm dentro wasm e' fuori portata); `sloth-syntax`, `sloth-ir` e `sloth-kernel`
   (mesh, primitive) sono gia' utilizzabili per parsing, IR e tassellazione.
