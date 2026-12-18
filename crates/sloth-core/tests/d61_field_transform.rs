// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! D-61: la conversione implicita `Field -> Solid` (D-49) non deve toccare i builtin che
//! accettano un `Field` (`move`, `rotate`, `scale`, ...): `field.move(...)` resta un campo.

use sloth_core::{BuildOptions, build_source};
use sloth_diag::Severity;

fn errors(src: &str) -> Vec<(String, String)> {
    build_source("t.sloth", src, &BuildOptions::default())
        .diagnostic_report
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error && !d.code.starts_with("FRM-P"))
        .map(|d| (d.code.to_string(), d.message.clone()))
        .collect()
}

#[test]
fn d61_move_on_field_stays_a_field() {
    let src = "sloth 1.2;\npart A() { field_to_solid(smooth_union(field_sphere(d: 8mm).move(by: [-5mm, 0mm, 0mm]), field_sphere(d: 6mm), k: 3mm), quality: \"normal\") }\n";
    assert!(errors(src).is_empty(), "{:?}", errors(src));
}

#[test]
fn d61_rotate_and_scale_on_field_stay_fields() {
    let src = "sloth 1.2;\npart A() { field_to_solid(smooth_union(field_sphere(d: 8mm).rotate(by: [0deg, 0deg, 30deg]), field_sphere(d: 6mm).scale(by: 1.5), k: 3mm), quality: \"normal\") }\n";
    assert!(errors(src).is_empty(), "{:?}", errors(src));
}

#[test]
fn d61_field_still_converts_where_a_solid_is_required() {
    // D-49: `Field` dove serve un `Solid` (qui `hollow` prende solo `Solid`).
    let src = "sloth 1.2;\npart A() { hollow(field_sphere(d: 20mm), 2mm) }\n";
    assert!(errors(src).is_empty(), "{:?}", errors(src));
}
