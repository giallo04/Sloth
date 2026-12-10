// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-51c3: `linear_pattern` e `symmetric` su `Field`.

use sloth_core::{BuildOptions, BuildOutput, build_source};

fn build(body: &str) -> BuildOutput {
    let src = format!("sloth 1.2;\npart P() {{\n{body}\n}}\n");
    let mut opts = BuildOptions::default();
    opts.dfam.set_lenient(true);
    build_source("m51c3.sloth", &src, &opts)
}

fn hash_of(expr: &str) -> String {
    let body = format!(
        "let a = move(field_sphere(r: 2mm), by: [3mm, 0mm, 0mm]);\nfield_to_solid({expr}, quality: \"draft\")"
    );
    let o = build(&body);
    assert!(
        o.exit_code == 0,
        "{expr}: {:?}",
        o.diagnostic_report
            .diagnostics
            .iter()
            .map(|d| format!("{}: {}", d.code, d.message))
            .collect::<Vec<_>>()
    );
    o.project_report.parts[0].ir_hash.clone()
}

#[test]
fn m51c3_linear_pattern_on_field_depends_on_count_and_axis() {
    let x3 = hash_of("linear_pattern(a, count: 3, step: [6mm, 0mm, 0mm])");
    assert_ne!(
        x3,
        hash_of("linear_pattern(a, count: 2, step: [6mm, 0mm, 0mm])")
    );
    assert_ne!(
        x3,
        hash_of("linear_pattern(a, count: 3, step: [0mm, 6mm, 0mm])")
    );
    assert_eq!(
        x3,
        hash_of("a.linear_pattern(count: 3, step: [6mm, 0mm, 0mm])")
    );
}

#[test]
fn m51c3_diagonal_step_is_rejected() {
    let o = build(
        "let a = field_sphere(r: 2mm);\nfield_to_solid(linear_pattern(a, count: 2, step: [3mm, 3mm, 0mm]), quality: \"draft\")",
    );
    assert!(o.exit_code != 0);
}

#[test]
fn m51c3_symmetric_on_field_positional_and_named_axis() {
    assert_eq!(
        hash_of("symmetric(a, \"x\")"),
        hash_of("symmetric(a, axis: \"x\")")
    );
    assert_ne!(
        hash_of("symmetric(a, axis: \"x\")"),
        hash_of("symmetric(a, axis: \"y\")")
    );
}

#[test]
fn m51c3_old_names_are_gone() {
    for call in ["f_repeat(a, period: 3mm, count: 2)", "f_mirror(a)"] {
        let o = build(&format!(
            "let a = field_sphere(r: 2mm);\nfield_to_solid({call}, quality: \"draft\")"
        ));
        assert!(o.exit_code != 0, "{call} compila ancora");
    }
}

#[test]
fn m51c3_solid_versions_still_work() {
    let o = build("linear_pattern(box(2mm), count: 3, step: [5mm, 0mm, 0mm])");
    assert!(o.exit_code == 0);
    let o = build("symmetric(move(box(2mm), by: [3mm, 0mm, 0mm]))");
    assert!(o.exit_code == 0);
}
