// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Difetti di chiusura di una mesh (M1, BR-04): bordi liberi, spigoli non-manifold, orientamento
//! incoerente o invertito, triangoli degeneri e auto-intersezioni.
//!
//! Il controllo gira sulla mesh finale esportata (BR-06). Tutto è deterministico: nessun
//! `HashMap` influenza l'ordine dei risultati (le celle della griglia si visitano ordinate).
//!
//! Convenzioni: i vertici a distanza <= [`WELD_TOL_MM`] contano come lo stesso vertice; un
//! triangolo con area < [`DEGENERATE_AREA_MM2`] è degenere.

use sloth_kernel::Mesh;
use std::collections::{BTreeMap, HashMap};

/// Tolleranza di saldatura/coincidenza (mm).
pub const WELD_TOL_MM: f64 = 1e-6;
/// Area sotto la quale un triangolo è degenere (mm²).
pub const DEGENERATE_AREA_MM2: f64 = 1e-9;
/// Oltre questo numero di coppie intersecanti il conteggio si ferma (il difetto è già certo).
const MAX_COUNTED_INTERSECTIONS: usize = 100_000;

/// Esito del controllo di chiusura.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ClosureReport {
    pub triangles: usize,
    /// Spigoli non ricoperti da due facce (bordi liberi).
    pub free_edges: usize,
    /// Spigoli condivisi da più di due facce.
    pub non_manifold_edges: usize,
    /// Spigoli a due facce percorsi nello stesso verso (orientamento incoerente).
    pub incoherent_edges: usize,
    /// Solido chiuso e coerente ma con volume con segno <= 0 (normali verso l'interno).
    pub inverted: bool,
    /// Triangoli con area < 1e-9 mm² o con due vertici saldati.
    pub degenerate_triangles: usize,
    /// Coppie di triangoli non adiacenti che si attraversano.
    pub self_intersections: usize,
    /// Posizione media (mm) dei difetti di ciascun tipo, se nota.
    pub free_edge_center: Option<[f64; 3]>,
    pub non_manifold_center: Option<[f64; 3]>,
    pub incoherent_center: Option<[f64; 3]>,
    pub degenerate_center: Option<[f64; 3]>,
    pub self_intersection_center: Option<[f64; 3]>,
}

impl ClosureReport {
    /// Nessun difetto di nessun tipo e almeno un triangolo.
    pub fn is_clean(&self) -> bool {
        self.triangles > 0
            && self.free_edges == 0
            && self.non_manifold_edges == 0
            && self.incoherent_edges == 0
            && !self.inverted
            && self.degenerate_triangles == 0
            && self.self_intersections == 0
    }
}

type V3 = [f64; 3];

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn norm(a: V3) -> f64 {
    dot(a, a).sqrt()
}
fn mid(a: V3, b: V3) -> V3 {
    [
        0.5 * (a[0] + b[0]),
        0.5 * (a[1] + b[1]),
        0.5 * (a[2] + b[2]),
    ]
}

#[derive(Default)]
struct Centroid {
    sum: [f64; 3],
    n: usize,
}
impl Centroid {
    fn add(&mut self, p: V3) {
        for (s, v) in self.sum.iter_mut().zip(p) {
            *s += v;
        }
        self.n += 1;
    }
    fn get(&self) -> Option<V3> {
        (self.n > 0).then(|| {
            let n = self.n as f64;
            [self.sum[0] / n, self.sum[1] / n, self.sum[2] / n]
        })
    }
}

