// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-41c2: export OBJ+MTL e PLY dal core.

use sloth_core::{BuildOptions, build_source};

const PAINTED: &str =
    "sloth 1.2;\npart A() {\n    paint(box(size: 10mm), color: rgb(255, 0, 0))\n}\n";
const PLAIN: &str = "sloth 1.2;\npart A() {\n    box(size: 10mm)\n}\n";

fn names(o: &sloth_core::BuildOutput) -> Vec<String> {
    o.extra_files.iter().map(|f| f.file_name.clone()).collect()
}

fn text(o: &sloth_core::BuildOutput, name: &str) -> String {
    let f = o.extra_files.iter().find(|f| f.file_name == name).unwrap();
    String::from_utf8(f.bytes.clone()).unwrap()
}

fn has_w5344(o: &sloth_core::BuildOutput) -> bool {
    o.diagnostic_report
        .diagnostics
        .iter()
        .any(|d| d.code == "FRM-W5344")
}

#[test]
fn m41c2_obj_with_color_writes_obj_and_mtl() {
    let o = BuildOptions {
        export_obj: true,
        ..Default::default()
    };
    let out = build_source("a.sloth", PAINTED, &o);
    assert_eq!(names(&out), ["A.obj", "A.mtl"]);
    assert!(text(&out, "A.obj").contains("mtllib A.mtl"));
    assert!(text(&out, "A.mtl").contains("Kd 1.000000 0.000000 0.000000"));
    assert!(!has_w5344(&out));
}

#[test]
fn m41c2_obj_without_color_has_no_mtl() {
    let o = BuildOptions {
        export_obj: true,
        ..Default::default()
    };
    let out = build_source("a.sloth", PLAIN, &o);
    assert_eq!(names(&out), ["A.obj"]);
    assert!(!text(&out, "A.obj").contains("mtllib"));
}

#[test]
fn m41c2_ply_has_face_colors() {
    let o = BuildOptions {
        export_ply: true,
        ..Default::default()
    };
    let out = build_source("a.sloth", PAINTED, &o);
    assert_eq!(names(&out), ["A.ply"]);
    let t = text(&out, "A.ply");
    assert!(t.contains("property uchar red"));
    assert!(t.contains(" 255 0 0 255\n"));
    assert!(!has_w5344(&out));
}

#[test]
fn m41c2_all_formats_in_fixed_order_and_deterministic() {
    let o = BuildOptions {
        export_3mf: true,
        export_obj: true,
        export_ply: true,
        ..Default::default()
    };
    let a = build_source("a.sloth", PAINTED, &o);
    let b = build_source("a.sloth", PAINTED, &o);
    assert_eq!(names(&a), ["A.3mf", "A.obj", "A.mtl", "A.ply"]);
    for (x, y) in a.extra_files.iter().zip(&b.extra_files) {
        assert_eq!(x.bytes, y.bytes, "{}", x.file_name);
    }
}

#[test]
fn m41c2_stl_is_identical_with_and_without_extra_formats() {
    let plain = build_source("a.sloth", PAINTED, &BuildOptions::default());
    let o = BuildOptions {
        export_obj: true,
        export_ply: true,
        ..Default::default()
    };
    let with = build_source("a.sloth", PAINTED, &o);
    assert_eq!(plain.stl_files[0].bytes, with.stl_files[0].bytes);
    assert!(has_w5344(&plain));
}
