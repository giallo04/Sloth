// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! D-57: `check` e `build` passano dallo stesso front end e le riscritture girano nell'ordine
//! fissato (forme brevi, poi unità implicite).

use sloth_core::{BuildOptions, build_source, check_source};
use sloth_diag::Severity;

fn check_errors(src: &str) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = check_source("t.sloth", src, false, false)
        .report
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| (d.code.to_string(), d.message.clone()))
        .collect();
    v.sort();
    v
}

/// Come per gli altri test di M2: i codici `FRM-P` sono regole DFAM di `build`, non del front end.
fn build_errors(src: &str) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = build_source("t.sloth", src, &BuildOptions::default())
        .diagnostic_report
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error && !d.code.starts_with("FRM-P"))
        .map(|d| (d.code.to_string(), d.message.clone()))
        .collect();
    v.sort();
    v
}

/// Sorgenti che falliscono nel front end: `check` e `build` devono dare gli stessi errori.
const FRONT_END_FAILURES: &[&str] = &[
    // parsing
    "sloth 2.0;\npart A() { sphere(r: 2 }\n",
    // risoluzione
    "sloth 2.0;\npart A() { no_such_function(3) }\n",
    // unità implicite in conflitto (E4016)
    "sloth 2.0;\npart A() { let a = 5; sphere(r: a).rotate(by: [0, 0, a]) }\n",
    // tipi
    "sloth 2.0;\npart A() { sphere(r: 5mm + 30deg) }\n",
    // forma 1.x
    "sloth 1.2;\npart A() { no_such_function(3mm) }\n",
];

#[test]
fn d57_check_and_build_agree_on_front_end_errors() {
    for src in FRONT_END_FAILURES {
        let c = check_errors(src);
        assert!(
            !c.is_empty(),
            "il sorgente doveva fallire nel front end:\n{src}"
        );
        assert_eq!(c, build_errors(src), "check e build divergono per:\n{src}");
    }
}

#[test]
fn d57_sugar_then_units_on_the_same_file() {
    // `.at(...)` e `.color(...)` (forme brevi) con numeri senza unità (unità implicite):
    // se i due passi girassero in ordine inverso o solo in uno dei due comandi,
    // uno tra `check` e `build` segnalerebbe errori.
    let src = "sloth 2.0;\npart A() { sphere(r: 2.8).at(14, -2.5, 16.5).color(#8a6242) }\n";
    assert!(check_errors(src).is_empty(), "{:?}", check_errors(src));
    assert!(build_errors(src).is_empty(), "{:?}", build_errors(src));
}

#[test]
fn d57_passes_order_is_declared() {
    assert_eq!(sloth_lower::PASSES, ["sugar", "units"]);
}
