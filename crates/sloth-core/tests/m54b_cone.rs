// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-54b: `field_cone` (cono arrotondato).

use sloth_core::{BuildOptions, build_source};

fn src(a: &str, b: &str, r1: &str, r2: &str) -> String {
    format!(
        "sloth 1.2;\npart C() {{\n    field_to_solid(field_cone(a: {a}, b: {b}, r1: {r1}, r2: {r2}), cell: 0.5mm)\n}}\n"
    )
}

fn tris(bytes: &[u8]) -> Vec<[[f64; 3]; 3]> {
    let n = u32::from_le_bytes(bytes[80..84].try_into().unwrap()) as usize;
    let mut out = Vec::with_capacity(n);
    for t in 0..n {
        let rec = 84 + t * 50;
        let mut tri = [[0.0; 3]; 3];
        for (v, p) in tri.iter_mut().enumerate() {
            for (a, c) in p.iter_mut().enumerate() {
                let o = rec + 12 + v * 12 + a * 4;
                *c = f32::from_le_bytes(bytes[o..o + 4].try_into().unwrap()) as f64;
            }
        }
        out.push(tri);
    }
    out
}

/// Estensione (max - min) sui tre assi: la pipeline porta il pezzo sul piano di stampa.
fn extent(bytes: &[u8]) -> [f64; 3] {
    let mut lo = [f64::MAX; 3];
    let mut hi = [f64::MIN; 3];
    for t in tris(bytes) {
        for p in t {
            for a in 0..3 {
                lo[a] = lo[a].min(p[a]);
                hi[a] = hi[a].max(p[a]);
            }
        }
    }
    [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]]
}

/// Volume con segno: invariante per traslazioni e rotazioni.
fn volume(bytes: &[u8]) -> f64 {
    tris(bytes)
        .iter()
        .map(|t| {
            let (a, b, c) = (t[0], t[1], t[2]);
            (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                + a[2] * (b[0] * c[1] - b[1] * c[0]))
                / 6.0
        })
        .sum()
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
fn m54b_diagonal_cone_has_the_analytic_volume() {
    // |b - a| = 10 mm, qualunque sia l'orientamento scelto dalla pipeline.
    let s = src("[0mm, 0mm, 0mm]", "[6mm, 8mm, 0mm]", "3mm", "1.5mm");
    let out = build_source("a.sloth", &s, &BuildOptions::default());
    assert_eq!(
        out.stl_files.len(),
        1,
        "{:?}",
        out.diagnostic_report.diagnostics
    );
    let v = volume(&out.stl_files[0].bytes);
    let want = analytic(10.0, 3.0, 1.5);
    assert!((v - want).abs() < 0.08 * want, "{v} vs {want}");
}

#[test]
fn m54b_vertical_cone_has_the_hull_extent() {
    let s = src("[0mm, 0mm, 10mm]", "[0mm, 0mm, 0mm]", "3mm", "1.5mm");
    let out = build_source("a.sloth", &s, &BuildOptions::default());
    assert_eq!(
        out.stl_files.len(),
        1,
        "{:?}",
        out.diagnostic_report.diagnostics
    );
    let e = extent(&out.stl_files[0].bytes);
    for (got, want) in e.iter().zip([6.0, 6.0, 14.5]) {
        assert!((got - want).abs() < 1.0, "{e:?}");
    }
}

#[test]
fn m54b_cone_is_deterministic() {
    let s = src("[0mm, 0mm, 0mm]", "[6mm, 8mm, 0mm]", "3mm", "1.5mm");
    let a = build_source("a.sloth", &s, &BuildOptions::default());
    let b = build_source("a.sloth", &s, &BuildOptions::default());
    assert_eq!(a.stl_files[0].bytes, b.stl_files[0].bytes);
}

#[test]
fn m54b_rejects_contained_spheres_and_equal_points() {
    for s in [
        src("[0mm, 0mm, 0mm]", "[0mm, 0mm, 2mm]", "4mm", "1mm"),
        src("[1mm, 1mm, 1mm]", "[1mm, 1mm, 1mm]", "2mm", "1mm"),
    ] {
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
}
