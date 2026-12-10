// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Operazioni di colorazione per triangolo su `Mesh` (M-52d, M-42).

use crate::field::{Sdf, value_noise, worley_f1};
use crate::{Mesh, Vec3};
use sloth_geom2::Region;
use std::collections::BTreeMap;

fn decode_srgb(byte: u32) -> f64 {
    let c = byte as f64 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        libm::pow((c + 0.055) / 1.055, 2.4)
    }
}

fn encode_srgb(x: f64) -> u32 {
    let x = if x.is_nan() { 0.0 } else { x.clamp(0.0, 1.0) };
    let v = if x <= 0.003_130_8 {
        12.92 * x
    } else {
        1.055 * libm::pow(x, 1.0 / 2.4) - 0.055
    };
    let q = (v * 255.0 + 0.5).floor();
    if q >= 255.0 { 255 } else { q as u32 }
}

fn srgb_to_oklab(r: u32, g: u32, b: u32) -> [f64; 3] {
    let (r, g, b) = (decode_srgb(r), decode_srgb(g), decode_srgb(b));
    let l = 0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b;
    let m = 0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b;
    let s = 0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b;
    let (l, m, s) = (libm::cbrt(l), libm::cbrt(m), libm::cbrt(s));
    [
        0.210_454_255_3 * l + 0.793_617_785_0 * m - 0.004_072_046_8 * s,
        1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s,
        0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s,
    ]
}

fn oklab_to_linear(lab: [f64; 3]) -> [f64; 3] {
    let [ll, a, b] = lab;
    let l_ = ll + 0.396_337_777_4 * a + 0.215_803_757_3 * b;
    let m_ = ll - 0.105_561_345_8 * a - 0.063_854_172_8 * b;
    let s_ = ll - 0.089_484_177_5 * a - 1.291_485_548_0 * b;
    let (l, m, s) = (l_ * l_ * l_, m_ * m_ * m_, s_ * s_ * s_);
    [
        4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s,
        -1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s,
        -0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_701_0 * s,
    ]
}

/// Interpolazione deterministica in Oklab tra `a` e `b` (`t` clampato in `0..=1`).
pub fn mix_oklab(a: u32, b: u32, t: f64) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let la = srgb_to_oklab(a >> 24, (a >> 16) & 0xFF, (a >> 8) & 0xFF);
    let lb = srgb_to_oklab(b >> 24, (b >> 16) & 0xFF, (b >> 8) & 0xFF);
    let lab = [
        la[0] + (lb[0] - la[0]) * t,
        la[1] + (lb[1] - la[1]) * t,
        la[2] + (lb[2] - la[2]) * t,
    ];
    let lin = oklab_to_linear(lab);
    let (xa, xb) = ((a & 0xFF) as f64, (b & 0xFF) as f64);
    let alpha = (xa + (xb - xa) * t + 0.5).floor();
    let alpha = if alpha >= 255.0 { 255 } else { alpha as u32 };
    (encode_srgb(lin[0]) << 24) | (encode_srgb(lin[1]) << 16) | (encode_srgb(lin[2]) << 8) | alpha
}

/// Colora i triangoli di `mesh` dove `inside(p)` è true. I triangoli che attraversano il confine
/// (o la cui proiezione potrebbe intersecare la maschera secondo `may_intersect`) vengono spezzati
/// a stella (1 -> 3 attorno al baricentro: stessa superficie, nessuna T-giunzione) fino a
/// `max_depth` o `min_area2`, mantenendo la validità manifold.
pub fn paint_mesh_by_mask<F, G>(
    mesh: &mut Mesh,
    rgba: u32,
    max_depth: u32,
    min_area2: f64,
    inside: F,
    may_intersect: G,
) where
    F: Fn([f64; 3]) -> bool,
    G: Fn([f64; 3], [f64; 3], [f64; 3]) -> bool,
{
    if mesh.triangles.is_empty() {
        return;
    }
    if mesh.regions.len() != mesh.triangles.len() {
        mesh.regions = vec![0; mesh.triangles.len()];
    }
    let mut vert_in: Vec<bool> = mesh
        .vertices
        .iter()
        .map(|v| inside([v.x, v.y, v.z]))
        .collect();
    let mut new_tris = Vec::with_capacity(mesh.triangles.len());
    let mut new_regs = Vec::with_capacity(mesh.triangles.len());

    let old_tris = std::mem::take(&mut mesh.triangles);
    let old_regs = std::mem::take(&mut mesh.regions);

    for (t, prev_reg) in old_tris.into_iter().zip(old_regs) {
        split_tri_by_mask(
            &mut mesh.vertices,
            &mut vert_in,
            t,
            prev_reg,
            rgba,
            0,
            max_depth,
            min_area2,
            &inside,
            &may_intersect,
            &mut new_tris,
            &mut new_regs,
        );
    }

    mesh.triangles = new_tris;
    mesh.regions = new_regs;
}

