// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-44b: filtri di posizione (`above`, `below`, `pos_axis`) per `edges`.

use sloth_core::{BuildOptions, BuildOutput, build_source};

fn build(body: &str) -> BuildOutput {
    let src = format!("sloth 1.2;\npart P() {{\n{body}\n}}\n");
    build_source("m44b.sloth", &src, &BuildOptions::default())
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
fn m44b_above_and_below_select_fewer_edges() {
    ok(r#"
    let b = box([10mm, 10mm, 10mm], align: "center");
    let all = field_to_solid(edges(b, r: 1mm), quality: "draft");
    let top = field_to_solid(edges(b, above: 4mm, r: 1mm), quality: "draft");
    let bottom = field_to_solid(edges(b, below: -4mm, r: 1mm), quality: "draft");
    assert volume(top) > 0mm3, "top edges selected";
    assert volume(top) < volume(all) * 0.6, "top is a subset";
    assert volume(bottom) < volume(all) * 0.6, "bottom is a subset";
    b"#);
}

#[test]
fn m44b_pos_axis_changes_the_selection() {
    ok(r#"
    let b = box([10mm, 10mm, 10mm], align: "center");
    let z = field_to_solid(edges(b, above: 4mm, r: 1mm), quality: "draft");
    let x = field_to_solid(edges(b, above: 4mm, pos_axis: "x", r: 1mm), quality: "draft");
    assert volume(x) > 0mm3, "edges at x = 5 selected";
    assert volume(x) < volume(field_to_solid(edges(b, r: 1mm), quality: "draft")) * 0.6, "subset";
    z"#);
}

#[test]
fn m44b_chamfer_respects_the_filter() {
    ok(r#"
    let b = box([10mm, 10mm, 10mm], align: "center");
    let all = chamfer(b, c: 1mm, quality: "draft");
    let top = chamfer(b, c: 1mm, edges: edges(b, above: 4mm), quality: "draft");
    assert volume(top) < volume(b), "top edges are chamfered";
    assert volume(top) > volume(all), "the other edges are untouched";
    b"#);
}

#[test]
fn m44b_bad_parameters_have_codes() {
    let o = build(
        r#"let f = edges(box([10mm, 10mm, 10mm]), above: 3mm, below: -3mm); box([1mm, 1mm, 1mm])"#,
    );
    assert!(diags(&o).contains("E5332"), "{}", diags(&o));
    let o = build(r#"let f = edges(box([10mm, 10mm, 10mm]), pos_axis: "x"); box([1mm, 1mm, 1mm])"#);
    assert!(diags(&o).contains("E5313"), "{}", diags(&o));
    let o = build(
        r#"let f = edges(box([10mm, 10mm, 10mm]), above: 1mm, pos_axis: "w"); box([1mm, 1mm, 1mm])"#,
    );
    assert!(diags(&o).contains("E4013"), "{}", diags(&o));
}
