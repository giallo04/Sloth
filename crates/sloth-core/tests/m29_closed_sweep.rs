// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-29: `sweep` e `pipe` lungo percorsi chiusi (toro, senza tappi).
//! I diagnostici DFAM (`-P0`) non riguardano la geometria e si ignorano.

use sloth_core::{BuildOptions, build_source};

const LOOP: &str = r#"spline([[10mm, 0mm, 0mm], [0mm, 10mm, 3mm], [-10mm, 0mm, 0mm], [0mm, -10mm, 3mm]], closed: true, segments: 16)"#;

fn src(body: &str) -> String {
    format!("sloth 1.2;\n\npart T() {{\n    {body}\n}}\n")
}

fn errors(source: &str) -> Vec<String> {
    let out = build_source("t.sloth", source, &BuildOptions::default());
    out.diagnostic_report
        .diagnostics
        .iter()
        .filter(|d| format!("{:?}", d.severity) == "Error" && !d.code.contains("-P0"))
        .map(|d| format!("{}: {}", d.code, d.message))
        .collect()
}

fn stl(body: &str) -> Vec<(String, Vec<u8>)> {
    let source = src(body);
    let out = build_source("t.sloth", &source, &BuildOptions::default());
    let e = errors(&source);
    assert!(e.is_empty(), "errori non DFAM: {e:?}");
    assert!(!out.stl_files.is_empty(), "nessun STL prodotto");
    out.stl_files
        .iter()
        .map(|f| (f.file_name.clone(), f.bytes.clone()))
        .collect()
}

#[test]
fn pipe_along_a_closed_spline_builds_and_is_reproducible() {
    let body = format!("pipe({LOOP}, d: 3mm)");
    assert_eq!(stl(&body), stl(&body));
}

#[test]
fn sweep_along_a_closed_spline_accepts_a_full_turn_twist() {
    let plain = format!("sweep(rect([4mm, 2mm]), {LOOP})");
    let twisted = format!("sweep(rect([4mm, 2mm]), {LOOP}, twist: 360deg)");
    assert_ne!(stl(&plain), stl(&twisted));
}

#[test]
fn sweep_along_a_closed_spline_rejects_partial_twist_and_scale() {
    let twist = errors(&src(&format!(
        "sweep(rect([4mm, 2mm]), {LOOP}, twist: 90deg)"
    )));
    assert!(twist.iter().any(|e| e.contains("E5310")), "{twist:?}");
    let scale = errors(&src(&format!("sweep(rect([4mm, 2mm]), {LOOP}, scale: 2)")));
    assert!(scale.iter().any(|e| e.contains("E5310")), "{scale:?}");
}
