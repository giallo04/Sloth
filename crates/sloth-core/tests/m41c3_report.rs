// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-41c3: i file extra compaiono in `report.json`.

use sloth_core::{BuildOptions, build_source};

const PAINTED: &str =
    "sloth 1.2;\npart A() {\n    paint(box(size: 10mm), color: rgb(255, 0, 0))\n}\n";

#[test]
fn m41c3_report_lists_extra_files_in_order() {
    let o = BuildOptions {
        export_3mf: true,
        export_obj: true,
        export_ply: true,
        ..Default::default()
    };
    let out = build_source("a.sloth", PAINTED, &o);
    assert_eq!(
        out.project_report.parts[0].extra_files,
        ["A.3mf", "A.obj", "A.mtl", "A.ply"]
    );
    let json = out.project_report.to_json_pretty().unwrap();
    assert!(json.contains("\"extra_files\""));
    assert!(json.contains("A.mtl"));
}

#[test]
fn m41c3_report_without_extra_files_is_unchanged() {
    let out = build_source("a.sloth", PAINTED, &BuildOptions::default());
    assert!(out.project_report.parts[0].extra_files.is_empty());
    let json = out.project_report.to_json_pretty().unwrap();
    assert!(!json.contains("extra_files"));
}
