// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-46: Operazioni 2D avanzate (`fillet2d`, `chamfer2d`, `minkowski2d`, `voronoi2d`, `hatch`).

use crate::boolean::{BoolOp, boolean};
use crate::triangulate::triangulate;
use crate::{GRID, IPoint, Region, Ring, Shape2Error};
use std::f64::consts::PI;

type P2 = [f64; 2];

fn ring_to_mm(r: &Ring) -> Vec<P2> {
    r.points()
        .iter()
        .map(|p| [p[0] as f64 / GRID, p[1] as f64 / GRID])
        .collect()
}

fn sub2(a: P2, b: P2) -> P2 {
    [a[0] - b[0], a[1] - b[1]]
}

fn add2(a: P2, b: P2) -> P2 {
    [a[0] + b[0], a[1] + b[1]]
}

fn mul2(a: P2, s: f64) -> P2 {
    [a[0] * s, a[1] * s]
}

fn dot2(a: P2, b: P2) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn cross2(a: P2, b: P2) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn len2(a: P2) -> f64 {
    (a[0] * a[0] + a[1] * a[1]).sqrt()
}

fn unit2(a: P2) -> Option<P2> {
    let l = len2(a);
    if l > 1e-12 {
        Some([a[0] / l, a[1] / l])
    } else {
        None
    }
}

fn dedupe_ring_mm(pts: &[P2]) -> Vec<P2> {
    let mut out: Vec<P2> = Vec::with_capacity(pts.len());
    for &p in pts {
        if out.last().is_none_or(|q| len2(sub2(p, *q)) > 1e-5) {
            out.push(p);
        }
    }
    if out.len() >= 2 && len2(sub2(out[0], *out.last().unwrap())) <= 1e-5 {
        out.pop();
    }
    out
}

fn rebuild_region(rings_mm: Vec<(Vec<P2>, bool)>) -> Result<Region, Shape2Error> {
    let mut rings = Vec::with_capacity(rings_mm.len());
    for (pts, want_ccw) in rings_mm {
        let clean = dedupe_ring_mm(&pts);
        if clean.len() < 3 {
            continue;
        }
        let mut r = Ring::from_mm(&clean)?;
        if r.is_ccw() != want_ccw {
            r = r.reversed();
        }
        rings.push(r);
    }
    let reg = Region::from_rings(rings);
    reg.validate()?;
    Ok(reg)
}

/// Arrotonda tutti gli spigoli di `reg` con raggio `r` e `segments` segmenti per arco (`fillet2d`).
pub fn fillet_region(reg: &Region, r: f64, segments: usize) -> Result<Region, Shape2Error> {
    if !r.is_finite() || r <= 0.0 {
        return Err(Shape2Error::NonFinite);
    }
    let segs = segments.clamp(2, 64);
    let mut out_rings = Vec::with_capacity(reg.rings().len());

    for ring in reg.rings() {
        let want_ccw = ring.is_ccw();
        let pts = ring_to_mm(ring);
        let n = pts.len();
        if n < 3 {
            continue;
        }
        let mut new_pts = Vec::with_capacity(n * (segs + 1));
        for i in 0..n {
            let a = pts[(i + n - 1) % n];
            let b = pts[i];
            let c = pts[(i + 1) % n];
            let l1 = len2(sub2(a, b));
            let l2 = len2(sub2(c, b));
            let (Some(u1), Some(u2)) = (unit2(sub2(a, b)), unit2(sub2(c, b))) else {
                new_pts.push(b);
                continue;
            };
            if cross2(u1, u2).abs() < 1e-6 {
                new_pts.push(b);
                continue;
            }
            let cos_a = dot2(u1, u2).clamp(-1.0 + 1e-9, 1.0 - 1e-9);
            let half = cos_a.acos() * 0.5;
            let tan_h = half.tan();
            let sin_h = half.sin();
            if tan_h.abs() < 1e-9 || sin_h.abs() < 1e-9 {
                new_pts.push(b);
                continue;
            }
            let max_t = 0.45 * l1.min(l2);
            let t = (r / tan_h).min(max_t);
            let r_eff = t * tan_h;
            let p1 = add2(b, mul2(u1, t));
            let p2 = add2(b, mul2(u2, t));
            let Some(bis) = unit2(add2(u1, u2)) else {
                new_pts.push(b);
                continue;
            };
            let center = add2(b, mul2(bis, r_eff / sin_h));
            let a1 = (p1[1] - center[1]).atan2(p1[0] - center[0]);
            let a2 = (p2[1] - center[1]).atan2(p2[0] - center[0]);
            let mut da = a2 - a1;
            while da > PI {
                da -= 2.0 * PI;
            }
            while da < -PI {
                da += 2.0 * PI;
            }
            for s in 0..=segs {
                let th = a1 + da * (s as f64) / (segs as f64);
                new_pts.push([center[0] + r_eff * th.cos(), center[1] + r_eff * th.sin()]);
            }
        }
        out_rings.push((new_pts, want_ccw));
    }
    rebuild_region(out_rings)
}

