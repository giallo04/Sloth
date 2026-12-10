// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-32c: `ffd` (free-form deformation) e `warp` da funzione utente.
//!
//! Copre: identita' con offset nulli, effetto geometrico, determinismo, mesh chiusa e i
//! codici di errore dei parametri non validi.

use sloth_core::{BuildOptions, BuildOutput, build_source};

/// Reticolo 2x2x2 di offset nulli (x piu' lento, z piu' veloce).
const ZERO_GRID: &str = r#"
    let z = [0mm, 0mm, 0mm];
    let col = [z, z];
    let row = [col, col];
    let grid = [row, row];
"#;

/// Reticolo 2x2x2 che alza di 5 mm i soli punti di controllo con z alta.
const LIFT_GRID: &str = r#"
    let z0 = [0mm, 0mm, 0mm];
    let z1 = [0mm, 0mm, 5mm];
    let col = [z0, z1];
    let row = [col, col];
    let grid = [row, row];
"#;

fn build(body: &str) -> BuildOutput {
    let src = format!("sloth 1.2;\npart P() {{\n{body}\n}}\n");
    let mut opts = BuildOptions::default();
    opts.dfam.set_lenient(true);
    build_source("m32c.sloth", &src, &opts)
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

/// Nessun diagnostico di mesh non valida (stessi codici di `bone_bracket`).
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

#[test]
fn m32c_ffd_with_zero_offsets_is_the_identity() {
    ok(&format!(
        r#"{ZERO_GRID}
    let f = field_box([10mm, 10mm, 10mm]);
    let plain = field_to_solid(f, quality: "draft");
    let same = field_to_solid(ffd(f, grid: grid), quality: "draft");
    assert volume(same) == volume(plain), "zero offsets are the identity";
    same"#
    ));
}

#[test]
fn m32c_ffd_lifting_the_top_stretches_the_solid() {
    ok(&format!(
        r#"{LIFT_GRID}
    let f = field_box([10mm, 10mm, 10mm]);
    let plain = field_to_solid(f, quality: "normal");
    let tall = field_to_solid(ffd(f, grid: grid), quality: "normal");
    assert volume(tall) > volume(plain) * 1.35, "the top moved up by 5mm: about 1.5x";
    assert volume(tall) < volume(plain) * 1.65, "the top moved up by 5mm: about 1.5x";
    assert bbox(tall).size.z > bbox(plain).size.z + 3mm, "taller";
    tall"#
    ));
}

#[test]
fn m32c_ffd_accepts_a_solid_and_explicit_bounds() {
    ok(&format!(
        r#"{LIFT_GRID}
    let b = box([10mm, 10mm, 10mm]);
    let tall = ffd(b, grid: grid, bounds: [[0mm, 0mm, 0mm], [10mm, 10mm, 10mm]], quality: "draft");
    assert volume(tall) > volume(b) * 1.3, "stretched";
    tall"#
    ));
}

#[test]
fn m32c_ffd_on_a_solid_is_closed_and_deterministic() {
    let body = format!(
        r#"{LIFT_GRID}
    ffd(box([10mm, 10mm, 10mm]), grid: grid, quality: "draft")"#
    );
    let o = build(&body);
    assert!(o.exit_code == 0, "{}", diags(&o));
    assert_closed(&o);
    assert_deterministic(&body);
}

#[test]
fn m32c_ffd_rejects_a_ragged_or_too_small_grid() {
    let o = build(&format!(
        r#"{ZERO_GRID}
    let ragged = [[col, col], [col]];
    ffd(box([10mm, 10mm, 10mm]), grid: ragged, quality: "draft")"#
    ));
    assert!(diags(&o).contains("E5332"), "{}", diags(&o));
    let o = build(&format!(
        r#"{ZERO_GRID}
    let tiny = [[[z]]];
    ffd(box([10mm, 10mm, 10mm]), grid: tiny, quality: "draft")"#
    ));
    assert!(diags(&o).contains("E5332"), "{}", diags(&o));
}

#[test]
fn m32c_ffd_bad_arguments_have_codes() {
    let o = build(&format!(
        r#"{ZERO_GRID}
    ffd(box([10mm, 10mm, 10mm]), grid: 3, quality: "draft")"#
    ));
    assert!(diags(&o).contains("E4010"), "{}", diags(&o));
    let o = build(
        r#"let bare = [[[[0, 0, 5], [0, 0, 5]], [[0, 0, 5], [0, 0, 5]]], [[[0, 0, 5], [0, 0, 5]], [[0, 0, 5], [0, 0, 5]]]];
    ffd(box([10mm, 10mm, 10mm]), grid: bare, quality: "draft")"#,
    );
    assert!(diags(&o).contains("E4012"), "{}", diags(&o));
    let o = build(&format!(
        r#"{ZERO_GRID}
    ffd(box([10mm, 10mm, 10mm]), grid: grid, nope: 1)"#
    ));
    assert!(diags(&o).contains("E5311"), "{}", diags(&o));
}

#[test]
fn m32c_warp_with_a_zero_function_is_the_identity() {
    ok(r#"
    let f = field_box([10mm, 10mm, 20mm]);
    let plain = field_to_solid(f, quality: "draft");
    let same = field_to_solid(warp(f, |p| [0mm, 0mm, 0mm]), quality: "draft");
    assert volume(same) == volume(plain), "a zero displacement is the identity";
    same"#);
}

#[test]
fn m32c_warp_scales_z_with_a_linear_function() {
    ok(r#"
    let f = field_box([10mm, 10mm, 20mm]);
    let plain = field_to_solid(f, quality: "normal");
    let tall = field_to_solid(warp(f, |p| [0mm, 0mm, p.z * 0.5], grid: 2), quality: "normal");
    assert volume(tall) > volume(plain) * 1.35, "z scaled by 1.5";
    assert volume(tall) < volume(plain) * 1.65, "z scaled by 1.5";
    tall"#);
}

#[test]
fn m32c_warp_shears_a_solid() {
    ok(r#"
    let b = box([10mm, 10mm, 20mm], align: "center");
    let sheared = warp(b, |p| [p.z * 0.1, 0mm, 0mm], grid: [2, 2, 5], quality: "normal");
    assert bbox(sheared).size.x > bbox(b).size.x + 1mm, "wider after the shear";
    assert volume(sheared) > volume(b) * 0.85, "shear keeps the volume";
    assert volume(sheared) < volume(b) * 1.15, "shear keeps the volume";
    sheared"#);
}

#[test]
fn m32c_warp_captures_variables_and_is_deterministic() {
    let body = r#"
    let k = 0.1;
    warp(box([10mm, 10mm, 20mm], align: "center"), |p| [p.z * k, 0mm, 0mm], grid: 3, quality: "draft")"#;
    let o = build(body);
    assert!(o.exit_code == 0, "{}", diags(&o));
    assert_closed(&o);
    assert_deterministic(body);
}

#[test]
fn m32c_warp_bad_arguments_have_codes() {
    let b = r#"box([10mm, 10mm, 20mm])"#;
    // spostamento senza unita'
    let o = build(&format!(
        r#"warp({b}, |p| [0, 0, 1], grid: 2, quality: "draft")"#
    ));
    assert!(diags(&o).contains("E4012"), "{}", diags(&o));
    // la funzione non restituisce un Vec3
    let o = build(&format!(r#"warp({b}, |p| 1mm, grid: 2, quality: "draft")"#));
    assert!(diags(&o).contains("E4010"), "{}", diags(&o));
    // non e' una funzione
    let o = build(&format!(r#"warp({b}, 5, grid: 2, quality: "draft")"#));
    assert!(diags(&o).contains("E4010"), "{}", diags(&o));
    // reticolo troppo piccolo
    let o = build(&format!(
        r#"warp({b}, |p| [0mm, 0mm, 1mm], grid: 1, quality: "draft")"#
    ));
    assert!(diags(&o).contains("E5332"), "{}", diags(&o));
    // quality e cell insieme
    let o = build(&format!(
        r#"warp({b}, |p| [0mm, 0mm, 1mm], grid: 2, quality: "draft", cell: 1mm)"#
    ));
    assert!(o.exit_code != 0, "{}", diags(&o));
}
