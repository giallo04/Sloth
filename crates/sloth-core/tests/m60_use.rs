// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-60: `use "file.sloth";` (include piatto di file utente).

use sloth_core::{BuildOptions, CheckOutput, build_source, check_source};
use std::path::{Path, PathBuf};

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sloth_m60_{}_{}", std::process::id(), name));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn write(dir: &Path, file: &str, text: &str) {
    std::fs::write(dir.join(file), text).unwrap();
}

fn main_name(dir: &Path) -> String {
    dir.join("main.sloth").display().to_string()
}

fn check(dir: &Path, src: &str) -> CheckOutput {
    check_source(&main_name(dir), src, false, false)
}

fn codes(out: &CheckOutput) -> Vec<String> {
    out.report
        .diagnostics
        .iter()
        .map(|d| d.code.clone())
        .collect()
}

const LIB_OK: &str = "sloth 1.2;\nfn side() -> Length {\n    20mm\n}\n";
const MAIN_OK: &str = "sloth 1.2;\nuse \"lib.sloth\";\npart A() {\n    box(size: side())\n}\n";

#[test]
fn m60_plain_use_checks_and_builds() {
    let d = tmp("plain");
    write(&d, "lib.sloth", LIB_OK);
    let c = check(&d, MAIN_OK);
    assert_eq!(c.exit_code, 0, "{:?}", c.report.diagnostics);
    let b = build_source(&main_name(&d), MAIN_OK, &BuildOptions::default());
    assert_eq!(b.exit_code, 0, "{:?}", b.diagnostic_report.diagnostics);
    assert_eq!(b.stl_files.len(), 1);
}

#[test]
fn m60_missing_file_is_e3410_at_the_use_line() {
    let d = tmp("missing");
    let c = check(&d, "sloth 1.2;\nuse \"nope.sloth\";\n");
    assert_eq!(codes(&c), vec!["FRM-E3410"], "{:?}", c.report.diagnostics);
    assert_eq!(c.exit_code, 1);
    let diag = &c.report.diagnostics[0];
    assert_eq!(diag.span.file, main_name(&d));
    assert_eq!(diag.span.start.line, 2);
}

#[test]
fn m60_cycle_is_e3411() {
    let d = tmp("cycle");
    write(
        &d,
        "a.sloth",
        "use \"b.sloth\";\nfn a() -> Length {\n    1mm\n}\n",
    );
    write(
        &d,
        "b.sloth",
        "use \"a.sloth\";\nfn b() -> Length {\n    1mm\n}\n",
    );
    let c = check(&d, "sloth 1.2;\nuse \"a.sloth\";\n");
    assert_eq!(codes(&c), vec!["FRM-E3411"], "{:?}", c.report.diagnostics);
}

#[test]
fn m60_diamond_includes_the_common_file_once() {
    let d = tmp("diamond");
    write(&d, "common.sloth", "fn c() -> Length {\n    1mm\n}\n");
    write(
        &d,
        "a.sloth",
        "use \"common.sloth\";\nfn a() -> Length {\n    c()\n}\n",
    );
    write(
        &d,
        "b.sloth",
        "use \"common.sloth\";\nfn b() -> Length {\n    c()\n}\n",
    );
    let src =
        "sloth 1.2;\nuse \"a.sloth\";\nuse \"b.sloth\";\npart P() {\n    box(size: a() + b())\n}\n";
    let c = check(&d, src);
    assert_eq!(c.exit_code, 0, "{:?}", c.report.diagnostics);
}

#[test]
fn m60_nested_paths_are_relative_to_the_importing_file() {
    let d = tmp("nested");
    std::fs::create_dir_all(d.join("sub")).unwrap();
    write(&d, "sub/inner.sloth", "fn i() -> Length {\n    3mm\n}\n");
    write(
        &d,
        "sub/outer.sloth",
        "use \"inner.sloth\";\nfn o() -> Length {\n    i()\n}\n",
    );
    let src = "sloth 1.2;\nuse \"sub/outer.sloth\";\npart P() {\n    box(size: o())\n}\n";
    let c = check(&d, src);
    assert_eq!(c.exit_code, 0, "{:?}", c.report.diagnostics);
}

#[test]
fn m60_library_with_a_part_is_e3412_at_its_own_line() {
    let d = tmp("libpart");
    write(
        &d,
        "lib.sloth",
        "sloth 1.2;\nfn ok() -> Length {\n    1mm\n}\npart Oops() {\n    box(size: 1mm)\n}\n",
    );
    let c = check(&d, "sloth 1.2;\nuse \"lib.sloth\";\n");
    assert_eq!(codes(&c), vec!["FRM-E3412"], "{:?}", c.report.diagnostics);
    let diag = &c.report.diagnostics[0];
    assert!(diag.span.file.ends_with("lib.sloth"), "{}", diag.span.file);
    assert_eq!(diag.span.start.line, 5);
}

#[test]
fn m60_error_inside_a_library_points_at_the_library() {
    let d = tmp("liberr");
    write(
        &d,
        "lib.sloth",
        "sloth 1.2;\nfn bad() -> Length {\n    missing_fn()\n}\n",
    );
    let src = "sloth 1.2;\nuse \"lib.sloth\";\npart A() {\n    box(size: bad())\n}\n";
    let c = check(&d, src);
    let diag = c
        .report
        .diagnostics
        .iter()
        .find(|x| x.code == "FRM-E3002")
        .unwrap_or_else(|| panic!("manca E3002: {:?}", c.report.diagnostics));
    assert!(diag.span.file.ends_with("lib.sloth"), "{}", diag.span.file);
    assert_eq!((diag.span.start.line, diag.span.start.col), (3, 5));
}

#[test]
fn m60_error_in_main_keeps_its_original_line() {
    let d = tmp("mainerr");
    write(&d, "lib.sloth", LIB_OK);
    let src = "sloth 1.2;\nuse \"lib.sloth\";\npart A() {\n    nope_fn()\n}\n";
    let c = check(&d, src);
    let diag = c
        .report
        .diagnostics
        .iter()
        .find(|x| x.code == "FRM-E3002")
        .unwrap_or_else(|| panic!("manca E3002: {:?}", c.report.diagnostics));
    assert_eq!(diag.span.file, main_name(&d));
    assert_eq!((diag.span.start.line, diag.span.start.col), (4, 5));
}

#[test]
fn m60_alias_form_is_e3413() {
    let d = tmp("alias");
    write(&d, "lib.sloth", LIB_OK);
    let c = check(&d, "sloth 1.2;\nuse \"lib.sloth\" as l;\n");
    assert_eq!(codes(&c), vec!["FRM-E3413"], "{:?}", c.report.diagnostics);
}

#[test]
fn m60_use_text_in_comments_is_ignored() {
    let d = tmp("comment");
    let src = "sloth 1.2;\n// use \"nope.sloth\";\npart A() {\n    box(size: 5mm)\n}\n";
    let c = check(&d, src);
    assert_eq!(c.exit_code, 0, "{:?}", c.report.diagnostics);
}

#[test]
fn m60_build_is_deterministic_with_imports() {
    let d = tmp("determinism");
    write(&d, "lib.sloth", LIB_OK);
    let o = BuildOptions::default();
    let a = build_source(&main_name(&d), MAIN_OK, &o);
    let b = build_source(&main_name(&d), MAIN_OK, &o);
    assert_eq!(a.stl_files.len(), 1);
    assert_eq!(a.stl_files[0].bytes, b.stl_files[0].bytes);
}
