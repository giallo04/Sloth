// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M3 T3: coordinate di superficie `(θ, t)` (`D-34`), landmark (`mark`, `@nome`, `canon`),
//! `.snap(to:)` e supporto `.pose(@landmark: rot(...))` (M2 US-19 AC-01).

use std::collections::BTreeMap;

use crate::KernelError;
use crate::body_sil::{BodySpec, fritsch_carlson_tangents, hermite_eval, superellipse_point};
use crate::mesh::{Mesh, Vec3};

/// Punto/riferimento orientato su una superficie (`@landmark`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceFrame {
    pub point: Vec3,
    pub normal: Vec3,
}

/// Errore per landmark mancante (`MSG-01`).
#[derive(Debug, Clone, PartialEq)]
pub struct MissingLandmarkError {
    pub name: String,
    pub available: Vec<String>,
}

impl std::fmt::Display for MissingLandmarkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Landmark `@{}` non definito. Disponibili: {}.",
            self.name,
            if self.available.is_empty() {
                "nessuno".to_string()
            } else {
                self.available.join(", ")
            }
        )
    }
}

impl From<MissingLandmarkError> for KernelError {
    fn from(e: MissingLandmarkError) -> Self {
        KernelError::Backend(e.to_string())
    }
}

/// Valuta la posizione e normale approssimata di `(θ_deg, t)` su una `BodySpec` (`D-34`: θ = 0 frontale `+Y`).
pub fn eval_body_surface_coord(
    spec: &BodySpec,
    theta_deg: f64,
    t: f64,
) -> Result<SurfaceFrame, KernelError> {
    if spec.sections.len() < 2 {
        return Err(KernelError::InvalidDimensions(
            "body deve avere almeno 2 sezioni per valutare (theta, t)",
        ));
    }
    let secs = &spec.sections;
    let zs: Vec<f64> = secs.iter().map(|s| s.z).collect();
    let ws: Vec<f64> = secs.iter().map(|s| s.w).collect();
    let ds: Vec<f64> = secs.iter().map(|s| s.effective_d()).collect();
    let cws: Vec<f64> = secs.iter().map(|s| s.cw).collect();
    let cds: Vec<f64> = secs.iter().map(|s| s.cd).collect();
    let ns: Vec<f64> = secs.iter().map(|s| s.n).collect();
    let rots: Vec<f64> = secs.iter().map(|s| s.rot).collect();
    let sharps: Vec<bool> = secs.iter().map(|s| s.sharp).collect();

    let mw = fritsch_carlson_tangents(&zs, &ws, &sharps);
    let md = fritsch_carlson_tangents(&zs, &ds, &sharps);
    let mcw = fritsch_carlson_tangents(&zs, &cws, &sharps);
    let mcd = fritsch_carlson_tangents(&zs, &cds, &sharps);
    let mn = fritsch_carlson_tangents(&zs, &ns, &sharps);
    let mrot = fritsch_carlson_tangents(&zs, &rots, &sharps);

    let z_min = zs[0];
    let z_max = zs[zs.len() - 1];
    let z = z_min + t.clamp(0.0, 1.0) * (z_max - z_min);

    let mut i = 0usize;
    while i + 2 < zs.len() && zs[i + 1] < z {
        i += 1;
    }
    let w = hermite_eval(zs[i], zs[i + 1], ws[i], ws[i + 1], mw[i], mw[i + 1], z).max(1e-4);
    let d = hermite_eval(zs[i], zs[i + 1], ds[i], ds[i + 1], md[i], md[i + 1], z).max(1e-4);
    let cw = hermite_eval(zs[i], zs[i + 1], cws[i], cws[i + 1], mcw[i], mcw[i + 1], z);
    let cd = hermite_eval(zs[i], zs[i + 1], cds[i], cds[i + 1], mcd[i], mcd[i + 1], z);
    let n = hermite_eval(zs[i], zs[i + 1], ns[i], ns[i + 1], mn[i], mn[i + 1], z).max(0.1);
    let rot = hermite_eval(
        zs[i],
        zs[i + 1],
        rots[i],
        rots[i + 1],
        mrot[i],
        mrot[i + 1],
        z,
    );

    let theta = theta_deg.to_radians();
    let p2 = superellipse_point(theta, w, d, n, rot);
    let p = Vec3::new(cw + p2[0], cd + p2[1], z);

    let len = (p2[0] * p2[0] + p2[1] * p2[1]).sqrt().max(1e-9);
    let normal = Vec3::new(p2[0] / len, p2[1] / len, 0.0);
    Ok(SurfaceFrame { point: p, normal })
}

