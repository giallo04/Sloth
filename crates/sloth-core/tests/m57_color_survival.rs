// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-57: le regioni di colore di un Field dipinto sopravvivono ai nodi trasformazione/warp.

use sloth_core::{BuildOptions, build_source};

fn has(bytes: &[u8], needle: &str) -> bool {
    bytes.windows(needle.len()).any(|w| w == needle.as_bytes())
}

fn opts() -> BuildOptions {
    BuildOptions {
        export_3mf: true,
        ..Default::default()
    }
}

fn src(expr: &str) -> String {
    format!(
        "sloth 1.2;
part T() {{
    let a = paint(move(field_sphere(r: 3mm), by: [-2mm, 0mm, 0mm]), color: rgb(255, 0, 0));
    let b = paint(move(field_sphere(r: 3mm), by: [2mm, 0mm, 0mm]), color: rgb(0, 0, 255));
    let f = smooth_union(a, b, k: 2mm);
    let ga = paint(move(field_sphere(r: 3mm), by: [0mm, -2mm, 0mm]), color: rgb(255, 0, 0));
    let gb = paint(move(field_sphere(r: 3mm), by: [0mm, 2mm, 0mm]), color: rgb(0, 0, 255));
    let g = smooth_union(ga, gb, k: 2mm);
    field_to_solid({expr}, cell: 0.6mm)
}}
"
    )
}

/// Ritorna Some(messaggio) se il caso perde un colore o non esporta.
fn check(expr: &str) -> Option<String> {
    let out = build_source("m57.sloth", &src(expr), &opts());
    if out.extra_files.len() != 1 {
        return Some(format!(
            "{expr}: nessun 3MF, diagnostici {:?}",
            out.diagnostic_report.diagnostics
        ));
    }
    let bytes = &out.extra_files[0].bytes;
    let mut missing = vec![];
    if !has(bytes, "#FF0000FF") {
        missing.push("rosso");
    }
    if !has(bytes, "#0000FFFF") {
        missing.push("blu");
    }
    if missing.is_empty() {
        None
    } else {
        Some(format!("{expr}: colori persi {missing:?}"))
    }
}

#[test]
fn m57_regions_survive_transform_and_warp_nodes() {
    let cases = [
        "f",
        "scale(f, by: 2)",
        "scale(f, by: [1, 2, 3])",
        "rotate(f, by: [30deg, 20deg, 45deg])",
        // symmetric tiene una meta' e la specchia: colori distribuiti lungo y (campo g)
        "symmetric(g, axis: \"x\")",
        "linear_pattern(f, count: 2, step: [12mm, 0mm, 0mm])",
        "taper(f, scale_end: 0.5, over: 20mm)",
        "twist(f, angle: 45deg, over: 20mm)",
        "wave(f, amp: 0.5mm, period: 10mm)",
        "bend(f, angle: 30deg, over: 20mm)",
        "shear(f, angle: 20deg)",
    ];
    let failures: Vec<String> = cases.iter().filter_map(|c| check(c)).collect();
    assert!(
        failures.is_empty(),
        "regioni perse:\n{}",
        failures.join("\n")
    );
}

#[test]
fn m57_regions_survive_field_from_solid() {
    let s = "sloth 1.2;
part T() {
    let a = paint(box(size: [6mm, 6mm, 6mm]), color: rgb(255, 0, 0));
    let b = paint(move(box(size: [6mm, 6mm, 6mm]), by: [8mm, 0mm, 0mm]), color: rgb(0, 0, 255));
    field_to_solid(field_from_solid(union([a, b])), cell: 0.6mm)
}
";
    let out = build_source("m57b.sloth", s, &opts());
    assert_eq!(
        out.extra_files.len(),
        1,
        "{:?}",
        out.diagnostic_report.diagnostics
    );
    assert!(has(&out.extra_files[0].bytes, "#FF0000FF"));
    assert!(has(&out.extra_files[0].bytes, "#0000FFFF"));
}

#[test]
fn m57_color_survival_is_deterministic() {
    let s = src("twist(f, angle: 45deg, over: 20mm)");
    let a = build_source("d.sloth", &s, &opts());
    let b = build_source("d.sloth", &s, &opts());
    assert_eq!(a.stl_files[0].bytes, b.stl_files[0].bytes);
    assert_eq!(a.extra_files[0].bytes, b.extra_files[0].bytes);
}
