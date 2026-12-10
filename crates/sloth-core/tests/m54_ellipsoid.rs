// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-54a: `field_ellipsoid`.

use sloth_core::{BuildOptions, build_source};

const ELL: &str = "sloth 1.2;
part E() {
    field_to_solid(field_ellipsoid(radii: [6mm, 4mm, 3mm]), cell: 0.5mm)
}
";

const BAD: &str = "sloth 1.2;
part E() {
    field_to_solid(field_ellipsoid(radii: [6mm, 0mm, 3mm]), cell: 0.5mm)
}
";

/// Estensione (max - min) sui tre assi di un STL binario.
fn stl_extent(bytes: &[u8]) -> [f32; 3] {
    let n = u32::from_le_bytes(bytes[80..84].try_into().unwrap()) as usize;
    let mut lo = [f32::MAX; 3];
    let mut hi = [f32::MIN; 3];
    for t in 0..n {
        let rec = 84 + t * 50;
        for v in 0..3 {
            for a in 0..3 {
                let o = rec + 12 + v * 12 + a * 4;
                let x = f32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
                lo[a] = lo[a].min(x);
                hi[a] = hi[a].max(x);
            }
        }
    }
    [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]]
}

#[test]
fn m54_ellipsoid_has_the_requested_extent() {
    let out = build_source("a.sloth", ELL, &BuildOptions::default());
    assert_eq!(
        out.stl_files.len(),
        1,
        "{:?}",
        out.diagnostic_report.diagnostics
    );
    let e = stl_extent(&out.stl_files[0].bytes);
    for (got, want) in e.iter().zip([12.0f32, 8.0, 6.0]) {
        assert!((got - want).abs() < 1.0, "{e:?}");
    }
}

#[test]
fn m54_ellipsoid_is_deterministic() {
    let a = build_source("a.sloth", ELL, &BuildOptions::default());
    let b = build_source("a.sloth", ELL, &BuildOptions::default());
    assert_eq!(a.stl_files[0].bytes, b.stl_files[0].bytes);
}

#[test]
fn m54_ellipsoid_rejects_non_positive_radii() {
    let out = build_source("a.sloth", BAD, &BuildOptions::default());
    assert!(
        out.diagnostic_report
            .diagnostics
            .iter()
            .any(|d| d.code.ends_with("E5332")),
        "{:?}",
        out.diagnostic_report.diagnostics
    );
}