/// Analizza la mesh e restituisce i difetti di chiusura.
pub fn analyze_closure(mesh: &Mesh) -> ClosureReport {
    let pos: Vec<V3> = mesh.vertices.iter().map(|v| [v.x, v.y, v.z]).collect();
    let tris = &mesh.triangles;
    let mut rep = ClosureReport {
        triangles: tris.len(),
        ..ClosureReport::default()
    };
    if tris.is_empty() {
        return rep;
    }

    // Saldatura per quantizzazione a WELD_TOL_MM: id canonico per vertice.
    let mut weld: HashMap<(i64, i64, i64), u32> = HashMap::new();
    let canon: Vec<u32> = pos
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let key = (
                (p[0] / WELD_TOL_MM).round() as i64,
                (p[1] / WELD_TOL_MM).round() as i64,
                (p[2] / WELD_TOL_MM).round() as i64,
            );
            *weld.entry(key).or_insert(i as u32)
        })
        .collect();

    // Triangoli degeneri e statistiche sugli spigoli (BTreeMap: ordine deterministico).
    let mut edges: BTreeMap<(u32, u32), (u32, u32, u32)> = BTreeMap::new(); // (n, avanti, indietro)
    let mut degenerate = Centroid::default();
    let mut live: Vec<usize> = Vec::with_capacity(tris.len());
    for (ti, &[a, b, c]) in tris.iter().enumerate() {
        let (pa, pb, pc) = (pos[a as usize], pos[b as usize], pos[c as usize]);
        let area = 0.5 * norm(cross(sub(pb, pa), sub(pc, pa)));
        let (ca, cb, cc) = (canon[a as usize], canon[b as usize], canon[c as usize]);
        if ca == cb || cb == cc || ca == cc || area < DEGENERATE_AREA_MM2 {
            rep.degenerate_triangles += 1;
            degenerate.add([
                (pa[0] + pb[0] + pc[0]) / 3.0,
                (pa[1] + pb[1] + pc[1]) / 3.0,
                (pa[2] + pb[2] + pc[2]) / 3.0,
            ]);
            if ca == cb || cb == cc || ca == cc {
                continue; // senza spigoli propri
            }
        }
        live.push(ti);
        for (u, v) in [(ca, cb), (cb, cc), (cc, ca)] {
            let (key, fwd) = if u < v {
                ((u, v), true)
            } else {
                ((v, u), false)
            };
            let e = edges.entry(key).or_insert((0, 0, 0));
            e.0 += 1;
            if fwd {
                e.1 += 1;
            } else {
                e.2 += 1;
            }
        }
    }
    rep.degenerate_center = degenerate.get();

    let (mut free_c, mut nm_c, mut inc_c) = (
        Centroid::default(),
        Centroid::default(),
        Centroid::default(),
    );
    for (&(u, v), &(n, fwd, bwd)) in &edges {
        let m = mid(pos[u as usize], pos[v as usize]);
        match n {
            1 => {
                rep.free_edges += 1;
                free_c.add(m);
            }
            2 => {
                if fwd != 1 || bwd != 1 {
                    rep.incoherent_edges += 1;
                    inc_c.add(m);
                }
            }
            _ => {
                rep.non_manifold_edges += 1;
                nm_c.add(m);
            }
        }
    }
    rep.free_edge_center = free_c.get();
    rep.non_manifold_center = nm_c.get();
    rep.incoherent_center = inc_c.get();

    rep.inverted = rep.free_edges == 0
        && rep.non_manifold_edges == 0
        && rep.incoherent_edges == 0
        && mesh.signed_volume_mm3() <= 0.0;

    let (count, center) = count_self_intersections(&pos, tris, &canon, &live);
    rep.self_intersections = count;
    rep.self_intersection_center = center;
    rep
}

struct Bounds {
    min: V3,
    max: V3,
}

fn tri_bounds(pos: &[V3], t: [u32; 3]) -> Bounds {
    let mut min = pos[t[0] as usize];
    let mut max = min;
    for &i in &t[1..] {
        for k in 0..3 {
            min[k] = min[k].min(pos[i as usize][k]);
            max[k] = max[k].max(pos[i as usize][k]);
        }
    }
    Bounds { min, max }
}

fn shares_vertex(canon: &[u32], a: [u32; 3], b: [u32; 3]) -> bool {
    a.iter()
        .any(|&x| b.iter().any(|&y| canon[x as usize] == canon[y as usize]))
}

/// Un segmento attraversa il triangolo (con margine di WELD_TOL_MM su entrambi i lati del piano).
fn segment_pierces(p: V3, q: V3, a: V3, b: V3, c: V3) -> bool {
    let n = cross(sub(b, a), sub(c, a));
    let len = norm(n);
    if len < 1e-18 {
        return false;
    }
    let d0 = dot(sub(p, a), n) / len;
    let d1 = dot(sub(q, a), n) / len;
    if d0.abs() <= WELD_TOL_MM || d1.abs() <= WELD_TOL_MM || (d0 > 0.0) == (d1 > 0.0) {
        return false;
    }
    let t = d0 / (d0 - d1);
    let x = [
        p[0] + t * (q[0] - p[0]),
        p[1] + t * (q[1] - p[1]),
        p[2] + t * (q[2] - p[2]),
    ];
    // Coordinate baricentriche tramite aree con segno proiettate sulla normale.
    let w0 = dot(cross(sub(b, x), sub(c, x)), n) / (len * len);
    let w1 = dot(cross(sub(c, x), sub(a, x)), n) / (len * len);
    let w2 = 1.0 - w0 - w1;
    let eps = 1e-9;
    w0 >= -eps && w1 >= -eps && w2 >= -eps
}

