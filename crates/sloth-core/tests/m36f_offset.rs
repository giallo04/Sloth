// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-36f: firma di `offset` scelta dal tipo, `shape:` su `Path2`, `E4203`.

use sloth_core::{BuildOptions, build_source};

fn src(body: &str) -> String {
    format!("sloth 1.2;\n\npart T() {{\n    {body}\n}}\n")
}

fn errors(source: &str) -> Vec<(String, String)> {
    build_source("t.sloth", source, &BuildOptions::default())
        .diagnostic_report
        .diagnostics
        .iter()
        .filter(|d| format!("{:?}", d.severity) == "Error" && !d.code.contains("-P0"))
        .map(|d| (d.code.clone(), d.message.clone()))
        .collect()
}

#[test]
fn solid_offset_with_join_and_quality_reports_join() {
    let e = errors(&src(
        r#"offset(sphere(d: 10mm), 1mm, join: "round", quality: "draft")"#,
    ));
    assert!(e.iter().any(|(c, _)| c.contains("E5314")), "{e:?}");
    assert!(!e.iter().any(|(c, _)| c.contains("E5311")), "{e:?}");
}

#[test]
fn solid_offset_with_join_only_reports_join() {
    let e = errors(&src(r#"offset(sphere(d: 10mm), 1mm, join: "round")"#));
    assert!(e.iter().any(|(c, _)| c.contains("E5314")), "{e:?}");
    assert!(!e.iter().any(|(c, _)| c.contains("E4010")), "{e:?}");
}

#[test]
fn path_offset_accepts_named_shape() {
    let e = errors(&src(
        "let p = path([[0mm, 0mm], [10mm, 0mm]]);\n    let q = offset(shape: p, delta: 2mm);\n    box([5mm, 5mm, 5mm])",
    ));
    assert!(e.is_empty(), "{e:?}");
}

#[test]
fn profile_offset_still_works() {
    let e = errors(&src(
        r#"extrude(offset(rect([10mm, 10mm]), 1mm, join: "round"), h: 2mm)"#,
    ));
    assert!(e.is_empty(), "{e:?}");
}

#[test]
fn union_mixing_roles_emits_e4203() {
    let e = errors(&src(
        "union([box([10mm, 10mm, 10mm]), cutter(box([5mm, 5mm, 5mm]))])",
    ));
    assert!(e.iter().any(|(c, _)| c.contains("E4203")), "{e:?}");
}
