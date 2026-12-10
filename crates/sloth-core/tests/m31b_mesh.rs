// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-31b: `smooth`, `simplify`, `remesh`.

use sloth_core::{BuildOptions, BuildOutput, build_source};

fn build(body: &str) -> BuildOutput {
    let src = format!("sloth 1.2;\npart P() {{\n{body}\n}}\n");
    build_source("m31b.sloth", &src, &BuildOptions::default())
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

/// Come `ok`, ma con i rilievi DFAM come avvisi: per i test che misurano la geometria di pezzi
/// non pensati per la stampa (uno smoothing forte arrotonda anche la faccia sul piano).
fn ok_lenient(body: &str) {
    let src = format!("sloth 1.2;\npart P() {{\n{body}\n}}\n");
    let mut opts = BuildOptions::default();
    opts.dfam.set_lenient(true);
    let o = build_source("m31b.sloth", &src, &opts);
    assert!(o.exit_code == 0, "{}", diags(&o));
}

#[test]
fn m31b_laplace_shrinks_and_taubin_keeps_more_volume() {
    ok_lenient(
        r#"
    let b = refine(box([10mm, 10mm, 10mm], align: "center"), max_edge: 1mm);
    let lap = smooth(b, iterations: 60, lambda: 0.5, method: "laplace");
    let tau = smooth(b, iterations: 60, lambda: 0.5);
    assert volume(lap) < volume(b) * 0.99, "laplace shrinks";
    assert volume(tau) > volume(lap), "taubin shrinks less";
    tau"#,
    );
}

#[test]
fn m31b_simplify_keeps_a_valid_smaller_solid() {
    ok(r#"
    let b = refine(box([10mm, 10mm, 10mm], align: "center"), max_edge: 1mm);
    let s = simplify(b, tolerance: 2.5mm);
    assert volume(s) > volume(b) * 0.5, "most of the volume is kept";
    assert volume(s) < volume(b) * 1.0001, "never grows";
    s"#);
}

#[test]
fn m31b_remesh_keeps_the_shape() {
    ok(r#"
    let s = sphere(d: 10mm);
    let r = remesh(s, quality: "draft");
    assert volume(r) > volume(s) * 0.85, "volume kept";
    assert volume(r) < volume(s) * 1.15, "volume kept";
    r"#);
}

#[test]
fn m31b_bad_arguments_have_codes() {
    let b = r#"box([10mm, 10mm, 10mm], align: "center")"#;
    let o = build(&format!("smooth({b}, iterations: 0)"));
    assert!(diags(&o).contains("E5332"), "{}", diags(&o));
    let o = build(&format!("smooth({b}, lambda: 1.5)"));
    assert!(diags(&o).contains("E5332"), "{}", diags(&o));
    let o = build(&format!(r#"smooth({b}, method: "x")"#));
    assert!(diags(&o).contains("E4013"), "{}", diags(&o));
    let o = build(&format!("simplify({b}, tolerance: 0mm)"));
    assert!(diags(&o).contains("E5332"), "{}", diags(&o));
    let o = build(&format!(
        "simplify(move({b}, by: [20mm, 20mm, 20mm]), tolerance: 100mm)"
    ));
    assert!(o.exit_code != 0, "{}", diags(&o));
}
