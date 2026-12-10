// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-56 (Blocco 2): operazioni sui percorsi, metaball, skin_path, field_skeleton e curve_deform.

use sloth_core::{BuildOptions, build_source};

fn ok(src: &str) {
    let out = build_source("m56b.sloth", src, &BuildOptions::default());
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
fn m56_path_queries_and_transforms() {
    ok(r#"sloth 1.2;
part P() {
    let p = path([[0mm, 0mm, 0mm], [10mm, 0mm, 0mm], [10mm, 10mm, 0mm]]);
    assert path_length(p) == 20mm, "length";
    let mid = point_at(p, 0.5);
    assert mid.x == 10mm && mid.y == 0mm, "point_at 0.5";
    let t0 = tangent_at(p, 0.25);
    assert t0.x > 0.99, "tangent_at first seg";
    let rev = reverse(p);
    let p0_rev = point_at(rev, 0.0);
    assert p0_rev.x == 10mm && p0_rev.y == 10mm, "reverse";
    let res = resample(p, 5);
    assert path_length(res) == 20mm, "resample preserves length";
    let sub = trim_path(p, 0.25, 0.75);
    assert path_length(sub) == 10mm, "trim_path length";
    let halves = split_path(p, 0.5);
    assert len(halves) == 2, "split_path count";
    assert path_length(halves[0]) == 10mm && path_length(halves[1]) == 10mm, "split_path halves";
    box(10mm)
}"#);
}

#[test]
fn m56_metaball_fuses_spheres() {
    ok(r#"sloth 1.2;
part P() {
    let mb = metaball(
        [[0mm, 0mm, 4mm], [5mm, 0mm, 4mm], [2.5mm, 4mm, 4mm]],
        r: 4mm,
        k: 2mm
    );
    let s = field_to_solid(clip(mb, normal: [0, 0, -1], offset: 0mm, keep: "below"), cell: 0.6mm);
    assert component_count(s) == 1, "single fused body";
    assert volume(s) > 100mm3, "non-trivial volume";
    s
}"#);
}

#[test]
fn m56_skin_path_and_field_skeleton() {
    ok(r#"sloth 1.2;
part P() {
    let branch1 = path([[0mm, 0mm, 0mm], [0mm, 0mm, 10mm]]);
    let branch2 = path([[0mm, 0mm, 6mm], [6mm, 0mm, 12mm]]);
    let sk = skin_path([branch1, branch2], r: 2.5mm, k: 1mm);
    let s1 = field_to_solid(clip(sk, normal: [0, 0, -1], offset: 0mm, keep: "below"), cell: 0.6mm);
    assert component_count(s1) == 1, "skin_path fused";

    let g = field_skeleton(
        [[15mm, 0mm, 0mm], [15mm, 0mm, 10mm], [21mm, 0mm, 14mm], [10mm, 0mm, 14mm]],
        [3mm, 2.2mm, 1.5mm, 1.5mm],
        [[0, 1], [1, 2], [1, 3]],
        k: 1mm
    );
    let s2 = field_to_solid(clip(g, normal: [0, 0, -1], offset: 0mm, keep: "below"), cell: 0.6mm);
    assert component_count(s2) == 1, "field_skeleton fused";
    union([s1, s2])
}"#);
}

#[test]
fn m56_curve_deform_bends_cylinder_along_path() {
    ok(r#"sloth 1.2;
part P() {
    let cyl = move(field_cylinder(r: 2.5mm, h: 16mm), by: [0mm, 0mm, 8mm]);
    let spine = path([[0mm, 0mm, 0mm], [0mm, 0mm, 8mm], [6mm, 0mm, 14mm]]);
    let bent = curve_deform(cyl, spine, axis: "z");
    let s = field_to_solid(clip(bent, normal: [0, 0, -1], offset: 0mm, keep: "below"), cell: 0.6mm);
    let bb = bbox(s);
    assert bb.max.x > 4mm, "bent reaches +X along curve";
    assert volume(s) > 100mm3, "non-trivial volume";
    s
}"#);
}
