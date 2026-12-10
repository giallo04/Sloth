// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-61: il formatter e' idempotente e produce sorgente valido per spread, `match` e lambda.

use sloth_core::{BuildOptions, build_source, format_source};

const SRC: &str = r#"sloth 1.2;
part P() {
    let base = { a: 1mm, b: 2mm };
    let r = { ..base, b: 5mm };
    let s = { ..{ ..base, b: 7mm }, c: 1mm };
    let d = match 2 { 0 => ({ a: 1 }), 1 | 2 if r.b > 1mm => ({ a: 2 }), k => ({ a: k }) };
    let q = match 1 { 1 => { let y = 4mm; y * 2 }, _ => 0mm };
    let w = match -3 { -3 => "neg", _ => "other" };
    let f = |x| match x { 0 => 0, k if k > 10 => k * 2, k => k + 1 };
    assert d.a == 2, "d";
    assert q == 8mm, "q";
    assert s.c == 1mm, "s";
    assert f(20) == 40, "f";
    box([10mm, 10mm, 10mm], align: "center")
}
"#;

#[test]
fn m61f_formatter_is_idempotent_on_spread_and_match() {
    let first = format_source("m61f.sloth", SRC).expect("first format");
    let second = format_source("m61f.sloth", &first).expect("second format");
    assert_eq!(first, second, "formatter must be idempotent:\n{first}");
}

#[test]
fn m61f_formatted_source_still_builds() {
    let first = format_source("m61f.sloth", SRC).expect("format");
    let mut opts = BuildOptions::default();
    opts.dfam.set_lenient(true);
    let o = build_source("m61f.sloth", &first, &opts);
    let msgs: Vec<String> = o
        .diagnostic_report
        .diagnostics
        .iter()
        .map(|d| format!("{}: {}", d.code, d.message))
        .collect();
    assert!(o.exit_code == 0, "{}\n---\n{first}", msgs.join(" | "));
}
