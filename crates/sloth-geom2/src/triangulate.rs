// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Triangolazione esatta di una `Region` (ear clipping con ponti per i fori).
//! Aritmetica intera (i128), ordine deterministico, auto-verifica del risultato.

use crate::{IPoint, Region};
use std::collections::{HashMap, HashSet};

pub type Tri = [IPoint; 3];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriangulateError {
    /// Un foro non è contenuto in nessun anello esterno.
    OrphanHole,
    /// Nessun ponte visibile tra un foro e il poligono.
    NoBridge,
    /// Nessun triangolo ritagliabile (input degenere o non valido).
    NoEar,
    /// Il risultato non ha superato l'auto-verifica.
    Verification,
}

impl std::fmt::Display for TriangulateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            TriangulateError::OrphanHole => "hole outside every outer ring",
            TriangulateError::NoBridge => "no visible bridge for a hole",
            TriangulateError::NoEar => "polygon cannot be triangulated",
            TriangulateError::Verification => "triangulation failed self-verification",
        })
    }
}

impl std::error::Error for TriangulateError {}

fn cross(o: IPoint, a: IPoint, b: IPoint) -> i128 {
    i128::from(a[0] - o[0]) * i128::from(b[1] - o[1])
        - i128::from(a[1] - o[1]) * i128::from(b[0] - o[0])
}

fn in_box(a: IPoint, b: IPoint, p: IPoint) -> bool {
    p[0] >= a[0].min(b[0])
        && p[0] <= a[0].max(b[0])
        && p[1] >= a[1].min(b[1])
        && p[1] <= a[1].max(b[1])
}

/// Intersezione tra segmenti, contatti inclusi.
fn seg_touch(a: IPoint, b: IPoint, c: IPoint, d: IPoint) -> bool {
    let d1 = cross(a, b, c);
    let d2 = cross(a, b, d);
    let d3 = cross(c, d, a);
    let d4 = cross(c, d, b);
    if ((d1 > 0 && d2 < 0) || (d1 < 0 && d2 > 0)) && ((d3 > 0 && d4 < 0) || (d3 < 0 && d4 > 0)) {
        return true;
    }
    (d1 == 0 && in_box(a, b, c))
        || (d2 == 0 && in_box(a, b, d))
        || (d3 == 0 && in_box(c, d, a))
        || (d4 == 0 && in_box(c, d, b))
}

