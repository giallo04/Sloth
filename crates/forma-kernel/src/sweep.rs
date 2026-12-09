//! Generazione di solidi 2-manifold da regioni 2D (`Extrude` e `Revolve`, M-25 fase 2e).
//!
//! Convenzione:
//! - Winding antiorario (CCW) visto dall'esterno.
//! - In `Region` gli anelli esterni sono CCW e i fori sono CW; ogni triangolo restituito da
//!   `triangulate` è CCW nel piano XY.
//! - Condividendo gli stessi indici vertice tra pareti e coperchi, la mesh risultante è
//!   strutturalmente chiusa e 2-manifold (`Mesh::check_manifold()`).

use crate::KernelError;
use crate::mesh::{Mesh, Vec3};
use forma_geom2::triangulate::triangulate;
use forma_geom2::{GRID, IPoint, Region};
use forma_ir::{IrArena, IrOp, NodeId};
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};

/// Soglia minima di scala per evitare mesh degeneri.
const MIN_SCALE: f64 = 1e-6;

struct IndexedRegion {
    /// Punti unici della regione (in coordinate di griglia `IPoint`), uno per ogni vertice degli anelli.
    points: Vec<IPoint>,
    /// Anelli come sequenze di indici in `points` (esterni CCW, fori CW).
    rings: Vec<Vec<u32>>,
    /// Triangoli della regione triangolata (CCW), con indici in `points`.
    triangles: Vec<[u32; 3]>,
}

fn index_region(region: &Region) -> Result<IndexedRegion, KernelError> {
    if region.is_empty() {
        return Err(KernelError::InvalidDimensions(
            "cannot sweep an empty 2D region",
        ));
    }
    region.validate().map_err(|_| {
        KernelError::InvalidDimensions("2D profile is self-intersecting or invalid")
    })?;

    let mut points: Vec<IPoint> = Vec::new();
    let mut point_to_idx: HashMap<IPoint, u32> = HashMap::new();
    let mut rings: Vec<Vec<u32>> = Vec::with_capacity(region.rings().len());

    for ring in region.rings() {
        let mut ring_indices = Vec::with_capacity(ring.points().len());
        for &pt in ring.points() {
            let idx = if let Some(&existing) = point_to_idx.get(&pt) {
                existing
            } else {
                let new_idx = points.len() as u32;
                points.push(pt);
                point_to_idx.insert(pt, new_idx);
                new_idx
            };
            ring_indices.push(idx);
        }
        rings.push(ring_indices);
    }

    let raw_tris = triangulate(region)
        .map_err(|_| KernelError::InvalidDimensions("2D profile triangulation failed"))?;
    if raw_tris.is_empty() {
        return Err(KernelError::InvalidDimensions(
            "2D profile produced no triangles",
        ));
    }

    let mut triangles = Vec::with_capacity(raw_tris.len());
    for [p0, p1, p2] in raw_tris {
        let i0 = *point_to_idx.get(&p0).ok_or(KernelError::InvalidDimensions(
            "triangulation vertex mismatch",
        ))?;
        let i1 = *point_to_idx.get(&p1).ok_or(KernelError::InvalidDimensions(
            "triangulation vertex mismatch",
        ))?;
        let i2 = *point_to_idx.get(&p2).ok_or(KernelError::InvalidDimensions(
            "triangulation vertex mismatch",
        ))?;
        triangles.push([i0, i1, i2]);
    }

    Ok(IndexedRegion {
        points,
        rings,
        triangles,
    })
}

pub(crate) fn extrude_steps(twist_rad: f64, _scale_top: [f64; 2]) -> usize {
    if twist_rad.abs() > 1e-9 {
        // Circa 1 strato ogni 10 gradi di torsione
        ((twist_rad.abs() / (PI / 18.0)).ceil() as usize).max(2)
    } else {
        1
    }
}

pub(crate) fn extrude_point(
    pt: IPoint,
    height: f64,
    twist_rad: f64,
    scale_top: [f64; 2],
    t: f64,
) -> Vec3 {
    let x0 = pt[0] as f64 / GRID;
    let y0 = pt[1] as f64 / GRID;
    let sx = 1.0 + (scale_top[0] - 1.0) * t;
    let sy = 1.0 + (scale_top[1] - 1.0) * t;
    let x = x0 * sx;
    let y = y0 * sy;
    let angle = twist_rad * t;
    let (s, c) = angle.sin_cos();
    Vec3::new(x * c - y * s, x * s + y * c, height * t)
}

