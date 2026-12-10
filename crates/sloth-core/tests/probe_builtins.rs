// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Sonda dei builtin (M-25). Il file elenca una `part` per funzione.

use sloth_core::{BuildOptions, build_source};
use std::collections::BTreeMap;

const PROBE: &str = include_str!("probe_builtins.sloth");

/// Stampa tutti i diagnostici raggruppati per codice.
/// `cargo test -p sloth-core probe_report -- --ignored --nocapture`
#[test]
#[ignore = "report manuale della sonda"]
fn probe_report() {
    let out = build_source("probe_builtins.sloth", PROBE, &BuildOptions::default());
    let mut by_code: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for d in &out.diagnostic_report.diagnostics {
        by_code
            .entry(d.code.as_str())
            .or_default()
            .push(d.message.as_str());
    }
    for (code, msgs) in &by_code {
        println!("{code}: {}", msgs.len());
        for m in msgs {
            println!("    {m}");
        }
    }
    println!(
        "exit_code = {}, stl = {}",
        out.exit_code,
        out.stl_files.len()
    );
}

/// Criterio di chiusura di M-25: da abilitare (togliere `ignore`) a fine sprint.
#[test]
fn probe_has_no_unimplemented_builtins() {
    let out = build_source("probe_builtins.sloth", PROBE, &BuildOptions::default());
    let bad: Vec<_> = out
        .diagnostic_report
        .diagnostics
        .iter()
        .filter(|d| d.code.starts_with("FRM-E"))
        .map(|d| format!("{}: {}", d.code, d.message))
        .collect();
    assert!(
        bad.is_empty(),
        "errori nella sonda (builtin non implementati o chiamate non valide): {bad:?}"
    );
}
