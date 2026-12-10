// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-48d: campi di rumore (`field_noise`, `field_worley`).

use sloth_core::{BuildOptions, BuildOutput, build_source};

fn build(body: &str) -> BuildOutput {
    let src = format!("sloth 1.2;\npart P() {{\n{body}\n}}\n");
    build_source("m48d.sloth", &src, &BuildOptions::default())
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
fn m48d_noise_cuts_the_box_and_depends_on_seed() {
    ok(r#"
    let b = field_box([10mm, 10mm, 10mm]);
    let n1 = field_to_solid(intersection([b, field_noise(3mm, seed: 1)]), quality: "normal");
    let n2 = field_to_solid(intersection([b, field_noise(3mm, seed: 2)]), quality: "normal");
    let n1b = field_to_solid(intersection([b, field_noise(3mm, seed: 1)]), quality: "normal");
    let full = box([10mm, 10mm, 10mm]);
    assert volume(n1) < volume(full) * 0.9, "noise removes material";
    assert volume(n1) > volume(full) * 0.1, "noise keeps material";
    assert volume(n1) == volume(n1b), "same seed, same volume";
    assert volume(n1) != volume(n2), "different seed, different volume";
    full"#);
}

#[test]
fn m48d_worley_pores_grow_with_r() {
    ok(r#"
    let b = field_box([10mm, 10mm, 10mm]);
    let s1 = field_to_solid(b - (field_worley(4mm, seed: 1, r: 1mm)), quality: "normal");
    let s2 = field_to_solid(b - (field_worley(4mm, seed: 1, r: 1.5mm)), quality: "normal");
    let full = box([10mm, 10mm, 10mm]);
    assert volume(s1) < volume(full), "pores remove material";
    assert volume(s2) < volume(s1), "bigger pores remove more";
    full"#);
}

#[test]
fn m48d_seed_is_required_and_unbounded_alone_is_rejected() {
    let o = build(r#"let f = field_noise(3mm); box([1mm, 1mm, 1mm])"#);
    assert!(diags(&o).contains("E5313"), "{}", diags(&o));
    let o = build(
        r#"let f = field_to_solid(field_worley(3mm, seed: 1, r: 1mm)); box([1mm, 1mm, 1mm])"#,
    );
    assert!(o.exit_code != 0, "{}", diags(&o));
}

#[test]
fn m48d_bad_parameters_have_codes() {
    let o = build(r#"let f = field_worley(3mm, seed: 1, r: 0mm); box([1mm, 1mm, 1mm])"#);
    assert!(diags(&o).contains("E5332"), "{}", diags(&o));
}
