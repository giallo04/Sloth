// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

#![allow(clippy::needless_range_loop)]
//! M-29: loft fra sezioni 2D lungo +Z.
//!
//! - Ogni sezione ha un contorno esterno (CCW) e zero o piu' buchi (CW, ordinati per area
//!   decrescente). Tutte le sezioni devono avere lo stesso numero di buchi.
//! - I contorni corrispondenti sono ricampionati allo stesso numero di punti inserendo
//!   punti medi sul lato piu' lungo (i vertici originali restano), agganciati alla griglia
//!   della `Region`, poi ruotati ciclicamente per minimizzare la somma dei quadrati delle
//!   distanze dalla sezione precedente (spareggio: primo indice).
//! - `smooth`: Catmull-Rom uniforme sulle posizioni xy fra le sezioni; la quota e' lineare.
//! - Solo + - * / e sqrt (nessuna funzione trascendente): risultato deterministico.

use crate::KernelError;
use crate::mesh::{Mesh, Vec3};
use sloth_geom2::triangulate::triangulate;
use sloth_geom2::{GRID, IPoint, Region};
use sloth_ir::{IrArena, NodeId};
use std::cmp::Ordering;
use std::collections::HashMap;

type P2 = [f64; 2];

const MAX_LOFT_VERTICES: usize = 4_000_000;
const MAX_SAMPLES: usize = 4096;
const MAX_STEPS: usize = 64;
const MAX_SECTIONS: usize = 256;

fn cmp2(a: P2, b: P2) -> Ordering {
    a[0].partial_cmp(&b[0])
        .unwrap_or(Ordering::Equal)
        .then(a[1].partial_cmp(&b[1]).unwrap_or(Ordering::Equal))
}

fn lex_min(r: &[P2]) -> P2 {
    r.iter().copied().fold(
        r[0],
        |m, p| if cmp2(p, m) == Ordering::Less { p } else { m },
    )
}

/// Doppia area con segno (formula dei lacci).
fn area2(r: &[P2]) -> f64 {
    let n = r.len();
    let mut a = 0.0;
    for i in 0..n {
        let (p, q) = (r[i], r[(i + 1) % n]);
        a += p[0] * q[1] - q[0] * p[1];
    }
    a
}

fn snap(p: P2) -> P2 {
    [(p[0] * GRID).round() / GRID, (p[1] * GRID).round() / GRID]
}

fn to_ip(p: P2) -> IPoint {
    [(p[0] * GRID).round() as _, (p[1] * GRID).round() as _]
}

/// Contorni di una sezione: esterno per primo, poi i buchi per area decrescente.
fn loft_rings(region: &Region) -> Result<Vec<Vec<P2>>, KernelError> {
    if region.is_empty() {
        return Err(KernelError::InvalidDimensions(
            "loft section is an empty 2D region",
        ));
    }
    region.validate().map_err(|_| {
        KernelError::InvalidDimensions("loft section is self-intersecting or invalid")
    })?;
    let mut outers: Vec<Vec<P2>> = Vec::new();
    let mut holes: Vec<(f64, Vec<P2>)> = Vec::new();
    for ring in region.rings() {
        let pts: Vec<P2> = ring
            .points()
            .iter()
            .map(|p| [p[0] as f64 / GRID, p[1] as f64 / GRID])
            .collect();
        if pts.len() < 3 {
            return Err(KernelError::InvalidDimensions(
                "loft section has a degenerate contour",
            ));
        }
        let a = area2(&pts);
        if a > 0.0 {
            outers.push(pts);
        } else {
            holes.push((-a, pts));
        }
    }
    if outers.len() != 1 {
        return Err(KernelError::InvalidDimensions(
            "loft sections must have exactly one outer contour",
        ));
    }
    holes.sort_by(|a, b| {
        b.0.partial_cmp(&a.0)
            .unwrap_or(Ordering::Equal)
            .then_with(|| cmp2(lex_min(&a.1), lex_min(&b.1)))
    });
    let mut out = Vec::with_capacity(1 + holes.len());
    out.push(outers.remove(0));
    out.extend(holes.into_iter().map(|(_, p)| p));
    Ok(out)
}

