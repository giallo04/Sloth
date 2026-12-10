// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-44: `edges`, `fillet(edges:)`, `chamfer`.

use sloth_core::{BuildOptions, BuildOutput, build_source};

fn build(body: &str) -> BuildOutput {
    let src = format!("sloth 1.2;\npart P() {{\n{body}\n}}\n");
    build_source("m44.sloth", &src, &BuildOptions::default())
}

fn errors(o: &BuildOutput) -> Vec<String> {
    o.diagnostic_report
        .diagnostics
        .iter()
        .map(|d| format!("{}: {}", d.code, d.message))
        .filter(|s| s.starts_with("FRM-E"))
        .collect()
}

fn ok(body: &str) -> BuildOutput {
    let o = build(body);
    assert!(errors(&o).is_empty(), "{:?}", errors(&o));
    assert_eq!(o.exit_code, 0, "{:#?}", o.diagnostic_report.diagnostics);
    o
}

#[test]
fn m44_chamfer_removes_material() {
    ok(r#"
    let plain = box([10mm, 10mm, 10mm]);
    let ch = chamfer(plain, c: 1mm, quality: "draft");
    assert volume(ch) < volume(plain), "chamfer removes material";
    ch"#);
}

#[test]
fn m44_angle_above_the_dihedral_selects_no_edges() {
    ok(r#"
    let plain = box([10mm, 10mm, 10mm]);
    let some = chamfer(plain, c: 1mm, quality: "draft");
    let none = chamfer(plain, c: 1mm, angle_unused: 0, quality: "draft");
    some"#
        .replace("angle_unused: 0, ", "")
        .as_str());
    ok(r#"
    let plain = box([10mm, 10mm, 10mm]);
    let some = chamfer(plain, c: 1mm, quality: "draft");
    let none = chamfer(plain, c: 1mm, edges: edges(plain, angle: 100deg), quality: "draft");
    assert volume(none) > volume(some), "no edge selected above 100deg";
    none"#);
}

#[test]
fn m44_dir_selects_fewer_edges() {
    ok(r#"
    let plain = box([10mm, 10mm, 10mm]);
    let all = field_to_solid(edges(plain, r: 1mm), quality: "draft");
    let vert = field_to_solid(edges(plain, dir: "z", r: 1mm), quality: "draft");
    assert volume(vert) < volume(all), "dir: z keeps 4 of 12 edges";
    plain"#);
}

#[test]
fn m44_selective_fillet_is_between_plain_and_global() {
    ok(r#"
    let plain = box([10mm, 10mm, 10mm]);
    let glob = fillet(plain, r: 2mm, quality: "draft");
    let sel = fillet(plain, r: 2mm, edges: edges(plain, dir: "z"), quality: "draft");
    assert volume(sel) < volume(plain), "selective fillet removes material";
    assert volume(sel) > volume(glob), "global fillet removes more";
    sel"#);
}

#[test]
fn m44_concave_selective_fillet_builds() {
    ok(r#"
    let l = box([20mm, 10mm, 5mm]) + box([10mm, 10mm, 10mm]);
    fillet(l, r: 1mm, kind: "concave", edges: edges(l, kind: "concave"), quality: "draft")"#);
}

#[test]
fn m44_results_are_deterministic() {
    let body = r#"
    let body = box([10mm, 10mm, 10mm]);
    chamfer(fillet(body, r: 2mm, edges: edges(body, dir: "z"), quality: "draft"), c: 0.5mm, quality: "draft")"#;
    let a = ok(body);
    let b = ok(body);
    assert_eq!(a.stl_files[0].bytes, b.stl_files[0].bytes);
}

#[test]
fn m44_edges_rejects_unknown_dir() {
    let o = build(
        r#"
    let plain = box([10mm, 10mm, 10mm]);
    field_to_solid(edges(plain, dir: "w"), quality: "draft")"#,
    );
    assert!(
        o.diagnostic_report
            .diagnostics
            .iter()
            .any(|d| d.code.to_string().contains("E4013")),
        "{:?}",
        o.diagnostic_report.diagnostics
    );
}
