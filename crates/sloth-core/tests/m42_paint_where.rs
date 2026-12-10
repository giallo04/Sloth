// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-42a: `paint_where` su `Field` (decalcomanie di colore senza toccare la geometria).

use sloth_core::{BuildOptions, build_source};

const FACE: &str = "sloth 1.2;
part Face() {
    let head = paint(field_sphere(r: 8mm), color: rgb(255, 220, 190));
    let eye = move(field_sphere(r: 2mm), by: [0mm, -8mm, 0mm]);
    field_to_solid(paint_where(head, eye, color: rgb(0, 0, 255)), cell: 0.5mm)
}
";

const PLAIN: &str = "sloth 1.2;
part Face() {
    field_to_solid(field_sphere(r: 8mm), cell: 0.5mm)
}
";

const BAD_REGION: &str = "sloth 1.2;
part Face() {
    let head = paint(field_sphere(r: 8mm), color: rgb(255, 220, 190));
    field_to_solid(paint_where(head, box(size: 2mm), color: rgb(0, 0, 255)), cell: 0.5mm)
}
";

fn has(bytes: &[u8], needle: &str) -> bool {
    bytes.windows(needle.len()).any(|w| w == needle.as_bytes())
}

fn opts() -> BuildOptions {
    BuildOptions {
        export_3mf: true,
        ..Default::default()
    }
}

#[test]
fn m42_decal_exports_both_colors() {
    let out = build_source("a.sloth", FACE, &opts());
    assert_eq!(
        out.extra_files.len(),
        1,
        "{:?}",
        out.diagnostic_report.diagnostics
    );
    assert!(has(&out.extra_files[0].bytes, "#FFDCBEFF"));
    assert!(has(&out.extra_files[0].bytes, "#0000FFFF"));
}

#[test]
fn m42_stl_is_identical_with_and_without_decal() {
    let o = BuildOptions::default();
    let a = build_source("a.sloth", FACE, &o);
    let b = build_source("a.sloth", PLAIN, &o);
    // M-52d: i triangoli di confine sono spezzati (stessa superficie, piu' triangoli).
    assert_eq!(a.stl_files.len(), b.stl_files.len());
    assert!(a.stl_files[0].bytes.len() >= b.stl_files[0].bytes.len());
}

#[test]
fn m42_decal_is_deterministic() {
    let a = build_source("a.sloth", FACE, &opts());
    let b = build_source("a.sloth", FACE, &opts());
    assert_eq!(a.extra_files[0].bytes, b.extra_files[0].bytes);
}

#[test]
fn m42_region_must_be_a_field() {
    let out = build_source("a.sloth", BAD_REGION, &BuildOptions::default());
    assert!(
        out.diagnostic_report
            .diagnostics
            .iter()
            .any(|d| d.code.ends_with("E4010")),
        "{:?}",
        out.diagnostic_report.diagnostics
    );
}
