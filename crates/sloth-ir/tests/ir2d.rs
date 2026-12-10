// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

use sloth_geom2::Region;
use sloth_ir::{IrArena, IrOp};

fn sq(s: f64) -> Region {
    Region::polygon(&[[0.0, 0.0], [s, 0.0], [s, s], [0.0, s]], &[]).unwrap()
}

#[test]
fn equal_regions_share_a_node() {
    let mut a = IrArena::new();
    let x = a.shape2(sq(2.0));
    let y = a.shape2(sq(2.0));
    assert_eq!(x, y);
    assert_ne!(x, a.shape2(sq(3.0)));
}

#[test]
fn union2_is_order_independent_and_flattened() {
    let mut a = IrArena::new();
    let (p, q, r) = (a.shape2(sq(1.0)), a.shape2(sq(2.0)), a.shape2(sq(3.0)));
    let u1 = a.union2(vec![p, q]);
    let u2 = a.union2(vec![q, p]);
    assert_eq!(u1, u2);
    let nested = a.union2(vec![u1, r]);
    let flat = a.union2(vec![r, q, p]);
    assert_eq!(nested, flat);
    match &a.get(flat).op {
        IrOp::Union2(c) => assert_eq!(c.len(), 3),
        other => panic!("{other:?}"),
    }
}

#[test]
fn single_child_boolean_collapses() {
    let mut a = IrArena::new();
    let p = a.shape2(sq(1.0));
    assert_eq!(a.union2(vec![p, p]), p);
    assert_eq!(a.intersection2(vec![p]), p);
}

#[test]
fn difference2_flattens_chains() {
    let mut a = IrArena::new();
    let (b, s1, s2) = (a.shape2(sq(5.0)), a.shape2(sq(1.0)), a.shape2(sq(2.0)));
    let d1 = a.difference2(b, vec![s1]);
    let chained = a.difference2(d1, vec![s2]);
    let direct = a.difference2(b, vec![s2, s1]);
    assert_eq!(chained, direct);
}

#[test]
fn hash_is_identical_across_arenas() {
    let mut a = IrArena::new();
    let mut b = IrArena::new();
    let x = a.shape2(sq(2.0));
    let y = b.shape2(sq(2.0));
    assert_eq!(a.hash_of(x), b.hash_of(y));
}
