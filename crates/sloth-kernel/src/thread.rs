// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-49: Filettatura parametrica elicoidale ISO/custom (`thread`).

use crate::KernelError;
use crate::mesh::{Mesh, Vec3};
use std::f64::consts::TAU;

/// Profilo trapezoidale ISO simmetrico in [0, 1] rispetto alla fase `phi` in [0, 1).
/// `0.0` = fondo, `1.0` = cresta.
#[inline]
fn iso_profile(phi: f64) -> f64 {
    let f = phi.rem_euclid(1.0);
    if f < 0.125 {
        0.0
    } else if f < 0.375 {
        (f - 0.125) / 0.25
    } else if f < 0.625 {
        1.0
    } else if f < 0.875 {
        1.0 - (f - 0.625) / 0.25
    } else {
        0.0
    }
}

/// Genera una mesh chiusa 2-manifold di filettatura elicoidale lungo +Z in `[0, length]`.
pub fn thread_mesh(
    d: f64,
    pitch: f64,
    length: f64,
    depth: f64,
    internal: bool,
    lead_in: f64,
    segments: u32,
) -> Result<Mesh, KernelError> {
    if !d.is_finite()
        || !pitch.is_finite()
        || !length.is_finite()
        || !depth.is_finite()
        || !lead_in.is_finite()
        || d <= 0.0
        || pitch <= 0.0
        || length <= 0.0
        || depth <= 0.0
        || lead_in < 0.0
    {
        return Err(KernelError::InvalidDimensions(
            "thread dimensions must be finite and positive",
        ));
    }
    let r_nom = d * 0.5;
    if !internal && depth >= r_nom * 0.9 {
        return Err(KernelError::InvalidDimensions(
            "thread depth must be smaller than radius",
        ));
    }
    let segs = (segments as usize).clamp(12, 256);
    let turns = length / pitch;
    let steps_per_turn = 8usize;
    let nz = ((turns * steps_per_turn as f64).ceil() as usize).clamp(4, 4096);

    let r_root = if internal { r_nom } else { r_nom - depth };
    let mut vertices = Vec::with_capacity((nz + 1) * segs + 2);

    for iz in 0..=nz {
        let z = length * (iz as f64) / (nz as f64);
        let fade = if lead_in > 1e-9 {
            let f0 = (z / lead_in).clamp(0.0, 1.0);
            let f1 = ((length - z) / lead_in).clamp(0.0, 1.0);
            let t = f0.min(f1);
            t * t * (3.0 - 2.0 * t)
        } else {
            1.0
        };
        for k in 0..segs {
            let th = TAU * (k as f64) / (segs as f64);
            let phi = z / pitch - (k as f64) / (segs as f64);
            let r = r_root + depth * fade * iso_profile(phi);
            vertices.push(Vec3::new(r * th.cos(), r * th.sin(), z));
        }
    }

    let bot_center = vertices.len() as u32;
    vertices.push(Vec3::new(0.0, 0.0, 0.0));
    let top_center = vertices.len() as u32;
    vertices.push(Vec3::new(0.0, 0.0, length));

    let mut tris = Vec::with_capacity(nz * segs * 2 + segs * 2);
    for iz in 0..nz {
        let b0 = (iz * segs) as u32;
        let b1 = ((iz + 1) * segs) as u32;
        for k in 0..segs {
            let k0 = k as u32;
            let k1 = ((k + 1) % segs) as u32;
            tris.push([b0 + k0, b0 + k1, b1 + k1]);
            tris.push([b0 + k0, b1 + k1, b1 + k0]);
        }
    }
    let top_ring = (nz * segs) as u32;
    for k in 0..segs {
        let k0 = k as u32;
        let k1 = ((k + 1) % segs) as u32;
        tris.push([bot_center, k1, k0]);
        tris.push([top_center, top_ring + k0, top_ring + k1]);
    }

    let mesh = Mesh::new(vertices, tris);
    let chk = mesh.check_manifold();
    if !chk.is_valid_solid() {
        return Err(KernelError::NonManifoldResult(chk));
    }
    Ok(mesh)
}
