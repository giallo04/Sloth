// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Query spaziali deterministiche su mesh triangolari (M-30).
//!
//! BVH con punto piu' vicino, distanza con segno (pseudonormali con peso angolare,
//! Baerentzen-Aanaes) e primo colpo di un raggio. Il crate non dipende dal kernel.
//! Determinismo: costruzione con ordinamenti totali (`total_cmp` + indice), solo operazioni
//! IEEE esatte e `sqrt`; l'unica funzione trascendente (`atan2`) viene da `libm`.
//! Convenzione: triangoli CCW con normali uscenti; la distanza e' negativa all'interno.
#![allow(clippy::needless_range_loop)]

pub type P3 = [f64; 3];

fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: P3, b: P3) -> P3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn scale(a: P3, s: f64) -> P3 {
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
fn normalize(a: P3) -> P3 {
    let l = dot(a, a).sqrt();
    if l > 0.0 && l.is_finite() {
        scale(a, 1.0 / l)
    } else {
        [0.0; 3]
    }
}

/// Parte del triangolo su cui cade il punto piu' vicino. `Edge(k)` collega i vertici
/// `k` e `(k + 1) % 3`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feature {
    Face,
    Edge(u8),
    Vertex(u8),
}

#[derive(Debug, Clone, Copy)]
pub struct Closest {
    pub point: P3,
    pub feature: Feature,
}

