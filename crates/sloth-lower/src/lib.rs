// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Abbassamento della sintassi di `sloth 2.0;` (D-57).
//!
//! Riscritture dell'AST che girano dopo il parsing e **prima** del risolutore, così che
//! risolutore, type checker e valutatore vedano la stessa forma lunga della 1.x (stesso
//! `ir_hash`):
//!
//! 1. [`sugar`]: forme brevi (`.at`, `.color`, `#colore`, `rows`, `sym`, `soft`/`hard`, ...);
//! 2. [`units`]: unità implicite per file (RFC A1).
//!
//! L'ordine conta: le unità si inferiscono sull'AST già riscritto dalle forme brevi.
//! Chi orchestra il front end (oggi `sloth-core`) deve chiamare i due passi in quest'ordine;
//! [`PASSES`] lo rende esplicito e testabile.

mod ast_build;
mod intent;
mod repeat;
mod selectors;
pub mod sugar;
pub mod units;

/// Nomi dei passi, nell'ordine in cui devono girare.
pub const PASSES: [&str; 2] = ["sugar", "units"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sugar_runs_before_units() {
        assert_eq!(PASSES, ["sugar", "units"]);
    }
}
