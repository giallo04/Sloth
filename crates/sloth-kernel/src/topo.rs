// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-45: Operazioni topologiche su `Mesh` (`separate_components`, `fill_hole`, `repair_mesh`, `bridge`).

use crate::KernelError;
use crate::mesh::{Mesh, Vec3};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

/// Separa una `Mesh` nelle sue componenti connesse, ordinate deterministicamente per AABB `min`.
pub fn separate_components_mesh(m: &Mesh) -> Vec<Mesh> {
    let nt = m.triangles.len();
    if nt == 0 {
        return Vec::new();
    }
    let mut v2t: Vec<Vec<usize>> = vec![Vec::new(); m.vertices.len()];
    for (ti, &[a, b, c]) in m.triangles.iter().enumerate() {
        v2t[a as usize].push(ti);
        v2t[b as usize].push(ti);
        v2t[c as usize].push(ti);
    }
    let mut visited = vec![false; nt];
    let mut out: Vec<(Mesh, [f64; 3])> = Vec::new();
    let mut queue = VecDeque::new();

    for start in 0..nt {
        if visited[start] {
            continue;
        }
        visited[start] = true;
        queue.push_back(start);
        let mut comp_tris = Vec::new();
        while let Some(ti) = queue.pop_front() {
            comp_tris.push(ti);
            for &vi in &m.triangles[ti] {
                for &adj in &v2t[vi as usize] {
                    if !visited[adj] {
                        visited[adj] = true;
                        queue.push_back(adj);
                    }
                }
            }
        }
        let mut vmap: HashMap<u32, u32> = HashMap::new();
        let mut verts = Vec::new();
        let mut tris = Vec::with_capacity(comp_tris.len());
        let mut bmin = [f64::INFINITY; 3];
        for &ti in &comp_tris {
            let tri = m.triangles[ti];
            let mut ntri = [0u32; 3];
            for k in 0..3 {
                let old = tri[k];
                let nv = *vmap.entry(old).or_insert_with(|| {
                    let id = verts.len() as u32;
                    let p = m.vertices[old as usize];
                    if p.x < bmin[0] {
                        bmin[0] = p.x;
                    }
                    if p.y < bmin[1] {
                        bmin[1] = p.y;
                    }
                    if p.z < bmin[2] {
                        bmin[2] = p.z;
                    }
                    verts.push(p);
                    id
                });
                ntri[k] = nv;
            }
            tris.push(ntri);
        }
        let mut sub = Mesh::new(verts, tris);
        if !m.regions.is_empty() && m.regions.len() == nt {
            sub.regions = comp_tris.iter().map(|&ti| m.regions[ti]).collect();
        }
        out.push((sub, bmin));
    }

    out.sort_by(|a, b| {
        a.1[0]
            .partial_cmp(&b.1[0])
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                a.1[1]
                    .partial_cmp(&b.1[1])
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| {
                a.1[2]
                    .partial_cmp(&b.1[2])
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });
    out.into_iter().map(|(mesh, _)| mesh).collect()
}

/// Tappa tutti i cicli di boundary edges della mesh (`fill_hole` / `cap`).
pub fn fill_holes_mesh(m: &Mesh) -> Result<Mesh, KernelError> {
    let mut directed: HashSet<(u32, u32)> = HashSet::with_capacity(m.triangles.len() * 3);
    for &[a, b, c] in &m.triangles {
        directed.insert((a, b));
        directed.insert((b, c));
        directed.insert((c, a));
    }
    // Un bordo aperto ha (u, v) presente ma (v, u) assente.
    // Il triangolo di chiusura deve avere il verso opposto (v -> u).
    let mut next_map: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for &(u, v) in &directed {
        if !directed.contains(&(v, u)) {
            next_map.entry(v).or_default().push(u);
        }
    }
    if next_map.is_empty() {
        return Ok(m.clone());
    }

    let mut verts = m.vertices.clone();
    let mut tris = m.triangles.clone();
    let mut regions = m.regions.clone();
    let default_reg = regions.first().copied().unwrap_or(0);

    while let Some(&start) = next_map.keys().next() {
        let mut loop_v = vec![start];
        let mut cur = start;
        let mut guard = 0usize;
        loop {
            guard += 1;
            if guard > m.vertices.len() + 4 {
                break;
            }
            let Some(list) = next_map.get_mut(&cur) else {
                break;
            };
            if list.is_empty() {
                next_map.remove(&cur);
                break;
            }
            let nxt = list.remove(0);
            if list.is_empty() {
                next_map.remove(&cur);
            }
            if nxt == start {
                break;
            }
            loop_v.push(nxt);
            cur = nxt;
        }
        if loop_v.len() < 3 {
            continue;
        }
        if loop_v.len() == 3 {
            tris.push([loop_v[0], loop_v[1], loop_v[2]]);
            if !regions.is_empty() {
                regions.push(default_reg);
            }
            continue;
        }
        let mut cx = 0.0;
        let mut cy = 0.0;
        let mut cz = 0.0;
        for &vi in &loop_v {
            let p = verts[vi as usize];
            cx += p.x;
            cy += p.y;
            cz += p.z;
        }
        let n = loop_v.len() as f64;
        let cid = verts.len() as u32;
        verts.push(Vec3::new(cx / n, cy / n, cz / n));
        for i in 0..loop_v.len() {
            let a = loop_v[i];
            let b = loop_v[(i + 1) % loop_v.len()];
            tris.push([a, b, cid]);
            if !regions.is_empty() {
                regions.push(default_reg);
            }
        }
    }

    let mut out = Mesh::new(verts, tris);
    out.regions = regions;
    Ok(out)
}

/// Ripara una mesh: salda vertici vicini, rimuove triangoli degeneri/duplicati, tappa buchi
/// e assicura orientamento uscente (volume > 0).
pub fn repair_mesh(m: &Mesh) -> Result<Mesh, KernelError> {
    let quant = 10_000.0f64; // 1e-4 mm
    let mut grid: BTreeMap<(i64, i64, i64), u32> = BTreeMap::new();
    let mut new_verts: Vec<Vec3> = Vec::new();
    let mut remap: Vec<u32> = Vec::with_capacity(m.vertices.len());

    for v in &m.vertices {
        let key = (
            (v.x * quant).round() as i64,
            (v.y * quant).round() as i64,
            (v.z * quant).round() as i64,
        );
        let id = *grid.entry(key).or_insert_with(|| {
            let idx = new_verts.len() as u32;
            new_verts.push(*v);
            idx
        });
        remap.push(id);
    }

    let mut seen_tris: HashSet<[u32; 3]> = HashSet::new();
    let mut new_tris: Vec<[u32; 3]> = Vec::with_capacity(m.triangles.len());
    let mut new_regs: Vec<u32> = Vec::new();
    let has_regs = m.regions.len() == m.triangles.len() && !m.regions.is_empty();

    for (ti, &[oa, ob, oc]) in m.triangles.iter().enumerate() {
        let a = remap[oa as usize];
        let b = remap[ob as usize];
        let c = remap[oc as usize];
        if a == b || b == c || c == a {
            continue;
        }
        let va = new_verts[a as usize];
        let vb = new_verts[b as usize];
        let vc = new_verts[c as usize];
        let ab = [vb.x - va.x, vb.y - va.y, vb.z - va.z];
        let ac = [vc.x - va.x, vc.y - va.y, vc.z - va.z];
        let cr = [
            ab[1] * ac[2] - ab[2] * ac[1],
            ab[2] * ac[0] - ab[0] * ac[2],
            ab[0] * ac[1] - ab[1] * ac[0],
        ];
        if cr[0] * cr[0] + cr[1] * cr[1] + cr[2] * cr[2] < 1e-20 {
            continue;
        }
        let mut key = [a, b, c];
        key.sort_unstable();
        if !seen_tris.insert(key) {
            continue;
        }
        new_tris.push([a, b, c]);
        if has_regs {
            new_regs.push(m.regions[ti]);
        }
    }

    let mut cleaned = Mesh::new(new_verts, new_tris);
    cleaned.regions = new_regs;
    let mut filled = fill_holes_mesh(&cleaned)?;

    // Verifica orientamento tramite volume con segno.
    let mut vol6 = 0.0f64;
    for &[a, b, c] in &filled.triangles {
        let va = filled.vertices[a as usize];
        let vb = filled.vertices[b as usize];
        let vc = filled.vertices[c as usize];
        vol6 += va.x * (vb.y * vc.z - vb.z * vc.y) - va.y * (vb.x * vc.z - vb.z * vc.x)
            + va.z * (vb.x * vc.y - vb.y * vc.x);
    }
    if vol6 < 0.0 {
        for t in &mut filled.triangles {
            t.swap(1, 2);
        }
    }
    Ok(filled)
}

/// Genera un tubo ponte chiuso 2-manifold tra due punti/facce `(pa, na, ra)` e `(pb, nb, rb)`.
#[allow(clippy::too_many_arguments)]
pub fn bridge_tube_mesh(
    pa: [f64; 3],
    na: [f64; 3],
    ra: f64,
    pb: [f64; 3],
    nb: [f64; 3],
    rb: f64,
    steps: usize,
    segs: usize,
) -> Result<Mesh, KernelError> {
    let dir = [pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]];
    let dist = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
    if dist < 1e-6 || ra <= 0.0 || rb <= 0.0 {
        return Err(KernelError::InvalidDimensions(
            "bridge endpoints must be distinct with positive radius",
        ));
    }
    let st = steps.clamp(1, 32);
    let sg = segs.clamp(8, 64);
    let handle = 0.4 * dist;

    // Hermite cubica tra pa (tangente na) e pb (tangente -nb)
    let eval_pos = |t: f64| -> [f64; 3] {
        let t2 = t * t;
        let t3 = t2 * t;
        let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
        let h10 = t3 - 2.0 * t2 + t;
        let h01 = -2.0 * t3 + 3.0 * t2;
        let h11 = t3 - t2;
        [
            h00 * pa[0] + h10 * na[0] * handle + h01 * pb[0] + h11 * (-nb[0]) * handle,
            h00 * pa[1] + h10 * na[1] * handle + h01 * pb[1] + h11 * (-nb[1]) * handle,
            h00 * pa[2] + h10 * na[2] * handle + h01 * pb[2] + h11 * (-nb[2]) * handle,
        ]
    };

    let mut centers = Vec::with_capacity(st + 1);
    for i in 0..=st {
        centers.push(eval_pos(i as f64 / st as f64));
    }
    let mut vertices = Vec::with_capacity((st + 1) * sg + 2);
    let mut prev_u = [0.0; 3];

    for i in 0..=st {
        let t = if i == 0 {
            [
                centers[1][0] - centers[0][0],
                centers[1][1] - centers[0][1],
                centers[1][2] - centers[0][2],
            ]
        } else if i == st {
            [
                centers[st][0] - centers[st - 1][0],
                centers[st][1] - centers[st - 1][1],
                centers[st][2] - centers[st - 1][2],
            ]
        } else {
            [
                centers[i + 1][0] - centers[i - 1][0],
                centers[i + 1][1] - centers[i - 1][1],
                centers[i + 1][2] - centers[i - 1][2],
            ]
        };
        let tl = (t[0] * t[0] + t[1] * t[1] + t[2] * t[2]).sqrt().max(1e-12);
        let tan = [t[0] / tl, t[1] / tl, t[2] / tl];
        let u = if i == 0 {
            let r = if tan[0].abs() < 0.9 {
                [1.0, 0.0, 0.0]
            } else {
                [0.0, 1.0, 0.0]
            };
            let cr = [
                r[1] * tan[2] - r[2] * tan[1],
                r[2] * tan[0] - r[0] * tan[2],
                r[0] * tan[1] - r[1] * tan[0],
            ];
            let cl = (cr[0] * cr[0] + cr[1] * cr[1] + cr[2] * cr[2])
                .sqrt()
                .max(1e-12);
            [cr[0] / cl, cr[1] / cl, cr[2] / cl]
        } else {
            let d = prev_u[0] * tan[0] + prev_u[1] * tan[1] + prev_u[2] * tan[2];
            let pr = [
                prev_u[0] - d * tan[0],
                prev_u[1] - d * tan[1],
                prev_u[2] - d * tan[2],
            ];
            let pl = (pr[0] * pr[0] + pr[1] * pr[1] + pr[2] * pr[2])
                .sqrt()
                .max(1e-12);
            [pr[0] / pl, pr[1] / pl, pr[2] / pl]
        };
        let v = [
            tan[1] * u[2] - tan[2] * u[1],
            tan[2] * u[0] - tan[0] * u[2],
            tan[0] * u[1] - tan[1] * u[0],
        ];
        prev_u = u;
        let rad = ra + (rb - ra) * (i as f64 / st as f64);
        let c = centers[i];
        for k in 0..sg {
            let th = std::f64::consts::TAU * (k as f64) / (sg as f64);
            let (s, co) = th.sin_cos();
            vertices.push(Vec3::new(
                c[0] + rad * (co * u[0] + s * v[0]),
                c[1] + rad * (co * u[1] + s * v[1]),
                c[2] + rad * (co * u[2] + s * v[2]),
            ));
        }
    }

    let c0_id = vertices.len() as u32;
    vertices.push(Vec3::new(centers[0][0], centers[0][1], centers[0][2]));
    let c1_id = vertices.len() as u32;
    vertices.push(Vec3::new(centers[st][0], centers[st][1], centers[st][2]));

    let mut tris = Vec::with_capacity(st * sg * 2 + sg * 2);
    for i in 0..st {
        let b0 = (i * sg) as u32;
        let b1 = ((i + 1) * sg) as u32;
        for k in 0..sg {
            let k0 = k as u32;
            let k1 = ((k + 1) % sg) as u32;
            tris.push([b0 + k0, b0 + k1, b1 + k1]);
            tris.push([b0 + k0, b1 + k1, b1 + k0]);
        }
    }
    let top_ring = (st * sg) as u32;
    for k in 0..sg {
        let k0 = k as u32;
        let k1 = ((k + 1) % sg) as u32;
        tris.push([c0_id, k1, k0]);
        tris.push([c1_id, top_ring + k0, top_ring + k1]);
    }
    Ok(Mesh::new(vertices, tris))
}