/// Punto piu' vicino a `p` sul triangolo `(a, b, c)` (Ericson, Real-Time Collision Detection).
pub fn closest_point_on_triangle(p: P3, a: P3, b: P3, c: P3) -> Closest {
    let ab = sub(b, a);
    let ac = sub(c, a);
    let ap = sub(p, a);
    let d1 = dot(ab, ap);
    let d2 = dot(ac, ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return Closest {
            point: a,
            feature: Feature::Vertex(0),
        };
    }
    let bp = sub(p, b);
    let d3 = dot(ab, bp);
    let d4 = dot(ac, bp);
    if d3 >= 0.0 && d4 <= d3 {
        return Closest {
            point: b,
            feature: Feature::Vertex(1),
        };
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return Closest {
            point: add(a, scale(ab, v)),
            feature: Feature::Edge(0),
        };
    }
    let cp = sub(p, c);
    let d5 = dot(ab, cp);
    let d6 = dot(ac, cp);
    if d6 >= 0.0 && d5 <= d6 {
        return Closest {
            point: c,
            feature: Feature::Vertex(2),
        };
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return Closest {
            point: add(a, scale(ac, w)),
            feature: Feature::Edge(2),
        };
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return Closest {
            point: add(b, scale(sub(c, b), w)),
            feature: Feature::Edge(1),
        };
    }
    let denom = 1.0 / (va + vb + vc);
    let v = vb * denom;
    let w = vc * denom;
    Closest {
        point: add(a, add(scale(ab, v), scale(ac, w))),
        feature: Feature::Face,
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Nearest {
    pub tri: u32,
    pub point: P3,
    pub dist2: f64,
    pub feature: Feature,
}

#[derive(Debug, Clone, Copy, Default)]
struct Node {
    min: P3,
    max: P3,
    left: u32,
    right: u32,
    start: u32,
    count: u32,
}

const LEAF: usize = 4;

#[derive(Debug, Clone)]
pub struct Bvh {
    verts: Vec<P3>,
    tris: Vec<[u32; 3]>,
    nodes: Vec<Node>,
    order: Vec<u32>,
    face_n: Vec<P3>,
    edge_n: Vec<[P3; 3]>,
    vert_n: Vec<P3>,
}

impl Bvh {
    /// Costruisce il BVH. Errore per mesh vuota, indici fuori range o coordinate non finite.
    pub fn new(verts: &[P3], tris: &[[u32; 3]]) -> Result<Bvh, &'static str> {
        if tris.is_empty() || verts.is_empty() {
            return Err("empty mesh");
        }
        if verts.iter().any(|v| v.iter().any(|c| !c.is_finite())) {
            return Err("non-finite vertex");
        }
        if tris
            .iter()
            .any(|t| t.iter().any(|&i| i as usize >= verts.len()))
        {
            return Err("triangle index out of range");
        }
        let mut b = Bvh {
            verts: verts.to_vec(),
            tris: tris.to_vec(),
            nodes: Vec::new(),
            order: (0..tris.len() as u32).collect(),
            face_n: Vec::new(),
            edge_n: Vec::new(),
            vert_n: Vec::new(),
        };
        b.compute_normals();
        let cent: Vec<P3> = (0..tris.len() as u32)
            .map(|t| {
                let [a, bb, c] = b.tv(t);
                scale(add(a, add(bb, c)), 1.0 / 3.0)
            })
            .collect();
        b.build(0, tris.len(), &cent);
        Ok(b)
    }

    fn tv(&self, t: u32) -> [P3; 3] {
        let [i, j, k] = self.tris[t as usize];
        [
            self.verts[i as usize],
            self.verts[j as usize],
            self.verts[k as usize],
        ]
    }

    fn compute_normals(&mut self) {
        let nt = self.tris.len();
        self.face_n = (0..nt as u32)
            .map(|t| {
                let [a, b, c] = self.tv(t);
                normalize(cross(sub(b, a), sub(c, a)))
            })
            .collect();
        // Vertici: somma delle normali di faccia pesate con l'angolo al vertice.
        self.vert_n = vec![[0.0; 3]; self.verts.len()];
        for t in 0..nt {
            let p = self.tv(t as u32);
            for k in 0..3 {
                let e1 = sub(p[(k + 1) % 3], p[k]);
                let e2 = sub(p[(k + 2) % 3], p[k]);
                let x = dot(cross(e1, e2), cross(e1, e2)).sqrt();
                let ang = libm::atan2(x, dot(e1, e2));
                let vi = self.tris[t][k] as usize;
                self.vert_n[vi] = add(self.vert_n[vi], scale(self.face_n[t], ang));
            }
        }
        for n in &mut self.vert_n {
            *n = normalize(*n);
        }
        // Spigoli: somma delle normali delle facce adiacenti.
        let mut edges: Vec<(u32, u32, u32, u8)> = Vec::with_capacity(nt * 3);
        for (t, tri) in self.tris.iter().enumerate() {
            for k in 0..3 {
                let (a, b) = (tri[k], tri[(k + 1) % 3]);
                edges.push((a.min(b), a.max(b), t as u32, k as u8));
            }
        }
        edges.sort_unstable();
        self.edge_n = vec![[[0.0; 3]; 3]; nt];
        let mut i = 0;
        while i < edges.len() {
            let mut j = i;
            let mut sum = [0.0; 3];
            while j < edges.len() && edges[j].0 == edges[i].0 && edges[j].1 == edges[i].1 {
                sum = add(sum, self.face_n[edges[j].2 as usize]);
                j += 1;
            }
            let n = normalize(sum);
            for e in &edges[i..j] {
                self.edge_n[e.2 as usize][e.3 as usize] = n;
            }
            i = j;
        }
    }

    fn build(&mut self, lo: usize, hi: usize, cent: &[P3]) -> u32 {
        let idx = self.nodes.len();
        self.nodes.push(Node::default());
        let mut mn = [f64::INFINITY; 3];
        let mut mx = [f64::NEG_INFINITY; 3];
        for &t in &self.order[lo..hi] {
            for v in self.tv(t) {
                for a in 0..3 {
                    mn[a] = mn[a].min(v[a]);
                    mx[a] = mx[a].max(v[a]);
                }
            }
        }
        let n = hi - lo;
        if n <= LEAF {
            self.nodes[idx] = Node {
                min: mn,
                max: mx,
                left: 0,
                right: 0,
                start: lo as u32,
                count: n as u32,
            };
            return idx as u32;
        }
        let mut cmin = [f64::INFINITY; 3];
        let mut cmax = [f64::NEG_INFINITY; 3];
        for &t in &self.order[lo..hi] {
            for a in 0..3 {
                cmin[a] = cmin[a].min(cent[t as usize][a]);
                cmax[a] = cmax[a].max(cent[t as usize][a]);
            }
        }
        let mut axis = 0;
        for a in 1..3 {
            if cmax[a] - cmin[a] > cmax[axis] - cmin[axis] {
                axis = a;
            }
        }
        self.order[lo..hi].sort_by(|&a, &b| {
            cent[a as usize][axis]
                .total_cmp(&cent[b as usize][axis])
                .then(a.cmp(&b))
        });
        let mid = lo + n / 2;
        let left = self.build(lo, mid, cent);
        let right = self.build(mid, hi, cent);
        self.nodes[idx] = Node {
            min: mn,
            max: mx,
            left,
            right,
            start: 0,
            count: 0,
        };
        idx as u32
    }

    fn box_d2(n: &Node, p: P3) -> f64 {
        let mut d2 = 0.0;
        for a in 0..3 {
            let d = (n.min[a] - p[a]).max(0.0).max(p[a] - n.max[a]);
            d2 += d * d;
        }
        d2
    }

    /// Triangolo piu' vicino a `p`. A parita' di distanza vince l'indice di triangolo minore.
    pub fn nearest(&self, p: P3) -> Nearest {
        let mut best: Option<Nearest> = None;
        let mut stack = vec![0u32];
        while let Some(ni) = stack.pop() {
            let n = &self.nodes[ni as usize];
            if let Some(b) = &best
                && Self::box_d2(n, p) > b.dist2
            {
                continue;
            }
            if n.count > 0 {
                let (s, e) = (n.start as usize, (n.start + n.count) as usize);
                for &t in &self.order[s..e] {
                    let [a, b, c] = self.tv(t);
                    let cp = closest_point_on_triangle(p, a, b, c);
                    let d = sub(p, cp.point);
                    let d2 = dot(d, d);
                    let better = match &best {
                        None => true,
                        Some(o) => d2 < o.dist2 || (d2 == o.dist2 && t < o.tri),
                    };
                    if better {
                        best = Some(Nearest {
                            tri: t,
                            point: cp.point,
                            dist2: d2,
                            feature: cp.feature,
                        });
                    }
                }
            } else {
                let l = Self::box_d2(&self.nodes[n.left as usize], p);
                let r = Self::box_d2(&self.nodes[n.right as usize], p);
                if l <= r {
                    stack.push(n.right);
                    stack.push(n.left);
                } else {
                    stack.push(n.left);
                    stack.push(n.right);
                }
            }
        }
        best.expect("BVH non vuoto")
    }

    /// Distanza con segno: negativa all'interno (richiede una mesh chiusa con normali uscenti).
    pub fn signed_distance(&self, p: P3) -> f64 {
        let n = self.nearest(p);
        if n.dist2 == 0.0 {
            return 0.0;
        }
        let t = n.tri as usize;
        let pn = match n.feature {
            Feature::Face => self.face_n[t],
            Feature::Edge(k) => self.edge_n[t][k as usize],
            Feature::Vertex(k) => self.vert_n[self.tris[t][k as usize] as usize],
        };
        let dist = n.dist2.sqrt();
        if dot(sub(p, n.point), pn) < 0.0 {
            -dist
        } else {
            dist
        }
    }

    /// Primo colpo del raggio `origin + t * dir` con `t >= 0`: `(t, triangolo)`.
    pub fn first_hit(&self, origin: P3, dir: P3) -> Option<(f64, u32)> {
        let inv = [1.0 / dir[0], 1.0 / dir[1], 1.0 / dir[2]];
        let mut best: Option<(f64, u32)> = None;
        let mut stack = vec![0u32];
        while let Some(ni) = stack.pop() {
            let n = &self.nodes[ni as usize];
            let tmax = best.map_or(f64::INFINITY, |b| b.0);
            if !ray_box(origin, inv, n, tmax) {
                continue;
            }
            if n.count > 0 {
                let (s, e) = (n.start as usize, (n.start + n.count) as usize);
                for &t in &self.order[s..e] {
                    let [a, b, c] = self.tv(t);
                    if let Some(h) = ray_tri(origin, dir, a, b, c) {
                        let better = match best {
                            None => true,
                            Some((bt, bi)) => h < bt || (h == bt && t < bi),
                        };
                        if better {
                            best = Some((h, t));
                        }
                    }
                }
            } else {
                stack.push(n.right);
                stack.push(n.left);
            }
        }
        best
    }
}

fn ray_box(o: P3, inv: P3, n: &Node, tmax: f64) -> bool {
    let mut t0 = 0.0_f64;
    let mut t1 = tmax;
    for a in 0..3 {
        let ta = (n.min[a] - o[a]) * inv[a];
        let tb = (n.max[a] - o[a]) * inv[a];
        let (lo, hi) = if ta < tb { (ta, tb) } else { (tb, ta) };
        if lo > t0 {
            t0 = lo;
        }
        if hi < t1 {
            t1 = hi;
        }
        if t0 > t1 {
            return false;
        }
    }
    true
}

/// Moller-Trumbore, `t >= 0`.
fn ray_tri(o: P3, d: P3, a: P3, b: P3, c: P3) -> Option<f64> {
    let e1 = sub(b, a);
    let e2 = sub(c, a);
    let pv = cross(d, e2);
    let det = dot(e1, pv);
    if det == 0.0 {
        return None;
    }
    let inv = 1.0 / det;
    let tv = sub(o, a);
    let u = dot(tv, pv) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let qv = cross(tv, e1);
    let v = dot(d, qv) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = dot(e2, qv) * inv;
    if t >= 0.0 { Some(t) } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cubo [-1, 1]^3, 12 triangoli CCW con normali uscenti.
    fn cube() -> (Vec<P3>, Vec<[u32; 3]>) {
        let v = vec![
            [-1.0, -1.0, -1.0],
            [1.0, -1.0, -1.0],
            [1.0, 1.0, -1.0],
            [-1.0, 1.0, -1.0],
            [-1.0, -1.0, 1.0],
            [1.0, -1.0, 1.0],
            [1.0, 1.0, 1.0],
            [-1.0, 1.0, 1.0],
        ];
        let t = vec![
            [0, 3, 2],
            [0, 2, 1],
            [4, 5, 6],
            [4, 6, 7],
            [0, 1, 5],
            [0, 5, 4],
            [3, 7, 6],
            [3, 6, 2],
            [0, 4, 7],
            [0, 7, 3],
            [1, 2, 6],
            [1, 6, 5],
        ];
        (v, t)
    }

    fn cube_sdf(p: P3) -> f64 {
        let q = [p[0].abs() - 1.0, p[1].abs() - 1.0, p[2].abs() - 1.0];
        let out = (q[0].max(0.0).powi(2) + q[1].max(0.0).powi(2) + q[2].max(0.0).powi(2)).sqrt();
        out + q[0].max(q[1]).max(q[2]).min(0.0)
    }

    fn grid() -> Vec<P3> {
        let mut pts = Vec::new();
        for i in -9..=9 {
            for j in -9..=9 {
                for k in -9..=9 {
                    pts.push([
                        i as f64 * 0.37,
                        j as f64 * 0.41 + 0.013,
                        k as f64 * 0.29 - 0.007,
                    ]);
                }
            }
        }
        pts
    }

    #[test]
    fn signed_distance_matches_analytic_cube_in_every_region() {
        let (v, t) = cube();
        let bvh = Bvh::new(&v, &t).unwrap();
        for p in grid() {
            let got = bvh.signed_distance(p);
            let want = cube_sdf(p);
            assert!((got - want).abs() < 1e-12, "{p:?}: {got} vs {want}");
        }
    }

    #[test]
    fn named_points_cover_face_edge_and_vertex() {
        let (v, t) = cube();
        let bvh = Bvh::new(&v, &t).unwrap();
        assert!((bvh.signed_distance([0.0, 0.0, 0.0]) + 1.0).abs() < 1e-12);
        assert!((bvh.signed_distance([3.0, 0.2, 0.1]) - 2.0).abs() < 1e-12);
        assert!((bvh.signed_distance([2.0, 2.0, 0.3]) - 2.0_f64.sqrt()).abs() < 1e-12);
        assert!((bvh.signed_distance([2.0, 2.0, 2.0]) - 3.0_f64.sqrt()).abs() < 1e-12);
        assert!(bvh.signed_distance([1.0, 0.2, 0.3]).abs() < 1e-12);
    }

    #[test]
    fn nearest_matches_brute_force() {
        let (v, t) = cube();
        let bvh = Bvh::new(&v, &t).unwrap();
        for p in grid() {
            let brute = t
                .iter()
                .map(|tri| {
                    let c = closest_point_on_triangle(
                        p,
                        v[tri[0] as usize],
                        v[tri[1] as usize],
                        v[tri[2] as usize],
                    );
                    let d = sub(p, c.point);
                    dot(d, d)
                })
                .fold(f64::INFINITY, f64::min);
            assert_eq!(bvh.nearest(p).dist2, brute, "{p:?}");
        }
    }

    #[test]
    fn first_hit_finds_the_near_face() {
        let (v, t) = cube();
        let bvh = Bvh::new(&v, &t).unwrap();
        let (tt, tri) = bvh.first_hit([-5.0, 0.1, 0.2], [1.0, 0.0, 0.0]).unwrap();
        assert!((tt - 4.0).abs() < 1e-12);
        assert!([8, 9].contains(&tri));
        assert!(bvh.first_hit([-5.0, 3.0, 0.0], [1.0, 0.0, 0.0]).is_none());
        let (tt, _) = bvh.first_hit([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]).unwrap();
        assert!((tt - 1.0).abs() < 1e-12);
    }

    #[test]
    fn construction_and_queries_are_deterministic() {
        let (v, t) = cube();
        let a = Bvh::new(&v, &t).unwrap();
        let b = Bvh::new(&v, &t).unwrap();
        for p in grid() {
            assert_eq!(
                a.signed_distance(p).to_bits(),
                b.signed_distance(p).to_bits()
            );
            assert_eq!(a.nearest(p).tri, b.nearest(p).tri);
        }
    }

    #[test]
    fn invalid_input_is_rejected() {
        assert!(Bvh::new(&[], &[]).is_err());
        assert!(Bvh::new(&[[0.0; 3]; 3], &[[0, 1, 3]]).is_err());
        assert!(Bvh::new(&[[0.0; 3], [f64::NAN, 0.0, 0.0], [1.0; 3]], &[[0, 1, 2]]).is_err());
    }
}
