// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-56 (Blocco 1): symmetric reale su Field, clip/cut_plane, grow/shrink/polar_pattern su Field,
//! inflate e crease/pinch.

use sloth_core::{BuildOptions, build_source};

fn ok(src: &str) {
    let out = build_source("m56.sloth", src, &BuildOptions::default());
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
fn m56_symmetric_real_union_on_negative_side_and_keep_side() {
    ok(r#"sloth 1.2;
part P() {
    let half = move(field_cylinder(d: 6mm, h: 8mm), by: [-5mm, 0mm, 0mm]);
    let sym = field_to_solid(symmetric(half, axis: "x", keep_side: false), cell: 0.6mm);
    let one = field_to_solid(half, cell: 0.6mm);
    assert volume(sym) > volume(one) * 1.6, "both sides";
    sym
}"#);
}

#[test]
fn m56_clip_and_move_preserve_bounds() {
    ok(r#"sloth 1.2;
part P() {
    let s = field_sphere(r: 6mm);
    let half = clip(s, normal: [0, 0, -1], offset: 0mm, keep: "below");
    let shifted = move(half, by: [0mm, 0mm, 0mm]);
    let sol = field_to_solid(shifted, cell: 0.5mm);
    assert volume(sol) > 200mm3 && volume(sol) < 600mm3, "half sphere";
    sol
}"#);
}

#[test]
fn m56_grow_shrink_polar_pattern_on_field() {
    ok(r#"sloth 1.2;
part P() {
    let base = field_cylinder(d: 6mm, h: 6mm);
    let bigger = grow(base, 1mm);
    let smaller = shrink(base, 1mm);
    assert volume(field_to_solid(bigger, cell: 0.6mm)) > volume(field_to_solid(smaller, cell: 0.6mm)), "grow > shrink";
    let arm = move(field_box(size: [6mm, 2mm, 4mm]), by: [4mm, 0mm, 0mm]);
    let star = polar_pattern(arm, count: 4, axis: "z");
    field_to_solid(union([base, star]), cell: 0.6mm)
}"#);
}

#[test]
fn m56_inflate_and_crease_sculpt_field() {
    ok(r#"sloth 1.2;
part P() {
    let cyl = field_cylinder(d: 12mm, h: 10mm);
    let mask_inf = move(field_sphere(r: 2.5mm), by: [6mm, 0mm, 0mm]);
    let inflated = inflate(cyl, mask_inf, 2mm, falloff: 1.5mm);
    let creased = crease(inflated, field_plane(normal: [0, 0, 1]), 1mm, width: 1.2mm);
    field_to_solid(creased, cell: 0.6mm)
}"#);
}
