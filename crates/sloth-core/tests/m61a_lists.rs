// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-61a: funzioni su liste (`concat`, `flatten`, `zip`, `enumerate`, `sort`, `min/max(list)`)
//! e helper polari (`polar`, `cylindrical`).

use sloth_core::{BuildOptions, BuildOutput, build_source};

fn build(body: &str) -> BuildOutput {
    let src = format!("sloth 1.2;\npart P() {{\n{body}\n}}\n");
    let mut opts = BuildOptions::default();
    opts.dfam.set_lenient(true);
    build_source("m61a.sloth", &src, &opts)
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

fn fails_with(body: &str, code: &str) {
    let o = build(body);
    assert!(o.exit_code != 0, "expected failure for: {body}");
    assert!(
        diags(&o).contains(code),
        "expected {code}, got: {}",
        diags(&o)
    );
}

const SOLID: &str = r#"box([10mm, 10mm, 10mm], align: "center")"#;

#[test]
fn m61a_concat_flatten_zip_enumerate() {
    ok(&format!(
        r#"
    assert len(concat([1, 2], [3])) == 3, "concat len";
    assert sum(concat([1, 2], [3])) == 6, "concat sum";
    assert sum(flatten([[1, 2], [3]])) == 6, "flatten";
    assert len(zip([1, 2, 3], [4, 5])) == 2, "zip truncates";
    assert sum(flatten(zip([1, 2], [3, 4]))) == 10, "zip pairs";
    assert sum(flatten(enumerate([5, 6]))) == 12, "enumerate";
    {SOLID}"#
    ));
}

#[test]
fn m61a_sort_ascending_descending_keeps_units() {
    ok(&format!(
        r#"
    let s = sort([3, 1, 2]);
    assert s[0] == 1, "asc first";
    assert s[2] == 3, "asc last";
    let d = sort([3mm, 1mm, 2mm], desc: true);
    assert d[0] == 3mm, "desc first keeps unit";
    assert d[2] == 1mm, "desc last";
    {SOLID}"#
    ));
}

#[test]
fn m61a_min_max_of_list() {
    ok(&format!(
        r#"
    assert min([3mm, 1mm, 2mm]) == 1mm, "min list";
    assert max([3mm, 1mm, 2mm]) == 3mm, "max list";
    assert min(2mm, 5mm) == 2mm, "min two args still works";
    {SOLID}"#
    ));
}

#[test]
fn m61a_min_max_of_empty_list_is_e5111() {
    fails_with(&format!("let m = max(range(0));\n{SOLID}"), "E5111");
}

#[test]
fn m61a_polar_and_cylindrical() {
    ok(&format!(
        r#"
    let p = polar(10mm, 0deg);
    assert abs(p.x - 10mm) < 0.001mm, "polar x";
    assert abs(p.y) < 0.001mm, "polar y";
    let q = polar(10mm, 90deg);
    assert abs(q.y - 10mm) < 0.001mm, "polar y at 90deg";
    let c = cylindrical(10mm, 90deg, 4mm);
    assert abs(c.z - 4mm) < 0.001mm, "cylindrical z";
    assert abs(c.y - 10mm) < 0.001mm, "cylindrical y";
    {SOLID}"#
    ));
}

#[test]
fn m61a_polar_rejects_non_angle() {
    let o = build(&format!("let p = polar(5mm, 2);\n{SOLID}"));
    assert!(o.exit_code != 0, "polar with a plain number must fail");
}
