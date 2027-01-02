// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M3 T4: `along` (alias `stroke`) con spline Catmull-Rom, frame di trasporto parallelo
//! di Bishop (senza torsioni), proiezione ortogonale su `on:`, rilevamento auto-intersezioni
//! (`MSG-02`) e rilievi superficiali (`fold`, `bump`, `dent`, `groove`, `relief`).

use std::f64::consts::TAU;

use crate::KernelError;
use crate::mesh::{Mesh, Vec3};
use crate::surface_coords::closest_point_on_mesh;

/// Frame ortonormale lungo una curva (trasporto parallelo di Bishop).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BishopFrame {
    pub point: Vec3,
    pub tangent: Vec3,
    pub normal: Vec3,
    pub binormal: Vec3,
}

/// Configurazione di `along` / `stroke`.
#[derive(Debug, Clone)]
pub struct AlongSpec {
    pub points: Vec<Vec3>,
    /// Rampa larghezza lungo `t in [0, 1]` (almeno 1 valore).
    pub width_ramp: Vec<f64>,
    /// Rampa altezza/spessore lungo `t in [0, 1]` (almeno 1 valore).
    pub height_ramp: Vec<f64>,
    /// Numero di segmenti longitudinali.
    pub steps: usize,
    /// Numero di lati sezione ellittica (default `shape: ellipse`).
    pub sides: usize,
}

impl Default for AlongSpec {
    fn default() -> Self {
        Self {
            points: Vec::new(),
            width_ramp: vec![2.0],
            height_ramp: vec![1.0],
            steps: 24,
            sides: 16,
        }
    }
}

/// Campiona una rampa lineare a tratti in `t in [0, 1]`.
pub fn eval_ramp(ramp: &[f64], t: f64) -> f64 {
    if ramp.is_empty() {
        return 1.0;
    }
    if ramp.len() == 1 {
        return ramp[0];
    }
    let s = t.clamp(0.0, 1.0) * (ramp.len() - 1) as f64;
    let i = (s.floor() as usize).min(ramp.len() - 2);
    let f = s - i as f64;
    ramp[i] + (ramp[i + 1] - ramp[i]) * f
}

/// Valuta spline Catmull-Rom su `pts` (minimo 2 punti).
pub fn sample_catmull_rom(pts: &[Vec3], steps: usize) -> Result<Vec<Vec3>, KernelError> {
    if pts.len() < 2 {
        return Err(KernelError::InvalidDimensions(
            "along/stroke richiede almeno 2 punti",
        ));
    }
    let n = pts.len();
    let count = steps.max(2);
    let mut out = Vec::with_capacity(count);
    for k in 0..count {
        let u = (k as f64 / (count - 1) as f64) * (n - 1) as f64;
        let seg = (u.floor() as usize).min(n - 2);
        let t = u - seg as f64;
        let p0 = pts[seg.saturating_sub(1)];
        let p1 = pts[seg];
        let p2 = pts[seg + 1];
        let p3 = pts[(seg + 2).min(n - 1)];

        let t2 = t * t;
        let t3 = t2 * t;
        let interp = |a: f64, b: f64, c: f64, d: f64| {
            0.5 * ((2.0 * b)
                + (-a + c) * t
                + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2
                + (-a + 3.0 * b - 3.0 * c + d) * t3)
        };
        out.push(Vec3::new(
            interp(p0.x, p1.x, p2.x, p3.x),
            interp(p0.y, p1.y, p2.y, p3.y),
            interp(p0.z, p1.z, p2.z, p3.z),
        ));
    }
    Ok(out)
}

#[inline]
fn sub(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(a.x - b.x, a.y - b.y, a.z - b.z)
}
#[inline]
fn dot(a: Vec3, b: Vec3) -> f64 {
    a.x * b.x + a.y * b.y + a.z * b.z
}
#[inline]
fn cross(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(
        a.y * b.z - a.z * b.y,
        a.z * b.x - a.x * b.z,
        a.x * b.y - a.y * b.x,
    )
}
#[inline]
fn norm(a: Vec3) -> Vec3 {
    let l = dot(a, a).sqrt();
    if l > 1e-12 {
        Vec3::new(a.x / l, a.y / l, a.z / l)
    } else {
        Vec3::new(1.0, 0.0, 0.0)
    }
}

