//! Sonda dei builtin (M-25). Il file elenca una `part` per funzione.

use forma_core::{BuildOptions, build_source};
use std::collections::BTreeMap;

const PROBE: &str = include_str!("probe_builtins.forma");

/// Stampa tutti i diagnostici raggruppati per codice.
/// `cargo test -p forma-core probe_report -- --ignored --nocapture`
#[test]
#[ignore = "report manuale della sonda"]
fn probe_report() {
    let out = build_source("probe_builtins.forma", PROBE, &BuildOptions::default());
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
#[ignore = "abilitare quando UNIMPLEMENTED è vuota"]
fn probe_has_no_unimplemented_builtins() {
    let out = build_source("probe_builtins.forma", PROBE, &BuildOptions::default());
    let bad: Vec<_> = out
        .diagnostic_report
        .diagnostics
        .iter()
        .filter(|d| d.code == "FRM-E9910")
        .map(|d| d.message.clone())
        .collect();
    assert!(bad.is_empty(), "builtin non implementati: {bad:?}");
}
