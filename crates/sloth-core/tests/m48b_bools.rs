// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-48b: booleane fra campi (esatte e lisce).

use sloth_core::{BuildOptions, BuildOutput, build_source};

fn build(body: &str) -> BuildOutput {
    let src = format!("sloth 1.2;\npart P() {{\n{body}\n}}\n");
    build_source("m48b.sloth", &src, &BuildOptions::default())
}

fn diags(o: &BuildOutput) -> String {
    o.diagnostic_report
        .diagnostics
        .iter()
        .map(|d| format!("{}: {}", d.code, d.message))
        .collect::<Vec<_>>()
        .join(" | ")
}

fn ok(body: &str) {
    let o = build(body);
    assert!(o.exit_code == 0, "{}", diags(&o));
}

fn code(body: &str) -> String {
    diags(&build(body))
}

#[test]
fn m48b_half_space_cuts_the_box_in_half() {
    ok(r#"
    let half = field_to_solid(intersection([field_box([10mm, 10mm, 10mm]), field_plane([0mm, 0mm, 1mm])]), quality: "normal");
    let full = box([10mm, 10mm, 10mm]);
    assert volume(half) > volume(full) * 0.47, "half too small";
    assert volume(half) < volume(full) * 0.53, "half too big";
    full"#);
}

#[test]
fn m48b_union_and_subtract_change_volume() {
    ok(r#"
    let s = field_sphere(r: 5mm);
    let t = move(field_sphere(r: 5mm), by: [5mm, 0mm, 0mm]);
    let one = field_to_solid(s, quality: "normal");
    let both = field_to_solid(union([s, t]), quality: "normal");
    let cut = field_to_solid(s - t, quality: "normal");
    assert volume(both) > volume(one), "union adds material";
    assert volume(cut) < volume(one), "subtract removes material";
    box([10mm, 10mm, 10mm])"#);
}

#[test]
fn m48b_smooth_results_are_never_larger_than_exact() {
    ok(r#"
    let b = field_box([10mm, 10mm, 10mm]);
    let s = field_sphere(r: 6mm);
    let exact = field_to_solid(intersection([b, s]), quality: "normal");
    let soft = field_to_solid(smooth_intersection(b, s, k: 3mm), quality: "normal");
    assert volume(soft) < volume(exact), "smooth intersection is smaller";
    assert volume(soft) > volume(exact) * 0.7, "smooth intersection too small";
    let c = move(field_sphere(r: 4mm), by: [5mm, 5mm, 5mm]);
    let sub = field_to_solid(b - c, quality: "normal");
    let ssub = field_to_solid(smooth_difference(b, c, k: 3mm), quality: "normal");
    assert volume(ssub) < volume(sub), "smooth difference is smaller";
    box([10mm, 10mm, 10mm])"#);
}

#[test]
fn m48b_bad_parameters_have_codes() {
    let c = code(
        r#"let f = field_to_solid(smooth_intersection(field_sphere(r: 3mm), field_sphere(r: 2mm), k: 0mm)); box([1mm, 1mm, 1mm])"#,
    );
    assert!(c.contains("E5332"), "{c}");
}

#[test]
fn m48b_two_planes_are_unbounded() {
    let c = code(
        r#"let f = field_to_solid(intersection([field_plane([0mm, 0mm, 1mm]), field_plane([1mm, 0mm, 0mm])])); box([1mm, 1mm, 1mm])"#,
    );
    assert!(c.contains("unbounded") || c.contains("E5332"), "{c}");
}
