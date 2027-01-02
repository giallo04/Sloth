// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! US-09 / US-15: `repeat` equivale ai pattern 1.x; gli alias avvisano con `SLO-D0001`.

use sloth_core::{BuildOptions, build_source, check_source};

fn src(body: &str) -> String {
    format!("sloth 2.0;\npart P {{\n    {body}\n}}\n")
}

fn codes(body: &str) -> Vec<String> {
    check_source("t.sloth", &src(body), false, false)
        .report
        .diagnostics
        .into_iter()
        .map(|d| d.code)
        .collect()
}

fn hash(body: &str) -> String {
    let out = build_source("t.sloth", &src(body), &BuildOptions::default());
    let parts = &out.project_report.parts;
    assert!(!parts.is_empty(), "{:?}", out.diagnostic_report.diagnostics);
    parts
        .iter()
        .map(|p| p.ir_hash.clone())
        .collect::<Vec<_>>()
        .join(",")
}

#[test]
fn around_matches_polar_pattern() {
    assert_eq!(
        hash("cylinder(5, d: 3).at(10).repeat(6, around: z)"),
        hash("polar_pattern(cylinder(5, d: 3).at(10), 6, axis: \"z\")"),
    );
}

#[test]
fn grid_matches_grid_pattern() {
    assert_eq!(
        hash("box(5).repeat(4, 3, step: [12, 12])"),
        hash("grid_pattern(box(5), 4, 3, 12, 12)"),
    );
}

#[test]
fn two_layouts_are_an_error() {
    let c = codes("box(5).repeat(4, around: z, step: [10, 0, 0])");
    assert!(c.iter().any(|c| c == "SLO-E2016"), "{c:?}");
}

#[test]
fn surface_needs_seed() {
    let c = codes("box(1).repeat(4, on: box(20))");
    assert!(c.iter().any(|c| c == "SLO-E2016"), "{c:?}");
}

#[test]
fn deprecated_alias_warns_and_canonical_does_not() {
    let c = codes("polar_pattern(box(2).at(10), 4)");
    assert!(c.iter().any(|c| c == "SLO-D0001"), "{c:?}");
    let c = codes("box(2).at(10).repeat(4, around: z)");
    assert!(!c.iter().any(|c| c == "SLO-D0001"), "{c:?}");
}
