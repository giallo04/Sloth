// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-32: `twist`, `taper`, `bend` e M-44e: `draft`.

use sloth_core::{BuildOptions, BuildOutput, build_source};

fn build(body: &str) -> BuildOutput {
    let src = format!("sloth 1.2;\npart P() {{\n{body}\n}}\n");
    build_source("m32.sloth", &src, &BuildOptions::default())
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
fn m32_twist_keeps_the_volume() {
    ok(r#"
    let f = field_box([6mm, 4mm, 20mm]);
    let plain = field_to_solid(f, quality: "normal");
    let tw = field_to_solid(twist(f, angle: 90deg, over: 20mm), quality: "normal");
    assert volume(tw) > volume(plain) * 0.9, "twist keeps the volume";
    assert volume(tw) < volume(plain) * 1.1, "twist adds no volume";
    tw"#);
}

#[test]
fn m32_taper_scales_the_volume() {
    ok(r#"
    let f = move(field_box([10mm, 10mm, 20mm]), by: [0mm, 0mm, 10mm]);
    let plain = field_to_solid(f, quality: "normal");
    let tp = field_to_solid(taper(f, scale_end: 0.5, over: 20mm), quality: "normal");
    let same = field_to_solid(taper(f, scale_end: 1.0, over: 20mm), quality: "normal");
    assert volume(tp) > volume(plain) * 0.5, "mean squared scale is about 0.58";
    assert volume(tp) < volume(plain) * 0.68, "mean squared scale is about 0.58";
    assert volume(same) == volume(plain), "scale_end 1 is the identity";
    tp"#);
}

#[test]
fn m32_bend_keeps_the_volume_of_a_centred_section() {
    ok(r#"
    let f = move(field_box([4mm, 4mm, 20mm]), by: [0mm, 0mm, 10mm]);
    let plain = field_to_solid(f, quality: "normal");
    let bent = field_to_solid(bend(f, angle: 60deg, over: 20mm), quality: "normal");
    assert volume(bent) > volume(plain) * 0.9, "Pappus: same volume";
    assert volume(bent) < volume(plain) * 1.1, "Pappus: same volume";
    bent"#);
}

#[test]
fn m32_bend_rejects_a_part_beyond_the_centre() {
    let o = build(
        r#"let s = field_to_solid(bend(field_box([40mm, 4mm, 20mm]), angle: 60deg, over: 20mm), quality: "draft"); s"#,
    );
    assert!(o.exit_code != 0, "{}", diags(&o));
    assert!(diags(&o).contains("E5332"), "{}", diags(&o));
}

#[test]
fn m32_draft_grows_with_the_pivot_distance() {
    ok(r#"
    let b = box([10mm, 10mm, 10mm]);
    let low = draft(b, angle: 2deg, pivot: -50mm, quality: "draft");
    let high = draft(b, angle: 2deg, pivot: 50mm, quality: "draft");
    assert volume(low) > volume(high), "a pivot far below widens, far above narrows";
    low"#);
}

#[test]
fn m32_bad_arguments_have_codes() {
    let b = "box([6mm, 4mm, 20mm])";
    let o = build(&format!("twist({b}, angle: 90deg, over: 0mm)"));
    assert!(diags(&o).contains("E5332"), "{}", diags(&o));
    let o = build(&format!(
        r#"bend({b}, angle: 45deg, over: 20mm, axis: "z", toward: "z")"#
    ));
    assert!(diags(&o).contains("E5332"), "{}", diags(&o));
    let o = build(&format!("taper({b}, scale_end: 0.0, over: 20mm)"));
    assert!(diags(&o).contains("E5332"), "{}", diags(&o));
    let o = build(&format!("draft({b}, angle: 85deg)"));
    assert!(diags(&o).contains("E5332"), "{}", diags(&o));
    let o = build(&format!(
        r#"twist({b}, angle: 90deg, over: 20mm, axis: "w")"#
    ));
    assert!(diags(&o).contains("E4013"), "{}", diags(&o));
}
