// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

use sloth_geom2::Region;
use sloth_geom2::boolean::{BoolOp, boolean};
use sloth_geom2::ops2d::split_components;

#[test]
fn touching_union_splits_into_valid_components() {
    let n = 64;
    let circle: Vec<[f64; 2]> = (0..n)
        .map(|i| {
            let t = std::f64::consts::TAU * i as f64 / n as f64;
            [6.0 + 4.0 * t.cos(), 4.0 * t.sin()]
        })
        .collect();
    let sq = Region::polygon(&[[-5.0, -5.0], [5.0, -5.0], [5.0, 5.0], [-5.0, 5.0]], &[]).unwrap();
    let c = Region::polygon(&circle, &[]).unwrap();
    let ab = boolean(BoolOp::Difference, &sq, &c).unwrap();
    let ba = boolean(BoolOp::Difference, &c, &sq).unwrap();
    let u = boolean(BoolOp::Union, &ab, &ba).unwrap();
    assert!(u.validate().is_err());
    let parts = split_components(&u);
    assert_eq!(parts.len(), 2);
    let mut total = 0.0;
    for p in &parts {
        assert!(p.validate().is_ok());
        total += p.area_mm2();
    }
    assert!((total - u.area_mm2()).abs() < 1e-6);
}
