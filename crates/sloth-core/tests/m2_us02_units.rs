// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! US-02 (RFC A1): unità implicite in `sloth 2.0;`.

use sloth_core::migrate::migrate_source;
use sloth_core::{BuildOptions, BuildOutput, build_source};

fn build(src: &str) -> BuildOutput {
    build_source("t.sloth", src, &BuildOptions::default())
}

fn errors(out: &BuildOutput) -> Vec<(String, String)> {
    out.diagnostic_report
        .diagnostics
        .iter()
        // I controlli di stampabilità (P****) non riguardano le unità.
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

fn same(concise: &str, explicit: &str) {
    assert_eq!(
        hashes(&format!("sloth 2.0;\n{concise}\n")),
        hashes(&format!("sloth 1.2;\n{explicit}\n"))
    );
}

fn fails(src: &str, code: &str, needle: &str) {
    let got = errors(&build(&format!("sloth 2.0;\n{src}\n")));
    assert!(
        got.iter()
            .any(|(c, m)| c.ends_with(code) && m.contains(needle)),
        "atteso {code} con {needle:?}: {got:?}"
    );
}

#[test]
fn m2_us02_ac01_position_vector() {
    same(
        "part A() { sphere(r: 2, align: \"center\").move(by: [14, -2.5, 16.5]) }",
        "part A() { sphere(r: 2mm, align: \"center\").move(by: [14mm, -2.5mm, 16.5mm]) }",
    );
}

#[test]
fn m2_us02_ac02_unit_cm() {
    same(
        "unit cm;\npart A() { box(2, align: \"center\") }",
        "part A() { box(20mm, align: \"center\") }",
    );
}

#[test]
fn m2_us02_ac03_length_and_angle_uses() {
    fails(
        "part A() { let a = 5; sphere(r: a, align: \"center\").rotate(by: [0, 0, a]) }",
        "E4016",
        "`a` is used both as",
    );
}

#[test]
fn m2_us02_ac04_length_plus_angle() {
    fails(
        "part A() { sphere(r: 5mm + 30deg, align: \"center\") }",
        "E4001",
        "`Length`",
    );
}

#[test]
fn m2_us02_ac05_let_from_use() {
    same(
        "part A() { let r = 5; sphere(r: r, align: \"center\") }",
        "part A() { sphere(r: 5mm, align: \"center\") }",
    );
}

#[test]
fn m2_us02_ac06_sum_and_factor() {
    same(
        "part A() { let w = 10mm; sphere(r: w * 0.5 + 2, align: \"center\") }",
        "part A() { sphere(r: 7mm, align: \"center\") }",
    );
    same(
        "unit cm;\npart A() { let w = 10mm; sphere(r: w * 0.5 + 2, align: \"center\") }",
        "part A() { sphere(r: 25mm, align: \"center\") }",
    );
}

#[test]
fn m2_us02_ac07_library_const_without_unit() {
    let dir = std::env::temp_dir().join(format!("sloth_us02_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("lib.sloth"), "sloth 2.0;\nconst R = 5;\n").unwrap();
    let main = dir.join("main.sloth");
    let out = build_source(
        main.to_str().unwrap(),
        "sloth 2.0;\nuse \"lib.sloth\";\npart A() { sphere(r: R, align: \"center\") }\n",
        &BuildOptions::default(),
    );
    std::fs::remove_dir_all(&dir).ok();
    let got = errors(&out);
    assert!(
        got.iter()
            .any(|(c, m)| c.ends_with("E4017") && m.contains("5mm")),
        "{got:?}"
    );
}

#[test]
fn m2_us02_ac08_migrate_keeps_ir_hash() {
    let old = "sloth 1.2;\n\n// commento da conservare\nconst R = 5mm;\n\npart A() {\n    let h = 10mm;\n    cylinder(r: 3mm, h: h).rotate(by: [0deg, 90deg, 0deg]).move(by: [R, 0mm, 2cm])\n}\n";
    let new = migrate_source("t.sloth", old).unwrap();
    assert!(new.starts_with("sloth 2.0;"), "{new}");
    assert!(new.contains("// commento da conservare"), "{new}");
    assert!(new.contains("const R = 5;"), "{new}");
    assert!(new.contains("2cm"), "{new}");
    assert!(!new.contains("deg") && !new.contains("3mm"), "{new}");
    assert_eq!(hashes(old), hashes(&new));
}

#[test]
fn m2_us02_ac09_pure_expression() {
    same(
        "part A() { sphere(r: 10 / 2, align: \"center\") }",
        "part A() { sphere(r: 5mm, align: \"center\") }",
    );
}

#[test]
fn m2_us02_ac10_radius_and_range_bound() {
    fails(
        "part A() {\n    let n = 5;\n    for i in 0..n { sphere(r: n, align: \"center\").move(by: [i * 20, 0, 0]) }\n}",
        "E4016",
        "`n` is used both as",
    );
}

/// BR-02: con `unit cm;` un numero non deve diventare mm in silenzio passando da una funzione.
#[test]
fn m2_us02_br02_lambdas_keep_the_file_unit() {
    let want = "part A() { box([20mm, 20mm, 10mm], align: \"center\") }";
    for body in [
        "let h = |i| 1; box([2, 2, h(0)], align: \"center\")",
        "let h = |n| match n { 0 => 1, _ => 2 }; box([2, 2, h(0)], align: \"center\")",
        "let h = |i| 1; box([2, 2, map(range(1), h)[0]], align: \"center\")",
        "let f = |v| v.x; box([2, 2, f([1, 0, 0])], align: \"center\")",
    ] {
        same(&format!("unit cm;\npart A() {{ {body} }}"), want);
    }
}

#[test]
fn m2_us02_armature_pose_and_warp() {
    same(
        "part A() { let arm = armature([{a: [0, 0, 0], b: [0, 0, 20], name: \"u\"}]); pose(cylinder(h: 20, d: 8, align: \"center\"), arm, {u: {rotate: [0, 30, 0]}}, falloff: 8, cell: 1) }",
        "part A() { let arm = armature([{a: [0mm, 0mm, 0mm], b: [0mm, 0mm, 20mm], name: \"u\"}]); pose(cylinder(h: 20mm, d: 8mm, align: \"center\"), arm, {u: {rotate: [0deg, 30deg, 0deg]}}, falloff: 8mm, cell: 1mm) }",
    );
    same(
        "part A() { warp(box([10, 10, 20], align: \"center\"), |p| [p.z * 0.1, 0, 2], grid: [2, 2, 4], cell: 1) }",
        "part A() { warp(box([10mm, 10mm, 20mm], align: \"center\"), |p| [p.z * 0.1, 0mm, 2mm], grid: [2, 2, 4], cell: 1mm) }",
    );
}

#[test]
fn m2_us02_set_without_unit_uses_the_file_unit() {
    let opts = BuildOptions {
        set_overrides: [("h".to_string(), "3".to_string())].into(),
        ..Default::default()
    };
    let out = build_source(
        "t.sloth",
        "sloth 2.0;\nunit cm;\nparam h: Length = 1;\npart A() { box([2, 2, h], align: \"center\") }\n",
        &opts,
    );
    assert_eq!(
        out.project_report.parts[0].ir_hash,
        hashes("sloth 1.2;\npart A() { box([20mm, 20mm, 30mm], align: \"center\") }\n")[0]
    );
}
