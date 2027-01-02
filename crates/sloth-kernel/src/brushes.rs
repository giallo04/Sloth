// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M3 T5: pennelli a falloff compatto (Wendland C2 / smoothstep) con supporto rigorosamente
//! nullo oltre il raggio `r`, registro ordinato delle operazioni, suddivisione Catmull-Clark
//! con crease e `loft` con ricampionamento automatico.

use std::collections::{BTreeMap, BTreeSet};

use crate::KernelError;
use crate::mesh::{Mesh, Vec3};

/// Funzione di falloff compatto **Wendland C2**: esattamente 0 per `d >= r`, 1 per `d = 0`.
#[inline]
pub fn wendland_c2(dist: f64, radius: f64) -> f64 {
    if radius <= 0.0 || dist >= radius {
        return 0.0;
    }
    let q = (dist / radius).max(0.0);
    let t = 1.0 - q;
    let t2 = t * t;
    t2 * t2 * (4.0 * q + 1.0)
}

/// Pennelli supportati (`B5`).
#[derive(Debug, Clone, PartialEq)]
pub enum BrushOp {
    Pull {
        center: Vec3,
        delta: Vec3,
        radius: f64,
    },
    Pinch {
        center: Vec3,
        strength: f64,
        radius: f64,
    },
    Smooth {
        center: Vec3,
        strength: f64,
        radius: f64,
        iterations: usize,
    },
    Inflate {
        center: Vec3,
        amount_mm: f64,
        radius: f64,
    },
}

/// Report ordinato delle operazioni di pennello applicate.
#[derive(Debug, Clone, Default)]
pub struct BrushReport {
    pub applied_order: Vec<String>,
}

fn vertex_normals(mesh: &Mesh) -> Vec<Vec3> {
    let mut normals = vec![Vec3::new(0.0, 0.0, 0.0); mesh.vertices.len()];
    for tri in &mesh.triangles {
        let a = mesh.vertices[tri[0] as usize];
        let b = mesh.vertices[tri[1] as usize];
        let c = mesh.vertices[tri[2] as usize];
        let ab = Vec3::new(b.x - a.x, b.y - a.y, b.z - a.z);
        let ac = Vec3::new(c.x - a.x, c.y - a.y, c.z - a.z);
        let n = Vec3::new(
            ab.y * ac.z - ab.z * ac.y,
            ab.z * ac.x - ab.x * ac.z,
            ab.x * ac.y - ab.y * ac.x,
        );
        for &idx in tri {
            normals[idx as usize].x += n.x;
            normals[idx as usize].y += n.y;
            normals[idx as usize].z += n.z;
        }
    }
    for n in &mut normals {
        let l = (n.x * n.x + n.y * n.y + n.z * n.z).sqrt();
        if l > 1e-12 {
            n.x /= l;
            n.y /= l;
            n.z /= l;
        } else {
            *n = Vec3::new(0.0, 0.0, 1.0);
        }
    }
    normals
}

fn dist(a: Vec3, b: Vec3) -> f64 {
    ((a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.z - b.z).powi(2)).sqrt()
}

