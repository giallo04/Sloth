// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-46: Operazioni 2D avanzate (`fillet2d`, `chamfer2d`, `minkowski2d`, `voronoi2d`, `hatch`, `svg_path`).

use sloth_core::{BuildOptions, build_source};

fn ok(src: &str) {
    let out = build_source("m46.sloth", src, &BuildOptions::default());
    assert!(
        !out.diagnostic_report
            .diagnostics
            .iter()
            .any(|d| matches!(d.severity, sloth_diag::Severity::Error)),
        "{:?}",
        out.diagnostic_report.diagnostics
    );
}

#[test]
fn m46_fillet2d_chamfer2d_minkowski2d() {
    ok(r#"sloth 1.2;
part P1() {
    let r = rect([12mm, 12mm]);
    let f = fillet2d(r, 2mm, segments: 8);
    let c = chamfer2d(r, 2mm);
    let base = rect([8mm, 8mm]);
    let m = minkowski2d(base, circle(d: 4mm, segments: 12));
    assert area(f) < area(r) && area(c) < area(r), "fillet2d and chamfer2d trim corners";
    assert area(m) > area(base) && area(m) < area(r), "minkowski2d expands base with rounded corners";
    extrude(f, 4mm)
}
part P2() {
    let c = chamfer2d(rect([12mm, 12mm]), 2mm);
    extrude(c, 4mm)
}
part P3() {
    let m = minkowski2d(rect([8mm, 8mm]), circle(d: 4mm, segments: 12));
    extrude(m, 4mm)
}"#);
}

#[test]
fn m46_voronoi2d_and_hatch() {
    ok(r#"sloth 1.2;
part P1() {
    let b = rect([24mm, 24mm]);
    let v = voronoi2d(b, count: 8, seed: 42, wall: 2mm);
    assert area(v) > 10mm2 && area(v) < area(b), "voronoi2d walls";
    extrude(v, 3mm)
}
part P2() {
    let b = rect([20mm, 20mm]);
    let h = hatch(b, spacing: 5mm, angle: 45deg, width: 1.5mm, cross: true);
    assert area(h) > 10mm2 && area(h) < area(b), "hatch grid";
    extrude(h, 3mm)
}"#);
}

#[test]
fn m46_svg_path_to_polygon_and_extrude() {
    ok(r#"sloth 1.2;
part P() {
    let p = svg_path("M 0 0 L 12 0 L 12 6 C 12 10 8 12 0 12 Z", scale: 1, flip_y: false, segments: 6);
    let s = polygon(p);
    assert area(s) > 80mm2, "svg_path polygon area";
    extrude(s, 5mm)
}"#);
}
