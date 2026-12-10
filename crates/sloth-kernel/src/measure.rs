// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Misure e interrogazioni geometriche su [`Mesh`] (M-25, gruppo E): baricentro, componenti
//! connesse, appartenenza di un punto e distanza minima tra mesh. Tutto deterministico.

use crate::mesh::{Mesh, Vec3};
use std::collections::BTreeMap;

type P3 = [f64; 3];

const LEAF: usize = 4;
const EDGES: [(usize, usize); 3] = [(0, 1), (1, 2), (2, 0)];

fn p3(v: Vec3) -> P3 {
    [v.x, v.y, v.z]
}
fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: P3, b: P3) -> P3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn mul(a: P3, s: f64) -> P3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: P3, b: P3) -> P3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn min3(a: P3, b: P3) -> P3 {
    [a[0].min(b[0]), a[1].min(b[1]), a[2].min(b[2])]
}
fn max3(a: P3, b: P3) -> P3 {
    [a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2])]
}

/// Baricentro volumetrico (tetraedri con segno rispetto all'origine). Per volume nullo
/// ripiega sul centro dell'AABB.
pub fn center_of_mass(mesh: &Mesh) -> Vec3 {
    let mut vol6 = 0.0;
    let mut acc: P3 = [0.0; 3];
    for &[i, j, k] in &mesh.triangles {
        let a = p3(mesh.vertices[i as usize]);
        let b = p3(mesh.vertices[j as usize]);
        let c = p3(mesh.vertices[k as usize]);
        let v = dot(a, cross(b, c));
        vol6 += v;
        acc = add(acc, mul(add(add(a, b), c), 0.25 * v));
    }
    if vol6.abs() < 1e-12 {
        let bb = mesh.aabb();
        return Vec3::new(
            (bb.min.x + bb.max.x) * 0.5,
            (bb.min.y + bb.max.y) * 0.5,
            (bb.min.z + bb.max.z) * 0.5,
        );
    }
    Vec3::new(acc[0] / vol6, acc[1] / vol6, acc[2] / vol6)
}

fn find(parent: &mut [usize], mut x: usize) -> usize {
    while parent[x] != x {
        parent[x] = parent[parent[x]];
        x = parent[x];
    }
    x
}

/// Componenti connesse dei triangoli (adiacenza per vertice, vertici saldati a 1e-6 mm).
pub fn component_count(mesh: &Mesh) -> usize {
    let mut ids: BTreeMap<(i64, i64, i64), usize> = BTreeMap::new();
    let mut vmap = Vec::with_capacity(mesh.vertices.len());
    for v in &mesh.vertices {
        let key = (
            (v.x * 1e6).round() as i64,
            (v.y * 1e6).round() as i64,
            (v.z * 1e6).round() as i64,
        );
        let next = ids.len();
        vmap.push(*ids.entry(key).or_insert(next));
    }
    let n = ids.len();
    let mut parent: Vec<usize> = (0..n).collect();
    let mut used = vec![false; n];
    for &[i, j, k] in &mesh.triangles {
        let (a, b, c) = (vmap[i as usize], vmap[j as usize], vmap[k as usize]);
        used[a] = true;
        used[b] = true;
        used[c] = true;
        for (x, y) in [(a, b), (b, c)] {
            let (rx, ry) = (find(&mut parent, x), find(&mut parent, y));
            if rx != ry {
                parent[rx.max(ry)] = rx.min(ry);
            }
        }
    }
    (0..n)
        .filter(|&x| used[x] && find(&mut parent, x) == x)
        .count()
}

/// Punto interno a una mesh chiusa: ray casting con direzione irrazionale (evita spigoli).
pub fn contains_point(mesh: &Mesh, o: [f64; 3]) -> bool {
    let d: P3 = [0.813_247_1, 0.442_093_7, 0.378_615_3];
    let mut hits = 0usize;
    for &[i, j, k] in &mesh.triangles {
        let a = p3(mesh.vertices[i as usize]);
        let b = p3(mesh.vertices[j as usize]);
        let c = p3(mesh.vertices[k as usize]);
        let e1 = sub(b, a);
        let e2 = sub(c, a);
        let h = cross(d, e2);
        let det = dot(e1, h);
        if det.abs() < 1e-14 {
            continue;
        }
        let f = 1.0 / det;
        let s = sub(o, a);
        let u = f * dot(s, h);
        if !(0.0..=1.0).contains(&u) {
            continue;
        }
        let q = cross(s, e1);
        let v = f * dot(d, q);
        if v < 0.0 || u + v > 1.0 {
            continue;
        }
        if f * dot(e2, q) > 1e-9 {
            hits += 1;
        }
    }
    hits % 2 == 1
}

// ---------------------------------------------------------------- distanza minima