/// Estrude una regione 2D lungo +Z da `z = 0` a `z = height`, con eventuali `twist_rad` e `scale_top`.
pub fn extrude_region(
    region: &Region,
    height: f64,
    twist_rad: f64,
    scale_top: [f64; 2],
) -> Result<Mesh, KernelError> {
    if !height.is_finite()
        || height <= 0.0
        || !twist_rad.is_finite()
        || !scale_top[0].is_finite()
        || !scale_top[1].is_finite()
        || scale_top[0] < MIN_SCALE
        || scale_top[1] < MIN_SCALE
    {
        return Err(KernelError::InvalidDimensions(
            "extrude requires height > 0 and positive finite scale",
        ));
    }

    // Componenti che si toccano in un punto: `validate` rifiuta la regione nel complesso,
    // ma ogni componente da sola e' valida. Si estrudono separatamente e si concatenano.
    if region.validate().is_err() {
        let parts = forma_geom2::ops2d::split_components(region);
        if parts.len() > 1 && parts.iter().all(|p| p.validate().is_ok()) {
            let mut acc: Option<Mesh> = None;
            for p in &parts {
                let m = extrude_region(p, height, twist_rad, scale_top)?;
                match acc.as_mut() {
                    Some(a) => a.append(&m),
                    None => acc = Some(m),
                }
            }
            if let Some(m) = acc {
                return Ok(m);
            }
        }
    }

    let indexed = index_region(region)?;
    let n_pts = indexed.points.len();
    let steps = extrude_steps(twist_rad, scale_top);
    let n_layers = steps + 1;

    let mut vertices = Vec::with_capacity(n_pts * n_layers);
    for layer in 0..n_layers {
        let t = layer as f64 / steps as f64;
        for &pt in &indexed.points {
            vertices.push(extrude_point(pt, height, twist_rad, scale_top, t));
        }
    }

    let cap_tris = indexed.triangles.len() * 2;
    let wall_edges: usize = indexed.rings.iter().map(Vec::len).sum();
    let mut triangles = Vec::with_capacity(cap_tris + wall_edges * steps * 2);

    // Coperchio inferiore (z = 0): normale verso -Z => winding invertito [a, c, b]
    for &[a, b, c] in &indexed.triangles {
        triangles.push([a, c, b]);
    }

    // Coperchio superiore (z = height): normale verso +Z => winding originale [a, b, c]
    let top_offset = (steps * n_pts) as u32;
    for &[a, b, c] in &indexed.triangles {
        triangles.push([top_offset + a, top_offset + b, top_offset + c]);
    }

    // Pareti laterali: per ogni strato e per ogni spigolo (a, b) degli anelli
    for layer in 0..steps {
        let base0 = (layer * n_pts) as u32;
        let base1 = ((layer + 1) * n_pts) as u32;
        for ring in &indexed.rings {
            let m = ring.len();
            for i in 0..m {
                let a = ring[i];
                let b = ring[(i + 1) % m];
                let a0 = base0 + a;
                let b0 = base0 + b;
                let b1 = base1 + b;
                let a1 = base1 + a;
                triangles.push([a0, b0, b1]);
                triangles.push([a0, b1, a1]);
            }
        }
    }

    let mesh = Mesh::new(vertices, triangles);
    let chk = mesh.check_manifold();
    if !chk.is_closed_manifold {
        return Err(KernelError::NonManifoldResult(chk));
    }
    Ok(mesh)
}

pub(crate) fn revolve_steps(angle_rad: f64, segments: u32) -> usize {
    let base = segments.max(3) as f64;
    ((base * (angle_rad / TAU)).ceil() as usize).max(3)
}

pub(crate) fn revolve_point(pt: IPoint, theta: f64) -> Vec3 {
    let r = pt[0] as f64 / GRID;
    let z = pt[1] as f64 / GRID;
    let (s, c) = theta.sin_cos();
    Vec3::new(r * c, r * s, z)
}

