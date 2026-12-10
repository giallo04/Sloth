// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-54d: `sweep(..., guide:)` con guide rail.

use sloth_core::{BuildOptions, build_source};

const PATH: &str = "path([[0mm, 0mm, 0mm], [0mm, 0mm, 20mm]])";

fn src(expr: &str) -> String {
    format!("sloth 1.2;\npart P() {{ {expr} }}\n")
}

fn codes(s: &str) -> Vec<String> {
    build_source("g.sloth", s, &BuildOptions::default())
        .diagnostic_report
        .diagnostics
        .iter()
        .map(|d| d.code.to_string())
        .collect()
}

#[test]
fn m54d_guided_sweep_builds_and_differs_from_plain() {
    let g = src(&format!(
        "sweep(rect([4mm, 4mm]), {PATH}, guide: path([[10mm, 0mm, 0mm], [20mm, 0mm, 20mm]]))"
    ));
    let p = src(&format!("sweep(rect([4mm, 4mm]), {PATH})"));
    let o = BuildOptions::default();
    let a = build_source("g.sloth", &g, &o);
    let b = build_source("p.sloth", &p, &o);
    assert!(
        !codes(&g).iter().any(|c| c.starts_with("FRM-E")),
        "{:?}",
        a.diagnostic_report.diagnostics
    );
    assert_eq!(a.stl_files.len(), 1);
    assert_ne!(a.stl_files[0].bytes, b.stl_files[0].bytes);
}

#[test]
fn m54d_guided_sweep_is_deterministic() {
    let g = src(&format!(
        "sweep(rect([4mm, 4mm]), {PATH}, guide: path([[10mm, 0mm, 0mm], [20mm, 0mm, 20mm]]))"
    ));
    let o = BuildOptions::default();
    let a = build_source("g.sloth", &g, &o);
    let b = build_source("g.sloth", &g, &o);
    assert_eq!(a.stl_files[0].bytes, b.stl_files[0].bytes);
}

#[test]
fn m54d_guide_starting_on_the_path_is_an_error() {
    let g = src(&format!(
        "sweep(rect([4mm, 4mm]), {PATH}, guide: path([[0mm, 0mm, 0mm], [5mm, 0mm, 20mm]]))"
    ));
    assert!(codes(&g).iter().any(|c| c.starts_with("FRM-E")));
}

#[test]
fn m54d_guided_loft_builds_and_is_deterministic() {
    let s = src(
        "loft([circle(d: 10mm), circle(d: 10mm)], h: 20mm, guide: path([[8mm, 0mm, 0mm], [12mm, 0mm, 20mm]]))",
    );
    let o = BuildOptions::default();
    let a = build_source("l.sloth", &s, &o);
    let b = build_source("l.sloth", &s, &o);
    assert!(
        !codes(&s).iter().any(|c| c.starts_with("FRM-E")),
        "{:?}",
        a.diagnostic_report.diagnostics
    );
    assert_eq!(a.stl_files.len(), 1);
    assert_eq!(a.stl_files[0].bytes, b.stl_files[0].bytes);
}

#[test]
fn m54d_guided_loft_differs_from_plain() {
    let g = src(
        "loft([circle(d: 10mm), circle(d: 10mm)], h: 20mm, guide: path([[8mm, 0mm, 0mm], [12mm, 0mm, 20mm]]))",
    );
    let p = src("loft([circle(d: 10mm), circle(d: 10mm)], h: 20mm)");
    let o = BuildOptions::default();
    let a = build_source("g.sloth", &g, &o);
    let b = build_source("p.sloth", &p, &o);
    assert_ne!(a.stl_files[0].bytes, b.stl_files[0].bytes);
}