fn closest_pt_tri(p: P3, a: P3, b: P3, c: P3) -> P3 {
    let ab = sub(b, a);
    let ac = sub(c, a);
    let ap = sub(p, a);
    let d1 = dot(ab, ap);
    let d2 = dot(ac, ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = sub(p, b);
    let d3 = dot(ab, bp);
    let d4 = dot(ac, bp);
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return add(a, mul(ab, d1 / (d1 - d3)));
    }
    let cp = sub(p, c);
    let d5 = dot(ab, cp);
    let d6 = dot(ac, cp);
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return add(a, mul(ac, d2 / (d2 - d6)));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return add(b, mul(sub(c, b), w));
    }
    let denom = 1.0 / (va + vb + vc);
    add(a, add(mul(ab, vb * denom), mul(ac, vc * denom)))
}

fn seg_seg_dist2(p1: P3, q1: P3, p2: P3, q2: P3) -> f64 {
    let d1 = sub(q1, p1);
    let d2 = sub(q2, p2);
    let r = sub(p1, p2);
    let a = dot(d1, d1);
    let e = dot(d2, d2);
    let f = dot(d2, r);
    let eps = 1e-18;
    if a <= eps && e <= eps {
        return dot(r, r);
    }
    let (s, t) = if a <= eps {
        (0.0, (f / e).clamp(0.0, 1.0))
    } else {
        let c = dot(d1, r);
        if e <= eps {
            ((-c / a).clamp(0.0, 1.0), 0.0)
        } else {
            let b = dot(d1, d2);
            let denom = a * e - b * b;
            let mut s0 = if denom > eps {
                ((b * f - c * e) / denom).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let mut t0 = (b * s0 + f) / e;
            if t0 < 0.0 {
                t0 = 0.0;
                s0 = (-c / a).clamp(0.0, 1.0);
            } else if t0 > 1.0 {
                t0 = 1.0;
                s0 = ((b - c) / a).clamp(0.0, 1.0);
            }
            (s0, t0)
        }
    };
    let c1 = add(p1, mul(d1, s));
    let c2 = add(p2, mul(d2, t));
    let d = sub(c1, c2);
    dot(d, d)
}

/// Distanza² minima tra due triangoli che non si attraversano (vertice-triangolo e
/// spigolo-spigolo).
fn tri_tri_dist2(t: &[P3; 3], u: &[P3; 3]) -> f64 {
    let mut best = f64::INFINITY;
    for &p in t {
        let d = sub(p, closest_pt_tri(p, u[0], u[1], u[2]));
        best = best.min(dot(d, d));
    }
    for &p in u {
        let d = sub(p, closest_pt_tri(p, t[0], t[1], t[2]));
        best = best.min(dot(d, d));
    }
    for &(a0, a1) in &EDGES {
        for &(b0, b1) in &EDGES {
            best = best.min(seg_seg_dist2(t[a0], t[a1], u[b0], u[b1]));
        }
    }
    best
}

struct BNode {
    min: P3,
    max: P3,
    left: usize,
    right: usize,
    start: usize,
    end: usize,
}

struct TriBvh {
    tris: Vec<[P3; 3]>,
    order: Vec<usize>,
    nodes: Vec<BNode>,
}

fn build(
    tris: &[[P3; 3]],
    order: &mut [usize],
    nodes: &mut Vec<BNode>,
    start: usize,
    end: usize,
) -> usize {
    let mut mn = [f64::INFINITY; 3];
    let mut mx = [f64::NEG_INFINITY; 3];
    for &t in &order[start..end] {
        for v in tris[t] {
            mn = min3(mn, v);
            mx = max3(mx, v);
        }
    }
    let idx = nodes.len();
    nodes.push(BNode {
        min: mn,
        max: mx,
        left: usize::MAX,
        right: usize::MAX,
        start,
        end,
    });
    if end - start <= LEAF {
        return idx;
    }
    let ext = sub(mx, mn);
    let ax = if ext[0] >= ext[1] && ext[0] >= ext[2] {
        0
    } else if ext[1] >= ext[2] {
        1
    } else {
        2
    };
    let key = |t: usize| tris[t][0][ax] + tris[t][1][ax] + tris[t][2][ax];
    order[start..end].sort_by(|&i, &j| key(i).total_cmp(&key(j)).then(i.cmp(&j)));
    let mid = (start + end) / 2;
    let l = build(tris, order, nodes, start, mid);
    let r = build(tris, order, nodes, mid, end);
    nodes[idx].left = l;
    nodes[idx].right = r;
    idx
}

impl TriBvh {
    fn new(mesh: &Mesh) -> Self {
        let tris: Vec<[P3; 3]> = mesh
            .triangles
            .iter()
            .map(|&[i, j, k]| {
                [
                    p3(mesh.vertices[i as usize]),
                    p3(mesh.vertices[j as usize]),
                    p3(mesh.vertices[k as usize]),
                ]
            })
            .filter(|t| {
                let n = cross(sub(t[1], t[0]), sub(t[2], t[0]));
                dot(n, n) > 1e-20
            })
            .collect();
        let mut order: Vec<usize> = (0..tris.len()).collect();
        let mut nodes = Vec::new();
        if !tris.is_empty() {
            let n = order.len();
            build(&tris, &mut order, &mut nodes, 0, n);
        }
        Self { tris, order, nodes }
    }
}

fn box_dist2(a: &BNode, b: &BNode) -> f64 {
    let dx = (a.min[0] - b.max[0]).max(b.min[0] - a.max[0]).max(0.0);
    let dy = (a.min[1] - b.max[1]).max(b.min[1] - a.max[1]).max(0.0);
    let dz = (a.min[2] - b.max[2]).max(b.min[2] - a.max[2]).max(0.0);
    dx * dx + dy * dy + dz * dz
}

fn diag2(n: &BNode) -> f64 {
    let e = sub(n.max, n.min);
    dot(e, e)
}

fn dual(a: &TriBvh, b: &TriBvh, ia: usize, ib: usize, best: &mut f64) {
    let na = &a.nodes[ia];
    let nb = &b.nodes[ib];
    if box_dist2(na, nb) >= *best {
        return;
    }
    let a_leaf = na.left == usize::MAX;
    let b_leaf = nb.left == usize::MAX;
    if a_leaf && b_leaf {
        for &ta in &a.order[na.start..na.end] {
            for &tb in &b.order[nb.start..nb.end] {
                let d = tri_tri_dist2(&a.tris[ta], &b.tris[tb]);
                if d < *best {
                    *best = d;
                }
            }
        }
        return;
    }
    if *best <= 0.0 {
        return;
    }
    if !a_leaf && (b_leaf || diag2(na) >= diag2(nb)) {
        let (l, r) = (na.left, na.right);
        if box_dist2(&a.nodes[l], nb) <= box_dist2(&a.nodes[r], nb) {
            dual(a, b, l, ib, best);
            dual(a, b, r, ib, best);
        } else {
            dual(a, b, r, ib, best);
            dual(a, b, l, ib, best);
        }
    } else {
        let (l, r) = (nb.left, nb.right);
        if box_dist2(na, &b.nodes[l]) <= box_dist2(na, &b.nodes[r]) {
            dual(a, b, ia, l, best);
            dual(a, b, ia, r, best);
        } else {
            dual(a, b, ia, r, best);
            dual(a, b, ia, l, best);
        }
    }
}

/// Distanza minima tra le superfici di due mesh (branch-and-bound su due BVH).
/// `f64::INFINITY` se una delle due è vuota. Non rileva la sola compenetrazione senza
/// vertici vicini: il chiamante controlla prima `overlap_volume`.
pub fn min_distance(a: &Mesh, b: &Mesh) -> f64 {
    let (ba, bb) = (TriBvh::new(a), TriBvh::new(b));
    if ba.nodes.is_empty() || bb.nodes.is_empty() {
        return f64::INFINITY;
    }
    let mut best = f64::INFINITY;
    dual(&ba, &bb, 0, 0, &mut best);
    best.sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube(o: [f64; 3], s: f64) -> Mesh {
        let v: Vec<Vec3> = (0..8)
            .map(|i| {
                Vec3::new(
                    o[0] + s * f64::from(i & 1),
                    o[1] + s * f64::from((i >> 1) & 1),
                    o[2] + s * f64::from((i >> 2) & 1),
                )
            })
            .collect();
        let t = vec![
            [0, 2, 3],
            [0, 3, 1],
            [4, 5, 7],
            [4, 7, 6],
            [0, 1, 5],
            [0, 5, 4],
            [2, 7, 3],
            [2, 6, 7],
            [0, 4, 6],
            [0, 6, 2],
            [1, 3, 7],
            [1, 7, 5],
        ];
        Mesh::new(v, t)
    }

    #[test]
    fn cube_measures() {
        let m = cube([0.0; 3], 2.0);
        assert!((m.volume_mm3() - 8.0).abs() < 1e-9);
        let c = center_of_mass(&m);
        assert!((c.x - 1.0).abs() < 1e-9 && (c.y - 1.0).abs() < 1e-9 && (c.z - 1.0).abs() < 1e-9);
        assert_eq!(component_count(&m), 1);
        assert!(contains_point(&m, [1.0, 1.0, 1.0]));
        assert!(!contains_point(&m, [3.0, 1.0, 1.0]));
        assert!(!contains_point(&m, [1.0, 1.0, -0.5]));
    }

    #[test]
    fn two_cubes_components_and_distance() {
        let a = cube([0.0; 3], 1.0);
        let b = cube([4.0, 0.0, 0.0], 1.0);
        let mut both = a.clone();
        both.append(&b);
        assert_eq!(component_count(&both), 2);
        assert!((min_distance(&a, &b) - 3.0).abs() < 1e-9);
        let diag = cube([2.0, 2.0, 2.0], 1.0);
        assert!((min_distance(&a, &diag) - 3.0_f64.sqrt()).abs() < 1e-9);
    }
}