/// Applica una sequenza ordinata di pennelli registrando l'ordine esatto nel `BrushReport`.
pub fn apply_brushes(mesh: &Mesh, ops: &[BrushOp]) -> Result<(Mesh, BrushReport), KernelError> {
    let mut verts = mesh.vertices.clone();
    let tris = mesh.triangles.clone();
    let mut report = BrushReport::default();

    for op in ops {
        match op {
            BrushOp::Pull {
                center,
                delta,
                radius,
            } => {
                if *radius <= 0.0 || !radius.is_finite() {
                    return Err(KernelError::InvalidDimensions("pull radius must be > 0"));
                }
                for v in &mut verts {
                    let w = wendland_c2(dist(*v, *center), *radius);
                    if w > 0.0 {
                        v.x += delta.x * w;
                        v.y += delta.y * w;
                        v.z += delta.z * w;
                    }
                }
                report.applied_order.push(format!("pull(r={radius:.2})"));
            }
            BrushOp::Pinch {
                center,
                strength,
                radius,
            } => {
                if *radius <= 0.0 || !radius.is_finite() {
                    return Err(KernelError::InvalidDimensions("pinch radius must be > 0"));
                }
                let s = strength.clamp(-1.0, 1.0);
                for v in &mut verts {
                    let w = wendland_c2(dist(*v, *center), *radius);
                    if w > 0.0 {
                        let k = s * w;
                        v.x += (center.x - v.x) * k;
                        v.y += (center.y - v.y) * k;
                        v.z += (center.z - v.z) * k;
                    }
                }
                report.applied_order.push(format!("pinch(r={radius:.2})"));
            }
            BrushOp::Smooth {
                center,
                strength,
                radius,
                iterations,
            } => {
                if *radius <= 0.0 || !radius.is_finite() {
                    return Err(KernelError::InvalidDimensions("smooth radius must be > 0"));
                }
                let mut adj: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); verts.len()];
                for tri in &tris {
                    let [a, b, c] = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
                    adj[a].insert(b);
                    adj[a].insert(c);
                    adj[b].insert(a);
                    adj[b].insert(c);
                    adj[c].insert(a);
                    adj[c].insert(b);
                }
                let s = strength.clamp(0.0, 1.0);
                for _ in 0..(*iterations).max(1) {
                    let prev = verts.clone();
                    for (i, v) in verts.iter_mut().enumerate() {
                        let w = wendland_c2(dist(prev[i], *center), *radius);
                        if w <= 0.0 || adj[i].is_empty() {
                            continue;
                        }
                        let mut avg = Vec3::new(0.0, 0.0, 0.0);
                        for &nb in &adj[i] {
                            avg.x += prev[nb].x;
                            avg.y += prev[nb].y;
                            avg.z += prev[nb].z;
                        }
                        let inv = 1.0 / adj[i].len() as f64;
                        let k = s * w;
                        v.x += (avg.x * inv - prev[i].x) * k;
                        v.y += (avg.y * inv - prev[i].y) * k;
                        v.z += (avg.z * inv - prev[i].z) * k;
                    }
                }
                report.applied_order.push(format!("smooth(r={radius:.2})"));
            }
            BrushOp::Inflate {
                center,
                amount_mm,
                radius,
            } => {
                if *radius <= 0.0 || !radius.is_finite() {
                    return Err(KernelError::InvalidDimensions("inflate radius must be > 0"));
                }
                let cur = Mesh::new(verts.clone(), tris.clone());
                let normals = vertex_normals(&cur);
                for (i, v) in verts.iter_mut().enumerate() {
                    let w = wendland_c2(dist(*v, *center), *radius);
                    if w > 0.0 {
                        let d = amount_mm * w;
                        v.x += normals[i].x * d;
                        v.y += normals[i].y * d;
                        v.z += normals[i].z * d;
                    }
                }
                report.applied_order.push(format!("inflate(r={radius:.2})"));
            }
        }
    }

    Ok((Mesh::new(verts, tris), report))
}

#[inline]
fn edge_key(a: u32, b: u32) -> (u32, u32) {
    if a < b { (a, b) } else { (b, a) }
}