/// Smussa tutti gli spigoli di `reg` con distanza `c` (`chamfer2d`).
pub fn chamfer_region(reg: &Region, c: f64) -> Result<Region, Shape2Error> {
    if !c.is_finite() || c <= 0.0 {
        return Err(Shape2Error::NonFinite);
    }
    let mut out_rings = Vec::with_capacity(reg.rings().len());
    for ring in reg.rings() {
        let want_ccw = ring.is_ccw();
        let pts = ring_to_mm(ring);
        let n = pts.len();
        if n < 3 {
            continue;
        }
        let mut new_pts = Vec::with_capacity(n * 2);
        for i in 0..n {
            let a = pts[(i + n - 1) % n];
            let b = pts[i];
            let c_pt = pts[(i + 1) % n];
            let l1 = len2(sub2(a, b));
            let l2 = len2(sub2(c_pt, b));
            let (Some(u1), Some(u2)) = (unit2(sub2(a, b)), unit2(sub2(c_pt, b))) else {
                new_pts.push(b);
                continue;
            };
            if cross2(u1, u2).abs() < 1e-6 {
                new_pts.push(b);
                continue;
            }
            let d = c.min(0.45 * l1.min(l2));
            new_pts.push(add2(b, mul2(u1, d)));
            new_pts.push(add2(b, mul2(u2, d)));
        }
        out_rings.push((new_pts, want_ccw));
    }
    rebuild_region(out_rings)
}

