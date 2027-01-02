// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! US-03 (RFC A2 e A3): `.at(...)`, `.color(...)` e `#colore` in `sloth 2.0;`.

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
fn m2_us03_ac01_at_and_color_match_1x() {
    same(
        "part A() { sphere(r: 2.8, align: \"center\").at(14, -2.5, 16.5).color(#8a6242) }",
        "part A() { sphere(r: 2.8mm, align: \"center\").move(by: [14mm, -2.5mm, 16.5mm]).paint(color: hex(\"#8a6242\")) }",
    );
}

#[test]
fn m2_us03_ac01_color_with_alpha_and_material() {
    same(
        "part A() { box([4, 4, 4], align: \"center\").color(#8a6242cc) }",
        "part A() { box([4mm, 4mm, 4mm], align: \"center\").paint(color: hex(\"#8a6242cc\")) }",
    );
    same(
        "part A() { box([4, 4, 4], align: \"center\").color(#8a6242) }",
        "part A() { box([4mm, 4mm, 4mm], align: \"center\").material(color: hex(\"#8a6242\")) }",
    );
}

#[test]
fn m2_us03_ac02_omitted_axes_are_zero() {
    same(
        "part A() { sphere(r: 2, align: \"center\").at(x: 14) }",
        "part A() { sphere(r: 2mm, align: \"center\").move(by: [14mm, 0mm, 0mm]) }",
    );
    same(
        "part A() { sphere(r: 2, align: \"center\").at(14) }",
        "part A() { sphere(r: 2mm, align: \"center\").move(by: [14mm, 0mm, 0mm]) }",
    );
    same(
        "part A() { sphere(r: 2, align: \"center\").at(1, 2) }",
        "part A() { sphere(r: 2mm, align: \"center\").move(by: [1mm, 2mm, 0mm]) }",
    );
    same(
        "part A() { sphere(r: 2, align: \"center\").at(z: 5, x: 1) }",
        "part A() { sphere(r: 2mm, align: \"center\").move(by: [1mm, 0mm, 5mm]) }",
    );
}

#[test]
fn m2_us03_at_accepts_list_and_by() {
    same(
        "part A() { sphere(r: 2, align: \"center\").at([1, 2, 3]) }",
        "part A() { sphere(r: 2mm, align: \"center\").move(by: [1mm, 2mm, 3mm]) }",
    );
    same(
        "part A() { sphere(r: 2, align: \"center\").at(by: [1, 2, 3]) }",
        "part A() { sphere(r: 2mm, align: \"center\").move(by: [1mm, 2mm, 3mm]) }",
    );
}

#[test]
fn m2_us03_at_with_units_and_expressions() {
    same(
        "const w = 10; part A() { sphere(r: 2, align: \"center\").at(w * 0.5 + 1, 2cm) }",
        "const w = 10mm; part A() { sphere(r: 2mm, align: \"center\").move(by: [w * 0.5 + 1mm, 20mm, 0mm]) }",
    );
}

#[test]
fn m2_us03_ac03_bad_color() {
    fails(
        "sloth 2.0;",
        "part A() { sphere(r: 2, align: \"center\").color(#8a62) }",
        "E2008",
        "#8a62",
    );
    fails(
        "sloth 2.0;",
        "part A() { sphere(r: 2, align: \"center\").color(#zzzzzz) }",
        "E2008",
        "#zzzzzz",
    );
}

#[test]
fn m2_us03_color_literal_needs_2_0() {
    fails(
        "sloth 1.2;",
        "part A() { sphere(r: 2mm, align: \"center\").paint(color: #8a6242) }",
        "E2008",
        "sloth 2.0",
    );
}

#[test]
fn m2_us03_bad_at_arguments() {
    for bad in [
        ".at()",
        ".at(1, 2, 3, 4)",
        ".at(x: 1, 2)",
        ".at(x: 1, x: 2)",
        ".at(w: 1)",
    ] {
        fails(
            "sloth 2.0;",
            &format!("part A() {{ sphere(r: 2, align: \"center\"){bad} }}"),
            "E2009",
            ".at",
        );
    }
}

#[test]
fn m2_us03_1x_files_keep_their_meaning() {
    // In un file 1.x `.at` non esiste: resta un nome sconosciuto, come prima.
    let got = errors(&build(
        "sloth 1.2;\npart A() { sphere(r: 2mm, align: \"center\").at(1mm, 2mm, 3mm) }\n",
    ));
    assert!(!got.is_empty());
}

#[test]
fn m2_us03_fmt_keeps_the_short_forms() {
    let src = "sloth 2.0;\npart A() {\n    sphere(r: 2, align: \"center\").at(1, 2, 3).color(#8a6242)\n}\n";
    let out = format_source("t.sloth", src).unwrap();
    assert!(out.contains(".at(1, 2, 3).color(#8a6242)"), "{out}");
}

#[test]
fn m2_us03_migrate_uses_the_short_forms_and_keeps_ir_hash() {
    let old = "sloth 1.2;\npart A() {\n    sphere(r: 2.8mm).move(by: [14mm, -2.5mm, 16.5mm]).paint(color: hex(\"#8a6242\"))\n        + box([2mm, 2mm, 2mm]).move(by: [0mm, 0mm, 5mm])\n        + box([2mm, 2mm, 2mm]).move(by: [5mm, 0mm, 0mm])\n        + box([2mm, 2mm, 2mm]).move(by: [1mm, 2mm, 0mm])\n}\n";
    let new = migrate_source("t.sloth", old).unwrap();
    assert!(new.contains(".at(14, -2.5, 16.5).color(#8a6242)"), "{new}");
    assert!(new.contains(".at(z: 5)"), "{new}");
    assert!(new.contains(".at(5)"), "{new}");
    assert!(new.contains(".at(1, 2)"), "{new}");
    assert_eq!(hashes(&new), hashes(old));
}

#[test]
fn m2_us03_migrate_leaves_non_literal_vectors_alone() {
    let old =
        "sloth 1.2;\npart A() {\n    let p = [1mm, 2mm, 3mm];\n    sphere(r: 2mm, align: \"center\").move(by: p)\n}\n";
    let new = migrate_source("t.sloth", old).unwrap();
    assert!(new.contains(".move(by: p)"), "{new}");
    assert_eq!(hashes(&new), hashes(old));
}
