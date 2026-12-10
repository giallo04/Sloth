// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-61b: `map`, `filter`, `fold` con funzioni nominate (nessuna lambda).

use sloth_core::{BuildOptions, BuildOutput, build_source};

fn build(fns: &str, body: &str) -> BuildOutput {
    let src = format!("sloth 1.2;\n{fns}\npart P() {{\n{body}\n}}\n");
    let mut opts = BuildOptions::default();
    opts.dfam.set_lenient(true);
    build_source("m61b.sloth", &src, &opts)
}

fn diags(o: &BuildOutput) -> String {
    o.diagnostic_report
        .diagnostics
        .iter()
        .map(|d| format!("{}: {}", d.code, d.message))
        .collect::<Vec<_>>()
        .join(" | ")
}

fn ok(fns: &str, body: &str) {
    let o = build(fns, body);
    assert!(o.exit_code == 0, "{}", diags(&o));
}

const SOLID: &str = r#"box([10mm, 10mm, 10mm], align: "center")"#;
const FNS: &str = r#"
fn double(x: Length) -> Length { x * 2 }
fn big(x: Length) -> Bool { x > 1.5mm }
fn add(a: Length, b: Length) -> Length { a + b }
"#;

#[test]
fn m61b_map_with_user_fn_by_name() {
    ok(
        FNS,
        &format!(
            r#"
    let m = map([1mm, 2mm, 3mm], "double");
    assert sum(m) == 12mm, "map doubles";
    assert len(m) == 3, "map keeps length";
    {SOLID}"#
        ),
    );
}

#[test]
fn m61b_filter_keeps_matching_elements() {
    ok(
        FNS,
        &format!(
            r#"
    let f = filter([1mm, 2mm, 3mm], "big");
    assert len(f) == 2, "filter len";
    assert sum(f) == 5mm, "filter keeps originals";
    {SOLID}"#
        ),
    );
}

#[test]
fn m61b_fold_accumulates() {
    ok(
        FNS,
        &format!(
            r#"
    assert fold([1mm, 2mm, 3mm], 0mm, "add") == 6mm, "fold sum";
    assert fold([1, 5, 3], 0, "max") == 5, "fold with builtin";
    {SOLID}"#
        ),
    );
}

#[test]
fn m61b_ufcs_and_builtin_by_name() {
    ok(
        FNS,
        &format!(
            r#"
    let m = [1mm, 2mm, 3mm].map("double");
    assert sum(m) == 12mm, "ufcs map";
    assert sum(map([1, -2, 3], "abs")) == 6, "builtin by name";
    {SOLID}"#
        ),
    );
}

#[test]
fn m61b_composes_with_m61a() {
    ok(
        FNS,
        &format!(
            r#"
    let m = sort(map([3mm, 1mm, 2mm], "double"), desc: true);
    assert m[0] == 6mm, "sorted mapped";
    {SOLID}"#
        ),
    );
}

#[test]
fn m61b_non_callable_is_e4010() {
    let o = build(FNS, &format!("let m = map([1mm, 2mm], 3);\n{SOLID}"));
    assert!(o.exit_code != 0);
    assert!(diags(&o).contains("E4010"), "{}", diags(&o));
}

#[test]
fn m61b_unknown_function_name_is_e3002() {
    let o = build(FNS, &format!("let m = map([1mm, 2mm], \"nope\");\n{SOLID}"));
    assert!(o.exit_code != 0);
    assert!(diags(&o).contains("E3002"), "{}", diags(&o));
}

#[test]
fn m61b_filter_predicate_must_return_bool() {
    let o = build(
        FNS,
        &format!("let m = filter([1mm, 2mm], \"double\");\n{SOLID}"),
    );
    assert!(o.exit_code != 0);
    assert!(diags(&o).contains("E4010"), "{}", diags(&o));
}

/// Sonda: la funzione passata come identificatore nudo (`map(xs, double)`).
#[test]
fn m61b_fn_as_bare_identifier() {
    ok(
        FNS,
        &format!(
            r#"
    assert sum(map([1mm, 2mm, 3mm], double)) == 12mm, "bare ident";
    {SOLID}"#
        ),
    );
}
