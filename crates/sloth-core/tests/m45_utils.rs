// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-45a: `mirror`/`symmetric` con `offset`, `split`, `section`, `hollow(open:)` con offset.

use sloth_core::{BuildOptions, BuildOutput, build_source};

fn build(body: &str) -> BuildOutput {
    let src = format!("sloth 1.2;\npart P() {{\n{body}\n}}\n");
    build_source("m45.sloth", &src, &BuildOptions::default())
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
fn m45_mirror_offset_moves_the_plane() {
    ok(r#"
    let b = move(box(5mm, align: "center"), by: [10mm, 0mm, 0mm]);
    let onto_itself = mirror(b, [1, 0, 0], offset: 10mm);
    let away = mirror(b, [1, 0, 0]);
    assert overlap_volume(b, onto_itself) > volume(b) * 0.99, "plane through the box centre";
    assert overlap_volume(b, away) < volume(b) * 0.01, "plane through the origin";
    b"#);
}

#[test]
fn m45_symmetric_offset_builds_a_pair() {
    ok(r#"
    let b = move(box(5mm, align: "center"), by: [10mm, 0mm, 0mm]);
    let pair = symmetric(b, axis: "x", offset: 15mm);
    assert volume(pair) > volume(b) * 1.99, "two copies";
    assert volume(pair) < volume(b) * 2.01, "no more than two";
    b"#);
}

#[test]
fn m45_split_halves_add_up() {
    ok(r#"
    let b = box([10mm, 20mm, 30mm], align: "center");
    let up = split(b, 5mm, side: "above");
    let down = split(b, 5mm, side: "below");
    assert volume(up) > volume(b) * 0.30, "upper third";
    assert volume(up) < volume(b) * 0.37, "upper third";
    assert volume(up) + volume(down) > volume(b) * 0.99, "halves add up";
    assert volume(up) + volume(down) < volume(b) * 1.01, "halves add up";
    let x = split(b, -3mm, axis: "x");
    assert volume(x) > volume(b) * 0.75, "x split keeps 8 of 10";
    assert volume(x) < volume(b) * 0.85, "x split keeps 8 of 10";
    b"#);
}

#[test]
fn m45_split_outside_the_solid() {
    ok(r#"
    let b = box(10mm, align: "center");
    let all = split(b, -20mm);
    assert volume(all) == volume(b), "plane below the solid keeps all of it";
    b"#);
    let o = build(r#"split(box(10mm, align: "center"), 20mm)"#);
    assert!(diags(&o).contains("E5332"), "{}", diags(&o));
    let o = build(r#"split(box(10mm, align: "center"), 1mm, side: "left")"#);
    assert!(diags(&o).contains("E4013"), "{}", diags(&o));
}

#[test]
fn m45_section_areas_follow_the_axis() {
    ok(r#"
    let b = box([10mm, 20mm, 30mm], align: "center");
    assert area(section(b, 0mm)) > 190mm2, "z section is 10 x 20";
    assert area(section(b, 0mm)) < 210mm2, "z section is 10 x 20";
    assert area(section(b, 0mm, axis: "x")) > 590mm2, "x section is 20 x 30";
    assert area(section(b, 0mm, axis: "x")) < 610mm2, "x section is 20 x 30";
    assert area(section(b, 0mm, axis: "y")) > 290mm2, "y section is 10 x 30";
    assert area(section(b, 0mm, axis: "y")) < 310mm2, "y section is 10 x 30";
    b"#);
}

#[test]
fn m45_hollow_offset_can_be_opened() {
    ok(r#"
    let s = cylinder(d: 20mm, h: 20mm);
    let closed = hollow(s, 2mm, method: "offset", quality: "draft");
    let top = hollow(s, 2mm, open: "top", method: "offset", quality: "draft");
    let bottom = hollow(s, 2mm, open: "bottom", method: "offset", quality: "draft");
    assert volume(top) < volume(closed), "the top cap is removed";
    assert volume(bottom) < volume(closed), "the bottom cap is removed";
    s"#);
    let o =
        build(r#"hollow(sphere(d: 10mm), 12mm, open: "top", method: "offset", quality: "draft")"#);
    assert!(diags(&o).contains("E5314"), "{}", diags(&o));
    let o =
        build(r#"hollow(sphere(d: 10mm), 1mm, open: "left", method: "offset", quality: "draft")"#);
    assert!(diags(&o).contains("E4013"), "{}", diags(&o));
}
