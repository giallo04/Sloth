// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-31a: `refine(s, max_edge)`.

use sloth_core::{BuildOptions, BuildOutput, build_source};

fn build(body: &str) -> BuildOutput {
    let src = format!("sloth 1.2;\npart P() {{\n{body}\n}}\n");
    build_source("m31a.sloth", &src, &BuildOptions::default())
}

fn diags(o: &BuildOutput) -> String {
    o.diagnostic_report
        .diagnostics
        .iter()
        .map(|d| format!("{}: {}", d.code, d.message))
        .collect::<Vec<_>>()
        .join(" | ")
}

#[test]
fn m31a_refine_keeps_the_shape() {
    let o = build(
        r#"
    let b = box([10mm, 10mm, 10mm], align: "center");
    let r = refine(b, max_edge: 2mm);
    assert volume(r) > volume(b) * 0.999, "volume kept";
    assert volume(r) < volume(b) * 1.001, "volume kept";
    r"#,
    );
    assert!(o.exit_code == 0, "{}", diags(&o));
}

#[test]
fn m31a_refine_composes_with_booleans() {
    let o = build(
        r#"
    let b = refine(box([10mm, 10mm, 10mm]), max_edge: 3mm);
    b - cylinder(h: 20mm, d: 4mm)"#,
    );
    assert!(o.exit_code == 0, "{}", diags(&o));
}

#[test]
fn m31a_bad_arguments_have_codes() {
    let o = build(r#"refine(box(10mm), max_edge: 0mm)"#);
    assert!(diags(&o).contains("E5332"), "{}", diags(&o));
    let o = build(r#"refine(box(10mm), max_edge: 2)"#);
    assert!(diags(&o).contains("E4012"), "{}", diags(&o));
}

#[test]
fn m31a_absurd_density_is_an_error() {
    let o = build(r#"refine(box(100mm), max_edge: 0.001mm)"#);
    assert!(o.exit_code != 0, "expected an error");
}
