// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Involucro convesso 3D di una nuvola di punti (`hull([[x, y, z], ...])`).
//!
//! Algoritmo incrementale deterministico: simplesso iniziale, poi ogni punto
//! esterno rimuove la regione visibile (connessa, a partire dalla faccia piu'
//! lontana) e la ricuce con un ventaglio di facce. I punti coplanari a una
//! faccia o interni non diventano vertici. L'output e' una lista di vertici e
//! triangoli con orientamento antiorario visto dall'esterno, la stessa
//! convenzione di `polyhedron`.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Risultato: vertici usati (nell'ordine di prima comparsa) e triangoli.
pub struct Hull3 {
    pub vertices: Vec<[f64; 3]>,
    pub triangles: Vec<[u32; 3]>,
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn norm(a: [f64; 3]) -> f64 {
    dot(a, a).sqrt()
}

#[derive(Clone, Copy)]
struct Face {
    v: [u32; 3],
    n: [f64; 3], // normale unitaria verso l'esterno
    d: f64,      // piano: n . x = d
}

fn make_face(pts: &[[f64; 3]], a: u32, b: u32, c: u32) -> Option<Face> {
    let (pa, pb, pc) = (pts[a as usize], pts[b as usize], pts[c as usize]);
    let n = cross(sub(pb, pa), sub(pc, pa));
    let len = norm(n);
    if len < 1e-300 {
        return None;
    }
    let n = [n[0] / len, n[1] / len, n[2] / len];
    Some(Face {
        v: [a, b, c],
        n,
        d: dot(n, pa),
    })
}

/// Calcola l'involucro convesso; `Err` se i punti sono meno di 4, non finiti o complanari.
pub fn convex_hull(points: &[[f64; 3]]) -> Result<Hull3, String> {
    if points.len() < 4 {
        return Err("`hull` needs at least 4 points".into());
    }
    if points.iter().any(|p| p.iter().any(|x| !x.is_finite())) {
        return Err("`hull` point coordinates must be finite".into());
    }
    let mut lo = points[0];
    let mut hi = points[0];
    for p in points {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    let extent = (0..3).map(|k| hi[k] - lo[k]).fold(0.0_f64, f64::max);
    if extent <= 0.0 {
        return Err("`hull` points are all identical".into());
    }
    let eps = extent * 1e-9;

    // Fonde i punti quasi coincidenti (entro 1e-6 dell'estensione): evita superfici aperte
    // quando due punti di una stessa sezione differiscono solo per rumore numerico.
    let weld = extent * 1e-6;
    let mut seen: BTreeSet<(i64, i64, i64)> = BTreeSet::new();
    let mut welded: Vec<[f64; 3]> = Vec::with_capacity(points.len());
    for p in points {
        let key = (
            (p[0] / weld).round() as i64,
            (p[1] / weld).round() as i64,
            (p[2] / weld).round() as i64,
        );
        if seen.insert(key) {
            welded.push(*p);
        }
    }
    let points: &[[f64; 3]] = &welded;
    if points.len() < 4 {
        return Err("`hull` needs at least 4 distinct points".into());
    }

    // Se la tolleranza stretta lascia una superficie aperta (rumore numerico su sezioni quasi
    // complanari), si riprova con tolleranze piu' larghe.
    let mut last = String::new();
    for mult in [1.0, 1e2, 1e4] {
        match build(points, eps * mult) {
            Ok(h) => return Ok(h),
            Err(e) => last = e,
        }
    }
    Err(last)
}

fn build(points: &[[f64; 3]], eps: f64) -> Result<Hull3, String> {
    // Simplesso iniziale: estremi in x, poi il punto piu' lontano dalla retta, poi dal piano.
    let mut i0 = 0usize;
    let mut i1 = 0usize;
    for (i, p) in points.iter().enumerate() {
        if p[0] < points[i0][0] {
            i0 = i;
        }
        if p[0] > points[i1][0] {
            i1 = i;
        }
    }
    if i0 == i1 {
        i1 = (0..points.len())
            .max_by(|&a, &b| {
                norm(sub(points[a], points[i0])).total_cmp(&norm(sub(points[b], points[i0])))
            })
            .unwrap();
    }
    let dir = sub(points[i1], points[i0]);
    let dlen = norm(dir);
    if dlen <= eps {
        return Err("`hull` points are all identical".into());
    }
    let mut i2 = usize::MAX;
    let mut best = eps;
    for (i, p) in points.iter().enumerate() {
        let dist = norm(cross(sub(*p, points[i0]), dir)) / dlen;
        if dist > best {
            best = dist;
            i2 = i;
        }
    }
    if i2 == usize::MAX {
        return Err("`hull` points are collinear: it needs a volume".into());
    }
    let base_n = cross(sub(points[i1], points[i0]), sub(points[i2], points[i0]));
    let base_len = norm(base_n);
    let mut i3 = usize::MAX;
    let mut best = eps;
    for (i, p) in points.iter().enumerate() {
        let dist = (dot(base_n, sub(*p, points[i0])) / base_len).abs();
        if dist > best {
            best = dist;
            i3 = i;
        }
    }
    if i3 == usize::MAX {
        return Err("`hull` points are coplanar: it needs a volume".into());
    }

    let (a, b, c, d) = (i0 as u32, i1 as u32, i2 as u32, i3 as u32);
    let centroid = {
        let mut s = [0.0; 3];
        for &i in &[a, b, c, d] {
            for k in 0..3 {
                s[k] += points[i as usize][k] / 4.0;
            }
        }
        s
    };
    let mut faces: Vec<Face> = Vec::new();
    for tri in [[a, b, c], [a, b, d], [a, c, d], [b, c, d]] {
        let mut f = make_face(points, tri[0], tri[1], tri[2]).ok_or("`hull` degenerate start")?;
        if dot(f.n, centroid) - f.d > 0.0 {
            f = make_face(points, tri[0], tri[2], tri[1]).ok_or("`hull` degenerate start")?;
        }
        faces.push(f);
    }

    let seeds = [a, b, c, d];
    for (i, p) in points.iter().enumerate() {
        let i = i as u32;
        if seeds.contains(&i) {
            continue;
        }
        // Faccia visibile piu' lontana.
        let mut start: Option<(usize, f64)> = None;
        for (fi, f) in faces.iter().enumerate() {
            let dist = dot(f.n, *p) - f.d;
            if dist > eps && start.is_none_or(|(_, bd)| dist > bd) {
                start = Some((fi, dist));
            }
        }
        let Some((start, _)) = start else { continue };

        // Adiacenza spigolo orientato -> faccia.
        let mut edge_face: BTreeMap<(u32, u32), usize> = BTreeMap::new();
        for (fi, f) in faces.iter().enumerate() {
            for k in 0..3 {
                edge_face.insert((f.v[k], f.v[(k + 1) % 3]), fi);
            }
        }
        // Regione visibile connessa.
        let mut visible: BTreeSet<usize> = BTreeSet::new();
        let mut queue = VecDeque::new();
        visible.insert(start);
        queue.push_back(start);
        while let Some(fi) = queue.pop_front() {
            let f = faces[fi];
            for k in 0..3 {
                let (u, w) = (f.v[k], f.v[(k + 1) % 3]);
                if let Some(&nb) = edge_face.get(&(w, u))
                    && !visible.contains(&nb)
                    && dot(faces[nb].n, *p) - faces[nb].d > eps
                {
                    visible.insert(nb);
                    queue.push_back(nb);
                }
            }
        }
        // Orizzonte: spigoli delle facce visibili il cui opposto non e' visibile.
        let mut horizon: Vec<(u32, u32)> = Vec::new();
        for &fi in &visible {
            let f = faces[fi];
            for k in 0..3 {
                let (u, w) = (f.v[k], f.v[(k + 1) % 3]);
                match edge_face.get(&(w, u)) {
                    Some(nb) if visible.contains(nb) => {}
                    _ => horizon.push((u, w)),
                }
            }
        }
        let mut next: Vec<Face> = faces
            .iter()
            .enumerate()
            .filter(|(fi, _)| !visible.contains(fi))
            .map(|(_, f)| *f)
            .collect();
        for (u, w) in horizon {
            if let Some(f) = make_face(points, u, w, i) {
                next.push(f);
            }
        }
        faces = next;
    }

    // Verifica di chiusura: ogni spigolo orientato ha il suo opposto, una volta sola.
    let mut edges: BTreeMap<(u32, u32), u32> = BTreeMap::new();
    for f in &faces {
        for k in 0..3 {
            *edges.entry((f.v[k], f.v[(k + 1) % 3])).or_default() += 1;
        }
    }
    for (&(u, w), &n) in &edges {
        if n != 1 || edges.get(&(w, u)) != Some(&1) {
            return Err("`hull` produced an open surface (points too close to degenerate)".into());
        }
    }

    // Ricompatta i vertici realmente usati.
    let mut remap: BTreeMap<u32, u32> = BTreeMap::new();
    let mut vertices = Vec::new();
    let mut triangles = Vec::with_capacity(faces.len());
    for f in &faces {
        let mut t = [0u32; 3];
        for k in 0..3 {
            let id = *remap.entry(f.v[k]).or_insert_with(|| {
                vertices.push(points[f.v[k] as usize]);
                (vertices.len() - 1) as u32
            });
            t[k] = id;
        }
        triangles.push(t);
    }
    Ok(Hull3 {
        vertices,
        triangles,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn volume(h: &Hull3) -> f64 {
        h.triangles
            .iter()
            .map(|t| {
                let (a, b, c) = (
                    h.vertices[t[0] as usize],
                    h.vertices[t[1] as usize],
                    h.vertices[t[2] as usize],
                );
                dot(a, cross(b, c)) / 6.0
            })
            .sum()
    }

    #[test]
    fn tetrahedron() {
        let h = convex_hull(&[
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [0.0, 10.0, 0.0],
            [0.0, 0.0, 10.0],
        ])
        .unwrap();
        assert_eq!(h.triangles.len(), 4);
        assert!((volume(&h) - 1000.0 / 6.0).abs() < 1e-9);
    }

    #[test]
    fn cube_ignores_interior_and_face_points() {
        let mut pts = Vec::new();
        for x in [0.0, 10.0] {
            for y in [0.0, 10.0] {
                for z in [0.0, 10.0] {
                    pts.push([x, y, z]);
                }
            }
        }
        pts.push([5.0, 5.0, 5.0]); // interno
        pts.push([5.0, 5.0, 10.0]); // sulla faccia
        pts.push([0.0, 5.0, 5.0]); // sulla faccia
        let h = convex_hull(&pts).unwrap();
        assert_eq!(h.vertices.len(), 8);
        assert!((volume(&h) - 1000.0).abs() < 1e-9);
    }

    #[test]
    fn stacked_rings_like_a_head() {
        // Anelli complanari a quote diverse: caso tipico delle sezioni a griglia.
        let mut pts = Vec::new();
        for (z, r) in [(0.0, 10.0), (5.0, 12.0), (10.0, 8.0)] {
            for k in 0..32 {
                let a = k as f64 * std::f64::consts::TAU / 32.0;
                pts.push([r * a.cos(), r * a.sin(), z]);
            }
        }
        let h = convex_hull(&pts).unwrap();
        assert!(volume(&h) > 0.0);
        let again = convex_hull(&pts).unwrap();
        assert_eq!(h.triangles, again.triangles); // deterministico
    }

    #[test]
    fn rejects_flat_and_short_inputs() {
        assert!(convex_hull(&[[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]).is_err());
        let flat = [
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 1.0],
            [0.0, 1.0, 1.0],
            [1.0, 1.0, 1.0],
        ];
        assert!(convex_hull(&flat).is_err());
    }
}
