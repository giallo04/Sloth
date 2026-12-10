// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! BVH per parte (§12): partizione mediana sull'asse di estensione maggiore dei centroidi,
//! tie-break per indice di triangolo, attraversamento in ordine fisso (sinistra prima).

use crate::geom::Tri;
use sloth_kernel::Vec3;

const LEAF_SIZE: usize = 4;
const BOX_SLACK: f64 = 1e-9;
const T_MIN: f64 = 1e-9;

#[derive(Debug, Clone, Copy)]
struct Node {
    min: [f64; 3],
    max: [f64; 3],
    left: u32,
    right: u32,
    start: u32,
    /// > 0 solo per le foglie.
    count: u32,
}

pub struct Bvh<'a> {
    tris: &'a [Tri],
    nodes: Vec<Node>,
    order: Vec<u32>,
}

fn comp(v: Vec3, axis: usize) -> f64 {
    match axis {
        0 => v.x,
        1 => v.y,
        _ => v.z,
    }
}

fn build_rec(
    tris: &[Tri],
    order: &mut [u32],
    start: usize,
    end: usize,
    nodes: &mut Vec<Node>,
) -> usize {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    let mut cmin = [f64::INFINITY; 3];
    let mut cmax = [f64::NEG_INFINITY; 3];
    for &i in &order[start..end] {
        let t = &tris[i as usize];
        for p in [t.a, t.b, t.c] {
            for ax in 0..3 {
                min[ax] = min[ax].min(comp(p, ax));
                max[ax] = max[ax].max(comp(p, ax));
            }
        }
        let ce = t.centroid();
        for ax in 0..3 {
            cmin[ax] = cmin[ax].min(comp(ce, ax));
            cmax[ax] = cmax[ax].max(comp(ce, ax));
        }
    }
    for ax in 0..3 {
        min[ax] -= BOX_SLACK;
        max[ax] += BOX_SLACK;
    }
    let idx = nodes.len();
    nodes.push(Node {
        min,
        max,
        left: 0,
        right: 0,
        start: start as u32,
        count: (end - start) as u32,
    });
    if end - start <= LEAF_SIZE {
        return idx;
    }
    let mut axis = 0;
    for ax in 1..3 {
        if cmax[ax] - cmin[ax] > cmax[axis] - cmin[axis] {
            axis = ax;
        }
    }
    order[start..end].sort_by(|&a, &b| {
        comp(tris[a as usize].centroid(), axis)
            .total_cmp(&comp(tris[b as usize].centroid(), axis))
            .then(a.cmp(&b))
    });
    let mid = (start + end) / 2;
    let l = build_rec(tris, order, start, mid, nodes);
    let r = build_rec(tris, order, mid, end, nodes);
    nodes[idx].left = l as u32;
    nodes[idx].right = r as u32;
    nodes[idx].count = 0;
    idx
}

fn ray_box(o: Vec3, d: Vec3, min: &[f64; 3], max: &[f64; 3], t_max: f64) -> bool {
    let oo = [o.x, o.y, o.z];
    let dd = [d.x, d.y, d.z];
    let (mut t0, mut t1) = (0.0f64, t_max);
    for ax in 0..3 {
        if dd[ax].abs() < 1e-15 {
            if oo[ax] < min[ax] || oo[ax] > max[ax] {
                return false;
            }
        } else {
            let inv = 1.0 / dd[ax];
            let mut a = (min[ax] - oo[ax]) * inv;
            let mut b = (max[ax] - oo[ax]) * inv;
            if a > b {
                std::mem::swap(&mut a, &mut b);
            }
            t0 = t0.max(a);
            t1 = t1.min(b);
            if t0 > t1 {
                return false;
            }
        }
    }
    true
}

/// Möller–Trumbore, entrambe le facce.
fn ray_tri(o: Vec3, d: Vec3, t: &Tri) -> Option<f64> {
    let e1 = t.b.sub(t.a);
    let e2 = t.c.sub(t.a);
    let p = d.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-14 {
        return None;
    }
    let inv = 1.0 / det;
    let s = o.sub(t.a);
    let u = s.dot(p) * inv;
    if !(-1e-9..=1.0 + 1e-9).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = d.dot(q) * inv;
    if v < -1e-9 || u + v > 1.0 + 1e-9 {
        return None;
    }
    let tt = e2.dot(q) * inv;
    (tt > T_MIN).then_some(tt)
}

impl<'a> Bvh<'a> {
    pub fn build(tris: &'a [Tri]) -> Self {
        let mut order: Vec<u32> = (0..tris.len() as u32).collect();
        let mut nodes = Vec::new();
        if !tris.is_empty() {
            build_rec(tris, &mut order, 0, tris.len(), &mut nodes);
        }
        Self { tris, nodes, order }
    }

    /// Primo impatto lungo il raggio `o + t·d` con `0 < t < t_max`: `(t, indice triangolo)`.
    /// A parità di `t` vince il primo incontrato nell'ordine fisso di attraversamento.
    pub fn first_hit(&self, o: Vec3, d: Vec3, t_max: f64) -> Option<(f64, usize)> {
        if self.nodes.is_empty() {
            return None;
        }
        let mut best_t = t_max;
        let mut best: Option<usize> = None;
        let mut stack = vec![0usize];
        while let Some(ni) = stack.pop() {
            let node = &self.nodes[ni];
            if !ray_box(o, d, &node.min, &node.max, best_t) {
                continue;
            }
            if node.count > 0 {
                for k in node.start..node.start + node.count {
                    let ti = self.order[k as usize] as usize;
                    if let Some(t) = ray_tri(o, d, &self.tris[ti]) {
                        if t < best_t {
                            best_t = t;
                            best = Some(ti);
                        }
                    }
                }
            } else {
                stack.push(node.right as usize);
                stack.push(node.left as usize);
            }
        }
        best.map(|ti| (best_t, ti))
    }
}