/// Rivolve una regione 2D (piano `(r, z)` con `r >= 0`) attorno all'asse Z di `angle_rad`.
pub fn revolve_region(region: &Region, angle_rad: f64, segments: u32) -> Result<Mesh, KernelError> {
    if !angle_rad.is_finite() || angle_rad <= 0.0 || angle_rad > TAU + 1e-9 {
        return Err(KernelError::InvalidDimensions(
            "revolve angle must be in (0, 2*PI]",
        ));
    }
    let angle = angle_rad.min(TAU);
    let is_full_turn = (TAU - angle).abs() <= 1e-9;

    let indexed = index_region(region)?;
    for &pt in &indexed.points {
        if pt[0] < 0 {
            return Err(KernelError::InvalidDimensions(
                "revolve profile must have x >= 0",
            ));
        }
    }

    let steps = revolve_steps(angle, segments);
    let n_slices = if is_full_turn { steps } else { steps + 1 };

    let mut vertices: Vec<Vec3> = Vec::new();
    // Mappa (slice, point_idx) -> vertex_idx; i punti con r == 0 sono saldati su tutte le slice
    let mut axis_vert: HashMap<usize, u32> = HashMap::new();
    let mut slice_map = vec![vec![0u32; indexed.points.len()]; n_slices];

    for (pi, &pt) in indexed.points.iter().enumerate() {
        if pt[0] == 0 {
            let v_idx = vertices.len() as u32;
            vertices.push(Vec3::new(0.0, 0.0, pt[1] as f64 / GRID));
            axis_vert.insert(pi, v_idx);
            for row in &mut slice_map {
                row[pi] = v_idx;
            }
        }
    }

    for (s, row) in slice_map.iter_mut().enumerate() {
        let theta = if is_full_turn {
            TAU * (s as f64) / (steps as f64)
        } else {
            angle * (s as f64) / (steps as f64)
        };
        for (pi, &pt) in indexed.points.iter().enumerate() {
            if !axis_vert.contains_key(&pi) {
                let v_idx = vertices.len() as u32;
                vertices.push(revolve_point(pt, theta));
                row[pi] = v_idx;
            }
        }
    }

    let mut triangles = Vec::new();

    // Superfici di rivoluzione tra slice consecutive
    for s in 0..steps {
        let s_next = if is_full_turn { (s + 1) % steps } else { s + 1 };
        for ring in &indexed.rings {
            let m = ring.len();
            for i in 0..m {
                let a = ring[i] as usize;
                let b = ring[(i + 1) % m] as usize;
                let a0 = slice_map[s][a];
                let b0 = slice_map[s][b];
                let b1 = slice_map[s_next][b];
                let a1 = slice_map[s_next][a];

                if a0 == a1 && b0 == b1 {
                    continue;
                }
                if a0 != b0 && b0 != b1 && b1 != a0 {
                    triangles.push([a0, b1, b0]);
                }
                if a0 != b1 && b1 != a1 && a1 != a0 {
                    triangles.push([a0, a1, b1]);
                }
            }
        }
    }

    // Tappi planari di inizio e fine per rivoluzione parziale (< 360°)
    if !is_full_turn {
        for &[a, b, c] in &indexed.triangles {
            let va = slice_map[0][a as usize];
            let vb = slice_map[0][b as usize];
            let vc = slice_map[0][c as usize];
            if va != vb && vb != vc && vc != va {
                triangles.push([va, vb, vc]);
            }
        }
        let last = steps;
        for &[a, b, c] in &indexed.triangles {
            let va = slice_map[last][a as usize];
            let vb = slice_map[last][b as usize];
            let vc = slice_map[last][c as usize];
            if va != vb && vb != vc && vc != va {
                triangles.push([va, vc, vb]);
            }
        }
    }

    let mesh = Mesh::new(vertices, triangles);
    let chk = mesh.check_manifold();
    if !chk.is_closed_manifold {
        return Err(KernelError::NonManifoldResult(chk));
    }
    Ok(mesh)
}

type V3 = [f64; 3];

/// Limite di sicurezza sui vertici di uno sweep (strati x punti del profilo).
const MAX_SWEEP_VERTICES: usize = 4_000_000;

fn v_add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn v_sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn v_mul(a: V3, s: f64) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn v_dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn v_cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn v_unit(a: V3) -> Option<V3> {
    let l = v_dot(a, a).sqrt();
    if l < 1e-12 {
        None
    } else {
        Some([a[0] / l, a[1] / l, a[2] / l])
    }
}

/// Porta un profilo 2D (piano XY, z = direzione del percorso) lungo una polilinea aperta.
///
/// - Frame a minima rotazione (riflessione doppia, Wang et al. 2008): solo + - * / e sqrt.
/// - La sezione sta nel piano bisettore a ogni vertice, con tangente = somma normalizzata
///   delle direzioni adiacenti.
/// - `twist_rad` e `scale_end` crescono linearmente con la lunghezza d'arco.
/// - Un percorso rettilineo lungo +Z riproduce `extrude_region`.
/// - Errore se la curva e' troppo stretta per la dimensione del profilo (auto-intersezione).
fn guide_point_at(pts: &[[f64; 3]], cum: &[f64], u: f64) -> [f64; 3] {
    let total = *cum.last().unwrap_or(&0.0);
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
    [
        pts[j][0] + (pts[j + 1][0] - pts[j][0]) * t,
        pts[j][1] + (pts[j + 1][1] - pts[j][1]) * t,
        pts[j][2] + (pts[j + 1][2] - pts[j][2]) * t,
    ]
}

