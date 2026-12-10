// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-61d: spread dei record `{ ..base }` e `{ ..base, k: v }`.

use sloth_core::{BuildOptions, BuildOutput, build_source};

const SOLID: &str = r#"box([10mm, 10mm, 10mm], align: "center")"#;

fn build(body: &str) -> BuildOutput {
    let src = format!("sloth 1.2;\npart P() {{\n{body}\n{SOLID}\n}}\n");
    let mut opts = BuildOptions::default();
    opts.dfam.set_lenient(true);
    build_source("m61d.sloth", &src, &opts)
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
fn m61d_plain_spread_copies_all_fields() {
    ok(r#"
    let base = { a: 1mm, b: 2mm };
    let r = { ..base };
    assert r.a == 1mm, "a";
    assert r.b == 2mm, "b";
    "#);
}

#[test]
fn m61d_explicit_field_overrides_base() {
    ok(r#"
    let base = { a: 1mm, b: 2mm };
    let r = { ..base, b: 5mm };
    assert r.a == 1mm, "a kept";
    assert r.b == 5mm, "b overridden";
    "#);
}

#[test]
fn m61d_spread_can_add_new_fields() {
    ok(r#"
    let base = { a: 1mm };
    let r = { ..base, c: 3mm };
    assert r.a == 1mm, "a";
    assert r.c == 3mm, "c";
    "#);
}

#[test]
fn m61d_base_is_not_mutated() {
    ok(r#"
    let base = { a: 1mm, b: 2mm };
    let r = { ..base, b: 9mm };
    assert base.b == 2mm, "base unchanged";
    assert r.b == 9mm, "copy changed";
    "#);
}

#[test]
fn m61d_nested_spread_and_trailing_comma() {
    ok(r#"
    let base = { a: 1mm, b: 2mm };
    let r = { ..{ ..base, b: 7mm }, c: 1mm, };
    assert r.a == 1mm, "a";
    assert r.b == 7mm, "b";
    assert r.c == 1mm, "c";
    let s = { ..base, };
    assert s.a == 1mm, "only spread, trailing comma";
    "#);
}

#[test]
fn m61d_spread_of_non_record_is_e4014() {
    let o = build("let r = { ..5 };");
    assert!(o.exit_code != 0, "doveva fallire");
    assert!(diags(&o).contains("E4014"), "{}", diags(&o));
}