/// Un passo deterministico di suddivisione **Catmull-Clark** su una mesh di quad con supporto `crease`.
pub fn catmull_clark_subdivide_quads(
    vertices: &[Vec3],
    quads: &[[u32; 4]],
    crease_edges: &BTreeSet<(u32, u32)>,
) -> (Vec<Vec3>, Vec<[u32; 4]>) {
    let nv = vertices.len();
    let nf = quads.len();

    // 1. Face points
    let mut face_pts = Vec::with_capacity(nf);
    for q in quads {
        let mut s = [0.0f64; 3];
        for &vid in q {
            let v = vertices[vid as usize];
            s[0] += v.x;
            s[1] += v.y;
            s[2] += v.z;
        }
        face_pts.push(Vec3::new(s[0] * 0.25, s[1] * 0.25, s[2] * 0.25));
    }

    // 2. Incidenza spigoli -> facce (BTreeMap per ordine deterministico)
    let mut edge_faces: BTreeMap<(u32, u32), Vec<usize>> = BTreeMap::new();
    let mut vert_faces: Vec<Vec<usize>> = vec![Vec::new(); nv];
    let mut vert_edges: Vec<BTreeSet<u32>> = vec![BTreeSet::new(); nv];

    for (fi, q) in quads.iter().enumerate() {
        for k in 0..4 {
            let a = q[k];
            let b = q[(k + 1) % 4];
            edge_faces.entry(edge_key(a, b)).or_default().push(fi);
            vert_faces[a as usize].push(fi);
            vert_edges[a as usize].insert(b);
            vert_edges[b as usize].insert(a);
        }
    }

    // 3. Nuovi vertici: originali + face_pts + edge_pts
    let mut new_verts = vec![Vec3::new(0.0, 0.0, 0.0); nv];
    let mut edge_vid: BTreeMap<(u32, u32), u32> = BTreeMap::new();
    let mut edge_pts = Vec::with_capacity(edge_faces.len());

    let face_base = nv as u32;
    let edge_base = (nv + nf) as u32;

    for (&(a, b), faces) in &edge_faces {
        let va = vertices[a as usize];
        let vb = vertices[b as usize];
        let is_crease = crease_edges.contains(&(a, b)) || faces.len() != 2;
        let ep = if is_crease {
            Vec3::new(
                0.5 * (va.x + vb.x),
                0.5 * (va.y + vb.y),
                0.5 * (va.z + vb.z),
            )
        } else {
            let f0 = face_pts[faces[0]];
            let f1 = face_pts[faces[1]];
            Vec3::new(
                0.25 * (va.x + vb.x + f0.x + f1.x),
                0.25 * (va.y + vb.y + f0.y + f1.y),
                0.25 * (va.z + vb.z + f0.z + f1.z),
            )
        };
        edge_vid.insert((a, b), edge_base + edge_pts.len() as u32);
        edge_pts.push(ep);
    }

    // 4. Aggiornamento vertici originali (regola Catmull-Clark + crease).
    for (vi, &v) in vertices.iter().enumerate() {
        let mut sharp_neighbors = Vec::new();
        for &nb in &vert_edges[vi] {
            let ek = edge_key(vi as u32, nb);
            let faces = &edge_faces[&ek];
            if crease_edges.contains(&ek) || faces.len() != 2 {
                sharp_neighbors.push(nb);
            }
        }
        if sharp_neighbors.len() >= 2 {
            // Regola crease: (6*v + n0 + n1) / 8 o corner se >=3.
            if sharp_neighbors.len() >= 3 {
                new_verts[vi] = v;
            } else {
                let n0 = vertices[sharp_neighbors[0] as usize];
                let n1 = vertices[sharp_neighbors[1] as usize];
                new_verts[vi] = Vec3::new(
                    (6.0 * v.x + n0.x + n1.x) / 8.0,
                    (6.0 * v.y + n0.y + n1.y) / 8.0,
                    (6.0 * v.z + n0.z + n1.z) / 8.0,
                );
            }
            continue;
        }

        let n = vert_faces[vi].len() as f64;
        if n < 1.0 {
            new_verts[vi] = v;
            continue;
        }
        let mut f_avg = [0.0f64; 3];
        for &fi in &vert_faces[vi] {
            f_avg[0] += face_pts[fi].x;
            f_avg[1] += face_pts[fi].y;
            f_avg[2] += face_pts[fi].z;
        }
        f_avg[0] /= n;
        f_avg[1] /= n;
        f_avg[2] /= n;

        let mut r_avg = [0.0f64; 3];
        let ne = vert_edges[vi].len() as f64;
        for &nb in &vert_edges[vi] {
            let vn = vertices[nb as usize];
            r_avg[0] += 0.5 * (v.x + vn.x);
            r_avg[1] += 0.5 * (v.y + vn.y);
            r_avg[2] += 0.5 * (v.z + vn.z);
        }
        r_avg[0] /= ne;
        r_avg[1] /= ne;
        r_avg[2] /= ne;

        new_verts[vi] = Vec3::new(
            (f_avg[0] + 2.0 * r_avg[0] + (n - 3.0) * v.x) / n,
            (f_avg[1] + 2.0 * r_avg[1] + (n - 3.0) * v.y) / n,
            (f_avg[2] + 2.0 * r_avg[2] + (n - 3.0) * v.z) / n,
        );
    }

    new_verts.extend(face_pts);
    new_verts.extend(edge_pts);

    // 5. Emissione nuovi quad (4 per quad originale).
    let mut new_quads = Vec::with_capacity(nf * 4);
    for (fi, q) in quads.iter().enumerate() {
        let fv = face_base + fi as u32;
        for k in 0..4 {
            let v = q[k];
            let next = q[(k + 1) % 4];
            let prev = q[(k + 3) % 4];
            let e_next = edge_vid[&edge_key(v, next)];
            let e_prev = edge_vid[&edge_key(prev, v)];
            new_quads.push([v, e_next, fv, e_prev]);
        }
    }
    (new_verts, new_quads)
}