fn triangles_cross(pos: &[V3], a: [u32; 3], b: [u32; 3]) -> bool {
    let pa = [pos[a[0] as usize], pos[a[1] as usize], pos[a[2] as usize]];
    let pb = [pos[b[0] as usize], pos[b[1] as usize], pos[b[2] as usize]];
    for i in 0..3 {
        if segment_pierces(pa[i], pa[(i + 1) % 3], pb[0], pb[1], pb[2]) {
            return true;
        }
        if segment_pierces(pb[i], pb[(i + 1) % 3], pa[0], pa[1], pa[2]) {
            return true;
        }
    }
    false
}

fn count_self_intersections(
    pos: &[V3],
    tris: &[[u32; 3]],
    canon: &[u32],
    live: &[usize],
) -> (usize, Option<V3>) {
    if live.len() < 2 {
        return (0, None);
    }
    let bounds: Vec<Bounds> = live.iter().map(|&t| tri_bounds(pos, tris[t])).collect();
    let mut gmin = bounds[0].min;
    let mut gmax = bounds[0].max;
    let mut mean_ext = 0.0;
    for b in &bounds {
        for k in 0..3 {
            gmin[k] = gmin[k].min(b.min[k]);
            gmax[k] = gmax[k].max(b.max[k]);
        }
        mean_ext += (0..3).map(|k| b.max[k] - b.min[k]).fold(0.0, f64::max);
    }
    mean_ext /= bounds.len() as f64;
    let span = (0..3).map(|k| gmax[k] - gmin[k]).fold(0.0, f64::max);
    let cell = mean_ext.max(span / 256.0).max(1e-3);
    let cell_of = |p: V3| -> [i64; 3] {
        [
            ((p[0] - gmin[0]) / cell).floor() as i64,
            ((p[1] - gmin[1]) / cell).floor() as i64,
            ((p[2] - gmin[2]) / cell).floor() as i64,
        ]
    };

    let pad = WELD_TOL_MM;
    let mut grid: HashMap<[i64; 3], Vec<u32>> = HashMap::new();
    let mut big: Vec<u32> = Vec::new();
    for (li, b) in bounds.iter().enumerate() {
        let lo = cell_of([b.min[0] - pad, b.min[1] - pad, b.min[2] - pad]);
        let hi = cell_of([b.max[0] + pad, b.max[1] + pad, b.max[2] + pad]);
        let cells: i64 = (0..3).map(|k| hi[k] - lo[k] + 1).product();
        if cells > 512 {
            big.push(li as u32);
            continue;
        }
        for x in lo[0]..=hi[0] {
            for y in lo[1]..=hi[1] {
                for z in lo[2]..=hi[2] {
                    grid.entry([x, y, z]).or_default().push(li as u32);
                }
            }
        }
    }

    let overlaps = |i: usize, j: usize| -> bool {
        (0..3).all(|k| {
            bounds[i].min[k] <= bounds[j].max[k] + pad && bounds[j].min[k] <= bounds[i].max[k] + pad
        })
    };
    let mut count = 0usize;
    let mut center = Centroid::default();
    let mut first: Option<V3> = None;
    let mut test = |i: usize, j: usize, count: &mut usize| {
        let (ti, tj) = (tris[live[i]], tris[live[j]]);
        if shares_vertex(canon, ti, tj) || !overlaps(i, j) {
            return;
        }
        if triangles_cross(pos, ti, tj) {
            *count += 1;
            let c = |t: [u32; 3]| {
                let (a, b, c) = (pos[t[0] as usize], pos[t[1] as usize], pos[t[2] as usize]);
                [
                    (a[0] + b[0] + c[0]) / 3.0,
                    (a[1] + b[1] + c[1]) / 3.0,
                    (a[2] + b[2] + c[2]) / 3.0,
                ]
            };
            let m = mid(c(ti), c(tj));
            first.get_or_insert(m);
            center.add(m);
        }
    };

    let mut keys: Vec<[i64; 3]> = grid.keys().copied().collect();
    keys.sort_unstable();
    'outer: for key in keys {
        let members = &grid[&key];
        for (a, &i) in members.iter().enumerate() {
            for &j in &members[a + 1..] {
                let (i, j) = (i as usize, j as usize);
                // Ogni coppia si prova solo nella cella dell'angolo minimo della loro intersezione.
                let corner = cell_of([
                    bounds[i].min[0].max(bounds[j].min[0]) - pad,
                    bounds[i].min[1].max(bounds[j].min[1]) - pad,
                    bounds[i].min[2].max(bounds[j].min[2]) - pad,
                ]);
                if corner != key {
                    continue;
                }
                test(i, j, &mut count);
                if count >= MAX_COUNTED_INTERSECTIONS {
                    break 'outer;
                }
            }
        }
    }
    for &g in &big {
        for other in 0..live.len() {
            if other as u32 != g && !big.contains(&(other as u32)) {
                test(g as usize, other, &mut count);
            }
        }
    }
    for (a, &g) in big.iter().enumerate() {
        for &h in &big[a + 1..] {
            test(g as usize, h as usize, &mut count);
        }
    }
    (count, first)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sloth_kernel::Vec3;

    fn cube(offset: f64, size: f64) -> Mesh {
        let mut m = Mesh::default();
        let o = offset;
        let s = size;
        for &(x, y, z) in &[
            (0., 0., 0.),
            (1., 0., 0.),
            (1., 1., 0.),
            (0., 1., 0.),
            (0., 0., 1.),
            (1., 0., 1.),
            (1., 1., 1.),
            (0., 1., 1.),
        ] {
            m.vertices.push(Vec3::new(o + x * s, o + y * s, o + z * s));
        }
        m.triangles = vec![
            [0, 2, 1],
            [0, 3, 2],
            [4, 5, 6],
            [4, 6, 7],
            [0, 1, 5],
            [0, 5, 4],
            [1, 2, 6],
            [1, 6, 5],
            [2, 3, 7],
            [2, 7, 6],
            [3, 0, 4],
            [3, 4, 7],
        ];
        m
    }

    #[test]
    fn clean_cube_has_no_defects() {
        let r = analyze_closure(&cube(0.0, 10.0));
        assert!(r.is_clean(), "{r:?}");
    }

    #[test]
    fn missing_face_gives_free_edges() {
        let mut m = cube(0.0, 10.0);
        m.triangles.pop();
        let r = analyze_closure(&m);
        assert!(r.free_edges > 0 && r.free_edge_center.is_some(), "{r:?}");
        assert!(!r.is_clean());
    }

    #[test]
    fn flipped_cube_is_inverted() {
        let mut m = cube(0.0, 10.0);
        for t in &mut m.triangles {
            t.swap(1, 2);
        }
        let r = analyze_closure(&m);
        assert!(r.inverted, "{r:?}");
        assert_eq!(r.incoherent_edges, 0);
    }

    #[test]
    fn one_flipped_face_is_incoherent() {
        let mut m = cube(0.0, 10.0);
        m.triangles[0].swap(1, 2);
        let r = analyze_closure(&m);
        assert!(r.incoherent_edges > 0, "{r:?}");
    }

    #[test]
    fn tiny_triangle_is_degenerate() {
        let mut m = cube(0.0, 10.0);
        let n = m.vertices.len() as u32;
        m.vertices.push(Vec3::new(0.0, 0.0, 0.0));
        m.vertices.push(Vec3::new(1e-6, 0.0, 0.0));
        m.vertices.push(Vec3::new(0.0, 1e-6, 0.0));
        m.triangles.push([n, n + 1, n + 2]);
        let r = analyze_closure(&m);
        assert!(r.degenerate_triangles >= 1, "{r:?}");
    }

    #[test]
    fn overlapping_cubes_self_intersect() {
        let a = cube(0.0, 10.0);
        let b = cube(5.0, 10.0);
        let mut m = a.clone();
        let n = m.vertices.len() as u32;
        m.vertices.extend(b.vertices.iter().copied());
        m.triangles
            .extend(b.triangles.iter().map(|t| [t[0] + n, t[1] + n, t[2] + n]));
        let r = analyze_closure(&m);
        assert!(r.self_intersections > 0, "{r:?}");
        assert!(r.self_intersection_center.is_some());
    }

    #[test]
    fn separate_cubes_do_not_intersect() {
        let a = cube(0.0, 10.0);
        let b = cube(20.0, 10.0);
        let mut m = a.clone();
        let n = m.vertices.len() as u32;
        m.vertices.extend(b.vertices.iter().copied());
        m.triangles
            .extend(b.triangles.iter().map(|t| [t[0] + n, t[1] + n, t[2] + n]));
        let r = analyze_closure(&m);
        assert_eq!(r.self_intersections, 0, "{r:?}");
        assert!(r.is_clean());
    }
}
