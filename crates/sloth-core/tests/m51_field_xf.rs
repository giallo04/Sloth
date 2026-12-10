// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-51a: `rotate` e `scale` su `Field` (nodi `FRotate`/`FScale`).

use sloth_core::{BuildOptions, BuildOutput, build_source};

fn build(body: &str) -> BuildOutput {
    let src = format!("sloth 1.2;\npart P() {{\n{body}\n}}\n");
    build_source("m51.sloth", &src, &BuildOptions::default())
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

fn build_lenient(body: &str) -> BuildOutput {
    let src = format!("sloth 1.2;\npart P() {{\n{body}\n}}\n");
    let mut opts = BuildOptions::default();
    opts.dfam.set_lenient(true);
    build_source("m51.sloth", &src, &opts)
}

fn ok_lenient(body: &str) {
    let o = build_lenient(body);
    assert!(o.exit_code == 0, "{}", diags(&o));
}

fn has_code(body: &str, code: &str) {
    let o = build(body);
    assert!(o.exit_code != 0, "atteso errore {code}");
    assert!(
        diags(&o).contains(code),
        "atteso {code}, trovato: {}",
        diags(&o)
    );
}

#[test]
fn m51_field_rotate_swaps_the_axes() {
    ok(r#"
    let f = field_box([20mm, 10mm, 4mm]);
    let rz = field_to_solid(rotate(f, by: [0deg, 0deg, 90deg]), quality: "draft");
    let rx = field_to_solid(rotate(f, by: [90deg, 0deg, 0deg]), quality: "draft");
    let ry = field_to_solid(rotate(f, by: [0deg, 90deg, 0deg]), quality: "draft");
    assert abs(bbox(rz).size.x - 10mm) < 3mm, "rz x";
    assert abs(bbox(rz).size.y - 20mm) < 3mm, "rz y";
    assert abs(bbox(rx).size.y - 4mm) < 3mm, "rx y";
    assert abs(bbox(rx).size.z - 10mm) < 3mm, "rx z";
    assert abs(bbox(ry).size.x - 4mm) < 3mm, "ry x";
    assert abs(bbox(ry).size.z - 20mm) < 3mm, "ry z";
    rz"#);
}

#[test]
fn m51_field_rotate_keeps_the_volume() {
    ok_lenient(
        r#"
    let f = field_box([20mm, 10mm, 6mm]);
    let plain = field_to_solid(f, quality: "normal");
    let rot = field_to_solid(rotate(f, by: [30deg, 20deg, 45deg]), quality: "normal");
    assert volume(rot) > volume(plain) * 0.93, "rotation keeps the volume";
    assert volume(rot) < volume(plain) * 1.07, "rotation adds no volume";
    rot"#,
    );
}

#[test]
fn m51_field_scale_scales_the_volume() {
    ok(r#"
    let f = field_box([10mm, 10mm, 10mm]);
    let plain = field_to_solid(f, quality: "normal");
    let big = field_to_solid(scale(f, by: 2), quality: "normal");
    let flat = field_to_solid(scale(f, by: [1, 2, 3]), quality: "normal");
    assert volume(big) > volume(plain) * 7.0, "uniform x2 gives about x8";
    assert volume(big) < volume(plain) * 9.0, "uniform x2 gives about x8";
    assert volume(flat) > volume(plain) * 5.4, "[1, 2, 3] gives about x6";
    assert volume(flat) < volume(plain) * 6.6, "[1, 2, 3] gives about x6";
    big"#);
}

#[test]
fn m51_field_transforms_compose_with_move() {
    ok(r#"
    let f = field_sphere(r: 5mm);
    let g = move(scale(rotate(f, by: [0deg, 0deg, 30deg]), by: 2), by: [20mm, 0mm, 0mm]);
    let s = field_to_solid(g, quality: "draft");
    assert abs(center_of_mass(s).x - 20mm) < 1mm, "centre moved";
    assert abs(bbox(s).size.x - 20mm) < 3mm, "radius 10mm";
    s"#);
}

#[test]
fn m51_field_transforms_are_deterministic() {
    let body = r#"
    let f = field_box([20mm, 10mm, 6mm]);
    field_to_solid(scale(rotate(f, by: [10deg, 20deg, 30deg]), by: [1.5, 1, 2]), quality: "draft")"#;
    let a = build_lenient(body);
    let b = build_lenient(body);
    assert!(a.exit_code == 0, "{}", diags(&a));
    assert!(b.exit_code == 0, "{}", diags(&b));
    let pa = &a.project_report.parts;
    let pb = &b.project_report.parts;
    assert!(!pa.is_empty(), "nessun pezzo");
    assert_eq!(a.stl_files.len(), b.stl_files.len());
    for (x, y) in a.stl_files.iter().zip(b.stl_files.iter()) {
        assert_eq!(x.bytes, y.bytes, "STL diverso fra due run");
    }
    assert_eq!(pa.len(), pb.len());
    for (x, y) in pa.iter().zip(pb.iter()) {
        assert_eq!(x.ir_hash, y.ir_hash, "ir_hash diverso");
        assert_eq!(x.triangles, y.triangles, "numero di triangoli diverso");
        assert_eq!(x.volume_mm3, y.volume_mm3, "volume diverso");
        assert_eq!(x.center_of_mass, y.center_of_mass, "baricentro diverso");
    }
}

#[test]
fn m51_field_scale_rejects_bad_factors() {
    has_code(
        r#"
    let f = field_sphere(r: 5mm);
    field_to_solid(scale(f, by: 0), quality: "draft")"#,
        "E5332",
    );
    has_code(
        r#"
    let f = field_sphere(r: 5mm);
    field_to_solid(scale(f, by: [1, -1, 1]), quality: "draft")"#,
        "E5332",
    );
}

#[test]
fn m51_field_rotate_scale_need_by() {
    has_code(
        r#"
    let f = field_sphere(r: 5mm);
    field_to_solid(rotate(f), quality: "draft")"#,
        "E5313",
    );
    has_code(
        r#"
    let f = field_sphere(r: 5mm);
    field_to_solid(scale(f), quality: "draft")"#,
        "E5313",
    );
}