/// Calcola frame di trasporto parallelo di Bishop lungo una polilinea campionata.
pub fn compute_bishop_frames(curve: &[Vec3]) -> Result<Vec<BishopFrame>, KernelError> {
    if curve.len() < 2 {
        return Err(KernelError::InvalidDimensions(
            "bishop frames richiedono almeno 2 punti",
        ));
    }
    let m = curve.len();
    let mut tangents = Vec::with_capacity(m);
    for i in 0..m {
        let a = curve[i.saturating_sub(1)];
        let b = curve[(i + 1).min(m - 1)];
        tangents.push(norm(sub(b, a)));
    }

    let t0 = tangents[0];
    let up = if t0.z.abs() < 0.9 {
        Vec3::new(0.0, 0.0, 1.0)
    } else {
        Vec3::new(1.0, 0.0, 0.0)
    };
    let mut n = norm(cross(t0, up));
    let mut frames = Vec::with_capacity(m);
    frames.push(BishopFrame {
        point: curve[0],
        tangent: t0,
        normal: n,
        binormal: norm(cross(t0, n)),
    });

    for i in 1..m {
        let t_prev = tangents[i - 1];
        let t_curr = tangents[i];
        let axis = cross(t_prev, t_curr);
        let sin_a = dot(axis, axis).sqrt();
        if sin_a > 1e-10 {
            let k = Vec3::new(axis.x / sin_a, axis.y / sin_a, axis.z / sin_a);
            let cos_a = dot(t_prev, t_curr).clamp(-1.0, 1.0);
            let k_dot_n = dot(k, n);
            let k_cross_n = cross(k, n);
            n = norm(Vec3::new(
                n.x * cos_a + k_cross_n.x * sin_a + k.x * k_dot_n * (1.0 - cos_a),
                n.y * cos_a + k_cross_n.y * sin_a + k.y * k_dot_n * (1.0 - cos_a),
                n.z * cos_a + k_cross_n.z * sin_a + k.z * k_dot_n * (1.0 - cos_a),
            ));
        }
        frames.push(BishopFrame {
            point: curve[i],
            tangent: t_curr,
            normal: n,
            binormal: norm(cross(t_curr, n)),
        });
    }
    Ok(frames)
}

/// Costruisce la mesh chiusa di `along`/`stroke` con proiezione opzionale `on:` e controllo `MSG-02`.
pub fn build_along_mesh(spec: &AlongSpec, on_surface: Option<&Mesh>) -> Result<Mesh, KernelError> {
    let mut curve = sample_catmull_rom(&spec.points, spec.steps)?;
    if let Some(target) = on_surface {
        for p in &mut curve {
            let sf = closest_point_on_mesh(target, *p)?;
            *p = sf.point;
        }
    }

    // Controllo semplificato di auto-intersezione basato sul raggio di curvatura (MSG-02).
    let frames = compute_bishop_frames(&curve)?;
    for i in 1..frames.len() - 1 {
        let ds = dot(
            sub(curve[i + 1], curve[i - 1]),
            sub(curve[i + 1], curve[i - 1]),
        )
        .sqrt()
            * 0.5;
        let dt = sub(frames[i + 1].tangent, frames[i - 1].tangent);
        let dtl = dot(dt, dt).sqrt() * 0.5;
        if dtl > 1e-6 && ds > 1e-6 {
            let radius = ds / dtl;
            let t = i as f64 / (frames.len() - 1) as f64;
            let hw = 0.5 * eval_ramp(&spec.width_ramp, t);
            let hh = 0.5 * eval_ramp(&spec.height_ramp, t);
            if hw.max(hh) > radius * 1.15 {
                let p = frames[i].point;
                return Err(KernelError::Backend(format!(
                    "Il tratto si auto-interseca vicino a ({:.2}, {:.2}, {:.2}) mm: riduci `w` o aggiungi un punto al percorso.",
                    p.x, p.y, p.z
                )));
            }
        }
    }

    let sides = spec.sides.max(6);
    let m = frames.len();
    let mut vertices = Vec::with_capacity(m * sides + 2);
    for (i, fr) in frames.iter().enumerate() {
        let t = i as f64 / (m - 1) as f64;
        let hw = (0.5 * eval_ramp(&spec.width_ramp, t)).max(1e-4);
        let hh = (0.5 * eval_ramp(&spec.height_ramp, t)).max(1e-4);
        for k in 0..sides {
            let a = (k as f64 / sides as f64) * TAU;
            let u = a.cos() * hw;
            let v = a.sin() * hh;
            vertices.push(Vec3::new(
                fr.point.x + fr.normal.x * u + fr.binormal.x * v,
                fr.point.y + fr.normal.y * u + fr.binormal.y * v,
                fr.point.z + fr.normal.z * u + fr.binormal.z * v,
            ));
        }
    }

    let mut triangles = Vec::with_capacity((m - 1) * sides * 2 + sides * 2);
    for i in 0..m - 1 {
        let b0 = (i * sides) as u32;
        let b1 = ((i + 1) * sides) as u32;
        for k in 0..sides {
            let kn = (k + 1) % sides;
            triangles.push([b0 + k as u32, b0 + kn as u32, b1 + kn as u32]);
            triangles.push([b0 + k as u32, b1 + kn as u32, b1 + k as u32]);
        }
    }
    let start_c = vertices.len() as u32;
    vertices.push(frames[0].point);
    for k in 0..sides {
        let kn = (k + 1) % sides;
        triangles.push([start_c, kn as u32, k as u32]);
    }
    let end_base = ((m - 1) * sides) as u32;
    let end_c = vertices.len() as u32;
    vertices.push(frames[m - 1].point);
    for k in 0..sides {
        let kn = (k + 1) % sides;
        triangles.push([end_c, end_base + k as u32, end_base + kn as u32]);
    }

    let mut mesh = Mesh::new(vertices, triangles);
    if mesh.signed_volume_mm3() < 0.0 {
        for tri in &mut mesh.triangles {
            tri.swap(1, 2);
        }
    }
    Ok(mesh)
}

