// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-54c: `pipe(path, r:, r_end:)`, tubo a raggio variabile.

use sloth_core::{BuildOptions, build_source};

fn src(pts: &str, r: &str, r_end: &str) -> String {
    format!(
        "sloth 1.2;\npart T() {{\n    pipe(path({pts}), r: {r}, r_end: {r_end}, cell: 0.5mm)\n}}\n"
    )
}

fn volume(bytes: &[u8]) -> f64 {
    let n = u32::from_le_bytes(bytes[80..84].try_into().unwrap()) as usize;
    let rd = |o: usize| f32::from_le_bytes(bytes[o..o + 4].try_into().unwrap()) as f64;
    let mut vol = 0.0;
    for t in 0..n {
        let rec = 84 + t * 50;
        let v = |i: usize| {
            [
                rd(rec + 12 + i * 12),
                rd(rec + 16 + i * 12),
                rd(rec + 20 + i * 12),
            ]
        };
        let (a, b, c) = (v(0), v(1), v(2));
        vol += (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
            + a[2] * (b[0] * c[1] - b[1] * c[0]))
            / 6.0;
    }
    vol
}

fn cap(r: f64, h: f64) -> f64 {
    std::f64::consts::PI * h * h * (3.0 * r - h) / 3.0
}

fn analytic(h: f64, r1: f64, r2: f64) -> f64 {
    let s = (r1 - r2) / h;
    let c = (1.0 - s * s).sqrt();
    let (rr1, rr2) = (r1 * c, r2 * c);
    let hh = h * c * c;
    let frustum = std::f64::consts::PI * hh / 3.0 * (rr1 * rr1 + rr1 * rr2 + rr2 * rr2);
    frustum + 4.0 / 3.0 * std::f64::consts::PI * r1.powi(3) - cap(r1, r1 * (1.0 - s))
        + cap(r2, r2 * (1.0 - s))
}

#[test]
fn m54c_straight_tube_matches_the_rounded_cone_volume() {
    let s = src(
        "[[0mm, 0mm, 0mm], [0mm, 0mm, 10mm], [0mm, 0mm, 20mm]]",
        "3mm",
        "1mm",
    );
    let out = build_source("a.sloth", &s, &BuildOptions::default());
    assert_eq!(
        out.stl_files.len(),
        1,
        "{:?}",
        out.diagnostic_report.diagnostics
    );
    let v = volume(&out.stl_files[0].bytes);
    let want = analytic(20.0, 3.0, 1.0);
    assert!((v - want).abs() < 0.10 * want, "{v} vs {want}");
}

#[test]
fn m54c_tube_is_deterministic() {
    let s = src(
        "[[0mm, 0mm, 0mm], [5mm, 0mm, 8mm], [5mm, 6mm, 16mm]]",
        "3mm",
        "1mm",
    );
    let a = build_source("a.sloth", &s, &BuildOptions::default());
    let b = build_source("a.sloth", &s, &BuildOptions::default());
    assert_eq!(a.stl_files[0].bytes, b.stl_files[0].bytes);
}

#[test]
fn m54c_rejects_too_steep_taper() {
    let s = src("[[0mm, 0mm, 0mm], [0mm, 0mm, 2mm]]", "4mm", "1mm");
    let out = build_source("a.sloth", &s, &BuildOptions::default());
    assert!(
        out.diagnostic_report
            .diagnostics
            .iter()
            .any(|d| d.code.ends_with("E5332")),
        "{:?}",
        out.diagnostic_report.diagnostics
    );
}