/// Converte quad orientati in una `Mesh` chiusa di triangoli.
pub fn quads_to_mesh(vertices: Vec<Vec3>, quads: &[[u32; 4]]) -> Mesh {
    let mut triangles = Vec::with_capacity(quads.len() * 2);
    for q in quads {
        triangles.push([q[0], q[1], q[2]]);
        triangles.push([q[0], q[2], q[3]]);
    }
    let mut m = Mesh::new(vertices, triangles);
    if m.signed_volume_mm3() < 0.0 {
        for tri in &mut m.triangles {
            tri.swap(1, 2);
        }
    }
    m
}

/// Ricampiona un anello 3D chiuso a `count` vertici equi-spaziati.
pub fn resample_ring_3d(ring: &[Vec3], count: usize) -> Vec<Vec3> {
    if ring.is_empty() {
        return vec![Vec3::new(0.0, 0.0, 0.0); count];
    }
    let m = ring.len();
    let mut cum = vec![0.0f64; m + 1];
    for i in 0..m {
        cum[i + 1] = cum[i] + dist(ring[i], ring[(i + 1) % m]);
    }
    let total = cum[m];
    if total < 1e-12 {
        return vec![ring[0]; count];
    }
    let mut out = Vec::with_capacity(count);
    for k in 0..count {
        let s = (k as f64 / count as f64) * total;
        let mut idx = 0;
        while idx + 1 < m && cum[idx + 1] < s {
            idx += 1;
        }
        let seg = (cum[idx + 1] - cum[idx]).max(1e-12);
        let t = ((s - cum[idx]) / seg).clamp(0.0, 1.0);
        let a = ring[idx];
        let b = ring[(idx + 1) % m];
        out.push(Vec3::new(
            a.x + (b.x - a.x) * t,
            a.y + (b.y - a.y) * t,
            a.z + (b.z - a.z) * t,
        ));
    }
    out
}

