// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-54e: `variable_fillet` (fillet convesso a raggio variabile).

use sloth_core::{BuildOptions, build_source};

fn src(expr: &str) -> String {
    format!("sloth 1.2;\npart P() {{ {expr} }}\n")
}

fn build(expr: &str) -> sloth_core::BuildOutput {
    build_source("vf.sloth", &src(expr), &BuildOptions::default())
}

fn has_error(o: &sloth_core::BuildOutput) -> bool {
    o.diagnostic_report
        .diagnostics
        .iter()
        .any(|d| d.code.to_string().starts_with("FRM-E"))
}

const BOX: &str = "box([10mm, 10mm, 10mm])";

fn vf(r0: &str, r1: &str) -> String {
    format!("variable_fillet({BOX}, {r0}, {r1}, from: -5mm, to: 10mm, cell: 0.4mm)")
}

#[test]
fn m54e_ramp_builds_and_differs_from_constant_radii() {
    let ramp = build(&vf("0.5mm", "2mm"));
    let lo = build(&vf("0.5mm", "0.5mm"));
    let hi = build(&vf("2mm", "2mm"));
    assert!(
        !has_error(&ramp),
        "{:?}",
        ramp.diagnostic_report.diagnostics
    );
    assert!(!has_error(&lo) && !has_error(&hi));
    assert_eq!(ramp.stl_files.len(), 1);
    assert_ne!(ramp.stl_files[0].bytes, lo.stl_files[0].bytes);
    assert_ne!(ramp.stl_files[0].bytes, hi.stl_files[0].bytes);
}

#[test]
fn m54e_is_deterministic() {
    let a = build(&vf("0.5mm", "2mm"));
    let b = build(&vf("0.5mm", "2mm"));
    assert_eq!(a.stl_files[0].bytes, b.stl_files[0].bytes);
}

#[test]
fn m54e_constant_radius_removes_material_like_fillet() {
    let plain = build(BOX);
    let r = build(&vf("1mm", "1mm"));
    assert!(!has_error(&r));
    assert_ne!(plain.stl_files[0].bytes, r.stl_files[0].bytes);
}

#[test]
fn m54e_invalid_arguments_are_errors() {
    assert!(has_error(&build(&format!(
        "variable_fillet({BOX}, 0mm, 2mm, from: 0mm, to: 10mm, cell: 0.5mm)"
    ))));
    // D-56: senza `from`/`to` l'intervallo si ricava dal riquadro del solido.
    assert!(!has_error(&build(&format!(
        "variable_fillet({BOX}, 1mm, 2mm, cell: 0.5mm)"
    ))));
    assert!(has_error(&build(&format!(
        "variable_fillet({BOX}, 1mm, 2mm, from: 3mm, to: 3mm, cell: 0.5mm)"
    ))));
}
