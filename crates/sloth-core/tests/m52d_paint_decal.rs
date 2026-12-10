// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-52d: `paint_decal` su `Field` e `Solid` + spezzatura adattiva dei confini.

use sloth_core::{BuildOptions, build_source};

const FIELD_DECAL: &str = "sloth 1.2;
part Face() {
    let head = paint(field_sphere(r: 8mm), color: rgb(255, 220, 190));
    let fr = frame(origin: [0mm, -8mm, 0mm], x: [1, 0, 0], z: [0, -1, 0]);
    let iris = paint_decal(head, circle(d: 4mm), fr, color: rgb(30, 90, 200), depth: 2mm);
    let pupil = paint_decal(iris, circle(d: 1.6mm), fr, color: rgb(10, 10, 10), depth: 2mm);
    field_to_solid(pupil, cell: 0.5mm)
}
";

const SOLID_DECAL: &str = "sloth 1.2;
part Badge() {
    let base = paint(box(size: [16mm, 16mm, 4mm]), color: rgb(220, 220, 220));
    let fr = frame(origin: [8mm, 8mm, 4mm], x: [1, 0, 0], z: [0, 0, 1]);
    paint_decal(base, circle(d: 6mm), fr, color: rgb(200, 30, 30), depth: 0.5mm)
}
";

fn has(bytes: &[u8], needle: &str) -> bool {
    bytes.windows(needle.len()).any(|w| w == needle.as_bytes())
}

fn opts_3mf() -> BuildOptions {
    BuildOptions {
        export_3mf: true,
        ..Default::default()
    }
}

#[test]
fn m52d_field_decal_exports_all_colors_and_is_deterministic() {
    let a = build_source("a.sloth", FIELD_DECAL, &opts_3mf());
    let b = build_source("a.sloth", FIELD_DECAL, &opts_3mf());
    assert_eq!(
        a.extra_files.len(),
        1,
        "{:?}",
        a.diagnostic_report.diagnostics
    );
    assert!(has(&a.extra_files[0].bytes, "#FFDCBEFF"));
    assert!(has(&a.extra_files[0].bytes, "#1E5AC8FF"));
    assert!(has(&a.extra_files[0].bytes, "#0A0A0AFF"));
    assert_eq!(a.extra_files[0].bytes, b.extra_files[0].bytes);
}

#[test]
fn m52d_solid_decal_exports_both_colors_and_stays_manifold() {
    let out = build_source("b.sloth", SOLID_DECAL, &opts_3mf());
    assert!(
        out.diagnostic_report.diagnostics.is_empty(),
        "{:?}",
        out.diagnostic_report.diagnostics
    );
    assert_eq!(out.extra_files.len(), 1);
    assert!(has(&out.extra_files[0].bytes, "#DCDCDCFF"));
    assert!(has(&out.extra_files[0].bytes, "#C81E1EFF"));
}
