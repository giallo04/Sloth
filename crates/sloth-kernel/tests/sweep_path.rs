// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

use sloth_kernel::shape2::Region;
use sloth_kernel::sweep::sweep_region;

fn circle(r: f64, n: usize) -> Vec<[f64; 2]> {
    (0..n)
        .map(|i| {
            let t = std::f64::consts::TAU * i as f64 / n as f64;
            [r * t.cos(), r * t.sin()]
        })
        .collect()
}

fn square(s: f64) -> Region {
    Region::polygon(&[[0.0, 0.0], [s, 0.0], [s, s], [0.0, s]], &[]).unwrap()
}

#[test]
fn straight_path_equals_extrude() {
    let reg = square(10.0);
    let path: Vec<[f64; 3]> = (0..=4).map(|i| [0.0, 0.0, 5.0 * i as f64]).collect();
    let m = sweep_region(&reg, &path, 0.0, [1.0, 1.0]).unwrap();
    assert!(m.check_manifold().is_valid_solid());
    assert!((m.volume_mm3() - 2000.0).abs() < 1e-6, "{}", m.volume_mm3());
    let zmax = m.vertices.iter().map(|v| v.z).fold(f64::MIN, f64::max);
    let zmin = m.vertices.iter().map(|v| v.z).fold(f64::MAX, f64::min);
    assert!((zmax - 20.0).abs() < 1e-9 && zmin.abs() < 1e-9);
}

#[test]
fn quarter_torus_matches_pappus() {
    let reg = Region::polygon(&circle(1.0, 32), &[]).unwrap();
    let segs = 90usize;
    let big = 10.0;
    let path: Vec<[f64; 3]> = (0..=segs)
        .map(|i| {
            let t = std::f64::consts::FRAC_PI_2 * i as f64 / segs as f64;
            [big * t.cos(), big * t.sin(), 0.0]
        })
        .collect();
    let m = sweep_region(&reg, &path, 0.0, [1.0, 1.0]).unwrap();
    assert!(m.check_manifold().is_valid_solid());
    let len: f64 = path
        .windows(2)
        .map(|w| ((w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2)).sqrt())
        .sum();
    let expected = reg.area_mm2() * len;
    let got = m.volume_mm3();
    assert!(
        (got - expected).abs() / expected < 0.005,
        "{got} vs {expected}"
    );
}

#[test]
fn too_sharp_bend_is_rejected_and_wide_bend_is_ok() {
    let reg = Region::polygon(&circle(1.0, 16), &[]).unwrap();
    let sharp = vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 1.0, 0.0]];
    assert!(sweep_region(&reg, &sharp, 0.0, [1.0, 1.0]).is_err());
    let wide = vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0]];
    let m = sweep_region(&reg, &wide, 0.0, [1.0, 1.0]).unwrap();
    assert!(m.check_manifold().is_valid_solid());
}

#[test]
fn twist_and_scale_give_valid_solids() {
    let reg = square(4.0);
    let path: Vec<[f64; 3]> = (0..=8).map(|i| [0.0, 0.0, 2.0 * i as f64]).collect();
    let m = sweep_region(&reg, &path, std::f64::consts::FRAC_PI_2, [0.5, 0.5]).unwrap();
    assert!(m.check_manifold().is_valid_solid());
    let plain = sweep_region(&reg, &path, 0.0, [1.0, 1.0]).unwrap();
    assert!(m.volume_mm3() < plain.volume_mm3());
}

#[test]
fn sweep_is_deterministic() {
    let reg = Region::polygon(&circle(1.0, 24), &[]).unwrap();
    let path: Vec<[f64; 3]> = (0..=40)
        .map(|i| {
            let t = 0.3 * i as f64;
            [8.0 * t.cos(), 8.0 * t.sin(), 0.4 * i as f64]
        })
        .collect();
    let a = sweep_region(&reg, &path, 0.7, [1.0, 1.5]).unwrap();
    let b = sweep_region(&reg, &path, 0.7, [1.0, 1.5]).unwrap();
    assert_eq!(a.volume_mm3().to_bits(), b.volume_mm3().to_bits());
    assert_eq!(a.triangles, b.triangles);
}
