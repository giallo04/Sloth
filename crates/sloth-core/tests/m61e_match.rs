// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-61e: `match` con letterali, `_`, binding, alternative `|` e guardie.

use sloth_core::{BuildOptions, BuildOutput, build_source};

const SOLID: &str = r#"box([10mm, 10mm, 10mm], align: "center")"#;

fn build(body: &str) -> BuildOutput {
    let src = format!("sloth 1.2;\npart P() {{\n{body}\n{SOLID}\n}}\n");
    let mut opts = BuildOptions::default();
    opts.dfam.set_lenient(true);
    build_source("m61e.sloth", &src, &opts)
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
fn m61e_int_literals_and_wildcard() {
    ok(r#"
    let n = 1;
    let d = match n { 0 => 1mm, 1 => 2mm, _ => 3mm };
    assert d == 2mm, "int";
    let e = match 9 { 0 => 1mm, _ => 3mm };
    assert e == 3mm, "wildcard";
    "#);
}

#[test]
fn m61e_alternatives() {
    ok(r#"
    let d = match 2 { 0 => 1mm, 1 | 2 | 3 => 2mm, _ => 9mm };
    assert d == 2mm, "alt";
    "#);
}

#[test]
fn m61e_binding_and_guard() {
    ok(r#"
    let f = |n| match n { 0 => 0, k if k > 10 => k * 2, k => k + 1 };
    assert f(0) == 0, "zero";
    assert f(20) == 40, "guard";
    assert f(5) == 6, "bind";
    "#);
}

#[test]
fn m61e_strings_and_bools() {
    ok(r#"
    let a = match "b" { "a" => 1, "b" => 2, _ => 3 };
    assert a == 2, "str";
    let b = match true { true => 10, false => 20 };
    assert b == 10, "bool";
    "#);
}

#[test]
fn m61e_quantity_and_negative_literals() {
    ok(r#"
    let a = match 5mm { 1mm => 1, 5mm => 2, _ => 3 };
    assert a == 2, "qty";
    let b = match -3 { -3 => 7, _ => 8 };
    assert b == 7, "neg";
    "#);
}

#[test]
fn m61e_block_body() {
    ok(r#"
    let d = match 1 { 1 => { let y = 4mm; y * 2 }, _ => 0mm };
    assert d == 8mm, "block";
    "#);
}

#[test]
fn m61e_binding_scope_does_not_leak() {
    let o = build("let d = match 1 { k => k };\nlet z = k;");
    assert!(o.exit_code != 0, "k non deve essere visibile");
    assert!(diags(&o).contains("E3001"), "{}", diags(&o));
}

#[test]
fn m61e_non_exhaustive_match_is_e4015() {
    let o = build("let d = match 5 { 0 => 1mm, 1 => 2mm };\nassert d == 1mm, \"x\";");
    assert!(o.exit_code != 0, "doveva fallire");
    assert!(diags(&o).contains("E4015"), "{}", diags(&o));
}

#[test]
fn m61e_guarded_catch_all_is_not_exhaustive() {
    let o = build("let d = match 1 { k if k > 0 => 1 };");
    assert!(diags(&o).contains("E4015"), "{}", diags(&o));
}

#[test]
fn m61e_bool_match_with_both_arms_is_exhaustive() {
    ok(r#"let d = match true { true => 1, false => 2 };
    assert d == 1, "ok";"#);
}

#[test]
fn m61e_missing_fat_arrow_is_a_syntax_error() {
    let o = build("let d = match 1 { 1 2 };");
    assert!(o.exit_code != 0, "doveva fallire");
    assert!(diags(&o).contains("E2001"), "{}", diags(&o));
}