/// Mappa deterministica di landmark (`mark`, `@nome`, `canon`).
#[derive(Debug, Clone, Default)]
pub struct LandmarkMap {
    entries: BTreeMap<String, SurfaceFrame>,
}

impl LandmarkMap {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn mark(&mut self, name: impl Into<String>, frame: SurfaceFrame) {
        self.entries.insert(name.into(), frame);
    }

    pub fn get(&self, name: &str) -> Result<SurfaceFrame, MissingLandmarkError> {
        self.entries
            .get(name)
            .copied()
            .ok_or_else(|| MissingLandmarkError {
                name: name.to_string(),
                available: self.entries.keys().cloned().collect(),
            })
    }

    /// Applica una funzione di deformazione (es. pennello o pose) a tutti i landmark tracciati.
    pub fn transform_all<F>(&mut self, mut f: F)
    where
        F: FnMut(Vec3) -> Vec3,
    {
        for frame in self.entries.values_mut() {
            frame.point = f(frame.point);
        }
    }

    /// Set canonico di landmark anatomici per una testa (`D-34`, θ = 0 frontale).
    pub fn canon_head(spec: &BodySpec) -> Result<Self, KernelError> {
        let mut lm = Self::new();
        lm.mark("front", eval_body_surface_coord(spec, 0.0, 0.5)?);
        lm.mark("occhio.L", eval_body_surface_coord(spec, 28.0, 0.58)?);
        lm.mark("occhio.R", eval_body_surface_coord(spec, -28.0, 0.58)?);
        lm.mark("naso", eval_body_surface_coord(spec, 0.0, 0.48)?);
        lm.mark("mento", eval_body_surface_coord(spec, 0.0, 0.28)?);
        lm.mark("nuca", eval_body_surface_coord(spec, 180.0, 0.55)?);
        Ok(lm)
    }

    /// Elenco ordinato dei nomi disponibili.
    pub fn names(&self) -> Vec<String> {
        self.entries.keys().cloned().collect()
    }
}

/// Punto più vicino e normale sulla mesh target (`.snap(to:)`).
pub fn closest_point_on_mesh(mesh: &Mesh, query: Vec3) -> Result<SurfaceFrame, KernelError> {
    if mesh.triangles.is_empty() {
        return Err(KernelError::InvalidDimensions("mesh target vuota per snap"));
    }
    let mut best_d2 = f64::INFINITY;
    let mut best_p = query;
    let mut best_n = Vec3::new(0.0, 0.0, 1.0);

    for tri in &mesh.triangles {
        let a = mesh.vertices[tri[0] as usize];
        let b = mesh.vertices[tri[1] as usize];
        let c = mesh.vertices[tri[2] as usize];
        let p = closest_point_on_triangle(query, a, b, c);
        let dx = p.x - query.x;
        let dy = p.y - query.y;
        let dz = p.z - query.z;
        let d2 = dx * dx + dy * dy + dz * dz;
        if d2 < best_d2 {
            best_d2 = d2;
            best_p = p;
            let ab = Vec3::new(b.x - a.x, b.y - a.y, b.z - a.z);
            let ac = Vec3::new(c.x - a.x, c.y - a.y, c.z - a.z);
            let nx = ab.y * ac.z - ab.z * ac.y;
            let ny = ab.z * ac.x - ab.x * ac.z;
            let nz = ab.x * ac.y - ab.y * ac.x;
            let l = (nx * nx + ny * ny + nz * nz).sqrt();
            if l > 1e-12 {
                best_n = Vec3::new(nx / l, ny / l, nz / l);
            }
        }
    }

    Ok(SurfaceFrame {
        point: best_p,
        normal: best_n,
    })
}