fn guide_scales_for_path(
    path: &[[f64; 3]],
    cum: &[f64],
    total: f64,
    guide: &[[f64; 3]],
) -> Result<Vec<f64>, KernelError> {
    if guide.len() < 2 {
        return Err(KernelError::InvalidDimensions(
            "sweep guide rail needs at least 2 points",
        ));
    }
    let mut gcum = Vec::with_capacity(guide.len());
    gcum.push(0.0);
    for i in 1..guide.len() {
        let dv = v_sub(guide[i], guide[i - 1]);
        let d = (dv[0] * dv[0] + dv[1] * dv[1] + dv[2] * dv[2]).sqrt();
        gcum.push(gcum[i - 1] + d);
    }
    let dv0 = v_sub(guide_point_at(guide, &gcum, 0.0), path[0]);
    let d0 = (dv0[0] * dv0[0] + dv0[1] * dv0[1] + dv0[2] * dv0[2]).sqrt();
    if d0 <= 1e-9 {
        return Err(KernelError::InvalidDimensions(
            "sweep guide rail start must be offset from path start",
        ));
    }
    let mut out = Vec::with_capacity(path.len());
    for i in 0..path.len() {
        let u = if total > 0.0 { cum[i] / total } else { 0.0 };
        let gp = guide_point_at(guide, &gcum, u);
        let dv = v_sub(gp, path[i]);
        let d = (dv[0] * dv[0] + dv[1] * dv[1] + dv[2] * dv[2]).sqrt();
        out.push((d / d0).max(MIN_SCALE));
    }
    Ok(out)
}

#[allow(clippy::needless_range_loop)]
pub fn sweep_region(
    region: &Region,
    path: &[[f64; 3]],
    twist_rad: f64,
    scale_end: [f64; 2],
) -> Result<Mesh, KernelError> {
    sweep_region_impl(region, path, twist_rad, scale_end, None)
}

