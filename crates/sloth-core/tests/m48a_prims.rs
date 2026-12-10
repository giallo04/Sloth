// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-48a: primitive di campo (`field_box`, `field_cylinder`, `field_torus`, `field_capsule`).

use sloth_core::{BuildOptions, BuildOutput, build_source};

fn build(body: &str) -> BuildOutput {
    let src = format!("sloth 1.2;\npart P() {{\n{body}\n}}\n");
    build_source("m48a.sloth", &src, &BuildOptions::default())
}

fn ok(body: &str) {
    let o = build(body);
    assert!(
        o.exit_code == 0,
        "{}",
        o.diagnostic_report
            .diagnostics
            .iter()
            .map(|d| format!("{}: {}", d.code, d.message))
            .collect::<Vec<_>>()
            .join(" | ")
    );
}

fn code(body: &str) -> String {
    build(body)
        .diagnostic_report
        .diagnostics
        .iter()
        .map(|d| format!("{}: {}", d.code, d.message))
        .collect::<Vec<_>>()
        .join(" | ")
}

#[test]
fn m48a_box_volume_matches_the_solid() {
    ok(r#"
    let f = field_to_solid(field_box([10mm, 6mm, 4mm]), quality: "normal");
    let s = box([10mm, 6mm, 4mm]);
    assert volume(f) > volume(s) * 0.95, "field box too small";
    assert volume(f) < volume(s) * 1.05, "field box too big";
    s"#);
}

#[test]
fn m48a_rounded_box_has_less_volume() {
    ok(r#"
    let sharp = field_to_solid(field_box([10mm, 10mm, 10mm]), quality: "normal");
    let soft = field_to_solid(field_box([10mm, 10mm, 10mm], round: 3mm), quality: "normal");
    assert volume(soft) < volume(sharp), "round removes material";
    box([10mm, 10mm, 10mm])"#);
}

#[test]
fn m48a_cylinder_volume_and_axis() {
    ok(r#"
    let z = field_to_solid(field_cylinder(10mm, r: 4mm), quality: "normal");
    let x = field_to_solid(field_cylinder(10mm, r: 4mm, axis: "x"), quality: "normal");
    let c = cylinder(10mm, r: 4mm);
    assert volume(z) > volume(c) * 0.95, "cylinder too small";
    assert volume(z) < volume(c) * 1.05, "cylinder too big";
    assert volume(x) > volume(c) * 0.95, "x cylinder too small";
    assert volume(x) < volume(c) * 1.05, "x cylinder too big";
    c"#);
}

#[test]
fn m48a_torus_volume_matches_pappus() {
    // V = 2 pi^2 R r^2 = 2 * 9.8696 * 8 * 4 = 631.65 mm3: confronto con un toro di
    // riferimento costruito per rivoluzione.
    ok(r#"
    let t = field_to_solid(field_torus(8mm, 2mm), quality: "fine");
    let unit = volume(box([1mm, 1mm, 1mm]));
    assert volume(t) / unit > 631.65 * 0.95, "torus too small";
    assert volume(t) / unit < 631.65 * 1.05, "torus too big";
    box([10mm, 10mm, 10mm])"#);
}

#[test]
fn m48a_capsule_is_longer_than_its_sphere() {
    ok(r#"
    let cap = field_to_solid(field_capsule([0mm, 0mm, 0mm], [10mm, 0mm, 0mm], r: 2mm), quality: "normal");
    let sph = field_to_solid(field_sphere(r: 2mm), quality: "normal");
    assert volume(cap) > volume(sph) * 2, "capsule longer than sphere";
    box([10mm, 10mm, 10mm])"#);
}

#[test]
fn m48a_bad_parameters_have_codes() {
    assert!(
        code(r#"let f = field_to_solid(field_torus(2mm, 3mm)); box([1mm, 1mm, 1mm])"#)
            .contains("E5332")
    );
    assert!(
        code(r#"let f = field_to_solid(field_cylinder(4mm, r: 1mm, axis: "w")); box([1mm, 1mm, 1mm])"#)
            .contains("E4013")
    );
    assert!(
        code(r#"let f = field_to_solid(field_box([4mm, 4mm, 4mm], round: 3mm)); box([1mm, 1mm, 1mm])"#)
            .contains("E5332")
    );
}

#[test]
fn m48a_plane_alone_is_rejected() {
    let c = code(r#"let f = field_to_solid(field_plane([0mm, 0mm, 1mm])); box([1mm, 1mm, 1mm])"#);
    assert!(
        c.contains("unbounded") || c.contains("E5332") || c.contains("E4010"),
        "{c}"
    );
}