fn closest_point_on_triangle(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    let sub = |u: Vec3, v: Vec3| Vec3::new(u.x - v.x, u.y - v.y, u.z - v.z);
    let add = |u: Vec3, v: Vec3| Vec3::new(u.x + v.x, u.y + v.y, u.z + v.z);
    let mul = |u: Vec3, s: f64| Vec3::new(u.x * s, u.y * s, u.z * s);
    let dot = |u: Vec3, v: Vec3| u.x * v.x + u.y * v.y + u.z * v.z;

    let ab = sub(b, a);
    let ac = sub(c, a);
    let ap = sub(p, a);
    let d1 = dot(ab, ap);
    let d2 = dot(ac, ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = sub(p, b);
    let d3 = dot(ab, bp);
    let d4 = dot(ac, bp);
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return add(a, mul(ab, v));
    }
    let cp = sub(p, c);
    let d5 = dot(ab, cp);
    let d6 = dot(ac, cp);
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return add(a, mul(ac, w));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return add(b, mul(sub(c, b), w));
    }
    let denom = 1.0 / (va + vb + vc);
    let v = vb * denom;
    let w = vc * denom;
    add(a, add(mul(ab, v), mul(ac, w)))
}

/// Applica `.pose(@landmark: rot(rx, ry, rz))` in gradi a una mesh attorno al pivot del landmark.
pub fn pose_mesh_at_landmark(
    mesh: &Mesh,
    landmarks: &LandmarkMap,
    landmark_name: &str,
    rot_deg: [f64; 3],
) -> Result<Mesh, KernelError> {
    let pivot = landmarks.get(landmark_name)?.point;
    let (rx, ry, rz) = (
        rot_deg[0].to_radians(),
        rot_deg[1].to_radians(),
        rot_deg[2].to_radians(),
    );
    let (sx, cx) = rx.sin_cos();
    let (sy, cy) = ry.sin_cos();
    let (sz, cz) = rz.sin_cos();

    let verts = mesh
        .vertices
        .iter()
        .map(|v| {
            let mut x = v.x - pivot.x;
            let mut y = v.y - pivot.y;
            let mut z = v.z - pivot.z;
            // Rotazione X
            let (ny, nz) = (y * cx - z * sx, y * sx + z * cx);
            y = ny;
            z = nz;
            // Rotazione Y
            let (nx, nz2) = (x * cy + z * sy, -x * sy + z * cy);
            x = nx;
            z = nz2;
            // Rotazione Z
            let (nx2, ny2) = (x * cz - y * sz, x * sz + y * cz);
            Vec3::new(pivot.x + nx2, pivot.y + ny2, pivot.z + z)
        })
        .collect();
    Ok(Mesh::new(verts, mesh.triangles.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body_sil::{BodySection, build_body_mesh};

    #[test]
    fn t3_landmarks_and_missing_error() {
        let spec = BodySpec {
            sections: vec![BodySection::new(0.0, 20.0), BodySection::new(100.0, 20.0)],
            ..Default::default()
        };
        let lm = LandmarkMap::canon_head(&spec).expect("canon");
        let front = lm.get("front").expect("front");
        assert!((front.point.y - 20.0).abs() < 0.1);
        assert!(front.point.x.abs() < 0.1);

        let err = lm.get("non_esiste").unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("@non_esiste") && msg.contains("Disponibili:"));
    }

    #[test]
    fn t3_snap_and_pose_deterministic() {
        let spec = BodySpec {
            sections: vec![BodySection::new(0.0, 10.0), BodySection::new(20.0, 10.0)],
            facets: 24,
            ..Default::default()
        };
        let mesh = build_body_mesh(&spec).unwrap();
        let snap = closest_point_on_mesh(&mesh, Vec3::new(0.0, 30.0, 10.0)).unwrap();
        assert!((snap.point.y - 10.0).abs() < 0.2);
        assert!(snap.normal.y > 0.9);

        let mut lm = LandmarkMap::new();
        lm.mark(
            "spalla",
            SurfaceFrame {
                point: Vec3::new(0.0, 0.0, 10.0),
                normal: Vec3::new(0.0, 1.0, 0.0),
            },
        );
        let posed1 = pose_mesh_at_landmark(&mesh, &lm, "spalla", [0.0, 0.0, 90.0]).unwrap();
        let posed2 = pose_mesh_at_landmark(&mesh, &lm, "spalla", [0.0, 0.0, 90.0]).unwrap();
        assert_eq!(posed1.vertices.len(), posed2.vertices.len());
        assert_eq!(posed1.triangles, posed2.triangles);
        assert!(posed1.check_manifold().is_valid_solid());
    }
}
