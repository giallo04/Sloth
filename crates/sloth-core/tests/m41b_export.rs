// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-41b: export 3MF e avviso di colore perso.

use sloth_core::{BuildOptions, build_source};

const PAINTED: &str =
    "sloth 1.2;\npart A() {\n    paint(box(size: 10mm), color: rgb(255, 0, 0))\n}\n";
const PLAIN: &str = "sloth 1.2;\npart A() {\n    box(size: 10mm)\n}\n";

fn has(bytes: &[u8], needle: &str) -> bool {
    bytes.windows(needle.len()).any(|w| w == needle.as_bytes())
}

#[test]
fn m41b_stl_is_identical_with_and_without_paint() {
    let o = BuildOptions::default();
    let a = build_source("a.sloth", PAINTED, &o);
    let b = build_source("a.sloth", PLAIN, &o);
    assert_eq!(a.stl_files.len(), 1);
    assert_eq!(a.stl_files[0].bytes, b.stl_files[0].bytes);
}

#[test]
fn m41b_colored_part_warns_when_exported_as_stl_only() {
    let out = build_source("a.sloth", PAINTED, &BuildOptions::default());
    assert!(out.extra_files.is_empty());
    assert!(
        out.diagnostic_report
            .diagnostics
            .iter()
            .any(|d| d.code == "FRM-W5344")
    );
}

#[test]
fn m41b_3mf_has_colors_and_no_warning() {
    let o = BuildOptions {
        export_3mf: true,
        ..Default::default()
    };
    let out = build_source("a.sloth", PAINTED, &o);
    assert_eq!(out.extra_files.len(), 1);
    let f = &out.extra_files[0];
    assert_eq!(f.file_name, "A.3mf");
    assert_eq!(&f.bytes[0..4], &[0x50, 0x4B, 0x03, 0x04]);
    assert!(has(&f.bytes, "basematerials"));
    assert!(has(&f.bytes, "#FF0000FF"));
    assert!(
        !out.diagnostic_report
            .diagnostics
            .iter()
            .any(|d| d.code == "FRM-W5344")
    );
    let again = build_source("a.sloth", PAINTED, &o);
    assert_eq!(again.extra_files[0].bytes, f.bytes);
}

#[test]
fn m41b_uncolored_3mf_has_no_materials() {
    let o = BuildOptions {
        export_3mf: true,
        ..Default::default()
    };
    let out = build_source("a.sloth", PLAIN, &o);
    assert_eq!(out.extra_files.len(), 1);
    assert!(!has(&out.extra_files[0].bytes, "basematerials"));
}