/// `loft` chiuso tra sezioni orientate anche con numero di punti diverso.
pub fn loft_resampling(sections: &[Vec<Vec3>]) -> Result<Mesh, KernelError> {
    if sections.len() < 2 {
        return Err(KernelError::InvalidDimensions(
            "loft richiede almeno 2 sezioni",
        ));
    }
    let target = sections.iter().map(|s| s.len()).max().unwrap_or(0).max(3);
    let rings: Vec<Vec<Vec3>> = sections
        .iter()
        .map(|s| {
            if s.len() == target {
                s.clone()
            } else {
                resample_ring_3d(s, target)
            }
        })
        .collect();

    let mut vertices = Vec::with_capacity(rings.len() * target + 2);
    for r in &rings {
        vertices.extend_from_slice(r);
    }
    let mut triangles = Vec::new();
    for r in 0..rings.len() - 1 {
        let b0 = (r * target) as u32;
        let b1 = ((r + 1) * target) as u32;
        for k in 0..target {
            let kn = (k + 1) % target;
            triangles.push([b0 + k as u32, b0 + kn as u32, b1 + kn as u32]);
            triangles.push([b0 + k as u32, b1 + kn as u32, b1 + k as u32]);
        }
    }
    let bot_c = vertices.len() as u32;
    let avg = |r: &[Vec3]| {
        let mut s = [0.0; 3];
        for v in r {
            s[0] += v.x;
            s[1] += v.y;
            s[2] += v.z;
        }
        let inv = 1.0 / r.len() as f64;
        Vec3::new(s[0] * inv, s[1] * inv, s[2] * inv)
    };
    vertices.push(avg(&rings[0]));
    for k in 0..target {
        triangles.push([bot_c, ((k + 1) % target) as u32, k as u32]);
    }
    let top_base = ((rings.len() - 1) * target) as u32;
    let top_c = vertices.len() as u32;
    vertices.push(avg(rings.last().unwrap()));
    for k in 0..target {
        triangles.push([
            top_c,
            top_base + k as u32,
            top_base + ((k + 1) % target) as u32,
        ]);
    }

    let mut mesh = Mesh::new(vertices, triangles);
    if mesh.signed_volume_mm3() < 0.0 {
        for tri in &mut mesh.triangles {
            tri.swap(1, 2);
        }
    }
    Ok(mesh)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t5_pull_falloff_exact_zero_beyond_radius_and_order_logged() {
        assert_eq!(wendland_c2(10.0, 10.0), 0.0);
        assert_eq!(wendland_c2(12.0, 10.0), 0.0);
        assert!((wendland_c2(0.0, 10.0) - 1.0).abs() < 1e-12);

        let cube = crate::primitives::tessellate_box(20.0, 20.0, 20.0, true);
        let center = cube.vertices[0];
        let (deformed, report) = apply_brushes(
            &cube,
            &[
                BrushOp::Pull {
                    center,
                    delta: Vec3::new(2.0, 0.0, 0.0),
                    radius: 9.0,
                },
                BrushOp::Inflate {
                    center,
                    amount_mm: 0.5,
                    radius: 9.0,
                },
            ],
        )
        .unwrap();

        assert_eq!(report.applied_order.len(), 2);
        assert!(report.applied_order[0].starts_with("pull"));
        assert!(report.applied_order[1].starts_with("inflate"));

        for (a, b) in cube.vertices.iter().zip(deformed.vertices.iter()) {
            if dist(*a, center) >= 9.0 {
                assert_eq!(a.x, b.x);
                assert_eq!(a.y, b.y);
                assert_eq!(a.z, b.z);
            }
        }
    }

    #[test]
    fn t5_catmull_clark_closed_cube_with_crease() {
        let verts = vec![
            Vec3::new(-1.0, -1.0, -1.0),
            Vec3::new(1.0, -1.0, -1.0),
            Vec3::new(1.0, 1.0, -1.0),
            Vec3::new(-1.0, 1.0, -1.0),
            Vec3::new(-1.0, -1.0, 1.0),
            Vec3::new(1.0, -1.0, 1.0),
            Vec3::new(1.0, 1.0, 1.0),
            Vec3::new(-1.0, 1.0, 1.0),
        ];
        let quads = vec![
            [0, 3, 2, 1],
            [4, 5, 6, 7],
            [0, 1, 5, 4],
            [2, 3, 7, 6],
            [1, 2, 6, 5],
            [3, 0, 4, 7],
        ];
        let mut creases = BTreeSet::new();
        creases.insert((4, 5));
        creases.insert((5, 6));
        let (nv, nq) = catmull_clark_subdivide_quads(&verts, &quads, &creases);
        assert_eq!(nq.len(), 24);
        let mesh = quads_to_mesh(nv, &nq);
        assert!(mesh.check_manifold().is_valid_solid());
    }

    #[test]
    fn t5_loft_resampling_different_counts_is_closed() {
        let s0 = vec![
            Vec3::new(-5.0, -5.0, 0.0),
            Vec3::new(5.0, -5.0, 0.0),
            Vec3::new(5.0, 5.0, 0.0),
            Vec3::new(-5.0, 5.0, 0.0),
        ];
        let s1: Vec<Vec3> = (0..8)
            .map(|k| {
                let a = (k as f64 / 8.0) * std::f64::consts::TAU;
                Vec3::new(a.cos() * 4.0, a.sin() * 4.0, 10.0)
            })
            .collect();
        let mesh = loft_resampling(&[s0, s1]).unwrap();
        assert!(mesh.check_manifold().is_valid_solid());
    }
}
