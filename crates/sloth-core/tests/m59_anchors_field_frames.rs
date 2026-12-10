// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-59: Ancore su Field (`anchor`, `with_anchor`, `attach`), `rotate`/`scale` con `pivot:`/`center:`,
//! `instances(target, frames)` e `path_pattern` controllabile (`step:`, `up:`, `scale_range:`, `jitter:`, `seed:`).

use sloth_core::{BuildOptions, build_source};

fn build(body: &str) -> sloth_core::BuildOutput {
    let s = format!("sloth 1.2;\npart P() {{\n    {body}\n}}\n");
    build_source("a.sloth", &s, &BuildOptions::default())
}

#[test]
fn m59_field_anchors_and_attach() {
    let out = build(
        r#"
        let head = field_sphere(r: 10mm);
        let eye_socket = frame(origin: [4mm, -8mm, 3mm], x: [1, 0, 0], z: [0, -1, 0]);
        let head_rigged = with_anchor(head, "eye_l", eye_socket);
        let head_moved = move(head_rigged, by: [0mm, 0mm, 20mm]);

        let eye = field_sphere(r: 2.5mm);
        let eye_placed = attach(eye, to: anchor(head_moved, "eye_l"), from: "center");
        let combined = smooth_union(head_moved, eye_placed, k: 0.5mm);
        let s = field_to_solid(combined, quality: "draft");

        let bb = bbox(s);
        assert bb.min.z > 9mm && bb.max.z < 31mm, "moved head z bounds";
        assert bb.min.y < -10.2mm, "attached eye protrudes in -y";

        s
        "#,
    );
    assert_eq!(out.exit_code, 0, "{:?}", out.diagnostic_report);
    assert!(!out.stl_files.is_empty());
}

#[test]
fn m59_rotate_and_scale_with_pivot_on_field_and_solid() {
    let out = build(
        r#"
        let f = move(field_sphere(r: 3mm), by: [20mm, 0mm, 0mm]);
        let f_rot = rotate(f, by: [0deg, 0deg, 90deg], pivot: [10mm, 0mm, 0mm]);
        let fb = bbox(f_rot);
        assert abs(fb.center.x - 10mm) < 0.2mm, "field pivot rotate x";
        assert abs(fb.center.y - 10mm) < 0.2mm, "field pivot rotate y";

        let f_sc = scale(f_rot, by: 2.0, center: [10mm, 10mm, 0mm]);
        let fbs = bbox(f_sc);
        assert abs(fbs.center.x - 10mm) < 0.2mm, "field center scale x";
        assert abs(fbs.size.x - 12mm) < 0.5mm, "field center scale diameter";

        let b = move(box([4mm, 4mm, 4mm]), by: [10mm, 0mm, 0mm]);
        let b_rot = rotate(b, by: [0deg, 0deg, 180deg], pivot: [5mm, 0mm, 0mm]);
        let bb = bbox(b_rot);
        assert abs(bb.center.x - 0mm) < 0.05mm, "solid pivot rotate x";

        b_rot
        "#,
    );
    assert_eq!(out.exit_code, 0, "{:?}", out.diagnostic_report);
    assert!(!out.stl_files.is_empty());
}

#[test]
fn m59_instances_on_frames_field_and_solid() {
    let out = build(
        r#"
        let frames = [
            frame(origin: [0mm, 0mm, 0mm], x: [1, 0, 0], z: [0, 0, 1]),
            frame(origin: [15mm, 0mm, 0mm], x: [1, 0, 0], z: [0, 0, 1]),
            frame(origin: [30mm, 0mm, 5mm], x: [1, 0, 0], z: [0, 0, 1]),
        ];

        let spike = field_cone(a: [0mm, 0mm, 0mm], b: [0mm, 0mm, 6mm], r1: 2mm, r2: 0.2mm);
        let spikes_field = instances(spike, frames, k: 0.1mm);
        let fb = bbox(spikes_field);
        assert fb.min.x < -1.5mm && fb.max.x > 31.5mm, "field instances span x";
        assert fb.max.z > 7.5mm, "third instance elevated z";

        let stud = cylinder(d: 3mm, h: 4mm);
        let studs_solid = instances(stud, frames);
        let sb = bbox(studs_solid);
        assert sb.max.x > 31mm, "solid instances span x";
        let base = move(box([70mm, 12mm, 5.5mm]), by: [0mm, 0mm, 0mm]);
        union([base, studs_solid])
        "#,
    );
    assert_eq!(out.exit_code, 0, "{:?}", out.diagnostic_report);
    assert!(!out.stl_files.is_empty());
}

#[test]
fn m59_path_pattern_step_up_scale_range_and_jitter() {
    let out = build(
        r#"
        let spine = path([
            [0mm, 0mm, 0mm],
            [10mm, 0mm, 5mm],
            [20mm, 0mm, 10mm],
            [30mm, 0mm, 5mm],
            [40mm, 0mm, 0mm],
        ]);

        let bead = field_ellipsoid(radii: [2.0mm, 3.0mm, 2.0mm]);
        let ridge = path_pattern(
            bead,
            spine,
            step: 8mm,
            align: true,
            up: [0, 0, 1],
            scale_range: [0.6, 1.4],
            jitter: [0.2mm, 0.2mm, 0.1mm],
            seed: 42,
            k: 0.2mm,
        );
        let s = field_to_solid(ridge, quality: "normal");
        let bb = bbox(s);
        assert bb.min.x < 1mm && bb.max.x > 38mm, "path_pattern spans spine";
        assert bb.max.z > 10mm, "path_pattern follows z arch";
        let bed = move(box([55mm, 12mm, 17mm]), by: [20mm, 0mm, -5mm]);
        union([bed, s])
        "#,
    );
    assert_eq!(out.exit_code, 0, "{:?}", out.diagnostic_report);
    assert!(!out.stl_files.is_empty());
}
