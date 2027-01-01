// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-30: `blend` end-to-end (r cambia il risultato, determinismo, errori, `auto` = `manifold`).
//! I diagnostici DFAM (`-P0`) non riguardano la geometria e si ignorano.

use sloth_core::{BuildOptions, KernelChoice, build_source};

fn src(r: &str) -> String {
    format!(
        r#"
sloth 1.2;

part Blob() {{
    blend(
        box([10mm, 6mm, 4mm], align: "center"),
        move(box([6mm, 6mm, 8mm], align: "center"), by: [9mm, 0mm, 0mm]),
        r: {r},
        quality: "draft"
    )
}}
"#
    )
}

fn blocking(out: &sloth_core::BuildOutput) -> Vec<String> {
    out.diagnostic_report
        .diagnostics
        .iter()
        .filter(|d| format!("{:?}", d.severity) == "Error" && !d.code.contains("-P0"))
        .map(|d| format!("{}: {}", d.code, d.message))
        .collect()
}

fn stl(source: &str, kernel: KernelChoice) -> Vec<(String, Vec<u8>)> {
    let opts = BuildOptions {
        kernel,
        ..Default::default()
    };
    let out = build_source("blend.sloth", source, &opts);
    let b = blocking(&out);
    assert!(b.is_empty(), "errori non DFAM: {b:?}");
    assert!(!out.stl_files.is_empty(), "nessun STL prodotto");
    out.stl_files
        .iter()
        .map(|f| (f.file_name.clone(), f.bytes.clone()))
        .collect()
}

#[test]
fn blend_is_deterministic_across_runs() {
    let s = src("2mm");
    assert_eq!(stl(&s, KernelChoice::Auto), stl(&s, KernelChoice::Auto));
}

#[test]
fn blend_radius_changes_the_result() {
    assert_ne!(
        stl(&src("1mm"), KernelChoice::Auto),
        stl(&src("4mm"), KernelChoice::Auto)
    );
}

#[test]
fn blend_converts_a_field_argument_to_solid() {
    let source = r#"
sloth 1.2;

part Bad() {
    blend(field_sphere(r: 3mm), box([4mm, 4mm, 4mm]), r: 1mm)
}
"#;
    let out = build_source("bad.sloth", source, &BuildOptions::default());
    // D-49/D-61: `blend` non accetta `Field`, quindi il campo diventa `Solid`.
    assert!(blocking(&out).is_empty(), "{:?}", blocking(&out));
    assert_eq!(out.stl_files.len(), 1);
}

#[cfg(feature = "manifold")]
#[test]
fn blend_auto_is_alias_of_manifold() {
    let s = src("2mm");
    assert!(stl(&s, KernelChoice::Auto) == stl(&s, KernelChoice::Manifold));
}
