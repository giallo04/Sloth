// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-32b: `center:` dei warp, `shear` e `wave`.

use sloth_core::{BuildOptions, BuildOutput, build_source};

fn build(body: &str) -> BuildOutput {
    let src = format!("sloth 1.2;\npart P() {{\n{body}\n}}\n");
    build_source("m32b.sloth", &src, &BuildOptions::default())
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
fn m32b_twist_center_keeps_the_volume() {
    ok(r#"
    let b = box([6mm, 4mm, 20mm]);
    let plain = b;
    let tw = twist(b, angle: 90deg, over: 20mm, center: [3mm, 2mm, 0mm]);
    let au = twist(b, angle: 90deg, over: 20mm, center: "auto");
    assert volume(tw) > volume(plain) * 0.9, "twist keeps the volume";
    assert volume(tw) < volume(plain) * 1.1, "twist adds no volume";
    assert volume(au) > volume(plain) * 0.9, "auto centre keeps the volume";
    assert volume(au) < volume(plain) * 1.1, "auto centre adds no volume";
    tw"#);
}

#[test]
fn m32b_shear_and_wave_keep_the_volume() {
    ok(r#"
    let b = box([10mm, 10mm, 20mm]);
    let sh = shear(b, angle: 20deg);
    let wv = wave(b, amp: 1mm, period: 10mm);
    assert volume(sh) > volume(b) * 0.9, "shear keeps the volume";
    assert volume(sh) < volume(b) * 1.1, "shear keeps the volume";
    assert volume(wv) > volume(b) * 0.9, "wave keeps the volume";
    assert volume(wv) < volume(b) * 1.1, "wave keeps the volume";
    sh"#);
}

#[test]
fn m32b_field_versions_compile() {
    ok(r#"
    let f = field_box([10mm, 10mm, 20mm]);
    let a = field_to_solid(shear(f, angle: 15deg, center: "auto"), quality: "draft");
    let b = field_to_solid(wave(f, amp: 1mm, period: 8mm, along: "y"), quality: "draft");
    a"#);
}

#[test]
fn m32b_bad_arguments_have_codes() {
    let b = "box([6mm, 4mm, 20mm])";
    let o = build(&format!(
        r#"twist({b}, angle: 90deg, over: 20mm, center: "middle")"#
    ));
    assert!(diags(&o).contains("E4013"), "{}", diags(&o));
    let o = build(&format!(r#"wave({b}, amp: 1mm, period: 0mm)"#));
    assert!(diags(&o).contains("E5332"), "{}", diags(&o));
    let o = build(&format!(
        r#"shear({b}, angle: 20deg, axis: "z", along: "z")"#
    ));
    assert!(diags(&o).contains("E5332"), "{}", diags(&o));
    let o = build(&format!(r#"shear({b}, angle: 85deg)"#));
    assert!(diags(&o).contains("E5332"), "{}", diags(&o));
    let o = build(&format!(r#"wave({b}, amp: 1mm, period: 10mm, along: "w")"#));
    assert!(diags(&o).contains("E4013"), "{}", diags(&o));
}
