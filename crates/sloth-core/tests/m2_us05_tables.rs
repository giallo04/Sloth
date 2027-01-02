// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! US-05 AC-01 e AC-03 (RFC A8): tabelle compatte `rows { ... }` in `sloth 2.0;`.

use sloth_core::migrate::migrate_source;
use sloth_core::{BuildOptions, BuildOutput, build_source, format_source};

fn build(src: &str) -> BuildOutput {
    build_source("t.sloth", src, &BuildOptions::default())
}

fn errors(out: &BuildOutput) -> Vec<(String, String)> {
    out.diagnostic_report
        .diagnostics
        .iter()
        .filter(|d| d.severity == sloth_diag::Severity::Error && !d.code.starts_with("SLO-P"))
        .map(|d| (d.code.to_string(), d.message.clone()))
        .collect()
}

fn hashes(src: &str) -> Vec<String> {
    let out = build(src);
    assert!(errors(&out).is_empty(), "{src}\n{:?}", errors(&out));
    let h: Vec<String> = out
        .project_report
        .parts
        .iter()
        .map(|p| p.ir_hash.clone())
        .collect();
    assert!(!h.is_empty(), "nessuna parte: {src}");
    h
}

/// Stesso `ir_hash` tra la forma breve 2.0 e la forma 1.x.
fn same(concise: &str, explicit: &str) {
    assert_eq!(
        hashes(&format!("sloth 2.0;\n{concise}\n")),
        hashes(&format!("sloth 1.2;\n{explicit}\n"))
    );
}

fn fails(header: &str, src: &str, code: &str, needle: &str) {
    let got = errors(&build(&format!("{header}\n{src}\n")));
    assert!(
        got.iter()
            .any(|(c, m)| c.ends_with(code) && m.contains(needle)),
        "atteso {code} con {needle:?}: {got:?}"
    );
}

#[test]
fn m2_us05_ac01_rows_match_the_list_of_lists() {
    same(
        "part A() { hull(rows { 0 0 0; 9 0 0; 0 9 0; 0 0 9 }) }",
        "part A() { hull([[0mm, 0mm, 0mm], [9mm, 0mm, 0mm], [0mm, 9mm, 0mm], [0mm, 0mm, 9mm]]) }",
    );
}

#[test]
fn m2_us05_negative_decimal_and_unit_cells() {
    same(
        "part A() { hull(rows { 4.68 -32.82 41; 1cm 0 0; 0 0.5 -2; 0 0 0 }) }",
        "part A() { hull([[4.68mm, -32.82mm, 41mm], [10mm, 0mm, 0mm], [0mm, 0.5mm, -2mm], [0mm, 0mm, 0mm]]) }",
    );
}

#[test]
fn m2_us05_trailing_semicolon_and_one_row() {
    same(
        "part A() { hull(rows { 0 0 0; 9 0 0; 0 9 0; 0 0 9; }) }",
        "part A() { hull([[0mm, 0mm, 0mm], [9mm, 0mm, 0mm], [0mm, 9mm, 0mm], [0mm, 0mm, 9mm]]) }",
    );
}

#[test]
fn m2_us05_ac03_row_with_a_missing_value() {
    fails(
        "sloth 2.0;",
        "part A() { hull(rows { 0 0 0; 9 0; 0 9 0; 0 0 9 }) }",
        "E2012",
        "row 2 has 2 values, expected 3",
    );
}

#[test]
fn m2_us05_bad_tables() {
    fails(
        "sloth 2.0;",
        "part A() { hull(rows { }) }",
        "E2012",
        "empty",
    );
    fails(
        "sloth 2.0;",
        "part A() { hull(rows { 0 a 0; 1 1 1 }) }",
        "E2012",
        "number",
    );
    fails(
        "sloth 2.0;",
        "part A() { hull(rows { 0 0 0 + 1; 1 1 1 }) }",
        "E2012",
        "number",
    );
}

#[test]
fn m2_us05_rows_needs_2_0() {
    fails(
        "sloth 1.2;",
        "part A() { hull(rows { 0mm 0mm 0mm; 9mm 0mm 0mm; 0mm 9mm 0mm; 0mm 0mm 9mm }) }",
        "E2013",
        "sloth 2.0",
    );
}

#[test]
fn m2_us05_rows_stays_a_valid_name() {
    same(
        "const rows = 3; part A() { sphere(r: rows, align: \"center\") }",
        "const rows = 3mm; part A() { sphere(r: rows, align: \"center\") }",
    );
}

#[test]
fn m2_us05_fmt_is_stable() {
    let src = "sloth 2.0;\npart A() {\n    hull(rows { 0 0 0; 9 0 0; 0 9 0; 0 0 9 })\n}\n";
    let once = format_source("t.sloth", src).unwrap();
    assert!(once.contains("rows {\n"), "{once}");
    assert!(once.contains("9 0 0;"), "{once}");
    assert_eq!(format_source("t.sloth", &once).unwrap(), once);
    assert_eq!(hashes(&once), hashes(src));
}

#[test]
fn m2_us05_migrate_turns_point_lists_into_tables() {
    let old = "sloth 1.2;\npart A() {\n    hull([[0mm, 0mm, 0mm], [9mm, 0mm, 0mm], [0mm, 9mm, 0mm], [0mm, 0mm, 9mm]])\n}\n";
    let new = migrate_source("t.sloth", old).unwrap();
    assert!(new.contains("rows {"), "{new}");
    assert!(!new.contains("[["), "{new}");
    assert_eq!(hashes(&new), hashes(old));
}

#[test]
fn m2_us05_migrate_keeps_lists_with_expressions_or_comments() {
    let old = "sloth 1.2;\nconst w = 4mm;\npart A() {\n    hull([[0mm, 0mm, 0mm], [w, 0mm, 0mm], [0mm, 9mm, 0mm], [0mm, 0mm, 9mm]])\n}\n";
    let new = migrate_source("t.sloth", old).unwrap();
    assert!(!new.contains("rows {"), "{new}");
    assert_eq!(hashes(&new), hashes(old));
}
