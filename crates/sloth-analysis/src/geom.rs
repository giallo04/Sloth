// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Geometria di supporto: triangoli precalcolati, regioni, inviluppi convessi.

use crate::Region;
use sloth_kernel::{Mesh, Vec3};
use std::collections::HashMap;

/// Tolleranza sul piano di stampa (§12): un triangolo con `z_max` ≤ questa soglia è «a contatto».
pub const BED_EPS: f64 = 0.05;

/// Triangolo con grandezze derivate (normale uscente, area, estremi in Z).
#[derive(Debug, Clone, Copy)]
pub struct Tri {
    pub a: Vec3,
    pub b: Vec3,
    pub c: Vec3,
    pub n: Vec3,
    pub area: f64,
    pub z_min: f64,
    pub z_max: f64,
}

impl Tri {
    pub fn centroid(&self) -> Vec3 {
        self.a.add(self.b).add(self.c).scale(1.0 / 3.0)
    }
}

pub fn triangles(mesh: &Mesh) -> Vec<Tri> {
    mesh.triangles
        .iter()
        .map(|&[i, j, k]| {
            let a = mesh.vertices[i as usize];
            let b = mesh.vertices[j as usize];
            let c = mesh.vertices[k as usize];
            let cr = b.sub(a).cross(c.sub(a));
            Tri {
                a,
                b,
                c,
                n: cr.normalize(),
                area: 0.5 * cr.length(),
                z_min: a.z.min(b.z).min(c.z),
                z_max: a.z.max(b.z).max(c.z),
            }
        })
        .collect()
}

/// Union-find deterministico: la radice è sempre l'indice minore.
pub struct UnionFind {
    parent: Vec<usize>,
}

impl UnionFind {
    pub fn new(n: usize) -> Self {
        Self {
            parent: (0..n).collect(),
        }
    }

    pub fn find(&mut self, x: usize) -> usize {
        let mut x = x;
        while self.parent[x] != x {
            self.parent[x] = self.parent[self.parent[x]];
            x = self.parent[x];
        }
        x
    }

    pub fn union(&mut self, a: usize, b: usize) {
        let (ra, rb) = (self.find(a), self.find(b));
        if ra != rb {
            self.parent[ra.max(rb)] = ra.min(rb);
        }
    }
}

/// Raggruppa i triangoli marcati in regioni connesse per spigolo condiviso.
/// Le regioni sono ordinate per indice minimo di triangolo; i triangoli in ciascuna sono crescenti.
pub fn group_regions(mesh: &Mesh, flagged: &[bool]) -> Vec<Vec<usize>> {
    let mut edge_owner: HashMap<(u32, u32), usize> = HashMap::new();
    let mut uf = UnionFind::new(mesh.triangles.len());
    for (ti, &[a, b, c]) in mesh.triangles.iter().enumerate() {
        if !flagged[ti] {
            continue;
        }
        for (u, v) in [(a, b), (b, c), (c, a)] {
            let key = if u < v { (u, v) } else { (v, u) };
            match edge_owner.get(&key) {
                Some(&owner) => uf.union(owner, ti),
                None => {
                    edge_owner.insert(key, ti);
                }
            }
        }
    }
    let mut slot: HashMap<usize, usize> = HashMap::new();
    let mut regions: Vec<Vec<usize>> = Vec::new();
    for (ti, &f) in flagged.iter().enumerate() {
        if !f {
            continue;
        }
        let root = uf.find(ti);
        let idx = *slot.entry(root).or_insert_with(|| {
            regions.push(Vec::new());
            regions.len() - 1
        });
        regions[idx].push(ti);
    }
    regions
}

