// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-32d: `armature` e `pose` (posa a scheletro su `Sdf::Skin`).
//!
//! Copre: identita' con posa nulla, effetto geometrico, determinismo, mesh chiusa,
//! pose per lista e per nome, `falloff` e codici di errore.

use sloth_core::{BuildOptions, BuildOutput, build_source};

fn build(body: &str) -> BuildOutput {
    let src = format!("sloth 1.2;\npart P() {{\n{body}\n}}\n");
    let mut opts = BuildOptions::default();
    opts.dfam.set_lenient(true);
    build_source("m32d.sloth", &src, &opts)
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

fn assert_closed(o: &BuildOutput) {
    for bad in ["E9900", "E9901", "W9900"] {
        assert!(
            !o.diagnostic_report
                .diagnostics
                .iter()
                .any(|d| d.code.contains(bad)),
            "mesh non valida ({bad}): {}",
            diags(o)
        );
    }
}

fn assert_deterministic(body: &str) {
    let a = build(body);
    let b = build(body);
    assert!(a.exit_code == 0, "{}", diags(&a));
    assert!(!a.stl_files.is_empty(), "nessun STL prodotto");
    assert_eq!(a.stl_files.len(), b.stl_files.len());
    for (x, y) in a.stl_files.iter().zip(&b.stl_files) {
        assert!(x.bytes == y.bytes, "STL diversi fra due build");
    }
}

/// Un braccio a due ossa lungo z: `upper` (0..20) e `lower` (20..40).
const ARM: &str = r#"
    let arm = armature([
        {a: [0mm, 0mm, 0mm], b: [0mm, 0mm, 20mm], name: "upper"},
        {a: [0mm, 0mm, 20mm], b: [0mm, 0mm, 40mm], name: "lower"},
    ]);
    let limb = cylinder(h: 40mm, d: 8mm);
"#;

#[test]
fn m32d_armature_accepts_records_and_point_chains() {
    ok(r#"
    let a = armature([{a: [0mm, 0mm, 0mm], b: [0mm, 0mm, 10mm]}]);
    let b = armature([[0mm, 0mm, 0mm], [0mm, 0mm, 10mm], [0mm, 0mm, 20mm]]);
    box([1mm, 1mm, 1mm])"#);
}

#[test]
fn m32d_pose_with_the_rest_pose_is_the_identity() {
    ok(&format!(
        r#"{ARM}
    let posed = pose(limb, arm, {{}}, quality: "draft");
    let plain = field_to_solid(field_from_solid(limb), quality: "draft");
    assert volume(posed) == volume(plain), "empty pose keeps the shape";
    posed"#
    ));
}

#[test]
fn m32d_pose_with_null_transforms_is_the_identity() {
    ok(&format!(
        r#"{ARM}
    let posed = pose(limb, arm, [{{}}, {{rotate: [0deg, 0deg, 0deg]}}], quality: "draft");
    let plain = field_to_solid(field_from_solid(limb), quality: "draft");
    assert volume(posed) == volume(plain), "null transforms keep the shape";
    posed"#
    ));
}

#[test]
fn m32d_pose_by_name_bends_the_limb() {
    ok(&format!(
        r#"{ARM}
    let posed = pose(limb, arm, {{lower: {{rotate: [0deg, 60deg, 0deg]}}}}, falloff: 8mm, quality: "draft");
    assert bbox(posed).size.z < bbox(limb).size.z - 3mm, "the folded forearm is lower";
    assert bbox(posed).size.x > bbox(limb).size.x + 3mm, "and sticks out sideways";
    posed"#
    ));
}

#[test]
fn m32d_pose_by_list_matches_the_record_form() {
    ok(&format!(
        r#"{ARM}
    let t = {{rotate: [0deg, 45deg, 0deg]}};
    let a = pose(limb, arm, [{{}}, t], quality: "draft");
    let b = pose(limb, arm, {{lower: t}}, quality: "draft");
    assert volume(a) == volume(b), "list and record are the same pose";
    a"#
    ));
}

#[test]
fn m32d_pose_translation_moves_the_whole_bone() {
    ok(&format!(
        r#"{ARM}
    let posed = pose(limb, arm, {{upper: {{move: [10mm, 0mm, 0mm]}}, lower: {{move: [10mm, 0mm, 0mm]}}}}, falloff: 30mm, quality: "draft");
    assert bbox(posed).min.x > bbox(limb).min.x + 6mm, "everything slid along x";
    posed"#
    ));
}

#[test]
fn m32d_pose_works_on_fields() {
    ok(&format!(
        r#"{ARM}
    let f = field_capsule([0mm, 0mm, 4mm], [0mm, 0mm, 36mm], 4mm);
    let posed = pose(f, arm, {{lower: {{rotate: [0deg, 30deg, 0deg]}}}}, falloff: 8mm);
    field_to_solid(posed, quality: "draft")"#
    ));
}

#[test]
fn m32d_pose_is_closed_and_deterministic() {
    let body = format!(
        r#"{ARM}
    pose(limb, arm, {{lower: {{rotate: [0deg, 40deg, 0deg]}}}}, falloff: 8mm, quality: "draft")"#
    );
    let o = build(&body);
    assert!(o.exit_code == 0, "{}", diags(&o));
    assert_closed(&o);
    assert_deterministic(&body);
}

#[test]
fn m32d_pose_accepts_an_armature_made_of_points() {
    ok(r#"
    let arm = armature([[0mm, 0mm, 0mm], [0mm, 0mm, 20mm], [0mm, 0mm, 40mm]]);
    pose(cylinder(h: 40mm, d: 8mm), arm, [{}, {rotate: [0deg, 20deg, 0deg]}], quality: "draft")"#);
}

#[test]
fn m32d_armature_bad_arguments_have_codes() {
    let o =
        build(r#"let _ = armature(map(range(0), |i| [0mm, 0mm, i * 1mm])); box([1mm, 1mm, 1mm])"#);
    assert!(diags(&o).contains("E5332"), "{}", diags(&o));
    let o = build(r#"let _ = armature([[0mm, 0mm, 0mm]]); box([1mm, 1mm, 1mm])"#);
    assert!(diags(&o).contains("E5332"), "{}", diags(&o));
    let o = build(
        r#"let _ = armature([{a: [0mm, 0mm, 0mm], b: [0mm, 0mm, 5mm], name: "x"}, {a: [0mm, 0mm, 5mm], b: [0mm, 0mm, 9mm], name: "x"}]); box([1mm, 1mm, 1mm])"#,
    );
    assert!(diags(&o).contains("E5312"), "{}", diags(&o));
    let o = build(r#"let _ = armature([{a: [0mm, 0mm, 0mm]}]); box([1mm, 1mm, 1mm])"#);
    assert!(diags(&o).contains("E5313"), "{}", diags(&o));
    let o = build(
        r#"let _ = armature([{a: [0mm, 0mm, 0mm], b: [0mm, 0mm, 5mm], zz: 1}]); box([1mm, 1mm, 1mm])"#,
    );
    assert!(diags(&o).contains("E5311"), "{}", diags(&o));
    let o = build(r#"let _ = armature([{a: [0, 0, 0], b: [0, 0, 5]}]); box([1mm, 1mm, 1mm])"#);
    assert!(diags(&o).contains("E4012"), "{}", diags(&o));
}

#[test]
fn m32d_pose_bad_arguments_have_codes() {
    // lunghezza della lista diversa dal numero di ossa
    let o = build(&format!(
        r#"{ARM} pose(limb, arm, [{{}}], quality: "draft")"#
    ));
    assert!(diags(&o).contains("E5332"), "{}", diags(&o));
    // osso sconosciuto
    let o = build(&format!(
        r#"{ARM} pose(limb, arm, {{ghost: {{}}}}, quality: "draft")"#
    ));
    assert!(diags(&o).contains("E5332"), "{}", diags(&o));
    // campo di posa sconosciuto
    let o = build(&format!(
        r#"{ARM} pose(limb, arm, {{lower: {{spin: 1}}}}, quality: "draft")"#
    ));
    assert!(diags(&o).contains("E5311"), "{}", diags(&o));
    // falloff non positivo
    let o = build(&format!(
        r#"{ARM} pose(limb, arm, {{}}, falloff: 0mm, quality: "draft")"#
    ));
    assert!(diags(&o).contains("E5332"), "{}", diags(&o));
    // rotate senza unita' d'angolo
    let o = build(&format!(
        r#"{ARM} pose(limb, arm, {{lower: {{rotate: [0, 30, 0]}}}}, quality: "draft")"#
    ));
    assert!(diags(&o).contains("E4010"), "{}", diags(&o));
}