#[allow(clippy::too_many_arguments)]
fn split_tri_by_mask<F, G>(
    verts: &mut Vec<Vec3>,
    vert_in: &mut Vec<bool>,
    t: [u32; 3],
    prev_reg: u32,
    rgba: u32,
    depth: u32,
    max_depth: u32,
    min_area2: f64,
    inside: &F,
    may_intersect: &G,
    tris: &mut Vec<[u32; 3]>,
    regs: &mut Vec<u32>,
) where
    F: Fn([f64; 3]) -> bool,
    G: Fn([f64; 3], [f64; 3], [f64; 3]) -> bool,
{
    let (a, b, c) = (
        verts[t[0] as usize],
        verts[t[1] as usize],
        verts[t[2] as usize],
    );
    let m = [
        (a.x + b.x + c.x) / 3.0,
        (a.y + b.y + c.y) / 3.0,
        (a.z + b.z + c.z) / 3.0,
    ];
    let m_in = inside(m);
    let i0 = vert_in[t[0] as usize];
    let i1 = vert_in[t[1] as usize];
    let i2 = vert_in[t[2] as usize];
    let all_in = i0 && i1 && i2 && m_in;
    let all_out = !i0 && !i1 && !i2 && !m_in;
    let uniform =
        all_in || (all_out && !may_intersect([a.x, a.y, a.z], [b.x, b.y, b.z], [c.x, c.y, c.z]));

    let ab = [b.x - a.x, b.y - a.y, b.z - a.z];
    let ac = [c.x - a.x, c.y - a.y, c.z - a.z];
    let cx = ab[1] * ac[2] - ab[2] * ac[1];
    let cy = ab[2] * ac[0] - ab[0] * ac[2];
    let cz = ab[0] * ac[1] - ab[1] * ac[0];
    let area2 = (cx * cx + cy * cy + cz * cz).sqrt();

    if depth >= max_depth || uniform || (depth >= 2 && area2 <= min_area2) {
        tris.push(t);
        regs.push(if m_in { rgba } else { prev_reg });
        return;
    }

    let mi = verts.len() as u32;
    verts.push(Vec3::new(m[0], m[1], m[2]));
    vert_in.push(m_in);
    for child in [[t[0], t[1], mi], [t[1], t[2], mi], [t[2], t[0], mi]] {
        split_tri_by_mask(
            verts,
            vert_in,
            child,
            prev_reg,
            rgba,
            depth + 1,
            max_depth,
            min_area2,
            inside,
            may_intersect,
            tris,
            regs,
        );
    }
}

