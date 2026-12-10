// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-62: `estimate` (dry-run): stima di celle e triangoli senza meshing.

use sloth_core::{BuildOptions, build_source};

fn src(body: &str) -> String {
    format!("sloth 1.2;\npart P() {{ {body} }}\n")
}

const CASES: [&str; 3] = [
    "field_to_solid(field_sphere(r: 10mm), cell: 1mm)",
    "field_to_solid(field_sphere(r: 10mm), cell: 0.5mm)",
    "field_to_solid(smooth_union(move(field_sphere(r: 5mm), by: [-4mm, 0mm, 0mm]), move(field_sphere(r: 5mm), by: [4mm, 0mm, 0mm]), k: 2mm), cell: 0.5mm)",
];

fn dry(s: &str, max_cells: usize) -> sloth_core::BuildOutput {
    let mut o = BuildOptions {
        dry_run: true,
        ..Default::default()
    };
    o.limits.max_cells = max_cells;
    build_source("e.sloth", s, &o)
}

#[test]
fn m62_estimate_is_within_factor_of_real_triangles() {
    for c in CASES {
        let s = src(c);
        let est = dry(&s, 8_000_000);
        assert!(est.stl_files.is_empty());
        let f = &est.estimates[0].fields[0];
        let real = build_source("r.sloth", &s, &BuildOptions::default());
        let tris = (real.stl_files[0].bytes.len() - 84) / 50;
        let ratio = f.est_triangles as f64 / tris as f64;
        eprintln!(
            "CALIB {c}: stima {} reali {tris} rapporto {ratio:.2}",
            f.est_triangles
        );
        assert!((0.5..=2.0).contains(&ratio), "{c}: rapporto {ratio}");
    }
}

#[test]
fn m62_estimate_flags_limit_without_error() {
    let est = dry(&src(CASES[1]), 1000);
    assert!(est.estimates[0].fields[0].exceeds_limit);
    assert!(
        !est.diagnostic_report
            .diagnostics
            .iter()
            .any(|d| d.code == "FRM-E5330"),
        "{:?}",
        est.diagnostic_report.diagnostics
    );
}

#[test]
fn m62_estimate_is_deterministic() {
    let a = dry(&src(CASES[2]), 8_000_000);
    let b = dry(&src(CASES[2]), 8_000_000);
    assert_eq!(a.estimates, b.estimates);
}
