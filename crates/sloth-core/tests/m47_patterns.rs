// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-47: `hex_pattern`, `spherical_pattern`, `scatter_surface`, `surface_pattern`.

use sloth_core::{BuildOptions, build_source};

fn ok(src: &str) {
    let out = build_source("m47.sloth", src, &BuildOptions::default());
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
fn m47_hex_and_spherical_pattern() {
    ok(r#"sloth 1.2;
part P1() {
    let base = move(box([26mm, 24mm, 2mm]), by: [0mm, 0mm, 0mm]);
    let pins = hex_pattern(cylinder(d: 3mm, h: 6mm), 3, 3, 7mm, align: "center");
    assert volume(pins) > volume(cylinder(d: 3mm, h: 6mm)) * 8.0, "hex_pattern 9 copies";
    union([base, pins])
}
part P2() {
    let core = move(field_sphere(r: 7.5mm), by: [0mm, 0mm, 7mm]);
    let spikes = move(spherical_pattern(field_sphere(r: 2.2mm), 12, r: 6.5mm), by: [0mm, 0mm, 7mm]);
    let body = clip(union([core, spikes]), normal: [0, 0, -1], offset: 0mm, keep: "below");
    field_to_solid(body, cell: 0.6mm)
}"#);
}

#[test]
fn m47_scatter_surface_and_surface_pattern() {
    ok(r#"sloth 1.2;
part P1() {
    let host = box([16mm, 16mm, 10mm]);
    let frames = scatter_surface(host, 8, seed: 11, min_dist: 2mm);
    assert len(frames) >= 4, "scatter_surface frames";
    let studs = instances(cylinder(d: 2mm, h: 2mm), frames);
    trim(union([host, studs]), normal: [0, 0, -1], offset: 0mm, keep: "below")
}
part P2() {
    let host = box([16mm, 16mm, 10mm]);
    let bumps = surface_pattern(host, sphere(d: 2.5mm, align: "center"), 6, seed: 5, min_dist: 2.5mm);
    trim(union([host, bumps]), normal: [0, 0, -1], offset: 0mm, keep: "below")
}"#);
}