/// Punto strettamente interno (si assume non sul bordo: gli anelli validi non si toccano).
fn point_in_ring(p: IPoint, pts: &[IPoint]) -> bool {
    let mut inside = false;
    let n = pts.len();
    let mut j = n - 1;
    for i in 0..n {
        let (a, b) = (pts[j], pts[i]);
        if (a[1] > p[1]) != (b[1] > p[1]) {
            let c = cross(a, b, p);
            if (b[1] > a[1] && c > 0) || (b[1] < a[1] && c < 0) {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}

fn rightmost(h: &[IPoint]) -> usize {
    let mut best = 0;
    for (i, p) in h.iter().enumerate() {
        let b = h[best];
        if p[0] > b[0] || (p[0] == b[0] && p[1] < b[1]) {
            best = i;
        }
    }
    best
}

fn merge_holes(outer: &[IPoint], holes: &[&[IPoint]]) -> Result<Vec<IPoint>, TriangulateError> {
    let mut order: Vec<usize> = (0..holes.len()).collect();
    order.sort_by_key(|&k| {
        let m = holes[k][rightmost(holes[k])];
        (std::cmp::Reverse(m[0]), m[1], k)
    });
    let mut poly = outer.to_vec();
    for (pos, &k) in order.iter().enumerate() {
        let h = holes[k];
        let mi = rightmost(h);
        let m = h[mi];
        let pending: Vec<&[IPoint]> = order[pos..].iter().map(|&j| holes[j]).collect();
        let mut cands: Vec<usize> = (0..poly.len()).collect();
        cands.sort_by_key(|&i| {
            let dx = i128::from(poly[i][0] - m[0]);
            let dy = i128::from(poly[i][1] - m[1]);
            (dx * dx + dy * dy, i)
        });
        let mut chosen = None;
        'cand: for &vi in &cands {
            let v = poly[vi];
            if v == m {
                continue;
            }
            let blocked = |a: IPoint, b: IPoint| -> bool {
                if a == m || b == m || a == v || b == v {
                    return false;
                }
                seg_touch(m, v, a, b)
            };
            let n = poly.len();
            for i in 0..n {
                if blocked(poly[i], poly[(i + 1) % n]) {
                    continue 'cand;
                }
            }
            for ph in &pending {
                let l = ph.len();
                for i in 0..l {
                    if blocked(ph[i], ph[(i + 1) % l]) {
                        continue 'cand;
                    }
                }
            }
            chosen = Some(vi);
            break;
        }
        let vi = chosen.ok_or(TriangulateError::NoBridge)?;
        let mut next = Vec::with_capacity(poly.len() + h.len() + 2);
        next.extend_from_slice(&poly[..=vi]);
        for t in 0..h.len() {
            next.push(h[(mi + t) % h.len()]);
        }
        next.push(m);
        next.extend_from_slice(&poly[vi..]);
        poly = next;
    }
    Ok(poly)
}

fn is_ear(poly: &[IPoint], next: &[usize], p: usize, i: usize, q: usize) -> bool {
    let (a, b, c) = (poly[p], poly[i], poly[q]);
    if cross(a, b, c) <= 0 {
        return false;
    }
    let mut r = next[q];
    while r != p {
        let pt = poly[r];
        if pt != a
            && pt != b
            && pt != c
            && cross(a, b, pt) >= 0
            && cross(b, c, pt) >= 0
            && cross(c, a, pt) >= 0
        {
            return false;
        }
        r = next[r];
    }
    true
}

fn ear_clip(poly: &[IPoint]) -> Result<Vec<Tri>, TriangulateError> {
    let n = poly.len();
    if n < 3 {
        return Err(TriangulateError::NoEar);
    }
    let mut prev: Vec<usize> = (0..n).map(|i| (i + n - 1) % n).collect();
    let mut next: Vec<usize> = (0..n).map(|i| (i + 1) % n).collect();
    let mut remaining = n;
    let mut cur = 0;
    let mut tris = Vec::with_capacity(n - 2);
    while remaining > 3 {
        let mut found = false;
        let mut i = cur;
        let attempts = remaining;
        for _ in 0..attempts {
            let (p, q) = (prev[i], next[i]);
            if is_ear(poly, &next, p, i, q) {
                tris.push([poly[p], poly[i], poly[q]]);
                next[p] = q;
                prev[q] = p;
                remaining -= 1;
                cur = q;
                found = true;
                break;
            }
            i = next[i];
        }
        if !found {
            return Err(TriangulateError::NoEar);
        }
    }
    let (a, b, c) = (cur, next[cur], next[next[cur]]);
    if cross(poly[a], poly[b], poly[c]) <= 0 {
        return Err(TriangulateError::NoEar);
    }
    tris.push([poly[a], poly[b], poly[c]]);
    Ok(tris)
}

fn verify(region: &Region, tris: &[Tri]) -> bool {
    let area: i128 = tris.iter().map(|t| cross(t[0], t[1], t[2])).sum();
    if area != region.area2() || tris.iter().any(|t| cross(t[0], t[1], t[2]) <= 0) {
        return false;
    }
    let mut open: HashMap<(IPoint, IPoint), i32> = HashMap::new();
    for t in tris {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            if let Some(c) = open.get_mut(&(b, a)) {
                if *c > 0 {
                    *c -= 1;
                    if *c == 0 {
                        open.remove(&(b, a));
                    }
                    continue;
                }
            }
            *open.entry((a, b)).or_insert(0) += 1;
        }
    }
    let mut boundary: HashSet<(IPoint, IPoint)> = HashSet::new();
    for ring in region.rings() {
        let p = ring.points();
        for i in 0..p.len() {
            boundary.insert((p[i], p[(i + 1) % p.len()]));
        }
    }
    open.len() == boundary.len() && open.iter().all(|(e, &c)| c == 1 && boundary.contains(e))
}

/// Triangola la regione. Triangoli antiorari; ogni vertice di anello è usato.
pub fn triangulate(region: &Region) -> Result<Vec<Tri>, TriangulateError> {
    let rings = region.rings();
    let outers: Vec<usize> = (0..rings.len()).filter(|&i| rings[i].is_ccw()).collect();
    let mut owned: Vec<Vec<usize>> = vec![Vec::new(); outers.len()];
    for (hi, ring) in rings.iter().enumerate() {
        if ring.is_ccw() {
            continue;
        }
        let probe = ring.points()[0];
        let mut best: Option<(usize, i128)> = None;
        for (oi, &ri) in outers.iter().enumerate() {
            if point_in_ring(probe, rings[ri].points()) {
                let a = rings[ri].signed_area2();
                if best.is_none_or(|(_, ba)| a < ba) {
                    best = Some((oi, a));
                }
            }
        }
        let (oi, _) = best.ok_or(TriangulateError::OrphanHole)?;
        owned[oi].push(hi);
    }
    let mut tris = Vec::new();
    for (oi, &ri) in outers.iter().enumerate() {
        let holes: Vec<&[IPoint]> = owned[oi].iter().map(|&h| rings[h].points()).collect();
        let poly = merge_holes(rings[ri].points(), &holes)?;
        tris.extend(ear_clip(&poly)?);
    }
    if !verify(region, &tris) {
        return Err(TriangulateError::Verification);
    }
    Ok(tris)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boolean::{BoolOp, boolean};

    fn sq(x: f64, y: f64, s: f64) -> Vec<[f64; 2]> {
        vec![[x, y], [x + s, y], [x + s, y + s], [x, y + s]]
    }

    /// Triangoli attesi per componente: V + 2H - 2C.
    fn check(r: &Region, comps: usize) {
        let t = triangulate(r).expect("triangulation");
        let verts: usize = r.rings().iter().map(|g| g.points().len()).sum();
        let holes = r.rings().iter().filter(|g| !g.is_ccw()).count();
        assert_eq!(t.len(), verts + 2 * holes - 2 * comps);
    }

    #[test]
    fn square_l_and_concave() {
        check(&Region::polygon(&sq(0.0, 0.0, 10.0), &[]).unwrap(), 1);
        let l = [
            [0.0, 0.0],
            [10.0, 0.0],
            [10.0, 4.0],
            [4.0, 4.0],
            [4.0, 10.0],
            [0.0, 10.0],
        ];
        check(&Region::polygon(&l, &[]).unwrap(), 1);
        let c = [
            [0.0, 0.0],
            [10.0, 0.0],
            [10.0, 10.0],
            [5.0, 3.0],
            [0.0, 10.0],
        ];
        check(&Region::polygon(&c, &[]).unwrap(), 1);
    }

    #[test]
    fn collinear_vertices_are_all_used() {
        let p = [
            [0.0, 0.0],
            [5.0, 0.0],
            [10.0, 0.0],
            [10.0, 5.0],
            [10.0, 10.0],
            [5.0, 10.0],
            [0.0, 10.0],
            [0.0, 5.0],
        ];
        check(&Region::polygon(&p, &[]).unwrap(), 1);
    }

    #[test]
    fn one_and_two_holes() {
        check(
            &Region::polygon(&sq(0.0, 0.0, 10.0), &[sq(3.0, 3.0, 4.0)]).unwrap(),
            1,
        );
        let two = Region::polygon(
            &sq(0.0, 0.0, 20.0),
            &[sq(2.0, 2.0, 4.0), sq(12.0, 8.0, 5.0)],
        )
        .unwrap();
        check(&two, 1);
    }

    #[test]
    fn island_inside_a_hole() {
        let frame = Region::polygon(&sq(0.0, 0.0, 20.0), &[sq(4.0, 4.0, 12.0)]).unwrap();
        let island = Region::polygon(&sq(8.0, 8.0, 4.0), &[]).unwrap();
        let r = boolean(BoolOp::Union, &frame, &island).unwrap();
        assert_eq!(r.rings().len(), 3);
        check(&r, 2);
    }

    #[test]
    fn empty_region_gives_no_triangles() {
        assert!(triangulate(&Region::empty()).unwrap().is_empty());
    }

    #[test]
    fn result_is_deterministic() {
        let r = Region::polygon(
            &sq(0.0, 0.0, 20.0),
            &[sq(2.0, 2.0, 4.0), sq(12.0, 8.0, 5.0)],
        )
        .unwrap();
        let a = triangulate(&r).unwrap();
        for _ in 0..50 {
            assert_eq!(triangulate(&r).unwrap(), a);
        }
    }
}
