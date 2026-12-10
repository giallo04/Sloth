// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-33: `thicken` e `offset` smistato per tipo (Solid -> grow/shrink).
//! I diagnostici DFAM (`-P0`) non riguardano la geometria e si ignorano.

use sloth_core::{BuildOptions, build_source};

fn src(body: &str) -> String {
    format!("sloth 1.2;\n\npart T() {{\n    {body}\n}}\n")
}

fn errors(source: &str) -> Vec<String> {
    let out = build_source("t.sloth", source, &BuildOptions::default());
    out.diagnostic_report
        .diagnostics
        .iter()
        .filter(|d| format!("{:?}", d.severity) == "Error" && !d.code.contains("-P0"))
        .map(|d| format!("{}: {}", d.code, d.message))
        .collect()
}

fn stl(body: &str) -> Vec<(String, Vec<u8>)> {
    let source = src(body);
    let out = build_source("t.sloth", &source, &BuildOptions::default());
    let e = errors(&source);
    assert!(e.is_empty(), "errori non DFAM: {e:?}");
    assert!(!out.stl_files.is_empty(), "nessun STL prodotto");
    out.stl_files
        .iter()
        .map(|f| (f.file_name.clone(), f.bytes.clone()))
        .collect()
}

#[test]
fn thicken_outer_and_inner_build_differ_and_are_reproducible() {
    let outer = r#"thicken(sphere(d: 10mm), t: 1mm, quality: "draft")"#;
    let inner = r#"thicken(sphere(d: 10mm), t: 1mm, side: "inner", quality: "draft")"#;
    let o = stl(outer);
    assert_ne!(o, stl(inner));
    assert_eq!(o, stl(outer));
    assert_eq!(stl(inner), stl(inner));
}

#[test]
fn thicken_outer_is_the_default_side() {
    assert_eq!(
        stl(r#"thicken(sphere(d: 10mm), t: 1mm, quality: "draft")"#),
        stl(r#"thicken(sphere(d: 10mm), t: 1mm, side: "outer", quality: "draft")"#)
    );
}

#[test]
fn thicken_rejects_bad_side_and_thickness() {
    let bad_side = errors(&src(
        r#"thicken(sphere(d: 10mm), t: 1mm, side: "middle", quality: "draft")"#,
    ));
    assert!(bad_side.iter().any(|e| e.contains("E4013")), "{bad_side:?}");
    let bad_t = errors(&src(
        r#"thicken(sphere(d: 10mm), t: 0mm, quality: "draft")"#,
    ));
    assert!(bad_t.iter().any(|e| e.contains("E5332")), "{bad_t:?}");
}

#[test]
fn thicken_both_is_centred_and_differs_from_outer_and_inner() {
    let both = r#"thicken(sphere(d: 10mm), t: 2mm, side: "both", quality: "draft")"#;
    let outer = r#"thicken(sphere(d: 10mm), t: 2mm, side: "outer", quality: "draft")"#;
    let inner = r#"thicken(sphere(d: 10mm), t: 2mm, side: "inner", quality: "draft")"#;
    let b = stl(both);
    assert_ne!(b, stl(outer));
    assert_ne!(b, stl(inner));
    assert_eq!(b, stl(both));
}

#[test]
fn offset_on_a_solid_matches_grow_and_shrink() {
    assert_eq!(
        stl(r#"offset(sphere(d: 10mm), 1mm, quality: "draft")"#),
        stl(r#"grow(sphere(d: 10mm), by: 1mm, quality: "draft")"#)
    );
    assert_eq!(
        stl(r#"offset(sphere(d: 10mm), -1mm, quality: "draft")"#),
        stl(r#"shrink(sphere(d: 10mm), by: 1mm, quality: "draft")"#)
    );
}

#[test]
fn offset_zero_on_a_solid_is_the_identity() {
    assert_eq!(stl(r#"offset(box(10mm), 0mm)"#), stl(r#"box(10mm)"#));
}

#[test]
fn offset_on_a_solid_rejects_join() {
    let e = errors(&src(
        r#"offset(sphere(d: 10mm), 1mm, join: "round", quality: "draft")"#,
    ));
    assert!(e.iter().any(|m| m.contains("E5314")), "{e:?}");
}

#[test]
fn offset_on_a_profile_still_works() {
    assert_eq!(
        stl(r#"extrude(offset(rect([10mm, 10mm]), 1mm, join: "round"), h: 2mm)"#),
        stl(r#"extrude(offset(rect([10mm, 10mm]), 1mm, join: "round"), h: 2mm)"#)
    );
}
