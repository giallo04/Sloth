// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-54: percorsi chiusi e `quality:` su `pipe(r_end:)`, sezione ellittica su `pipe` e `field_tube`.

use sloth_core::{BuildOptions, build_source};

fn ok(src: &str) {
    let out = build_source("m54_tubes.sloth", src, &BuildOptions::default());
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
fn m54_closed_tapered_pipe_and_quality() {
    ok(r#"sloth 1.2;
part P() {
    let loop_p = path([[0mm, 0mm, 1mm], [12mm, 0mm, 1mm], [12mm, 12mm, 1mm], [0mm, 12mm, 1mm]], closed: true);
    let s = pipe(loop_p, r: 2.5mm, r_end: 1.5mm, quality: "draft");
    let clipped = trim(s, normal: [0, 0, -1], offset: 0mm, keep: "below");
    assert volume(clipped) > 100mm3, "closed tapered pipe";
    clipped
}"#);
}

#[test]
fn m54_elliptical_pipe_and_field_tube() {
    ok(r#"sloth 1.2;
part P() {
    let p1 = path([[0mm, 0mm, 0mm], [0mm, 0mm, 12mm]]);
    let s1 = pipe(p1, rx: 4mm, ry: 1.8mm);
    let bb1 = bbox(s1);
    assert bb1.size.x > bb1.size.y * 1.5, "elliptical pipe wider in X";

    let p2 = path([[15mm, 0mm, 0mm], [15mm, 0mm, 14mm]]);
    let ft = field_tube(p2, rx: 4mm, ry: 1.5mm, rx_end: 2mm, ry_end: 0.8mm);
    let s2 = field_to_solid(clip(ft, normal: [0, 0, -1], offset: 0mm, keep: "below"), cell: 0.6mm);
    let bb2 = bbox(s2);
    assert bb2.size.x > bb2.size.y * 1.5, "elliptical field_tube wider in X";
    let base = move(box([24mm, 6mm, 2mm]), by: [-5mm, -3mm, 0mm]);
    union([base, s1, s2])
}"#);
}
