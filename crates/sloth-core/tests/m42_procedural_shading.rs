// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-42: shading procedurale, maschere geometriche, cavita'/curvatura e texture su Field e Solid.

use sloth_core::{BuildOptions, build_source};

const SOLID_WHERE: &str = "sloth 1.2;
part A() {
    let base = paint(box(size: [10mm, 10mm, 10mm]), color: rgb(200, 200, 200));
    let reg = move(field_sphere(r: 4mm), by: [5mm, 5mm, 10mm]);
    paint_where(base, reg, color: rgb(20, 40, 220))
}
";

const FIELD_SHADING: &str = "sloth 1.2;
part B() {
    let s = smooth_union(
        field_cylinder(d: 14mm, h: 8mm),
        move(field_cylinder(d: 14mm, h: 8mm), by: [10mm, 0mm, 0mm]),
        k: 1mm
    );
    let g = gradient(s, from: rgb(220, 180, 140), to: rgb(140, 80, 50), axis: \"z\");
    let cav = paint_cavity(g, color: rgb(40, 20, 10), threshold: 0.05);
    let top = paint_by_normal(cav, dir: [0, 0, 1], angle: 35deg, color: rgb(250, 250, 255));
    field_to_solid(top, cell: 0.6mm)
}
";

const SOLID_GRAD_AND_CURV: &str = "sloth 1.2;
part C() {
    let b = gradient(box(size: [10mm, 10mm, 10mm]), from: rgb(30, 60, 90), to: rgb(90, 150, 210), p0: [0mm, 0mm, 0mm], p1: [10mm, 0mm, 10mm]);
    paint_curvature(b, color: rgb(240, 240, 240), convex: true, threshold: 0.1)
}
";

const NOISE_AND_WORLEY: &str = "sloth 1.2;
part N() {
    let f = paint_noise(field_cylinder(d: 12mm, h: 10mm), scale: 3mm, seed: 42, from: rgb(80, 50, 30), to: rgb(180, 130, 90));
    field_to_solid(f, cell: 0.8mm)
}
part W() {
    paint_worley(cylinder(d: 12mm, h: 10mm), scale: 3mm, seed: 7, from: rgb(40, 40, 40), to: rgb(200, 200, 200))
}
";

fn has(bytes: &[u8], needle: &str) -> bool {
    bytes.windows(needle.len()).any(|w| w == needle.as_bytes())
}

fn opts_3mf() -> BuildOptions {
    BuildOptions {
        export_3mf: true,
        ..Default::default()
    }
}

#[test]
fn m42_paint_where_on_solid_works() {
    let out = build_source("a.sloth", SOLID_WHERE, &opts_3mf());
    assert!(
        out.diagnostic_report.diagnostics.is_empty(),
        "{:?}",
        out.diagnostic_report.diagnostics
    );
    assert_eq!(out.extra_files.len(), 1);
    assert!(has(&out.extra_files[0].bytes, "#C8C8C8FF"));
    assert!(has(&out.extra_files[0].bytes, "#1428DCFF"));
}

#[test]
fn m42_field_gradient_cavity_and_normal_work() {
    let out = build_source("b.sloth", FIELD_SHADING, &opts_3mf());
    assert!(
        !out.diagnostic_report
            .diagnostics
            .iter()
            .any(|d| matches!(d.severity, sloth_diag::Severity::Error)),
        "{:?}",
        out.diagnostic_report.diagnostics
    );
    assert_eq!(out.extra_files.len(), 1);
    assert!(has(&out.extra_files[0].bytes, "#28140AFF"));
    assert!(has(&out.extra_files[0].bytes, "#FAFAFFFF"));
}

#[test]
fn m42_solid_gradient_and_curvature_work() {
    let out = build_source("c.sloth", SOLID_GRAD_AND_CURV, &opts_3mf());
    assert!(
        out.diagnostic_report.diagnostics.is_empty(),
        "{:?}",
        out.diagnostic_report.diagnostics
    );
    assert_eq!(out.extra_files.len(), 1);
    assert!(has(&out.extra_files[0].bytes, "#F0F0F0FF"));
}

#[test]
fn m42_noise_and_worley_are_deterministic() {
    let a = build_source("n.sloth", NOISE_AND_WORLEY, &opts_3mf());
    let b = build_source("n.sloth", NOISE_AND_WORLEY, &opts_3mf());
    assert!(
        a.diagnostic_report.diagnostics.is_empty(),
        "{:?}",
        a.diagnostic_report.diagnostics
    );
    assert_eq!(a.extra_files.len(), 2);
    assert_eq!(a.extra_files[0].bytes, b.extra_files[0].bytes);
    assert_eq!(a.extra_files[1].bytes, b.extra_files[1].bytes);
}
