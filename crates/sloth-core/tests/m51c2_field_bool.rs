// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-51c2: `union`/`intersection` su liste di `Field`, `a + b` e `a - b` fra `Field`.

use sloth_core::{BuildOptions, BuildOutput, build_source};

fn build(body: &str) -> BuildOutput {
    let src = format!("sloth 1.2;\npart P() {{\n{body}\n}}\n");
    let mut opts = BuildOptions::default();
    opts.dfam.set_lenient(true);
    build_source("m51c2.sloth", &src, &opts)
}

fn diags(o: &BuildOutput) -> String {
    o.diagnostic_report
        .diagnostics
        .iter()
        .map(|d| format!("{}: {}", d.code, d.message))
        .collect::<Vec<_>>()
        .join(" | ")
}

fn hash_of(expr: &str) -> String {
    let body = format!(
        "let a = field_sphere(r: 3mm);\nlet b = move(field_sphere(r: 3mm), by: [2mm, 0mm, 0mm]);\nlet c = move(field_sphere(r: 3mm), by: [0mm, 2mm, 0mm]);\nfield_to_solid({expr}, quality: \"draft\")"
    );
    let o = build(&body);
    assert!(o.exit_code == 0, "{expr}: {}", diags(&o));
    o.project_report.parts[0].ir_hash.clone()
}

#[test]
fn m51c2_plus_is_union() {
    assert_eq!(hash_of("a + b"), hash_of("union([a, b])"));
}

#[test]
fn m51c2_minus_is_subtraction() {
    let sub = hash_of("a - b");
    assert_ne!(sub, hash_of("a + b"));
    assert_ne!(sub, hash_of("intersection([a, b])"));
    assert_ne!(sub, hash_of("a"));
}

#[test]
fn m51c2_intersection_differs_from_union() {
    assert_ne!(hash_of("intersection([a, b])"), hash_of("union([a, b])"));
}

#[test]
fn m51c2_list_folds_left() {
    assert_eq!(
        hash_of("union([a, b, c])"),
        hash_of("union([union([a, b]), c])")
    );
    assert_eq!(hash_of("union([a, b, c])"), hash_of("a + b + c"));
}

#[test]
fn m51c2_mixed_list_is_rejected() {
    let o = build(
        "let a = field_sphere(r: 3mm);\nfield_to_solid(union([a, sphere(r: 3mm)]), quality: \"draft\")",
    );
    assert!(o.exit_code != 0);
}

#[test]
fn m51c2_old_names_are_gone() {
    for call in [
        "field_union(a, a)",
        "field_intersect(a, a)",
        "field_subtract(a, a)",
    ] {
        let o = build(&format!(
            "let a = field_sphere(r: 3mm);\nfield_to_solid({call}, quality: \"draft\")"
        ));
        assert!(o.exit_code != 0, "{call} compila ancora");
    }
}
