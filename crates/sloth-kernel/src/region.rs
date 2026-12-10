// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Realizzazione dei nodi IR 2D in `Region` canoniche (condivisa dai due backend).

use crate::KernelError;
use sloth_geom2::boolean::{BoolOp, boolean};
use sloth_geom2::offset::{Join, offset};
use sloth_geom2::{GRID, Region, Ring};
use sloth_ir::{IrArena, IrOp, NodeId};

fn bad(_: sloth_geom2::Shape2Error) -> KernelError {
    KernelError::InvalidDimensions("2D region operation failed (degenerate or out of range)")
}

fn fold(arena: &IrArena, ids: &[NodeId], op: BoolOp) -> Result<Region, KernelError> {
    let mut it = ids.iter();
    let first = it
        .next()
        .ok_or(KernelError::InvalidDimensions("empty 2D boolean"))?;
    let mut acc = realize_region(arena, *first)?;
    for id in it {
        acc = boolean(op, &acc, &realize_region(arena, *id)?).map_err(bad)?;
    }
    Ok(acc)
}

fn transform(region: &Region, m: &[f64; 6]) -> Result<Region, KernelError> {
    let det = m[0] * m[4] - m[1] * m[3];
    if !det.is_finite() || det == 0.0 {
        return Err(KernelError::InvalidDimensions("singular 2D transform"));
    }
    let mut rings = Vec::new();
    for ring in region.rings() {
        let pts: Vec<[f64; 2]> = ring
            .points()
            .iter()
            .map(|p| {
                let (x, y) = (p[0] as f64 / GRID, p[1] as f64 / GRID);
                [m[0] * x + m[1] * y + m[2], m[3] * x + m[4] * y + m[5]]
            })
            .collect();
        let r = Ring::from_mm(&pts).map_err(bad)?;
        rings.push(if det < 0.0 { r.reversed() } else { r });
    }
    Ok(Region::from_rings(rings))
}

/// Valuta un nodo 2D. Errore se il nodo non è una regione.
pub fn realize_region(arena: &IrArena, id: NodeId) -> Result<Region, KernelError> {
    match &arena.get(id).op {
        IrOp::Shape2(r) => Ok(r.clone()),
        IrOp::Union2(c) => fold(arena, c, BoolOp::Union),
        IrOp::Intersection2(c) => fold(arena, c, BoolOp::Intersection),
        IrOp::Difference2 { base, subtract } => {
            let mut acc = realize_region(arena, *base)?;
            for s in subtract {
                acc =
                    boolean(BoolOp::Difference, &acc, &realize_region(arena, *s)?).map_err(bad)?;
            }
            Ok(acc)
        }
        IrOp::Offset2 {
            child,
            delta,
            join,
            join_param,
        } => {
            let j = match join {
                0 => Join::Bevel,
                1 => Join::Miter(*join_param),
                2 => Join::Round(*join_param),
                _ => return Err(KernelError::InvalidDimensions("unknown offset join")),
            };
            offset(&realize_region(arena, *child)?, *delta, j).map_err(bad)
        }
        IrOp::Transform2 { child, m } => transform(&realize_region(arena, *child)?, m),
        _ => Err(KernelError::InvalidDimensions("node is not a 2D region")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sq(x: f64, s: f64) -> Region {
        Region::polygon(&[[x, 0.0], [x + s, 0.0], [x + s, s], [x, s]], &[]).unwrap()
    }

    #[test]
    fn union_of_shapes_matches_boolean() {
        let mut a = IrArena::new();
        let (p, q) = (a.shape2(sq(0.0, 10.0)), a.shape2(sq(5.0, 10.0)));
        let u = a.union2(vec![p, q]);
        let r = realize_region(&a, u).unwrap();
        assert!((r.area_mm2() - 150.0).abs() < 1e-9);
    }

    #[test]
    fn mirror_keeps_canonical_orientation() {
        let mut a = IrArena::new();
        let s = a.shape2(sq(1.0, 2.0));
        let t = a.intern(IrOp::Transform2 {
            child: s,
            m: [-1.0, 0.0, 0.0, 0.0, 1.0, 0.0],
        });
        let r = realize_region(&a, t).unwrap();
        assert!((r.area_mm2() - 4.0).abs() < 1e-9);
        assert!(r.rings()[0].is_ccw());
        assert!(r.validate().is_ok());
    }

    #[test]
    fn translate_is_exact() {
        let mut a = IrArena::new();
        let s = a.shape2(sq(0.0, 2.0));
        let t = a.intern(IrOp::Transform2 {
            child: s,
            m: [1.0, 0.0, 3.0, 0.0, 1.0, -1.0],
        });
        assert_eq!(
            realize_region(&a, t).unwrap().bbox_mm(),
            Some(([3.0, -1.0], [5.0, 1.0]))
        );
    }

    #[test]
    fn offset_node_grows_square() {
        let mut a = IrArena::new();
        let s = a.shape2(sq(0.0, 10.0));
        let o = a.intern(IrOp::Offset2 {
            child: s,
            delta: 1.0,
            join: 1,
            join_param: 0.1,
        });
        assert!((realize_region(&a, o).unwrap().area_mm2() - 144.0).abs() < 1e-6);
    }

    #[test]
    fn solid_node_is_rejected() {
        let mut a = IrArena::new();
        let b = a.box3(1.0, 1.0, 1.0, false);
        assert!(realize_region(&a, b).is_err());
    }
}
