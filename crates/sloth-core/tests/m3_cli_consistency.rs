// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Regressione: `torus` accetta `segments:` come `cylinder` e `sphere`,
//! e `box(w, d, h, align: ...)` funziona anche con argomenti nominati in 2.0.

use sloth_core::{BuildOptions, build_source};

fn non_dfam_errors(name: &str, source: &str) -> Vec<String> {
    let out = build_source(name, source, &BuildOptions::default());
    out.diagnostic_report
        .diagnostics
        .iter()
        .filter(|d| format!("{:?}", d.severity) == "Error" && !d.code.contains("-P0"))
        .map(|d| format!("{}: {}", d.code, d.message))
        .collect()
}

#[test]
fn torus_accepts_segments_argument() {
    let errs = non_dfam_errors(
        "torus_segs.sloth",
        "sloth 2.0;\npart P() { torus(10, 2, segments: 32) }",
    );
    assert!(errs.is_empty(), "unexpected errors: {errs:?}");
}

#[test]
fn box_three_positional_accepts_align() {
    let errs = non_dfam_errors(
        "box_3_align.sloth",
        "sloth 2.0;\npart P() { box(80, 44, 80, align: \"center\") }",
    );
    assert!(errs.is_empty(), "unexpected errors: {errs:?}");
}
