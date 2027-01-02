// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Regressione: `capsule` da sola deve essere sempre chiusa 2-manifold senza auto-intersezioni
//! in `sloth 1.2;` e `sloth 2.0;`, per varie dimensioni e rotazioni.

use sloth_core::{BuildOptions, build_source};

fn check_closed(name: &str, source: &str) {
    let out = build_source(name, source, &BuildOptions::default());
    let errs: Vec<String> = out
        .diagnostic_report
        .diagnostics
        .iter()
        .filter(|d| format!("{:?}", d.severity) == "Error" && !d.code.contains("-P0"))
        .map(|d| format!("{}: {}", d.code, d.message))
        .collect();
    assert!(errs.is_empty(), "{name}: unexpected errors: {errs:?}");
    assert_eq!(out.stl_files.len(), 1, "{name}: expected 1 STL output");
}

#[test]
fn capsule_is_closed_in_1_2_and_2_0_across_sizes_and_rotations() {
    let cases = [
        (
            "cap_20_2_v2.sloth",
            "sloth 2.0;\npart P() { capsule(h: 20, r: 2) }",
        ),
        (
            "cap_30_5_v2.sloth",
            "sloth 2.0;\npart P() { capsule(h: 30, r: 5) }",
        ),
        (
            "cap_20_d4_v12.sloth",
            "sloth 1.2;\npart P() { capsule(h: 20mm, d: 4mm) }",
        ),
        (
            "cap_sphere_limit.sloth",
            "sloth 2.0;\npart P() { capsule(h: 10, r: 5) }",
        ),
        (
            "cap_rotated.sloth",
            "sloth 2.0;\npart P() { capsule(h: 24, r: 3).rotate(by: [35, 20, 15]) }",
        ),
        (
            "cap_bottom.sloth",
            "sloth 2.0;\npart P() { capsule(h: 18, r: 3, align: \"bottom\") }",
        ),
    ];
    for (name, src) in cases {
        check_closed(name, src);
    }
}
