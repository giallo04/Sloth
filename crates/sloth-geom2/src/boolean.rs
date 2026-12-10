// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Booleani 2D esatti sulla griglia intera (i_overlay, API i32, scala fissa 1e-6 mm).

use crate::{GRID, Region, Ring, Shape2Error};
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay::{Overlay, ShapeType};
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::i_float::int::point::IntPoint;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoolOp {
    Union,
    Intersection,
    Difference,
}

fn to_int(r: &Region) -> Result<Vec<Vec<IntPoint>>, Shape2Error> {
    r.rings()
        .iter()
        .map(|ring| {
            ring.points()
                .iter()
                .map(|p| {
                    let x = i32::try_from(p[0]).map_err(|_| Shape2Error::OutOfRange)?;
                    let y = i32::try_from(p[1]).map_err(|_| Shape2Error::OutOfRange)?;
                    Ok(IntPoint::new(x, y))
                })
                .collect()
        })
        .collect()
}

/// `a OP b`. Il risultato è sempre in forma canonica, indipendente dall'ordine interno della libreria.
pub fn boolean(op: BoolOp, a: &Region, b: &Region) -> Result<Region, Shape2Error> {
    let subj = to_int(a)?;
    let clip = to_int(b)?;
    let rule = match op {
        BoolOp::Union => OverlayRule::Union,
        BoolOp::Intersection => OverlayRule::Intersect,
        BoolOp::Difference => OverlayRule::Difference,
    };
    let mut overlay = Overlay::new(subj.len() + clip.len());
    overlay.add_contours(&subj, ShapeType::Subject);
    overlay.add_contours(&clip, ShapeType::Clip);
    let shapes = overlay.overlay(rule, FillRule::EvenOdd);

    let mut rings = Vec::new();
    for shape in &shapes {
        for contour in shape {
            let pts: Vec<[f64; 2]> = contour
                .iter()
                .map(|p| [f64::from(p.x) / GRID, f64::from(p.y) / GRID])
                .collect();
            rings.push(Ring::from_mm(&pts)?);
        }
    }
    Ok(Region::from_rings(rings))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sq(x: f64, y: f64, s: f64) -> Region {
        Region::polygon(&[[x, y], [x + s, y], [x + s, y + s], [x, y + s]], &[]).unwrap()
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn union_intersection_difference_areas() {
        let a = sq(0.0, 0.0, 10.0);
        let b = sq(5.0, 5.0, 10.0);
        assert!(close(
            boolean(BoolOp::Union, &a, &b).unwrap().area_mm2(),
            175.0
        ));
        assert!(close(
            boolean(BoolOp::Intersection, &a, &b).unwrap().area_mm2(),
            25.0
        ));
        assert!(close(
            boolean(BoolOp::Difference, &a, &b).unwrap().area_mm2(),
            75.0
        ));
    }

    #[test]
    fn difference_makes_a_hole() {
        let a = sq(0.0, 0.0, 10.0);
        let b = sq(3.0, 3.0, 4.0);
        let r = boolean(BoolOp::Difference, &a, &b).unwrap();
        assert_eq!(r.rings().len(), 2);
        assert!(close(r.area_mm2(), 84.0));
        assert!(r.validate().is_ok());
    }

    #[test]
    fn union_is_order_independent() {
        let a = sq(0.0, 0.0, 10.0);
        let b = sq(5.0, 5.0, 10.0);
        let ab = boolean(BoolOp::Union, &a, &b).unwrap();
        let ba = boolean(BoolOp::Union, &b, &a).unwrap();
        assert_eq!(ab, ba);
        for _ in 0..100 {
            assert_eq!(boolean(BoolOp::Union, &a, &b).unwrap(), ab);
        }
    }

    #[test]
    fn disjoint_intersection_is_empty() {
        let r = boolean(BoolOp::Intersection, &sq(0.0, 0.0, 1.0), &sq(5.0, 5.0, 1.0)).unwrap();
        assert!(r.is_empty());
    }

    #[test]
    fn identity_and_roundtrip_are_exact() {
        let a = sq(0.123456, -7.654321, 3.000001);
        let r = boolean(BoolOp::Union, &a, &a).unwrap();
        assert_eq!(r, a);
    }

    #[test]
    fn out_of_i32_range_is_rejected() {
        let far = sq(5000.0, 0.0, 1.0);
        assert_eq!(
            boolean(BoolOp::Union, &far, &far),
            Err(Shape2Error::OutOfRange)
        );
    }
}