/// Bounding box e area di un insieme di triangoli.
pub fn region_of(tris: &[Tri], idxs: &[usize]) -> Region {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    let mut area = 0.0;
    for &i in idxs {
        let t = &tris[i];
        area += t.area;
        for p in [t.a, t.b, t.c] {
            for (ax, c) in [p.x, p.y, p.z].into_iter().enumerate() {
                min[ax] = min[ax].min(c);
                max[ax] = max[ax].max(c);
            }
        }
    }
    if idxs.is_empty() {
        min = [0.0; 3];
        max = [0.0; 3];
    }
    Region {
        min,
        max,
        area_mm2: area,
    }
}

fn cross2(o: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
}

/// Inviluppo convesso 2D (Andrew), antiorario, senza duplicare il primo punto.
pub fn convex_hull(mut pts: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    pts.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    pts.dedup();
    if pts.len() < 3 {
        return pts;
    }
    let mut lower: Vec<(f64, f64)> = Vec::new();
    for &p in &pts {
        while lower.len() >= 2 && cross2(lower[lower.len() - 2], lower[lower.len() - 1], p) <= 0.0 {
            lower.pop();
        }
        lower.push(p);
    }
    let mut upper: Vec<(f64, f64)> = Vec::new();
    for &p in pts.iter().rev() {
        while upper.len() >= 2 && cross2(upper[upper.len() - 2], upper[upper.len() - 1], p) <= 0.0 {
            upper.pop();
        }
        upper.push(p);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

/// Lato corto del rettangolo di area minima che racchiude l'inviluppo (una orientazione per
/// spigolo dell'inviluppo, come nei rotating calipers). `0.0` se l'inviluppo è degenere.
pub fn min_rect_short_side(hull: &[(f64, f64)]) -> f64 {
    if hull.len() < 3 {
        return 0.0;
    }
    let mut best_area = f64::INFINITY;
    let mut best_short = 0.0;
    for (i, &p) in hull.iter().enumerate() {
        let q = hull[(i + 1) % hull.len()];
        let (dx, dy) = (q.0 - p.0, q.1 - p.1);
        let len = (dx * dx + dy * dy).sqrt();
        if len < 1e-12 {
            continue;
        }
        let (ux, uy) = (dx / len, dy / len);
        let (vx, vy) = (-uy, ux);
        let (mut u0, mut u1) = (f64::INFINITY, f64::NEG_INFINITY);
        let (mut v0, mut v1) = (f64::INFINITY, f64::NEG_INFINITY);
        for &(x, y) in hull {
            let u = x * ux + y * uy;
            let v = x * vx + y * vy;
            u0 = u0.min(u);
            u1 = u1.max(u);
            v0 = v0.min(v);
            v1 = v1.max(v);
        }
        let (w, h) = (u1 - u0, v1 - v0);
        if w * h < best_area - 1e-12 {
            best_area = w * h;
            best_short = w.min(h);
        }
    }
    best_short
}

/// `p` è dentro (o sul bordo, entro `eps`) l'inviluppo convesso antiorario `hull`.
pub fn point_in_convex(hull: &[(f64, f64)], p: (f64, f64), eps: f64) -> bool {
    if hull.len() < 3 {
        return false;
    }
    hull.iter()
        .enumerate()
        .all(|(i, &a)| cross2(a, hull[(i + 1) % hull.len()], p) >= -eps)
}

/// Baricentro del solido (tetraedri con l'origine). Se il volume è nullo, centro del bbox.
pub fn center_of_mass(mesh: &Mesh) -> Vec3 {
    let mut vol6 = 0.0;
    let mut acc = Vec3::ZERO;
    for &[i, j, k] in &mesh.triangles {
        let a = mesh.vertices[i as usize];
        let b = mesh.vertices[j as usize];
        let c = mesh.vertices[k as usize];
        let v = a.dot(b.cross(c));
        vol6 += v;
        acc = acc.add(a.add(b).add(c).scale(0.25 * v));
    }
    if vol6.abs() < 1e-12 {
        let bb = mesh.aabb();
        return bb.min.add(bb.max).scale(0.5);
    }
    acc.scale(1.0 / vol6)
}
