// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-43: `max_colors` (regola DFAM P0011) esposto da `process`, `print` e `DfamConfig`.

use sloth_core::{BuildOptions, BuildOutput, build_source};

const THREE_COLORS: &str = r#"
    let a = paint(box([10mm, 10mm, 10mm]), color: rgb(255, 0, 0));
    let b = paint(move(box([10mm, 10mm, 10mm]), by: [12mm, 0mm, 0mm]), color: rgb(0, 255, 0));
    let c = paint(move(box([10mm, 10mm, 10mm]), by: [24mm, 0mm, 0mm]), color: rgb(0, 0, 255));
    union([a, b, c])
"#;

fn build(src: &str, opts: &BuildOptions) -> BuildOutput {
    build_source("m43.sloth", src, opts)
}

fn lenient() -> BuildOptions {
    let mut o = BuildOptions::default();
    o.dfam.set_lenient(true);
    o
}

fn has_code(o: &BuildOutput, code: &str) -> bool {
    o.diagnostic_report
        .diagnostics
        .iter()
        .any(|d| d.code.contains(code))
}

#[test]
fn m43_no_limit_means_no_p0011() {
    let src = format!("sloth 1.2;\npart P() {{\n{THREE_COLORS}\n}}\n");
    let o = build(&src, &lenient());
    assert!(!has_code(&o, "P0011"));
}

#[test]
fn m43_process_max_colors_triggers_p0011() {
    let src =
        format!("sloth 1.2;\nprocess {{ max_colors: 2 }};\npart P() {{\n{THREE_COLORS}\n}}\n");
    let o = build(&src, &lenient());
    assert!(
        has_code(&o, "P0011"),
        "{:?}",
        o.diagnostic_report.diagnostics
    );
}

#[test]
fn m43_process_max_colors_not_exceeded_is_quiet() {
    let src =
        format!("sloth 1.2;\nprocess {{ max_colors: 3 }};\npart P() {{\n{THREE_COLORS}\n}}\n");
    let o = build(&src, &lenient());
    assert!(!has_code(&o, "P0011"));
}

#[test]
fn m43_print_max_colors_overrides_process() {
    let src = format!(
        "sloth 1.2;\nprocess {{ max_colors: 8 }};\npart P() {{\n    print {{ max_colors: 2 }};\n{THREE_COLORS}\n}}\n"
    );
    let o = build(&src, &lenient());
    assert!(
        has_code(&o, "P0011"),
        "{:?}",
        o.diagnostic_report.diagnostics
    );
}

#[test]
fn m43_dfam_config_max_colors_applies_when_the_source_is_silent() {
    let src = format!("sloth 1.2;\npart P() {{\n{THREE_COLORS}\n}}\n");
    let mut o = lenient();
    o.dfam.set("max_colors", "2").unwrap();
    let o = build(&src, &o);
    assert!(
        has_code(&o, "P0011"),
        "{:?}",
        o.diagnostic_report.diagnostics
    );
}

#[test]
fn m43_source_value_wins_over_dfam_config() {
    let src =
        format!("sloth 1.2;\nprocess {{ max_colors: 5 }};\npart P() {{\n{THREE_COLORS}\n}}\n");
    let mut o = lenient();
    o.dfam.set("max_colors", "1").unwrap();
    let o = build(&src, &o);
    assert!(!has_code(&o, "P0011"));
}

#[test]
fn m43_p0011_severity_can_be_overridden() {
    let src =
        format!("sloth 1.2;\nprocess {{ max_colors: 1 }};\npart P() {{\n{THREE_COLORS}\n}}\n");
    let mut o = lenient();
    o.dfam.set("P0011", "off").unwrap();
    let o = build(&src, &o);
    assert!(!has_code(&o, "P0011"));
}

#[test]
fn m43_invalid_max_colors_is_e5302() {
    let src =
        format!("sloth 1.2;\nprocess {{ max_colors: 0 }};\npart P() {{\n{THREE_COLORS}\n}}\n");
    let o = build(&src, &lenient());
    assert!(
        has_code(&o, "E5302"),
        "{:?}",
        o.diagnostic_report.diagnostics
    );
}