/// Porta il contorno a `n` punti dividendo ripetutamente il lato piu' lungo.
fn resample(r: &[P2], n: usize) -> Vec<P2> {
    let mut v = r.to_vec();
    while v.len() < n {
        let m = v.len();
        let mut best = 0;
        let mut best_l = -1.0;
        for i in 0..m {
            let (a, b) = (v[i], v[(i + 1) % m]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let l = dx * dx + dy * dy;
            if l > best_l {
                best_l = l;
                best = i;
            }
        }
        let (a, b) = (v[best], v[(best + 1) % m]);
        v.insert(best + 1, [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5]);
    }
    v
}

fn normalise(r: &[P2], n: usize) -> Result<Vec<P2>, KernelError> {
    let v: Vec<P2> = resample(r, n).into_iter().map(snap).collect();
    let m = v.len();
    for i in 0..m {
        if v[i] == v[(i + 1) % m] {
            return Err(KernelError::InvalidDimensions(
                "loft section is too small to be resampled: reduce `samples`",
            ));
        }
    }
    Ok(v)
}

fn rotate(v: &[P2], s: usize) -> Vec<P2> {
    let n = v.len();
    (0..n).map(|i| v[(i + s) % n]).collect()
}

fn best_shift(prev: &[P2], cur: &[P2]) -> usize {
    let n = cur.len();
    let mut best = 0;
    let mut best_d = f64::INFINITY;
    for s in 0..n {
        let mut d = 0.0;
        for i in 0..n {
            let q = cur[(i + s) % n];
            let (dx, dy) = (q[0] - prev[i][0], q[1] - prev[i][1]);
            d += dx * dx + dy * dy;
        }
        if d < best_d {
            best_d = d;
            best = s;
        }
    }
    best
}

/// Catmull-Rom uniforme su una coordinata.
fn cr1(a: f64, b: f64, c: f64, d: f64, t: f64) -> f64 {
    let t2 = t * t;
    let t3 = t2 * t;
    0.5 * ((2.0 * b)
        + (-a + c) * t
        + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2
        + (-a + 3.0 * b - 3.0 * c + d) * t3)
}

/// Triangoli del tappo: indici locali (posizione nello strato).
fn cap_triangles(
    flat: &[P2],
    ring_off: &[usize],
    counts: &[usize],
) -> Result<Vec<[u32; 3]>, KernelError> {
    let outer: Vec<P2> = flat[ring_off[0]..ring_off[0] + counts[0]].to_vec();
    let holes: Vec<Vec<P2>> = (1..counts.len())
        .map(|k| flat[ring_off[k]..ring_off[k] + counts[k]].to_vec())
        .collect();
    let region = Region::polygon(&outer, &holes).map_err(|_| {
        KernelError::InvalidDimensions("loft section is invalid after normalisation")
    })?;
    let total: usize = region.rings().iter().map(|r| r.points().len()).sum();
    if total != flat.len() {
        return Err(KernelError::InvalidDimensions(
            "loft section lost vertices during normalisation",
        ));
    }
    let tris = triangulate(&region)
        .map_err(|_| KernelError::InvalidDimensions("loft cap triangulation failed"))?;
    let mut map: HashMap<IPoint, u32> = HashMap::with_capacity(flat.len());
    for (i, p) in flat.iter().enumerate() {
        map.insert(to_ip(*p), i as u32);
    }
    let mut out = Vec::with_capacity(tris.len());
    for [p0, p1, p2] in tris {
        let get = |p: IPoint| {
            map.get(&p)
                .copied()
                .ok_or(KernelError::InvalidDimensions("loft cap vertex mismatch"))
        };
        out.push([get(p0)?, get(p1)?, get(p2)?]);
    }
    Ok(out)
}

fn loft_guide_radius_at_z(guide: &[[f64; 3]], z: f64) -> f64 {
    // Interpolazione lineare del raggio radiale hypot(x, y) lungo la guida rispetto a z.
    for w in guide.windows(2) {
        let (a, b) = (w[0], w[1]);
        if (a[2] <= z && z <= b[2]) || (b[2] <= z && z <= a[2]) {
            let dz = b[2] - a[2];
            let t = if dz.abs() > 1e-12 {
                ((z - a[2]) / dz).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let x = a[0] + (b[0] - a[0]) * t;
            let y = a[1] + (b[1] - a[1]) * t;
            return (x * x + y * y).sqrt();
        }
    }
    let first = guide[0];
    let last = guide[guide.len() - 1];
    let pick = if (z - first[2]).abs() <= (z - last[2]).abs() {
        first
    } else {
        last
    };
    (pick[0] * pick[0] + pick[1] * pick[1]).sqrt()
}

pub fn loft_regions(
    regions: &[Region],
    zs: &[f64],
    samples: usize,
    smooth: bool,
    steps: usize,
) -> Result<Mesh, KernelError> {
    loft_regions_impl(regions, zs, samples, smooth, steps, None)
}

fn loft_regions_impl(
    regions: &[Region],
    zs: &[f64],
    samples: usize,
    smooth: bool,
    steps: usize,
    guide: Option<&[[f64; 3]]>,
) -> Result<Mesh, KernelError> {
    let m = regions.len();
    if !(2..=MAX_SECTIONS).contains(&m) || zs.len() != m || zs.iter().any(|z| !z.is_finite()) {
        return Err(KernelError::InvalidDimensions(
            "loft requires 2 to 256 sections and one finite height per section",
        ));
    }
    if zs.windows(2).any(|w| w[1] <= w[0]) {
        return Err(KernelError::InvalidDimensions(
            "loft heights must be strictly increasing",
        ));
    }
    if samples != 0 && !(3..=MAX_SAMPLES).contains(&samples) {
        return Err(KernelError::InvalidDimensions(
            "loft samples must be in 3..=4096",
        ));
    }
    if smooth && !(1..=MAX_STEPS).contains(&steps) {
        return Err(KernelError::InvalidDimensions(
            "loft steps must be in 1..=64",
        ));
    }
    let steps = if smooth { steps } else { 1 };

    let mut raw: Vec<Vec<Vec<P2>>> = Vec::with_capacity(m);
    for r in regions {
        raw.push(loft_rings(r)?);
    }
    let n_rings = raw[0].len();
    if raw.iter().any(|r| r.len() != n_rings) {
        return Err(KernelError::InvalidDimensions(
            "loft sections must have the same number of holes",
        ));
    }
    let mut counts = vec![0usize; n_rings];
    for k in 0..n_rings {
        let mx = raw.iter().map(|r| r[k].len()).max().unwrap_or(3);
        counts[k] = if samples == 0 {
            mx
        } else if samples >= mx {
            samples
        } else {
            return Err(KernelError::InvalidDimensions(
                "loft samples is smaller than the number of section vertices",
            ));
        };
    }
    let mut ring_off = vec![0usize; n_rings];
    let mut total = 0usize;
    for k in 0..n_rings {
        ring_off[k] = total;
        total += counts[k];
    }
    let n_layers = (m - 1) * steps + 1;
    if n_layers.saturating_mul(total) > MAX_LOFT_VERTICES {
        return Err(KernelError::InvalidDimensions(
            "loft would produce too many vertices",
        ));
    }

    let mut aligned: Vec<Vec<Vec<P2>>> = Vec::with_capacity(m);
    for s in 0..m {
        let mut out = Vec::with_capacity(n_rings);
        for k in 0..n_rings {
            let v = normalise(&raw[s][k], counts[k])?;
            let shift = if s == 0 {
                let lm = lex_min(&v);
                v.iter().position(|p| *p == lm).unwrap_or(0)
            } else {
                best_shift(&aligned[s - 1][k], &v)
            };
            out.push(rotate(&v, shift));
        }
        aligned.push(out);
    }
    let flat: Vec<Vec<P2>> = aligned
        .iter()
        .map(|rings| rings.iter().flatten().copied().collect())
        .collect();

    // Strati: le sezioni sono esatte; gli strati intermedi (smooth) sono interpolati.
    let mut layers: Vec<(Vec<P2>, f64)> = Vec::with_capacity(n_layers);
    for i in 0..m - 1 {
        for j in 0..steps {
            if j == 0 {
                layers.push((flat[i].clone(), zs[i]));
                continue;
            }
            let t = j as f64 / steps as f64;
            let z = zs[i] + (zs[i + 1] - zs[i]) * t;
            let p0 = &flat[i.saturating_sub(1)];
            let p1 = &flat[i];
            let p2 = &flat[i + 1];
            let p3 = &flat[(i + 2).min(m - 1)];
            let pts: Vec<P2> = (0..total)
                .map(|q| {
                    [
                        cr1(p0[q][0], p1[q][0], p2[q][0], p3[q][0], t),
                        cr1(p0[q][1], p1[q][1], p2[q][1], p3[q][1], t),
                    ]
                })
                .collect();
            layers.push((pts, z));
        }
    }
    layers.push((flat[m - 1].clone(), zs[m - 1]));

    let r0_guide = match guide {
        Some(g) => {
            if g.len() < 2 {
                return Err(KernelError::InvalidDimensions(
                    "loft guide rail needs at least 2 points",
                ));
            }
            let r0 = loft_guide_radius_at_z(g, zs[0]);
            if r0 <= 1e-9 {
                return Err(KernelError::InvalidDimensions(
                    "loft guide rail radius at z0 must be > 0",
                ));
            }
            Some((g, r0))
        }
        None => None,
    };

    let mut vertices: Vec<Vec3> = Vec::with_capacity(layers.len() * total);
    for (pts, z) in &layers {
        let gs = match r0_guide {
            Some((g, r0)) => (loft_guide_radius_at_z(g, *z) / r0).max(0.05),
            None => 1.0,
        };
        for p in pts {
            vertices.push(Vec3::new(p[0] * gs, p[1] * gs, *z));
        }
    }

    let bottom = cap_triangles(&flat[0], &ring_off, &counts)?;
    let top = cap_triangles(&flat[m - 1], &ring_off, &counts)?;
    let wall_edges: usize = counts.iter().sum();
    let mut triangles: Vec<[u32; 3]> =
        Vec::with_capacity(bottom.len() + top.len() + wall_edges * (layers.len() - 1) * 2);
    for &[a, b, c] in &bottom {
        triangles.push([a, c, b]);
    }
    let top_off = ((layers.len() - 1) * total) as u32;
    for &[a, b, c] in &top {
        triangles.push([top_off + a, top_off + b, top_off + c]);
    }
    for l in 0..layers.len() - 1 {
        let b0 = (l * total) as u32;
        let b1 = ((l + 1) * total) as u32;
        for k in 0..n_rings {
            let off = ring_off[k] as u32;
            let c = counts[k];
            for i in 0..c {
                let a = off + i as u32;
                let b = off + ((i + 1) % c) as u32;
                triangles.push([b0 + a, b0 + b, b1 + b]);
                triangles.push([b0 + a, b1 + b, b1 + a]);
            }
        }
    }

    let mesh = Mesh::new(vertices, triangles);
    let chk = mesh.check_manifold();
    if !chk.is_valid_solid() {
        return Err(KernelError::NonManifoldResult(chk));
    }
    Ok(mesh)
}

/// Loft a partire dai nodi IR delle sezioni.
pub fn loft_from_ir(
    arena: &IrArena,
    sections: &[NodeId],
    zs: &[f64],
    samples: u32,
    smooth: bool,
    steps: u32,
) -> Result<Mesh, KernelError> {
    let mut regions = Vec::with_capacity(sections.len());
    for &s in sections {
        regions.push(crate::region::realize_region(arena, s)?);
    }
    loft_regions(&regions, zs, samples as usize, smooth, steps as usize)
}

/// Loft con guide rail 3D (M-54).
pub fn loft_from_ir_guided(
    arena: &IrArena,
    sections: &[NodeId],
    zs: &[f64],
    guide: NodeId,
    samples: u32,
    smooth: bool,
    steps: u32,
) -> Result<Mesh, KernelError> {
    let mut regions = Vec::with_capacity(sections.len());
    for &s in sections {
        regions.push(crate::region::realize_region(arena, s)?);
    }
    let guide_pts = match &arena.get(guide).op {
        sloth_ir::IrOp::Path { points, .. } => points.as_slice(),
        _ => {
            return Err(KernelError::InvalidDimensions(
                "loft guide expects a path node",
            ));
        }
    };
    loft_regions_impl(
        &regions,
        zs,
        samples as usize,
        smooth,
        steps as usize,
        Some(guide_pts),
    )
}
