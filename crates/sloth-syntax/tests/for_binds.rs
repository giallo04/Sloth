// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Cicli `for` a più legami (RFC A11): `for i, x in L` e `for i in A, j in B`.

use sloth_diag::SourceFile;
use sloth_syntax::{fmt::format_module, parse};

fn roundtrip(src: &str) -> String {
    let out = parse(&SourceFile::new("t.sloth", src));
    assert!(
        out.diagnostics.is_empty(),
        "unexpected diagnostics: {:?}",
        out.diagnostics
    );
    format_module(&out.module)
}

fn wrap(expr: &str) -> String {
    format!("sloth 2.0;\npart P {{\n    {expr}\n}}\n")
}

#[test]
fn m2_a11_single_bind_is_unchanged() {
    let f = roundtrip(&wrap("union(for i in 0..3 { sphere(1).at(i) })"));
    assert!(f.contains("for i in 0..3"), "{f}");
}

#[test]
fn m2_a11_indexed_bind_is_kept_by_the_formatter() {
    let f = roundtrip(&wrap("union(for i, p in pts { sphere(1).at(by: p) })"));
    assert!(f.contains("for i, p in pts"), "{f}");
}

#[test]
fn m2_a11_product_is_kept_by_the_formatter() {
    let f = roundtrip(&wrap(
        "union(for i in 0..3, j in 0..i where i + j < 4 { sphere(1).at(i, j) })",
    ));
    assert!(
        f.contains("for i in 0..3, j in 0..i where i + j < 4"),
        "{f}"
    );
}

#[test]
fn m2_a11_indexed_and_product_combine() {
    let f = roundtrip(&wrap(
        "union(for k, a in xs, b in 0..2 { sphere(1).at(k, b) })",
    ));
    assert!(f.contains("for k, a in xs, b in 0..2"), "{f}");
}

#[test]
fn m2_a11_missing_in_is_an_error() {
    let out = parse(&SourceFile::new(
        "t.sloth",
        &wrap("union(for i, p { sphere(1) })"),
    ));
    assert!(out.diagnostics.iter().any(|d| d.code.ends_with("E2001")));
}

#[test]
fn m2_a11_formatting_is_idempotent() {
    let once = roundtrip(&wrap(
        "union(for i, p in pts, j in 0..2 { sphere(1).at(i, j) })",
    ));
    let twice = roundtrip(&once);
    assert_eq!(once, twice);
}