/// Proietta una `Shape2` lungo `frame` su `mesh` entro `depth` (M-52d).
pub fn paint_decal_mesh(mesh: &mut Mesh, region: &Region, frame: [f64; 12], depth: f64, rgba: u32) {
    let Some((lo, hi)) = region.bbox_mm() else {
        return;
    };
    let to_uvw = |p: [f64; 3]| -> [f64; 3] {
        let dx = p[0] - frame[0];
        let dy = p[1] - frame[1];
        let dz = p[2] - frame[2];
        [
            dx * frame[3] + dy * frame[4] + dz * frame[5],
            dx * frame[6] + dy * frame[7] + dz * frame[8],
            dx * frame[9] + dy * frame[10] + dz * frame[11],
        ]
    };
    paint_mesh_by_mask(
        mesh,
        rgba,
        5,
        0.04,
        |p| {
            let [u, v, w] = to_uvw(p);
            w.abs() <= depth
                && u >= lo[0]
                && u <= hi[0]
                && v >= lo[1]
                && v <= hi[1]
                && region.contains_mm([u, v])
        },
        |a, b, c| {
            let ua = to_uvw(a);
            let ub = to_uvw(b);
            let uc = to_uvw(c);
            let u_min = ua[0].min(ub[0]).min(uc[0]);
            let u_max = ua[0].max(ub[0]).max(uc[0]);
            let v_min = ua[1].min(ub[1]).min(uc[1]);
            let v_max = ua[1].max(ub[1]).max(uc[1]);
            let w_min = ua[2].min(ub[2]).min(uc[2]);
            let w_max = ua[2].max(ub[2]).max(uc[2]);
            u_max >= lo[0]
                && u_min <= hi[0]
                && v_max >= lo[1]
                && v_min <= hi[1]
                && w_max >= -depth
                && w_min <= depth
        },
    );
}

/// Colora `mesh` dove `mask.eval(p) <= 0.0` (M-42).
pub fn paint_where_mesh(
    mesh: &mut Mesh,
    mask: &Sdf,
    mask_bounds: Option<([f64; 3], [f64; 3])>,
    rgba: u32,
) {
    paint_mesh_by_mask(
        mesh,
        rgba,
        4,
        0.04,
        |p| mask.eval(p) <= 0.0,
        |a, b, c| match mask_bounds {
            Some((lo, hi)) => {
                for k in 0..3 {
                    let t_min = a[k].min(b[k]).min(c[k]);
                    let t_max = a[k].max(b[k]).max(c[k]);
                    if t_max < lo[k] || t_min > hi[k] {
                        return false;
                    }
                }
                true
            }
            None => true,
        },
    );
}

fn tri_centroid(mesh: &Mesh, t: [u32; 3]) -> [f64; 3] {
    let (a, b, c) = (
        mesh.vertices[t[0] as usize],
        mesh.vertices[t[1] as usize],
        mesh.vertices[t[2] as usize],
    );
    [
        (a.x + b.x + c.x) / 3.0,
        (a.y + b.y + c.y) / 3.0,
        (a.z + b.z + c.z) / 3.0,
    ]
}

fn tri_normal(mesh: &Mesh, t: [u32; 3]) -> Option<[f64; 3]> {
    let (a, b, c) = (
        mesh.vertices[t[0] as usize],
        mesh.vertices[t[1] as usize],
        mesh.vertices[t[2] as usize],
    );
    let ab = [b.x - a.x, b.y - a.y, b.z - a.z];
    let ac = [c.x - a.x, c.y - a.y, c.z - a.z];
    let n = [
        ab[1] * ac[2] - ab[2] * ac[1],
        ab[2] * ac[0] - ab[0] * ac[2],
        ab[0] * ac[1] - ab[1] * ac[0],
    ];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if len > 1e-12 {
        Some([n[0] / len, n[1] / len, n[2] / len])
    } else {
        None
    }
}

/// Gradiente lineare Oklab per triangolo lungo `axis` o da `p0` a `p1` (M-42).
pub fn paint_gradient_mesh(
    mesh: &mut Mesh,
    p0: [f64; 3],
    p1: [f64; 3],
    axis: u8,
    use_axis: bool,
    from: u32,
    to: u32,
) {
    if mesh.triangles.is_empty() {
        return;
    }
    let (q0, q1) = if use_axis {
        let bb = mesh.aabb();
        let a = axis as usize;
        let mut s = [0.0; 3];
        let mut e = [0.0; 3];
        s[a] = [bb.min.x, bb.min.y, bb.min.z][a];
        e[a] = [bb.max.x, bb.max.y, bb.max.z][a];
        if (e[a] - s[a]).abs() <= 1e-12 {
            e[a] = s[a] + 1.0;
        }
        (s, e)
    } else {
        (p0, p1)
    };
    let d = [q1[0] - q0[0], q1[1] - q0[1], q1[2] - q0[2]];
    let len2 = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).max(1e-12);
    mesh.regions = mesh
        .triangles
        .iter()
        .map(|&t| {
            let m = tri_centroid(mesh, t);
            let t_val =
                ((m[0] - q0[0]) * d[0] + (m[1] - q0[1]) * d[1] + (m[2] - q0[2]) * d[2]) / len2;
            mix_oklab(from, to, t_val)
        })
        .collect();
}