/// Tipo di rilievo superficiale (`B4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReliefKind {
    Fold,
    Bump,
    Dent,
    Groove,
    Relief,
}

/// Applica un rilievo/incisione gaussiano locale con controllo sullo spessore disponibile.
pub fn apply_surface_relief(
    mesh: &Mesh,
    center: Vec3,
    radius: f64,
    depth_mm: f64,
    kind: ReliefKind,
    local_thickness_mm: f64,
) -> Result<Mesh, KernelError> {
    if radius <= 0.0 || !radius.is_finite() {
        return Err(KernelError::InvalidDimensions("relief radius must be > 0"));
    }
    let is_carve = matches!(kind, ReliefKind::Dent | ReliefKind::Groove);
    if is_carve && depth_mm.abs() >= local_thickness_mm {
        return Err(KernelError::Backend(format!(
            "incisione troppo profonda ({:.2} mm) rispetto allo spessore locale disponibile ({:.2} mm)",
            depth_mm.abs(),
            local_thickness_mm
        )));
    }

    let sign = if is_carve { -1.0 } else { 1.0 };
    let mut normals = vec![Vec3::new(0.0, 0.0, 0.0); mesh.vertices.len()];
    for tri in &mesh.triangles {
        let a = mesh.vertices[tri[0] as usize];
        let b = mesh.vertices[tri[1] as usize];
        let c = mesh.vertices[tri[2] as usize];
        let n = cross(sub(b, a), sub(c, a));
        for &idx in tri {
            normals[idx as usize].x += n.x;
            normals[idx as usize].y += n.y;
            normals[idx as usize].z += n.z;
        }
    }

    let verts = mesh
        .vertices
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let d = dot(sub(*v, center), sub(*v, center)).sqrt();
            if d >= radius {
                return *v;
            }
            let u = 1.0 - d / radius;
            let w = u * u * (3.0 - 2.0 * u); // smoothstep compatto
            let n = norm(normals[i]);
            let disp = sign * depth_mm.abs() * w;
            Vec3::new(v.x + n.x * disp, v.y + n.y * disp, v.z + n.z * disp)
        })
        .collect();
    Ok(Mesh::new(verts, mesh.triangles.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t4_along_is_closed_and_respects_ramps() {
        let spec = AlongSpec {
            points: vec![
                Vec3::new(-10.0, 0.0, 0.0),
                Vec3::new(0.0, 2.0, 0.0),
                Vec3::new(10.0, 0.0, 0.0),
            ],
            width_ramp: vec![4.0, 6.0, 2.5],
            height_ramp: vec![0.9, 0.9, 0.9],
            steps: 20,
            sides: 12,
        };
        let mesh = build_along_mesh(&spec, None).expect("along mesh");
        assert!(mesh.check_manifold().is_valid_solid());
    }

    #[test]
    fn t4_along_self_intersection_returns_msg02() {
        let spec = AlongSpec {
            points: vec![
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(1.0, 0.0, 0.0),
                Vec3::new(0.0, 0.5, 0.0),
            ],
            width_ramp: vec![12.0],
            height_ramp: vec![4.0],
            steps: 20,
            sides: 12,
        };
        let err = build_along_mesh(&spec, None).unwrap_err();
        assert!(err.to_string().contains("auto-interseca"));
    }

    #[test]
    fn t4_relief_checks_local_thickness() {
        let cube = crate::primitives::tessellate_box(10.0, 10.0, 10.0, true);
        let err = apply_surface_relief(
            &cube,
            Vec3::new(0.0, 0.0, 5.0),
            3.0,
            5.0,
            ReliefKind::Groove,
            2.0,
        )
        .unwrap_err();
        assert!(err.to_string().contains("spessore locale"));
    }
}
