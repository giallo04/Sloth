// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-48e: `linear_pattern`, `symmetric` su `Field` e `lattice` graduato.

use sloth_core::{BuildOptions, BuildOutput, build_source};

fn build(body: &str) -> BuildOutput {
    let src = format!("sloth 1.2;\npart P() {{\n{body}\n}}\n");
    build_source("m48e.sloth", &src, &BuildOptions::default())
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

#[test]
fn m48e_repeat_multiplies_the_volume() {
    ok(r#"
    let one = field_to_solid(field_sphere(r: 2mm), quality: "draft");
    let row = field_to_solid(linear_pattern(field_sphere(r: 2mm), count: 3, step: [8mm, 0mm, 0mm]), quality: "draft");
    let single = field_to_solid(linear_pattern(field_sphere(r: 2mm), count: 1, step: [8mm, 0mm, 0mm]), quality: "draft");
    assert volume(row) > volume(one) * 2.5, "three copies";
    assert volume(row) < volume(one) * 3.5, "no more than three";
    assert volume(single) == volume(one), "count 1 is the identity";
    one"#);
}

#[test]
fn m48e_repeat_chains_over_axes() {
    ok(r#"
    let one = field_to_solid(field_sphere(r: 2mm), quality: "draft");
    let row = linear_pattern(field_sphere(r: 2mm), count: 2, step: [8mm, 0mm, 0mm]);
    let grid = field_to_solid(linear_pattern(row, count: 2, step: [0mm, 8mm, 0mm]), quality: "draft");
    assert volume(grid) > volume(one) * 3.4, "four copies";
    assert volume(grid) < volume(one) * 4.6, "no more than four";
    one"#);
}

#[test]
fn m48e_mirror_doubles_and_rejects_empty_side() {
    ok(r#"
    let half = move(field_sphere(r: 2mm), by: [3mm, 0mm, 0mm]);
    let one = field_to_solid(half, quality: "draft");
    let both = field_to_solid(symmetric(half, axis: "x"), quality: "draft");
    assert volume(both) > volume(one) * 1.6, "mirrored copy";
    assert volume(both) < volume(one) * 2.4, "only one mirrored copy";
    one"#);
    let o = build(
        r#"let f = field_to_solid(symmetric(move(field_sphere(r: 1mm), by: [-5mm, 0mm, 0mm])), quality: "draft"); box([1mm, 1mm, 1mm])"#,
    );
    assert!(o.exit_code != 0, "{}", diags(&o));
}

#[test]
fn m48e_graded_lattice_sits_between_thin_and_thick() {
    ok(r#"
    let thin = lattice(sphere(d: 12mm), period: 6mm, thickness: 1mm, quality: "draft");
    let thick = lattice(sphere(d: 12mm), period: 6mm, thickness: 3mm, quality: "draft");
    let grad = lattice(sphere(d: 12mm), period: 6mm, thickness: 1mm, thickness_end: 3mm, grade_from: -6mm, grade_to: 6mm, quality: "draft");
    let same = lattice(sphere(d: 12mm), period: 6mm, thickness: 1mm, thickness_end: 1mm, grade_from: -6mm, grade_to: 6mm, quality: "draft");
    assert volume(grad) > volume(thin), "thicker than the thin lattice";
    assert volume(grad) < volume(thick), "thinner than the thick lattice";
    assert volume(same) == volume(thin), "equal thickness is the plain lattice";
    grad"#);
}

#[test]
fn m48e_grade_parameters_are_checked() {
    let o = build(r#"lattice(sphere(d: 10mm), period: 5mm, thickness: 1mm, thickness_end: 2mm)"#);
    assert!(diags(&o).contains("E5313"), "{}", diags(&o));
    let o = build(
        r#"lattice(sphere(d: 10mm), period: 5mm, thickness: 1mm, grade_from: 0mm, grade_to: 5mm)"#,
    );
    assert!(diags(&o).contains("E5313"), "{}", diags(&o));
    let o = build(
        r#"lattice(sphere(d: 10mm), period: 5mm, thickness: 1mm, thickness_end: 2mm, grade_axis: "w", grade_from: 0mm, grade_to: 5mm)"#,
    );
    assert!(diags(&o).contains("E4013"), "{}", diags(&o));
}