/// Colora le facce di `mesh` la cui normale è entro `cos_angle` da `dir` (M-42).
pub fn paint_by_normal_mesh(mesh: &mut Mesh, dir: [f64; 3], cos_angle: f64, rgba: u32) {
    if mesh.triangles.is_empty() {
        return;
    }
    if mesh.regions.len() != mesh.triangles.len() {
        mesh.regions = vec![0; mesh.triangles.len()];
    }
    for (i, &t) in mesh.triangles.iter().enumerate() {
        if let Some(n) = tri_normal(mesh, t) {
            let dot = n[0] * dir[0] + n[1] * dir[1] + n[2] * dir[2];
            if dot >= cos_angle {
                mesh.regions[i] = rgba;
            }
        }
    }
}

/// Colora cavità (`convex == false`) o spigoli esposti (`convex == true`) di `mesh` (M-42).
pub fn paint_curvature_mesh(mesh: &mut Mesh, threshold: f64, convex: bool, rgba: u32) {
    let nt = mesh.triangles.len();
    if nt == 0 {
        return;
    }
    if mesh.regions.len() != nt {
        mesh.regions = vec![0; nt];
    }
    let mut normals = Vec::with_capacity(nt);
    let mut centroids = Vec::with_capacity(nt);
    let mut edge_map: BTreeMap<(u32, u32), Vec<usize>> = BTreeMap::new();
    for (ti, &t) in mesh.triangles.iter().enumerate() {
        normals.push(tri_normal(mesh, t));
        centroids.push(tri_centroid(mesh, t));
        for e in 0..3 {
            let u = t[e];
            let v = t[(e + 1) % 3];
            let key = if u < v { (u, v) } else { (v, u) };
            edge_map.entry(key).or_default().push(ti);
        }
    }

    for (ti, &t) in mesh.triangles.iter().enumerate() {
        let Some(ni) = normals[ti] else { continue };
        let ci = centroids[ti];
        let mut best_score = 0.0_f64;
        for e in 0..3 {
            let u = t[e];
            let v = t[(e + 1) % 3];
            let key = if u < v { (u, v) } else { (v, u) };
            if let Some(adj) = edge_map.get(&key) {
                for &tj in adj {
                    if tj == ti {
                        continue;
                    }
                    let Some(nj) = normals[tj] else { continue };
                    let cj = centroids[tj];
                    let diff = [cj[0] - ci[0], cj[1] - ci[1], cj[2] - ci[2]];
                    let side = ni[0] * diff[0] + ni[1] * diff[1] + ni[2] * diff[2];
                    let is_concave = side > 1e-9;
                    let is_convex = side < -1e-9;
                    if (convex && is_convex) || (!convex && is_concave) {
                        let angle_score =
                            1.0 - (ni[0] * nj[0] + ni[1] * nj[1] + ni[2] * nj[2]).clamp(-1.0, 1.0);
                        if angle_score > best_score {
                            best_score = angle_score;
                        }
                    }
                }
            }
        }
        if best_score > threshold {
            mesh.regions[ti] = rgba;
        }
    }
}

/// Texture procedurale (`kind: 0 = noise, 1 = worley`) per triangolo tra `from` e `to` (M-42).
pub fn paint_texture_mesh(mesh: &mut Mesh, kind: u8, scale: f64, seed: i64, from: u32, to: u32) {
    if mesh.triangles.is_empty() {
        return;
    }
    let s = seed as u64;
    mesh.regions = mesh
        .triangles
        .iter()
        .map(|&t| {
            let m = tri_centroid(mesh, t);
            let p = [m[0] / scale, m[1] / scale, m[2] / scale];
            let val = if kind == 0 {
                (value_noise(s, p) * 0.5 + 0.5).clamp(0.0, 1.0)
            } else {
                (worley_f1(s, p) / 1.2).clamp(0.0, 1.0)
            };
            mix_oklab(from, to, val)
        })
        .collect();
}
