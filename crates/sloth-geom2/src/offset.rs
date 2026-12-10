// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Offset 2D con scala fissa (1 unità = 1e-6 mm): indipendente dal bbox, quindi deterministico.

use crate::{GRID, Region, Ring, Shape2Error};
use i_overlay::mesh::outline::offset::OutlineOffset;
use i_overlay::mesh::style::{LineJoin, OutlineStyle};

/// Stile dei giunti agli spigoli.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Join {
    Bevel,
    /// Angolo minimo (rad) sotto cui lo spigolo viene smussato.
    Miter(f64),
    /// Rapporto `L/R` (lunghezza massima del segmento / raggio dell'arco).
    Round(f64),
}

/// Offset di `delta_mm` (positivo = espande gli esterni e restringe i fori).
pub fn offset(region: &Region, delta_mm: f64, join: Join) -> Result<Region, Shape2Error> {
    if !delta_mm.is_finite() {
        return Err(Shape2Error::NonFinite);
    }
    if region.is_empty() {
        return Ok(Region::empty());
    }
    let contours: Vec<Vec<[f64; 2]>> = region
        .rings()
        .iter()
        .map(|r| {
            r.points()
                .iter()
                .map(|p| [p[0] as f64, p[1] as f64])
                .collect()
        })
        .collect();
    let lj = match join {
        Join::Bevel => LineJoin::Bevel,
        Join::Miter(a) => LineJoin::Miter(a),
        Join::Round(r) => LineJoin::Round(r),
    };
    let style = OutlineStyle::<f64>::new(delta_mm * GRID).line_join(lj);
    let shapes: Vec<Vec<Vec<[f64; 2]>>> = contours
        .outline_fixed_scale(&style, 1.0)
        .map_err(|_| Shape2Error::OutOfRange)?;
    let mut rings = Vec::new();
    for shape in &shapes {
        for contour in shape {
            let pts: Vec<[f64; 2]> = contour.iter().map(|p| [p[0] / GRID, p[1] / GRID]).collect();
            rings.push(Ring::from_mm(&pts)?);
        }
    }
    Ok(Region::from_rings(rings))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sq(x: f64, y: f64, s: f64) -> Vec<[f64; 2]> {
        vec![[x, y], [x + s, y], [x + s, y + s], [x, y + s]]
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn miter_grow_and_shrink_square() {
        let r = Region::polygon(&sq(0.0, 0.0, 10.0), &[]).unwrap();
        assert!(close(
            offset(&r, 1.0, Join::Miter(0.1)).unwrap().area_mm2(),
            144.0
        ));
        assert!(close(
            offset(&r, -1.0, Join::Miter(0.1)).unwrap().area_mm2(),
            64.0
        ));
    }

    #[test]
    fn bevel_and_round_are_between_square_and_miter() {
        let r = Region::polygon(&sq(0.0, 0.0, 10.0), &[]).unwrap();
        let bevel = offset(&r, 1.0, Join::Bevel).unwrap().area_mm2();
        let round = offset(&r, 1.0, Join::Round(0.1)).unwrap().area_mm2();
        assert!(close(bevel, 142.0));
        assert!(round > bevel && round < 144.0);
    }

    #[test]
    fn hole_shrinks_when_growing() {
        let r = Region::polygon(&sq(0.0, 0.0, 20.0), &[sq(4.0, 4.0, 12.0)]).unwrap();
        let g = offset(&r, 1.0, Join::Miter(0.1)).unwrap();
        assert_eq!(g.rings().len(), 2);
        assert!(close(g.area_mm2(), 484.0 - 100.0));
        assert!(g.validate().is_ok());
    }

    #[test]
    fn shrinking_past_zero_gives_empty() {
        let r = Region::polygon(&sq(0.0, 0.0, 4.0), &[]).unwrap();
        assert!(offset(&r, -3.0, Join::Miter(0.1)).unwrap().is_empty());
    }

    #[test]
    fn offset_is_deterministic_and_origin_independent_in_area() {
        let a = Region::polygon(&sq(0.0, 0.0, 10.0), &[]).unwrap();
        let first = offset(&a, 1.5, Join::Round(0.2)).unwrap();
        for _ in 0..50 {
            assert_eq!(offset(&a, 1.5, Join::Round(0.2)).unwrap(), first);
        }
        let b = Region::polygon(&sq(100.0, -50.0, 10.0), &[]).unwrap();
        let ob = offset(&b, 1.5, Join::Round(0.2)).unwrap();
        assert!(close(first.area_mm2(), ob.area_mm2()));
    }
}
