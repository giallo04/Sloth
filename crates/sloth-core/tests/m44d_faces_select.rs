// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-44d: `faces:` come selettore di `fillet` e `chamfer`.

use sloth_core::{BuildOptions, BuildOutput, build_source};

fn build(body: &str) -> BuildOutput {
    let src = format!("sloth 1.2;\npart P() {{\n{body}\n}}\n");
    build_source("m44d.sloth", &src, &BuildOptions::default())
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
fn m44d_chamfer_on_top_face_only() {
    ok(r#"
    let b = box([10mm, 10mm, 10mm], align: "center");
    let all = chamfer(b, c: 1mm, quality: "draft");
    let top = chamfer(b, c: 1mm, faces: faces(b, dir: "z"), quality: "draft");
    assert volume(top) < volume(b), "top edges are chamfered";
    assert volume(top) > volume(all), "the other edges are untouched";
    b"#);
}

#[test]
fn m44d_fillet_on_top_face_only() {
    ok(r#"
    let b = box([10mm, 10mm, 10mm], align: "center");
    let all = fillet(b, r: 2mm, cell: 0.5mm);
    let top = fillet(b, r: 2mm, faces: faces(b, dir: "z"), cell: 0.5mm);
    assert volume(top) > volume(all), "fewer edges are rounded";
    b"#);
}

#[test]
fn m44d_faces_combines_with_field_booleans() {
    ok(r#"
    let b = box([10mm, 10mm, 10mm], align: "center");
    let both = union([faces(b, dir: "z"), faces(b, dir: "-z")]);
    let c = chamfer(b, c: 1mm, faces: both, quality: "draft");
    assert volume(c) < volume(b), "chamfered";
    b"#);
}

#[test]
fn m44d_errors_have_codes() {
    let o = build(
        r#"let b = box([10mm, 10mm, 10mm]);
chamfer(b, c: 1mm, edges: edges(b), faces: faces(b), quality: "draft")"#,
    );
    assert!(diags(&o).contains("E5314"), "{}", diags(&o));
    let o = build(
        r#"let b = box([10mm, 10mm, 10mm]);
fillet(b, r: 1mm, edges: edges(b), faces: faces(b), quality: "draft")"#,
    );
    assert!(diags(&o).contains("E5314"), "{}", diags(&o));
    let o = build(r#"chamfer(box([10mm, 10mm, 10mm]), c: 1mm, faces: 5mm)"#);
    assert!(diags(&o).contains("E4010"), "{}", diags(&o));
}

#[test]
fn m44d_region_without_edges_is_reported() {
    let o = build(
        r#"let b = box([10mm, 10mm, 10mm], align: "center");
chamfer(b, c: 1mm, faces: move(faces(b, dir: "z"), by: [0mm, 0mm, -20mm]), quality: "draft")"#,
    );
    assert!(diags(&o).contains("no edges selected"), "{}", diags(&o));
}