#[allow(clippy::needless_range_loop)]
fn sweep_region_impl(
    region: &Region,
    path: &[[f64; 3]],
    twist_rad: f64,
    scale_end: [f64; 2],
    guide: Option<&[[f64; 3]]>,
) -> Result<Mesh, KernelError> {
    let n = path.len();
    if n < 2
        || path.iter().flatten().any(|c| !c.is_finite())
        || !twist_rad.is_finite()
        || !scale_end[0].is_finite()
        || !scale_end[1].is_finite()
        || scale_end[0] < MIN_SCALE
        || scale_end[1] < MIN_SCALE
    {
        return Err(KernelError::InvalidDimensions(
            "sweep requires a finite path of at least 2 points and positive finite scale",
        ));
    }
    let indexed = index_region(region)?;
    let n_pts = indexed.points.len();
    if n.saturating_mul(n_pts) > MAX_SWEEP_VERTICES {
        return Err(KernelError::InvalidDimensions(
            "sweep would produce too many vertices",
        ));
    }

    // Direzioni e lunghezze dei segmenti.
    let mut unit: Vec<V3> = Vec::with_capacity(n - 1);
    let mut seg_len: Vec<f64> = Vec::with_capacity(n - 1);
    let mut cum: Vec<f64> = vec![0.0; n];
    for i in 0..n - 1 {
        let d = v_sub(path[i + 1], path[i]);
        let u = v_unit(d).ok_or(KernelError::InvalidDimensions(
            "sweep path has coincident consecutive points",
        ))?;
        let l = v_dot(d, d).sqrt();
        unit.push(u);
        seg_len.push(l);
        cum[i + 1] = cum[i] + l;
    }
    let total = cum[n - 1];

    // Tangenti ai vertici.
    let mut tan: Vec<V3> = Vec::with_capacity(n);
    tan.push(unit[0]);
    for i in 1..n - 1 {
        let s = v_add(unit[i - 1], unit[i]);
        tan.push(v_unit(s).ok_or(KernelError::InvalidDimensions(
            "sweep path doubles back on itself",
        ))?);
    }
    tan.push(unit[n - 2]);

    // Curvatura: la parte interna di una curva non deve collassare.
    let extent = indexed
        .points
        .iter()
        .map(|p| {
            let (x, y) = (p[0] as f64 / GRID, p[1] as f64 / GRID);
            (x * x + y * y).sqrt()
        })
        .fold(0.0_f64, f64::max);
    let s_max = scale_end[0].max(scale_end[1]).max(1.0);
    let reach = extent * s_max;
    for i in 1..n - 1 {
        let c = v_dot(unit[i - 1], unit[i]).clamp(-1.0, 1.0);
        let tan_half = ((1.0 - c) / (1.0 + c).max(1e-12)).sqrt();
        if reach * tan_half > 0.5 * seg_len[i - 1].min(seg_len[i]) {
            return Err(KernelError::InvalidDimensions(
                "sweep path curvature is too tight for the profile size: the result would self-intersect",
            ));
        }
    }

    // Frame iniziale deterministico: proiezione di X (di Y se il percorso parte lungo X).
    let t0 = tan[0];
    let refv: V3 = if t0[0].abs() > 0.9 {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let n0 = v_unit(v_sub(refv, v_mul(t0, v_dot(refv, t0))))
        .ok_or(KernelError::InvalidDimensions("sweep frame is degenerate"))?;
    let mut normals: Vec<V3> = Vec::with_capacity(n);
    normals.push(n0);
    for i in 0..n - 1 {
        let r = normals[i];
        let v1 = v_sub(path[i + 1], path[i]);
        let c1 = v_dot(v1, v1);
        let r_l = v_sub(r, v_mul(v1, 2.0 / c1 * v_dot(v1, r)));
        let t_l = v_sub(tan[i], v_mul(v1, 2.0 / c1 * v_dot(v1, tan[i])));
        let v2 = v_sub(tan[i + 1], t_l);
        let c2 = v_dot(v2, v2);
        let r_next = if c2 < 1e-24 {
            r_l
        } else {
            v_sub(r_l, v_mul(v2, 2.0 / c2 * v_dot(v2, r_l)))
        };
        // Riortogonalizza contro la tangente e normalizza.
        let r_next = v_sub(r_next, v_mul(tan[i + 1], v_dot(r_next, tan[i + 1])));
        normals.push(
            v_unit(r_next).ok_or(KernelError::InvalidDimensions("sweep frame is degenerate"))?,
        );
    }

    let g_scales = match guide {
        Some(g) => Some(guide_scales_for_path(path, &cum, total, g)?),
        None => None,
    };

    // Vertici: uno strato per punto del percorso.
    let mut vertices: Vec<Vec3> = Vec::with_capacity(n * n_pts);
    for i in 0..n {
        let u = if total > 0.0 { cum[i] / total } else { 0.0 };
        let gs = g_scales.as_ref().map_or(1.0, |v| v[i]);
        let sx = (1.0 + (scale_end[0] - 1.0) * u) * gs;
        let sy = (1.0 + (scale_end[1] - 1.0) * u) * gs;
        let (s, c) = (twist_rad * u).sin_cos();
        let nrm = normals[i];
        let bin = v_cross(tan[i], nrm);
        for &pt in &indexed.points {
            let x = pt[0] as f64 / GRID * sx;
            let y = pt[1] as f64 / GRID * sy;
            let xr = x * c - y * s;
            let yr = x * s + y * c;
            vertices.push(Vec3::new(
                path[i][0] + xr * nrm[0] + yr * bin[0],
                path[i][1] + xr * nrm[1] + yr * bin[1],
                path[i][2] + xr * nrm[2] + yr * bin[2],
            ));
        }
    }

    // Topologia identica a `extrude_region`: coperchi + pareti con indici condivisi.
    let steps = n - 1;
    let cap_tris = indexed.triangles.len() * 2;
    let wall_edges: usize = indexed.rings.iter().map(Vec::len).sum();
    let mut triangles = Vec::with_capacity(cap_tris + wall_edges * steps * 2);
    for &[a, b, c] in &indexed.triangles {
        triangles.push([a, c, b]);
    }
    let top_offset = (steps * n_pts) as u32;
    for &[a, b, c] in &indexed.triangles {
        triangles.push([top_offset + a, top_offset + b, top_offset + c]);
    }
    for layer in 0..steps {
        let base0 = (layer * n_pts) as u32;
        let base1 = ((layer + 1) * n_pts) as u32;
        for ring in &indexed.rings {
            let m = ring.len();
            for i in 0..m {
                let a = ring[i];
                let b = ring[(i + 1) % m];
                let (a0, b0, b1, a1) = (base0 + a, base0 + b, base1 + b, base1 + a);
                triangles.push([a0, b0, b1]);
                triangles.push([a0, b1, a1]);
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

/// Porta un profilo 2D lungo una polilinea CHIUSA (senza punto finale duplicato): toro, senza tappi.
///
/// - Stessi frame a minima rotazione di `sweep_region`, propagati lungo tutto il giro.
/// - Olonomia: dopo un giro il frame torna ruotato di `phi` attorno alla tangente; la rotazione
///   `-phi` e' distribuita linearmente sulla lunghezza d'arco, cosi' l'ultimo anello combacia col primo.
/// - `twist_rad` deve essere multiplo di 2*PI e `scale_end` = 1, altrimenti la sezione non si richiude.
#[allow(clippy::needless_range_loop)]
pub fn sweep_region_closed(
    region: &Region,
    path: &[[f64; 3]],
    twist_rad: f64,
    scale_end: [f64; 2],
) -> Result<Mesh, KernelError> {
    let n = path.len();
    if n < 3 || path.iter().flatten().any(|c| !c.is_finite()) || !twist_rad.is_finite() {
        return Err(KernelError::InvalidDimensions(
            "closed sweep requires a finite path of at least 3 points",
        ));
    }
    if (scale_end[0] - 1.0).abs() > 1e-12 || (scale_end[1] - 1.0).abs() > 1e-12 {
        return Err(KernelError::InvalidDimensions(
            "sweep along a closed path requires scale 1 (the section must close on itself)",
        ));
    }
    let k = twist_rad / TAU;
    if (k - k.round()).abs() > 1e-9 {
        return Err(KernelError::InvalidDimensions(
            "sweep along a closed path requires a twist that is a multiple of 360deg",
        ));
    }
    let indexed = index_region(region)?;
    let n_pts = indexed.points.len();
    if n.saturating_mul(n_pts) > MAX_SWEEP_VERTICES {
        return Err(KernelError::InvalidDimensions(
            "sweep would produce too many vertices",
        ));
    }

    // Segmenti ciclici: i -> (i + 1) % n.
    let mut unit: Vec<V3> = Vec::with_capacity(n);
    let mut seg_len: Vec<f64> = Vec::with_capacity(n);
    let mut cum: Vec<f64> = vec![0.0; n + 1];
    for i in 0..n {
        let d = v_sub(path[(i + 1) % n], path[i]);
        let u = v_unit(d).ok_or(KernelError::InvalidDimensions(
            "sweep path has coincident consecutive points",
        ))?;
        let l = v_dot(d, d).sqrt();
        unit.push(u);
        seg_len.push(l);
        cum[i + 1] = cum[i] + l;
    }
    let total = cum[n];

    // Tangenti ai vertici (bisettore dei due segmenti adiacenti).
    let mut tan: Vec<V3> = Vec::with_capacity(n);
    for i in 0..n {
        let s = v_add(unit[(i + n - 1) % n], unit[i]);
        tan.push(v_unit(s).ok_or(KernelError::InvalidDimensions(
            "sweep path doubles back on itself",
        ))?);
    }

    // Curvatura (scala = 1, quindi reach = extent).
    let reach = indexed
        .points
        .iter()
        .map(|p| {
            let (x, y) = (p[0] as f64 / GRID, p[1] as f64 / GRID);
            (x * x + y * y).sqrt()
        })
        .fold(0.0_f64, f64::max);
    for i in 0..n {
        let prev = (i + n - 1) % n;
        let c = v_dot(unit[prev], unit[i]).clamp(-1.0, 1.0);
        let tan_half = ((1.0 - c) / (1.0 + c).max(1e-12)).sqrt();
        if reach * tan_half > 0.5 * seg_len[prev].min(seg_len[i]) {
            return Err(KernelError::InvalidDimensions(
                "sweep path curvature is too tight for the profile size: the result would self-intersect",
            ));
        }
    }

    // Frame iniziale deterministico (come nel caso aperto).
    let t0 = tan[0];
    let refv: V3 = if t0[0].abs() > 0.9 {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let n0 = v_unit(v_sub(refv, v_mul(t0, v_dot(refv, t0))))
        .ok_or(KernelError::InvalidDimensions("sweep frame is degenerate"))?;
    // normals[i] per i in 0..n; normals[n] e' il frame trasportato di ritorno sul vertice 0.
    let mut normals: Vec<V3> = Vec::with_capacity(n + 1);
    normals.push(n0);
    for i in 0..n {
        let j = (i + 1) % n;
        let r = normals[i];
        let v1 = v_sub(path[j], path[i]);
        let c1 = v_dot(v1, v1);
        let r_l = v_sub(r, v_mul(v1, 2.0 / c1 * v_dot(v1, r)));
        let t_l = v_sub(tan[i], v_mul(v1, 2.0 / c1 * v_dot(v1, tan[i])));
        let v2 = v_sub(tan[j], t_l);
        let c2 = v_dot(v2, v2);
        let r_next = if c2 < 1e-24 {
            r_l
        } else {
            v_sub(r_l, v_mul(v2, 2.0 / c2 * v_dot(v2, r_l)))
        };
        let r_next = v_sub(r_next, v_mul(tan[j], v_dot(r_next, tan[j])));
        normals.push(
            v_unit(r_next).ok_or(KernelError::InvalidDimensions("sweep frame is degenerate"))?,
        );
    }

    // Olonomia: angolo di cui il frame di ritorno e' ruotato rispetto a n0 attorno a t0.
    let n_end = normals[n];
    let bin0 = v_cross(t0, n0);
    let phi = v_dot(n_end, bin0).atan2(v_dot(n_end, n0));
    let spin = twist_rad - phi;

    let mut vertices: Vec<Vec3> = Vec::with_capacity(n * n_pts);
    for i in 0..n {
        let u = if total > 0.0 { cum[i] / total } else { 0.0 };
        let (s, c) = (spin * u).sin_cos();
        let nrm = normals[i];
        let bin = v_cross(tan[i], nrm);
        for &pt in &indexed.points {
            let x = pt[0] as f64 / GRID;
            let y = pt[1] as f64 / GRID;
            let xr = x * c - y * s;
            let yr = x * s + y * c;
            vertices.push(Vec3::new(
                path[i][0] + xr * nrm[0] + yr * bin[0],
                path[i][1] + xr * nrm[1] + yr * bin[1],
                path[i][2] + xr * nrm[2] + yr * bin[2],
            ));
        }
    }

    // Solo pareti: lo strato n coincide con lo strato 0.
    let wall_edges: usize = indexed.rings.iter().map(Vec::len).sum();
    let mut triangles = Vec::with_capacity(wall_edges * n * 2);
    for layer in 0..n {
        let base0 = (layer * n_pts) as u32;
        let base1 = (((layer + 1) % n) * n_pts) as u32;
        for ring in &indexed.rings {
            let m = ring.len();
            for i in 0..m {
                let a = ring[i];
                let b = ring[(i + 1) % m];
                let (a0, b0, b1, a1) = (base0 + a, base0 + b, base1 + b, base1 + a);
                triangles.push([a0, b0, b1]);
                triangles.push([a0, b1, a1]);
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

/// Sweep a partire dai nodi IR (profilo 2D e nodo `Path`, aperto o chiuso).
pub fn sweep_from_ir(
    arena: &IrArena,
    profile: NodeId,
    path: NodeId,
    twist_rad: f64,
    scale_end: [f64; 2],
) -> Result<Mesh, KernelError> {
    let region = crate::region::realize_region(arena, profile)?;
    match &arena.get(path).op {
        IrOp::Path {
            closed: false,
            points,
            ..
        } => sweep_region(&region, points, twist_rad, scale_end),
        IrOp::Path {
            closed: true,
            points,
            ..
        } => sweep_region_closed(&region, points, twist_rad, scale_end),
        _ => Err(KernelError::InvalidDimensions("sweep expects a path node")),
    }
}

/// Sweep con guide rail 3D (M-54).
pub fn sweep_from_ir_guided(
    arena: &IrArena,
    profile: NodeId,
    path: NodeId,
    guide: NodeId,
    twist_rad: f64,
    scale_end: [f64; 2],
) -> Result<Mesh, KernelError> {
    let region = crate::region::realize_region(arena, profile)?;
    let guide_pts = match &arena.get(guide).op {
        IrOp::Path { points, .. } => points.as_slice(),
        _ => {
            return Err(KernelError::InvalidDimensions(
                "sweep guide expects a path node",
            ));
        }
    };
    match &arena.get(path).op {
        IrOp::Path {
            closed: false,
            points,
            ..
        } => sweep_region_impl(&region, points, twist_rad, scale_end, Some(guide_pts)),
        IrOp::Path { closed: true, .. } => Err(KernelError::InvalidDimensions(
            "sweep with guide rail requires an open path",
        )),
        _ => Err(KernelError::InvalidDimensions("sweep expects a path node")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use forma_geom2::boolean::{BoolOp, boolean};

    fn circle_pts(r: f64, n: usize) -> Vec<[f64; 2]> {
        (0..n)
            .map(|i| {
                let t = TAU * i as f64 / n as f64;
                [r * t.cos(), r * t.sin()]
            })
            .collect()
    }

    fn ring_path(r: f64, n: usize, wave: f64) -> Vec<[f64; 3]> {
        (0..n)
            .map(|i| {
                let t = TAU * i as f64 / n as f64;
                [r * t.cos(), r * t.sin(), wave * (2.0 * t).sin()]
            })
            .collect()
    }

    #[test]
    fn closed_sweep_of_a_circle_is_a_torus() {
        let region = Region::polygon(&circle_pts(2.0, 24), &[]).unwrap();
        let mesh =
            sweep_region_closed(&region, &ring_path(10.0, 64, 0.0), 0.0, [1.0, 1.0]).unwrap();
        assert!(mesh.check_manifold().is_valid_solid());
        let exact = 2.0 * PI * PI * 10.0 * 2.0 * 2.0;
        let ratio = mesh.volume_mm3() / exact;
        assert!((ratio - 1.0).abs() < 0.04, "ratio = {ratio}");
    }

    #[test]
    fn closed_sweep_on_a_non_planar_loop_is_valid() {
        let region = Region::polygon(&circle_pts(1.5, 16), &[]).unwrap();
        let path = ring_path(12.0, 96, 3.0);
        for twist in [0.0, TAU, -TAU] {
            let mesh = sweep_region_closed(&region, &path, twist, [1.0, 1.0]).unwrap();
            assert!(mesh.check_manifold().is_valid_solid(), "twist = {twist}");
        }
    }

    #[test]
    fn closed_sweep_rejects_partial_twist_and_scale() {
        let region = Region::polygon(&circle_pts(2.0, 16), &[]).unwrap();
        let path = ring_path(10.0, 48, 0.0);
        assert!(sweep_region_closed(&region, &path, 1.0, [1.0, 1.0]).is_err());
        assert!(sweep_region_closed(&region, &path, 0.0, [1.0, 2.0]).is_err());
    }

    fn sq(x: f64, y: f64, s: f64) -> Vec<[f64; 2]> {
        vec![[x, y], [x + s, y], [x + s, y + s], [x, y + s]]
    }

    #[test]
    fn extrude_square_is_closed_manifold_with_exact_volume() {
        let reg = Region::polygon(&sq(0.0, 0.0, 10.0), &[]).unwrap();
        let mesh = extrude_region(&reg, 5.0, 0.0, [1.0, 1.0]).unwrap();
        assert!(mesh.check_manifold().is_closed_manifold);
        assert!((mesh.volume_mm3() - 500.0).abs() < 1e-6);
    }

    #[test]
    fn extrude_with_hole_is_closed_manifold_with_exact_volume() {
        let reg = Region::polygon(&sq(0.0, 0.0, 10.0), &[sq(3.0, 3.0, 4.0)]).unwrap();
        let mesh = extrude_region(&reg, 6.0, 0.0, [1.0, 1.0]).unwrap();
        assert!(mesh.check_manifold().is_closed_manifold);
        assert!((mesh.volume_mm3() - 504.0).abs() < 1e-6);
    }

    #[test]
    fn extrude_with_island_inside_hole_is_closed_manifold() {
        let frame = Region::polygon(&sq(0.0, 0.0, 20.0), &[sq(4.0, 4.0, 12.0)]).unwrap();
        let island = Region::polygon(&sq(8.0, 8.0, 4.0), &[]).unwrap();
        let reg = boolean(BoolOp::Union, &frame, &island).unwrap();
        let mesh = extrude_region(&reg, 3.0, 0.0, [1.0, 1.0]).unwrap();
        assert!(mesh.check_manifold().is_closed_manifold);
        assert!((mesh.volume_mm3() - 816.0).abs() < 1e-6);
    }

    #[test]
    fn extrude_with_twist_and_scale_is_closed_manifold() {
        let reg = Region::polygon(&sq(-5.0, -5.0, 10.0), &[sq(-2.0, -2.0, 4.0)]).unwrap();
        let mesh = extrude_region(&reg, 20.0, PI / 2.0, [0.5, 0.5]).unwrap();
        assert!(mesh.check_manifold().is_closed_manifold);
        assert!(mesh.volume_mm3() > 0.0);
    }

    #[test]
    fn revolve_full_and_partial_are_closed_manifold() {
        let reg = Region::polygon(&sq(5.0, 0.0, 5.0), &[]).unwrap();
        let full = revolve_region(&reg, TAU, 128).unwrap();
        assert!(full.check_manifold().is_closed_manifold);
        let expected = 375.0 * PI;
        assert!((full.volume_mm3() - expected).abs() < 2.0);

        let half = revolve_region(&reg, PI, 128).unwrap();
        assert!(half.check_manifold().is_closed_manifold);
        assert!((half.volume_mm3() - expected * 0.5).abs() < 1.5);
    }

    #[test]
    fn revolve_touching_axis_welds_poles_cleanly() {
        let cone_prof = Region::polygon(&[[0.0, 0.0], [6.0, 0.0], [0.0, 10.0]], &[]).unwrap();
        let mesh = revolve_region(&cone_prof, TAU, 128).unwrap();
        assert!(mesh.check_manifold().is_closed_manifold);
        assert!((mesh.volume_mm3() - 120.0 * PI).abs() < 1.0);
    }
}
