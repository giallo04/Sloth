// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! W9903: le componenti sotto `cell^3` scartate da `field_to_solid` vengono segnalate.

use sloth_core::{BuildOptions, build_source};

fn codes(src: &str) -> Vec<String> {
    let out = build_source("w9903.sloth", src, &BuildOptions::default());
    out.diagnostic_report
        .diagnostics
        .iter()
        .map(|d| d.code.to_string())
        .collect()
}

const DUST: &str = "sloth 1.2;

part Dust() {
    field_to_solid(
        smooth_union(
            field_sphere(d: 20mm),
            move(field_sphere(d: 0.6mm), by: [30mm, 0mm, 0mm]),
            k: 1mm
        ),
        cell: 0.5mm
    )
}
";

const CLEAN: &str = "sloth 1.2;

part Clean() {
    field_to_solid(field_sphere(d: 20mm), cell: 0.5mm)
}
";

#[test]
fn dropped_fragment_is_reported() {
    let c = codes(DUST);
    assert!(c.iter().any(|x| x.contains("W9903")), "codici: {c:?}");
}

#[test]
fn clean_field_solid_is_not_reported() {
    let c = codes(CLEAN);
    assert!(!c.iter().any(|x| x.contains("W9903")), "codici: {c:?}");
}
