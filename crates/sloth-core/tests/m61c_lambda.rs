// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-61c: lambda anonime `|x| expr`, `|x: T| expr`, `|| expr`.

use sloth_core::{BuildOptions, BuildOutput, build_source};

const SOLID: &str = r#"box([10mm, 10mm, 10mm], align: "center")"#;

fn build(body: &str) -> BuildOutput {
    let src = format!("sloth 1.2;\npart P() {{\n{body}\n{SOLID}\n}}\n");
    let mut opts = BuildOptions::default();
    opts.dfam.set_lenient(true);
    build_source("m61c.sloth", &src, &opts)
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

#[test]
fn m61c_map_filter_fold_with_lambda() {
    ok(r#"
    assert sum(map([1mm, 2mm, 3mm], |x| x * 2)) == 12mm, "map";
    let f = filter([1mm, 2mm, 3mm], |x| x > 1.5mm);
    assert len(f) == 2, "filter len";
    assert sum(f) == 5mm, "filter sum";
    assert fold([1mm, 2mm, 3mm], 0mm, |a, b| a + b) == 6mm, "fold";
    "#);
}

#[test]
fn m61c_typed_parameters_and_block_body() {
    ok(r#"
    assert sum(map([1mm, 2mm, 3mm], |x: Length| x * 2)) == 12mm, "typed";
    let g = map([1mm, 2mm], |x| { let y = x * 3; y });
    assert sum(g) == 9mm, "block body";
    "#);
}

#[test]
fn m61c_zero_arg_lambda() {
    ok(r#"
    let f = || 5mm;
    assert f() == 5mm, "zero-arg";
    "#);
}

#[test]
fn m61c_let_bound_lambda_is_callable() {
    ok(r#"
    let f = |x| x * 2;
    assert f(3) == 6, "call";
    "#);
}

#[test]
fn m61c_captures_local_variables() {
    ok(r#"
    let k = 3;
    let m = map([1, 2, 3], |x| x * k);
    assert sum(m) == 18, "capture";
    "#);
}

#[test]
fn m61c_capture_survives_leaving_its_scope() {
    ok(r#"
    let f = if true { let k = 4mm; |x| x * k } else { |x| x };
    assert sum(map([1mm, 2mm], f)) == 12mm, "escaped closure";
    "#);
}

#[test]
fn m61c_composes_with_named_fn_strings_and_m61a() {
    ok(r#"
    let m = sort(map([3mm, 1mm, 2mm], |x| x * 2), desc: true);
    assert m[0] == 6mm, "sorted";
    assert sum(map([1, -2, 3], "abs")) == 6, "string name still works";
    "#);
}

#[test]
fn m61c_bitwise_or_is_still_an_error() {
    let o = build("let a = 1 | 2;");
    assert!(o.exit_code != 0, "`|` as a binary operator must still fail");
}

#[test]
fn m61c_unterminated_parameters_is_an_error() {
    let o = build("let f = |x x * 2;");
    assert!(o.exit_code != 0);
}
