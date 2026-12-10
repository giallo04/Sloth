// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Test per 4H-1 (`anchors`, `has_anchor`, `ground`, `place_on`, `rotate_to`, `look_at`)
//! e `offset_path` con `join:` e `Path3`.

use sloth_core::{BuildOptions, build_source};

fn build(body: &str) -> sloth_core::BuildOutput {
    let src = format!("sloth 1.2;\npart P() {{\n{body}\n}}\n");
    let mut opts = BuildOptions::default();
    opts.dfam.set_lenient(true);
    build_source("m4h1.sloth", &src, &opts)
}

fn ok(body: &str) {
    let o = build(body);
    assert!(
        o.exit_code == 0,
        "exit {}: {:?}",
        o.exit_code,
        o.diagnostic_report.diagnostics
    );
    assert!(
        !o.diagnostic_report
            .diagnostics
            .iter()
            .any(|d| d.severity == sloth_diag::Severity::Error),
        "{:?}",
        o.diagnostic_report.diagnostics
    );
}

#[test]
fn m4h1_anchors_and_has_anchor_on_solid_and_field() {
    ok(r#"
    let b = with_anchor(with_anchor(box([10mm, 10mm, 10mm]), "tip", frame([0mm, 0mm, 10mm])), "base", frame([0mm, 0mm, 0mm]));
    let names = anchors(b);
    assert len(names) == 2, "2 custom anchors";
    assert names[0] == "base" && names[1] == "tip", "sorted";
    assert has_anchor(b, "tip"), "custom anchor";
    assert has_anchor(b, "top"), "bbox token";
    assert !(has_anchor(b, "missing")), "unknown";
    let f = with_anchor(field_box([10mm, 10mm, 10mm]), "f1", frame([0mm, 0mm, 5mm]));
    assert len(anchors(f)) == 1 && anchors(f)[0] == "f1", "field anchors";
    assert has_anchor(f, "f1") && !(has_anchor(f, "nope")), "field has_anchor";
    b"#);
}

#[test]
fn m4h1_ground_and_place_on() {
    ok(r#"
    let base = box([20mm, 20mm, 10mm]);
    let cap = cylinder(h: 8mm, d: 6mm);
    let placed = place_on(cap, base);
    let bb = bbox(placed);
    assert abs(bb.min.z - 10mm) < 0.01mm, "cap sits on base top";
    let lifted = move(box([10mm, 10mm, 10mm]), by: [0mm, 0mm, 7mm]);
    let grounded = ground(lifted);
    assert abs(bbox(grounded).min.z) < 0.01mm, "grounded at z=0";
    let grounded2 = ground(lifted, z: 3mm);
    assert abs(bbox(grounded2).min.z - 3mm) < 0.01mm, "grounded at z=3";
    base + placed"#);
}

#[test]
fn m4h1_rotate_to_and_look_at() {
    ok(r#"
    let cyl = cylinder(h: 20mm, d: 4mm, align: "bottom");
    let tilted = rotate_to(cyl, [0, 0, 1], [1, 0, 0]);
    let bb = bbox(tilted);
    assert bb.max.x > 18mm && bb.size.z < 5mm, "rotated from +Z to +X";
    let arrow = box([4mm, 20mm, 4mm], align: "center");
    let aimed = look_at(arrow, [10mm, 0mm, 0mm]);
    let bba = bbox(aimed);
    assert bba.size.x > 18mm && bba.size.y < 5mm, "looked at +X";
    tilted"#);
}

#[test]
fn m4h1_offset_path_join_and_path3() {
    ok(r#"
    let p = path([[0mm, 0mm], [10mm, 0mm], [10mm, 10mm]]);
    let m = offset_path(p, -2mm, join: "miter");
    let b = offset_path(p, -2mm, join: "bevel");
    let r = offset_path(p, -2mm, join: "round", segments: 6);
    assert abs(path_length(m) - 24mm) < 0.01mm, "miter outer length is 24mm";
    assert path_length(b) < path_length(m), "bevel cuts outer corner";
    assert path_length(r) < path_length(m) && path_length(r) > path_length(b), "round between bevel and miter";
    let p3 = path([[0mm, 0mm, 0mm], [10mm, 0mm, 0mm], [10mm, 10mm, 0mm]]);
    let o3 = offset_path(p3, -2mm, join: "bevel");
    assert abs(path_length(o3) - path_length(b)) < 0.01mm, "Path3 bevel matches 2D";
    sweep(circle(d: 2mm), o3)"#);
}
