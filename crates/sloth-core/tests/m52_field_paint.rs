// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-52c: `paint`/`material` su `Field`, colore per regione nel meshing da campo.

use sloth_core::{BuildOptions, build_source};

const TWO: &str = "sloth 1.2;
part Blobs() {
    let a = paint(move(field_sphere(r: 3mm), by: [-2mm, 0mm, 0mm]), color: rgb(255, 0, 0));
    let b = paint(move(field_sphere(r: 3mm), by: [2mm, 0mm, 0mm]), color: rgb(0, 0, 255));
    field_to_solid(smooth_union(a, b, k: 2mm), cell: 0.5mm)
}
";

const PLAIN: &str = "sloth 1.2;
part Blobs() {
    let a = move(field_sphere(r: 3mm), by: [-2mm, 0mm, 0mm]);
    let b = move(field_sphere(r: 3mm), by: [2mm, 0mm, 0mm]);
    field_to_solid(smooth_union(a, b, k: 2mm), cell: 0.5mm)
}
";

const BAD_COLOR: &str = "sloth 1.2;
part Blobs() {
    field_to_solid(paint(field_sphere(r: 3mm), color: 3), cell: 0.5mm)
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
fn m52_two_painted_blobs_export_both_colors() {
    let out = build_source("a.sloth", TWO, &opts());
    assert_eq!(
        out.extra_files.len(),
        1,
        "{:?}",
        out.diagnostic_report.diagnostics
    );
    let f = &out.extra_files[0];
    assert!(has(&f.bytes, "basematerials"));
    assert!(has(&f.bytes, "#FF0000FF"));
    assert!(has(&f.bytes, "#0000FFFF"));
    assert!(
        !out.diagnostic_report
            .diagnostics
            .iter()
            .any(|d| d.code == "FRM-W5344")
    );
}

#[test]
fn m52_stl_is_identical_with_and_without_paint() {
    let o = BuildOptions::default();
    let a = build_source("a.sloth", TWO, &o);
    let b = build_source("a.sloth", PLAIN, &o);
    assert_eq!(a.stl_files.len(), 1);
    // M-52d: i triangoli di confine sono spezzati (stessa superficie, piu' triangoli).
    assert_eq!(a.stl_files.len(), b.stl_files.len());
    assert!(a.stl_files[0].bytes.len() >= b.stl_files[0].bytes.len());
}

#[test]
fn m52_painted_field_is_deterministic() {
    let a = build_source("a.sloth", TWO, &opts());
    let b = build_source("a.sloth", TWO, &opts());
    assert_eq!(a.extra_files[0].bytes, b.extra_files[0].bytes);
}

#[test]
fn m52_stl_only_painted_field_warns_about_lost_color() {
    let out = build_source("a.sloth", TWO, &BuildOptions::default());
    assert!(
        out.diagnostic_report
            .diagnostics
            .iter()
            .any(|d| d.code == "FRM-W5344")
    );
}

#[test]
fn m52_paint_on_field_rejects_non_color() {
    let out = build_source("a.sloth", BAD_COLOR, &BuildOptions::default());
    assert!(
        out.diagnostic_report
            .diagnostics
            .iter()
            .any(|d| d.code.ends_with("E4010")),
        "{:?}",
        out.diagnostic_report.diagnostics
    );
}