fn convex_hull_2d(mut pts: Vec<P2>) -> Vec<P2> {
    pts.sort_by(|a, b| {
        a[0].partial_cmp(&b[0])
            .unwrap()
            .then_with(|| a[1].partial_cmp(&b[1]).unwrap())
    });
    let mut lower: Vec<P2> = Vec::new();
    for &p in &pts {
        while lower.len() >= 2
            && cross2(
                sub2(lower[lower.len() - 1], lower[lower.len() - 2]),
                sub2(p, lower[lower.len() - 2]),
            ) <= 1e-9
        {
            lower.pop();
        }
        lower.push(p);
    }
    let mut upper: Vec<P2> = Vec::new();
    for &p in pts.iter().rev() {
        while upper.len() >= 2
            && cross2(
                sub2(upper[upper.len() - 1], upper[upper.len() - 2]),
                sub2(p, upper[upper.len() - 2]),
            ) <= 1e-9
        {
            upper.pop();
        }
        upper.push(p);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

fn union_balanced(mut regs: Vec<Region>) -> Result<Region, Shape2Error> {
    if regs.is_empty() {
        return Ok(Region::empty());
    }
    while regs.len() > 1 {
        let mut next = Vec::with_capacity(regs.len().div_ceil(2));
        for ch in regs.chunks(2) {
            if ch.len() == 2 {
                next.push(boolean(BoolOp::Union, &ch[0], &ch[1])?);
            } else {
                next.push(ch[0].clone());
            }
        }
        regs = next;
    }
    Ok(regs.into_iter().next().unwrap())
}

/// Somma di Minkowski 2D tra due `Region` (supporta forme convesse, concave e fori).
pub fn minkowski_regions(a: &Region, b: &Region) -> Result<Region, Shape2Error> {
    if a.is_empty() || b.is_empty() {
        return Ok(Region::empty());
    }
    let ta = triangulate(a).map_err(|_| Shape2Error::SelfIntersecting)?;
    let tb = triangulate(b).map_err(|_| Shape2Error::SelfIntersecting)?;
    let mut parts = Vec::with_capacity(ta.len() * tb.len());
    let ipt_mm = |p: IPoint| [p[0] as f64 / GRID, p[1] as f64 / GRID];

    for t1 in &ta {
        let p1 = [ipt_mm(t1[0]), ipt_mm(t1[1]), ipt_mm(t1[2])];
        for t2 in &tb {
            let p2 = [ipt_mm(t2[0]), ipt_mm(t2[1]), ipt_mm(t2[2])];
            let mut sum = Vec::with_capacity(9);
            for a_pt in &p1 {
                for b_pt in &p2 {
                    sum.push(add2(*a_pt, *b_pt));
                }
            }
            let hull = convex_hull_2d(sum);
            if hull.len() >= 3 {
                if let Ok(r) = Region::polygon(&hull, &[]) {
                    if !r.is_empty() {
                        parts.push(r);
                    }
                }
            }
        }
    }
    union_balanced(parts)
}

/// Inviluppo convesso dei vertici di tutti gli anelli delle regioni.
pub fn hull_regions(regs: &[Region]) -> Result<Region, Shape2Error> {
    let mut pts: Vec<P2> = Vec::new();
    for r in regs {
        for ring in r.rings() {
            for p in ring.points() {
                pts.push([p[0] as f64 / GRID, p[1] as f64 / GRID]);
            }
        }
    }
    if pts.len() < 3 {
        return Ok(Region::empty());
    }
    let hull = convex_hull_2d(pts);
    if hull.len() < 3 {
        return Ok(Region::empty());
    }
    Region::polygon(&hull, &[])
}

/// Divide una regione nelle sue componenti: ogni anello esterno (CCW) con i fori (CW) che contiene.
/// Serve per profili le cui componenti si toccano in un punto e che `validate` rifiuta nel complesso.
pub fn split_components(region: &Region) -> Vec<Region> {
    let outers: Vec<&Ring> = region.rings().iter().filter(|r| r.is_ccw()).collect();
    let holes: Vec<&Ring> = region.rings().iter().filter(|r| !r.is_ccw()).collect();
    let mut groups: Vec<Vec<Ring>> = outers.iter().map(|o| vec![(*o).clone()]).collect();
    for h in holes {
        let Some(&pt) = h.points().first() else {
            continue;
        };
        let p = [pt[0] as f64 / GRID, pt[1] as f64 / GRID];
        for (i, o) in outers.iter().enumerate() {
            if Region::from_rings(vec![(*o).clone()]).contains_mm(p) {
                groups[i].push(h.clone());
                break;
            }
        }
    }
    groups.into_iter().map(Region::from_rings).collect()
}

fn clip_poly_halfplane(poly: &[P2], m: P2, n: P2, offset: f64) -> Vec<P2> {
    // Mantiene dot(x - m, n) <= offset
    if poly.is_empty() {
        return Vec::new();
    }
    let eval = |p: P2| dot2(sub2(p, m), n) - offset;
    let mut out = Vec::with_capacity(poly.len());
    for i in 0..poly.len() {
        let a = poly[i];
        let b = poly[(i + 1) % poly.len()];
        let da = eval(a);
        let db = eval(b);
        let ina = da <= 0.0;
        let inb = db <= 0.0;
        if ina && inb {
            out.push(b);
        } else if ina && !inb {
            let t = da / (da - db);
            out.push(add2(a, mul2(sub2(b, a), t)));
        } else if !ina && inb {
            let t = da / (da - db);
            out.push(add2(a, mul2(sub2(b, a), t)));
            out.push(b);
        }
    }
    out
}

/// Tassellazione Voronoi 2D ritagliata su `bounds`.
/// Se `cells_only` è `false`, restituisce la rete di pareti di spessore `wall` (`bounds - cells`).
pub fn voronoi_region(
    sites: &[P2],
    bounds: &Region,
    wall: f64,
    cells_only: bool,
) -> Result<Region, Shape2Error> {
    let Some((bmin, bmax)) = bounds.bbox_mm() else {
        return Ok(Region::empty());
    };
    if sites.is_empty() || !wall.is_finite() || wall < 0.0 {
        return Err(Shape2Error::NonFinite);
    }
    let pad = 2.0;
    let base_rect = vec![
        [bmin[0] - pad, bmin[1] - pad],
        [bmax[0] + pad, bmin[1] - pad],
        [bmax[0] + pad, bmax[1] + pad],
        [bmin[0] - pad, bmax[1] + pad],
    ];
    let half_w = 0.5 * wall;
    let mut cell_regs = Vec::with_capacity(sites.len());

    for (i, &pi) in sites.iter().enumerate() {
        let mut poly = base_rect.clone();
        for (j, &pj) in sites.iter().enumerate() {
            if i == j {
                continue;
            }
            let Some(n) = unit2(sub2(pj, pi)) else {
                continue;
            };
            let mid = mul2(add2(pi, pj), 0.5);
            poly = clip_poly_halfplane(&poly, mid, n, -half_w);
            if poly.len() < 3 {
                break;
            }
        }
        let clean = dedupe_ring_mm(&poly);
        if clean.len() >= 3 {
            if let Ok(r) = Region::polygon(&clean, &[]) {
                if !r.is_empty() {
                    cell_regs.push(r);
                }
            }
        }
    }

    let cells = union_balanced(cell_regs)?;
    if cells_only {
        boolean(BoolOp::Intersection, bounds, &cells)
    } else {
        boolean(BoolOp::Difference, bounds, &cells)
    }
}

/// Tratteggio lineare o incrociato (`hatch`) ritagliato dentro `shape`.
pub fn hatch_region(
    shape: &Region,
    spacing: f64,
    angle_rad: f64,
    width: f64,
    cross: bool,
) -> Result<Region, Shape2Error> {
    let Some((bmin, bmax)) = shape.bbox_mm() else {
        return Ok(Region::empty());
    };
    if !spacing.is_finite() || spacing <= 0.0 || !width.is_finite() || width <= 0.0 {
        return Err(Shape2Error::NonFinite);
    }
    let center = [0.5 * (bmin[0] + bmax[0]), 0.5 * (bmin[1] + bmax[1])];
    let dx = bmax[0] - bmin[0];
    let dy = bmax[1] - bmin[1];
    let half_len = 0.5 * (dx * dx + dy * dy).sqrt() + spacing + width;
    let half_w = 0.5 * width;
    let kmax = (half_len / spacing).ceil() as i32;

    let mut strips = Vec::new();
    let angles = if cross {
        vec![angle_rad, angle_rad + PI * 0.5]
    } else {
        vec![angle_rad]
    };
    for ang in angles {
        let u = [ang.cos(), ang.sin()];
        let n = [-ang.sin(), ang.cos()];
        for k in -kmax..=kmax {
            let c = add2(center, mul2(n, k as f64 * spacing));
            let pts = [
                add2(sub2(c, mul2(u, half_len)), mul2(n, -half_w)),
                add2(add2(c, mul2(u, half_len)), mul2(n, -half_w)),
                add2(add2(c, mul2(u, half_len)), mul2(n, half_w)),
                add2(sub2(c, mul2(u, half_len)), mul2(n, half_w)),
            ];
            if let Ok(r) = Region::polygon(&pts, &[]) {
                strips.push(r);
            }
        }
    }
    let grid = union_balanced(strips)?;
    boolean(BoolOp::Intersection, shape, &grid)
}
