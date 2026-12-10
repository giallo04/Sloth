// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-44c: `edges(within_min:, within_max:)` e `faces(...)`.

use sloth_core::{BuildOptions, BuildOutput, build_source};

fn build(body: &str) -> BuildOutput {
    let src = format!("sloth 1.2;\npart P() {{\n{body}\n}}\n");
    build_source("m44c.sloth", &src, &BuildOptions::default())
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
fn m44c_within_selects_a_subset_of_edges() {
    ok(r#"
    let b = box([10mm, 10mm, 10mm], align: "center");
    let all = field_to_solid(edges(b, r: 1mm), quality: "draft");
    let top = field_to_solid(edges(b, within_min: [-6mm, -6mm, 4mm], r: 1mm), quality: "draft");
    let bottom = field_to_solid(edges(b, within_max: [6mm, 6mm, -4mm], r: 1mm), quality: "draft");
    assert volume(top) > 0mm3, "top edges selected";
    assert volume(top) < volume(all) * 0.6, "top is a subset";
    assert volume(bottom) < volume(all) * 0.6, "bottom is a subset";
    b"#);
}

#[test]
fn m44c_chamfer_inherits_within() {
    ok(r#"
    let b = box([10mm, 10mm, 10mm], align: "center");
    let all = chamfer(b, c: 1mm, quality: "draft");
    let top = chamfer(b, c: 1mm, edges: edges(b, within_min: [-6mm, -6mm, 4mm]), quality: "draft");
    assert volume(top) < volume(b), "top edges are chamfered";
    assert volume(top) > volume(all), "the other edges are untouched";
    b"#);
}

#[test]
fn m44c_faces_selects_one_side() {
    ok(r#"
    let b = box([10mm, 10mm, 10mm], align: "center");
    let top = field_to_solid(faces(b, dir: "z", r: 1mm), quality: "draft");
    assert volume(top) > 100mm3, "top face region";
    assert volume(top) < 400mm3, "only the top face";
    b"#);
}

#[test]
fn m44c_bad_parameters_have_codes() {
    let o = build(
        r#"let f = edges(box([10mm, 10mm, 10mm]), within_min: [5mm, 0mm, 0mm], within_max: [-5mm, 1mm, 1mm]); box([1mm, 1mm, 1mm])"#,
    );
    assert!(diags(&o).contains("E5332"), "{}", diags(&o));
    let o =
        build(r#"let f = edges(box([10mm, 10mm, 10mm]), within_min: 5mm); box([1mm, 1mm, 1mm])"#);
    assert!(diags(&o).contains("E4010"), "{}", diags(&o));
    let o = build(r#"let f = faces(box([10mm, 10mm, 10mm]), dir: "up"); box([1mm, 1mm, 1mm])"#);
    assert!(diags(&o).contains("E4013"), "{}", diags(&o));
    let o = build(r#"let f = faces(box([10mm, 10mm, 10mm]), angle: 200deg); box([1mm, 1mm, 1mm])"#);
    assert!(diags(&o).contains("E5332"), "{}", diags(&o));
}

#[test]
fn m44c_empty_selection_is_reported() {
    let has_error = |o: &BuildOutput| {
        o.diagnostic_report
            .diagnostics
            .iter()
            .any(|d| d.code.starts_with("FRM-E"))
    };
    let o = build(
        r#"field_to_solid(faces(box([10mm, 10mm, 10mm]), dir: "z", angle: 1deg, r: 1mm), quality: "draft")"#,
    );
    assert!(!has_error(&o), "{}", diags(&o));
    let o = build(
        r#"let f = edges(box([10mm, 10mm, 10mm]), within_min: [100mm, 100mm, 100mm]);
field_to_solid(f, quality: "draft")"#,
    );
    assert!(diags(&o).contains("no edges selected"), "{}", diags(&o));
}
