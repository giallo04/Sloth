// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-56: `field_tube`, `path_pattern`, `scatter`.

use sloth_core::{BuildOptions, build_source};

fn build(body: &str) -> sloth_core::BuildOutput {
    let s = format!("sloth 1.2;\npart P() {{\n    {body}\n}}\n");
    build_source("a.sloth", &s, &BuildOptions::default())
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

fn sorted_extent(bytes: &[u8]) -> [f64; 3] {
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
    let mut e = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
    e.sort_by(|a, b| b.partial_cmp(a).unwrap());
    e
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

fn has_code(out: &sloth_core::BuildOutput, code: &str) -> bool {
    out.diagnostic_report
        .diagnostics
        .iter()
        .any(|d| d.code.ends_with(code))
}

#[test]
fn m56_tube_radii_follow_the_points() {
    // raggi 3, 2, 1 a 0, 10, 20 mm: lineari, quindi uguale a un cono arrotondato 3 -> 1.
    let out = build(
        "field_to_solid(field_tube(path([[0mm, 0mm, 0mm], [0mm, 0mm, 10mm], [0mm, 0mm, 20mm]]), radii: [3mm, 2mm, 1mm]), cell: 0.5mm)",
    );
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
fn m56_tube_rejects_wrong_radii_count_and_mixed_forms() {
    let out = build(
        "field_to_solid(field_tube(path([[0mm, 0mm, 0mm], [0mm, 0mm, 10mm], [0mm, 0mm, 20mm]]), radii: [3mm, 2mm]), cell: 0.5mm)",
    );
    assert!(
        has_code(&out, "E5310"),
        "{:?}",
        out.diagnostic_report.diagnostics
    );
    let out = build(
        "field_to_solid(field_tube(path([[0mm, 0mm, 0mm], [0mm, 0mm, 10mm]]), radii: [3mm, 2mm], r: 2mm), cell: 0.5mm)",
    );
    assert!(
        has_code(&out, "E5314"),
        "{:?}",
        out.diagnostic_report.diagnostics
    );
}

#[test]
fn m56_path_pattern_spans_the_path() {
    // 5 sfere r 3 a passo 5 lungo 20 mm: estensione 26 x 6 x 6 (ordinata).
    let out = build(
        "field_to_solid(path_pattern(field_sphere(r: 3mm), path([[0mm, 0mm, 0mm], [20mm, 0mm, 0mm]]), count: 5), cell: 0.5mm)",
    );
    assert_eq!(
        out.stl_files.len(),
        1,
        "{:?}",
        out.diagnostic_report.diagnostics
    );
    let e = sorted_extent(&out.stl_files[0].bytes);
    for (got, want) in e.iter().zip([26.0, 6.0, 6.0]) {
        assert!((got - want).abs() < 1.5, "{e:?}");
    }
}

#[test]
fn m56_scatter_is_seeded_and_requires_a_seed() {
    let body = |seed: i32| {
        format!(
            "field_to_solid(scatter(field_sphere(r: 3mm), 4, min: [0mm, 0mm, 0mm], max: [4mm, 4mm, 0mm], seed: {seed}), cell: 0.5mm)"
        )
    };
    let a = build(&body(7));
    let b = build(&body(7));
    let c = build(&body(8));
    assert_eq!(
        a.stl_files.len(),
        1,
        "{:?}",
        a.diagnostic_report.diagnostics
    );
    assert_eq!(a.stl_files[0].bytes, b.stl_files[0].bytes);
    assert_ne!(a.stl_files[0].bytes, c.stl_files[0].bytes);
    let m = build(
        "field_to_solid(scatter(field_sphere(r: 3mm), 4, min: [0mm, 0mm, 0mm], max: [4mm, 4mm, 0mm]), cell: 0.5mm)",
    );
    assert!(
        has_code(&m, "E5313"),
        "{:?}",
        m.diagnostic_report.diagnostics
    );
}
