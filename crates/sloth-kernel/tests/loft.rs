// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

use sloth_geom2::Region;
use sloth_kernel::loft::loft_regions;

fn sq(x: f64, y: f64, s: f64) -> Region {
    Region::polygon(&[[x, y], [x + s, y], [x + s, y + s], [x, y + s]], &[]).unwrap()
}

fn sq_hole(s: f64) -> Region {
    let hole = vec![[3.0, 3.0], [3.0, 7.0], [7.0, 7.0], [7.0, 3.0]];
    Region::polygon(&[[0.0, 0.0], [s, 0.0], [s, s], [0.0, s]], &[hole]).unwrap()
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-6 * b.abs().max(1.0)
}

#[test]
fn identical_sections_equal_a_prism() {
    let m = loft_regions(
        &[sq(0.0, 0.0, 10.0), sq(0.0, 0.0, 10.0)],
        &[0.0, 10.0],
        0,
        false,
        1,
    )
    .unwrap();
    assert!(near(m.volume_mm3(), 1000.0));
    assert!(m.signed_volume_mm3() > 0.0);
}

#[test]
fn frustum_volume_matches_the_formula() {
    let m = loft_regions(
        &[sq(0.0, 0.0, 10.0), sq(0.0, 0.0, 5.0)],
        &[0.0, 6.0],
        0,
        false,
        1,
    )
    .unwrap();
    assert!(near(m.volume_mm3(), 350.0));
    assert!(m.signed_volume_mm3() > 0.0);
}

#[test]
fn sections_with_holes() {
    let m = loft_regions(&[sq_hole(10.0), sq_hole(10.0)], &[0.0, 10.0], 0, false, 1).unwrap();
    assert!(near(m.volume_mm3(), 840.0));
    assert!(m.signed_volume_mm3() > 0.0);
}

#[test]
fn hole_count_mismatch_is_an_error() {
    assert!(
        loft_regions(
            &[sq_hole(10.0), sq(0.0, 0.0, 10.0)],
            &[0.0, 5.0],
            0,
            false,
            1
        )
        .is_err()
    );
}

#[test]
fn heights_must_increase() {
    assert!(
        loft_regions(
            &[sq(0.0, 0.0, 4.0), sq(0.0, 0.0, 4.0)],
            &[5.0, 5.0],
            0,
            false,
            1
        )
        .is_err()
    );
    assert!(loft_regions(&[sq(0.0, 0.0, 4.0)], &[0.0], 0, false, 1).is_err());
}

#[test]
fn smooth_is_a_valid_deterministic_solid() {
    let secs = [sq(0.0, 0.0, 10.0), sq(2.0, 2.0, 6.0), sq(1.0, 1.0, 8.0)];
    let a = loft_regions(&secs, &[0.0, 5.0, 12.0], 0, true, 4).unwrap();
    let b = loft_regions(&secs, &[0.0, 5.0, 12.0], 0, true, 4).unwrap();
    assert!(a.signed_volume_mm3() > 0.0);
    assert_eq!(a.volume_mm3().to_bits(), b.volume_mm3().to_bits());
}

#[test]
fn different_vertex_counts_are_resampled() {
    let tri = Region::polygon(&[[0.0, 0.0], [10.0, 0.0], [5.0, 8.0]], &[]).unwrap();
    let m = loft_regions(&[sq(0.0, 0.0, 10.0), tri], &[0.0, 10.0], 0, false, 1).unwrap();
    assert!(m.signed_volume_mm3() > 0.0);
}
