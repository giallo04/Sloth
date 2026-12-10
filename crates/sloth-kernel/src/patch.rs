// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-49: Superfici parametriche spessorate (`patch`: Coons da 4 curve o Bezier su griglia).

use crate::KernelError;
use crate::mesh::{Mesh, Vec3};
use sloth_ir::{IrArena, IrOp, NodeId};

type P3 = [f64; 3];

fn sub3(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add3(a: P3, b: P3) -> P3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn mul3(a: P3, s: f64) -> P3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn cross3(a: P3, b: P3) -> P3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn norm3(a: P3) -> Option<P3> {
    let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    if l > 1e-12 {
        Some([a[0] / l, a[1] / l, a[2] / l])
    } else {
        None
    }
}

fn sample_path_arc(pts: &[P3], u: f64) -> P3 {
    if pts.len() == 1 {
        return pts[0];
    }
    let mut cum = Vec::with_capacity(pts.len());
    cum.push(0.0);
    for i in 1..pts.len() {
        let d = sub3(pts[i], pts[i - 1]);
        cum.push(cum[i - 1] + (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt());
    }
    let total = *cum.last().unwrap();
    let s = u.clamp(0.0, 1.0) * total;
    let mut j = 0usize;
    while j + 2 < pts.len() && cum[j + 1] < s {
        j += 1;
    }
    let seg = cum[j + 1] - cum[j];
    let t = if seg > 1e-12 {
        ((s - cum[j]) / seg).clamp(0.0, 1.0)
    } else {
        0.0
    };
    add3(pts[j], mul3(sub3(pts[j + 1], pts[j]), t))
}

fn bernstein(n: usize, i: usize, t: f64) -> f64 {
    let mut binom = 1.0f64;
    let k = i.min(n - i);
    for m in 0..k {
        binom *= (n - m) as f64 / (m + 1) as f64;
    }
    binom * t.powi(i as i32) * (1.0 - t).powi((n - i) as i32)
}

fn solidify_grid(grid: &[P3], nu: usize, nv: usize, thickness: f64) -> Result<Mesh, KernelError> {
    if !thickness.is_finite() || thickness <= 0.0 {
        return Err(KernelError::InvalidDimensions(
            "patch thickness must be finite and > 0",
        ));
    }
    if nu < 2 || nv < 2 || grid.len() != nu * nv {
        return Err(KernelError::InvalidDimensions("invalid patch grid size"));
    }
    let at = |i: usize, j: usize| grid[i * nv + j];
    let half = 0.5 * thickness;

    let mut top = Vec::with_capacity(nu * nv);
    let mut bot = Vec::with_capacity(nu * nv);
    for i in 0..nu {
        let i0 = i.saturating_sub(1);
        let i1 = (i + 1).min(nu - 1);
        for j in 0..nv {
            let j0 = j.saturating_sub(1);
            let j1 = (j + 1).min(nv - 1);
            let du = sub3(at(i1, j), at(i0, j));
            let dv = sub3(at(i, j1), at(i, j0));
            let n = norm3(cross3(du, dv)).ok_or(KernelError::InvalidDimensions(
                "degenerate patch surface normal",
            ))?;
            let p = at(i, j);
            let off = mul3(n, half);
            top.push(Vec3::new(p[0] + off[0], p[1] + off[1], p[2] + off[2]));
            bot.push(Vec3::new(p[0] - off[0], p[1] - off[1], p[2] - off[2]));
        }
    }

    let n_pts = nu * nv;
    let mut vertices = Vec::with_capacity(2 * n_pts);
    vertices.extend(top);
    vertices.extend(bot);

    let tid = |i: usize, j: usize| (i * nv + j) as u32;
    let bid = |i: usize, j: usize| (n_pts + i * nv + j) as u32;

    let mut tris = Vec::with_capacity(4 * (nu - 1) * (nv - 1) + 4 * ((nu - 1) + (nv - 1)));
    // Superficie top (+N) e bottom (-N)
    for i in 0..nu - 1 {
        for j in 0..nv - 1 {
            let t00 = tid(i, j);
            let t10 = tid(i + 1, j);
            let t11 = tid(i + 1, j + 1);
            let t01 = tid(i, j + 1);
            tris.push([t00, t10, t11]);
            tris.push([t00, t11, t01]);

            let b00 = bid(i, j);
            let b10 = bid(i + 1, j);
            let b11 = bid(i + 1, j + 1);
            let b01 = bid(i, j + 1);
            tris.push([b00, b11, b10]);
            tris.push([b00, b01, b11]);
        }
    }

    // 4 bordi laterali
    // i = 0 (j: 0 -> nv-1)
    for j in 0..nv - 1 {
        tris.push([tid(0, j), tid(0, j + 1), bid(0, j + 1)]);
        tris.push([tid(0, j), bid(0, j + 1), bid(0, j)]);
    }
    // i = nu - 1 (j: nv-1 -> 0)
    for j in 0..nv - 1 {
        tris.push([tid(nu - 1, j + 1), tid(nu - 1, j), bid(nu - 1, j)]);
        tris.push([tid(nu - 1, j + 1), bid(nu - 1, j), bid(nu - 1, j + 1)]);
    }
    // j = 0 (i: nu-1 -> 0)
    for i in 0..nu - 1 {
        tris.push([tid(i + 1, 0), tid(i, 0), bid(i, 0)]);
        tris.push([tid(i + 1, 0), bid(i, 0), bid(i + 1, 0)]);
    }
    // j = nv - 1 (i: 0 -> nu-1)
    for i in 0..nu - 1 {
        tris.push([tid(i, nv - 1), tid(i + 1, nv - 1), bid(i + 1, nv - 1)]);
        tris.push([tid(i, nv - 1), bid(i + 1, nv - 1), bid(i, nv - 1)]);
    }

    let mesh = Mesh::new(vertices, tris);
    let chk = mesh.check_manifold();
    if !chk.is_valid_solid() {
        return Err(KernelError::NonManifoldResult(chk));
    }
    Ok(mesh)
}

/// Costruisce la mesh di `IrOp::Patch` (M-49).
#[allow(clippy::too_many_arguments)]
pub fn patch_from_ir(
    arena: &IrArena,
    kind: u8,
    curves: &[NodeId],
    grid: &[P3],
    rows: u32,
    cols: u32,
    thickness: f64,
    u_steps: u32,
    v_steps: u32,
) -> Result<Mesh, KernelError> {
    let nu = (u_steps as usize).clamp(2, 128) + 1;
    let nv = (v_steps as usize).clamp(2, 128) + 1;
    let mut pts = Vec::with_capacity(nu * nv);

    if kind == 0 {
        if curves.len() != 4 {
            return Err(KernelError::InvalidDimensions(
                "Coons patch requires 4 boundary paths (u0, u1, v0, v1)",
            ));
        }
        let mut cpts = Vec::with_capacity(4);
        for &cid in curves {
            match &arena.get(cid).op {
                IrOp::Path { points, .. } if points.len() >= 2 => cpts.push(points.as_slice()),
                _ => {
                    return Err(KernelError::InvalidDimensions(
                        "Coons patch boundary must be a Path with at least 2 points",
                    ));
                }
            }
        }
        let (u0, u1, v0, v1) = (cpts[0], cpts[1], cpts[2], cpts[3]);
        let p00 = mul3(
            add3(sample_path_arc(u0, 0.0), sample_path_arc(v0, 0.0)),
            0.5,
        );
        let p10 = mul3(
            add3(sample_path_arc(u0, 1.0), sample_path_arc(v1, 0.0)),
            0.5,
        );
        let p01 = mul3(
            add3(sample_path_arc(u1, 0.0), sample_path_arc(v0, 1.0)),
            0.5,
        );
        let p11 = mul3(
            add3(sample_path_arc(u1, 1.0), sample_path_arc(v1, 1.0)),
            0.5,
        );

        for i in 0..nu {
            let u = i as f64 / (nu - 1) as f64;
            let cu0 = sample_path_arc(u0, u);
            let cu1 = sample_path_arc(u1, u);
            for j in 0..nv {
                let v = j as f64 / (nv - 1) as f64;
                let dv0 = sample_path_arc(v0, v);
                let dv1 = sample_path_arc(v1, v);
                let ruled_u = add3(mul3(cu0, 1.0 - v), mul3(cu1, v));
                let ruled_v = add3(mul3(dv0, 1.0 - u), mul3(dv1, u));
                let bilin = add3(
                    add3(mul3(p00, (1.0 - u) * (1.0 - v)), mul3(p10, u * (1.0 - v))),
                    add3(mul3(p01, (1.0 - u) * v), mul3(p11, u * v)),
                );
                pts.push(sub3(add3(ruled_u, ruled_v), bilin));
            }
        }
    } else {
        let r = rows as usize;
        let c = cols as usize;
        if r < 2 || c < 2 || grid.len() != r * c {
            return Err(KernelError::InvalidDimensions(
                "Bezier patch requires at least a 2x2 control grid",
            ));
        }
        for i in 0..nu {
            let u = i as f64 / (nu - 1) as f64;
            for j in 0..nv {
                let v = j as f64 / (nv - 1) as f64;
                let mut acc = [0.0; 3];
                for ir in 0..r {
                    let bu = bernstein(r - 1, ir, u);
                    for jc in 0..c {
                        let bv = bernstein(c - 1, jc, v);
                        let w = bu * bv;
                        let cp = grid[ir * c + jc];
                        acc[0] += cp[0] * w;
                        acc[1] += cp[1] * w;
                        acc[2] += cp[2] * w;
                    }
                }
                pts.push(acc);
            }
        }
    }

    solidify_grid(&pts, nu, nv, thickness)
}

/// Genera una mesh chiusa 2-manifold da una heightmap `w x h` di byte `0..=255` su una base `z = 0` (M-49).
pub fn heightmap_mesh(
    w: u32,
    h: u32,
    pixels: &[u8],
    width: f64,
    height: f64,
    depth: f64,
    base: f64,
) -> Result<Mesh, KernelError> {
    let nu = w as usize;
    let nv = h as usize;
    if nu < 2 || nv < 2 || pixels.len() != nu * nv {
        return Err(KernelError::InvalidDimensions(
            "heightmap requires at least 2x2 pixels",
        ));
    }
    if !width.is_finite()
        || !height.is_finite()
        || !depth.is_finite()
        || !base.is_finite()
        || width <= 0.0
        || height <= 0.0
        || depth < 0.0
        || base <= 0.0
    {
        return Err(KernelError::InvalidDimensions(
            "heightmap width/height/base must be > 0 and depth >= 0",
        ));
    }
    let n_pts = nu * nv;
    let mut vertices = Vec::with_capacity(2 * n_pts);
    for iy in 0..nv {
        let y = -0.5 * height + height * (iy as f64) / ((nv - 1) as f64);
        for ix in 0..nu {
            let x = -0.5 * width + width * (ix as f64) / ((nu - 1) as f64);
            let px = pixels[iy * nu + ix] as f64 / 255.0;
            vertices.push(Vec3::new(x, y, base + depth * px));
        }
    }
    for iy in 0..nv {
        let y = -0.5 * height + height * (iy as f64) / ((nv - 1) as f64);
        for ix in 0..nu {
            let x = -0.5 * width + width * (ix as f64) / ((nu - 1) as f64);
            vertices.push(Vec3::new(x, y, 0.0));
        }
    }

    let tid = |ix: usize, iy: usize| (iy * nu + ix) as u32;
    let bid = |ix: usize, iy: usize| (n_pts + iy * nu + ix) as u32;
    let mut tris = Vec::with_capacity(4 * (nu - 1) * (nv - 1) + 4 * ((nu - 1) + (nv - 1)));
    for iy in 0..nv - 1 {
        for ix in 0..nu - 1 {
            let t00 = tid(ix, iy);
            let t10 = tid(ix + 1, iy);
            let t11 = tid(ix + 1, iy + 1);
            let t01 = tid(ix, iy + 1);
            tris.push([t00, t10, t11]);
            tris.push([t00, t11, t01]);

            let b00 = bid(ix, iy);
            let b10 = bid(ix + 1, iy);
            let b11 = bid(ix + 1, iy + 1);
            let b01 = bid(ix, iy + 1);
            tris.push([b00, b11, b10]);
            tris.push([b00, b01, b11]);
        }
    }
    for ix in 0..nu - 1 {
        tris.push([tid(ix + 1, 0), tid(ix, 0), bid(ix, 0)]);
        tris.push([tid(ix + 1, 0), bid(ix, 0), bid(ix + 1, 0)]);
        tris.push([tid(ix, nv - 1), tid(ix + 1, nv - 1), bid(ix + 1, nv - 1)]);
        tris.push([tid(ix, nv - 1), bid(ix + 1, nv - 1), bid(ix, nv - 1)]);
    }
    for iy in 0..nv - 1 {
        tris.push([tid(0, iy), tid(0, iy + 1), bid(0, iy + 1)]);
        tris.push([tid(0, iy), bid(0, iy + 1), bid(0, iy)]);
        tris.push([tid(nu - 1, iy + 1), tid(nu - 1, iy), bid(nu - 1, iy)]);
        tris.push([tid(nu - 1, iy + 1), bid(nu - 1, iy), bid(nu - 1, iy + 1)]);
    }

    let mesh = Mesh::new(vertices, tris);
    let chk = mesh.check_manifold();
    if !chk.is_valid_solid() {
        return Err(KernelError::NonManifoldResult(chk));
    }
    Ok(mesh)
}
