// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M3 T2: primitive parametriche `body` (sezioni con interpolazione cubica monotona
//! Fritsch-Carlson) e `sil` (silhouette fronte + fianco).
//!
//! Convenzioni:
//! - `D-34`: `θ = 0` sul lato frontale (`+Y` in coordinate locali Sloth).
//! - `D-35`: sezioni `poly` esplicite supportate.
//! - Default `body`: `caps: [flat, flat]`, `n: 2.0`, `d: w`, `cw: 0`, `cd: 0`, `rot: 0`.
//! - Default `sil`: `n: 2.0`; profilo `front` dimezzato (`x >= 0`) specchiato automaticamente.

use std::f64::consts::TAU;

use crate::KernelError;
use crate::mesh::{Mesh, Vec3};

/// Tipo di tappo superiore/inferiore per `body`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CapKind {
    #[default]
    Flat,
    Round,
}

/// Errore di validazione di `body`/`sil` con numero di riga 1-based.
#[derive(Debug, Clone, PartialEq)]
pub struct BodyError {
    pub line: usize,
    pub message: String,
}

impl std::fmt::Display for BodyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "riga {}: {}", self.line, self.message)
    }
}

impl From<BodyError> for KernelError {
    fn from(err: BodyError) -> Self {
        KernelError::Backend(err.to_string())
    }
}

/// Singola sezione trasversale di `body`.
#[derive(Debug, Clone, PartialEq)]
pub struct BodySection {
    /// Quota assiale `z` (mm).
    pub z: f64,
    /// Semi-larghezza (asse X, mm).
    pub w: f64,
    /// Semi-profondità (asse Y, mm). Se `None`, default `d = w`.
    pub d: Option<f64>,
    /// Offset centro X (mm). Default `0.0`.
    pub cw: f64,
    /// Offset centro Y (mm). Default `0.0`.
    pub cd: f64,
    /// Esponente superellisse (2.0 = ellisse, >2 = squadrato). Default `2.0`.
    pub n: f64,
    /// Rotazione attorno all'asse locale Z (radianti). Default `0.0`.
    pub rot: f64,
    /// `!` = spigolo vivo (interrompe continuità della derivata Fritsch-Carlson).
    pub sharp: bool,
    /// Sezione poligonale esplicita (`D-35`, punti `[x, y]`).
    pub poly: Option<Vec<[f64; 2]>>,
}

impl BodySection {
    pub fn new(z: f64, w: f64) -> Self {
        Self {
            z,
            w,
            d: None,
            cw: 0.0,
            cd: 0.0,
            n: 2.0,
            rot: 0.0,
            sharp: false,
            poly: None,
        }
    }

    #[inline]
    pub fn effective_d(&self) -> f64 {
        self.d.unwrap_or(self.w)
    }
}

/// Specifiche complete per `body`.
#[derive(Debug, Clone)]
pub struct BodySpec {
    pub sections: Vec<BodySection>,
    pub caps: [CapKind; 2],
    /// Numero di sfaccettature circonferenziali (`facets`).
    pub facets: usize,
    /// Suddivisioni verticali per intervallo tra sezioni.
    pub v_steps: usize,
    /// Specchiatura asse X (`sym`).
    pub sym: bool,
    /// Spina curva opzionale (campionata per `t in [0, 1]`).
    pub spine: Option<Vec<[f64; 3]>>,
}

impl Default for BodySpec {
    fn default() -> Self {
        Self {
            sections: Vec::new(),
            caps: [CapKind::Flat, CapKind::Flat],
            facets: 32,
            v_steps: 4,
            sym: false,
            spine: None,
        }
    }
}

/// Valida le righe di `body` secondo le regole M3 T2:
/// - almeno 2 sezioni
/// - quote `z` non strettamente decrescenti (stessa quota consecutiva = gradino consentito)
/// - `w >= 0` e `d >= 0`
/// - esponente `n > 0`
pub fn validate_body_sections(sections: &[BodySection]) -> Result<(), BodyError> {
    if sections.len() < 2 {
        return Err(BodyError {
            line: 1,
            message: "body richiede almeno 2 sezioni".into(),
        });
    }
    for (idx, s) in sections.iter().enumerate() {
        let line = idx + 1;
        if !s.z.is_finite() {
            return Err(BodyError {
                line,
                message: "quota z non finita".into(),
            });
        }
        if !s.w.is_finite() || s.w < 0.0 {
            return Err(BodyError {
                line,
                message: format!("larghezza w negativa o non finita ({})", s.w),
            });
        }
        let d = s.effective_d();
        if !d.is_finite() || d < 0.0 {
            return Err(BodyError {
                line,
                message: format!("profondità d negativa o non finita ({})", d),
            });
        }
        if !s.n.is_finite() || s.n <= 0.0 {
            return Err(BodyError {
                line,
                message: format!("esponente n deve essere > 0 ({})", s.n),
            });
        }
        if idx > 0 && s.z < sections[idx - 1].z {
            return Err(BodyError {
                line,
                message: format!(
                    "quota z decrescente: {} < {} (riga {})",
                    s.z,
                    sections[idx - 1].z,
                    idx
                ),
            });
        }
    }
    Ok(())
}

/// Calcola le tangenti monotone di Fritsch-Carlson su una sequenza `(z_i, y_i)`.
/// Rispetta `sharp[i]` azzerando la tangente sul punto marcato con `!`.
pub fn fritsch_carlson_tangents(z: &[f64], y: &[f64], sharp: &[bool]) -> Vec<f64> {
    let n = z.len();
    if n < 2 {
        return vec![0.0; n];
    }
    let mut delta = vec![0.0f64; n - 1];
    for i in 0..n - 1 {
        let h = z[i + 1] - z[i];
        delta[i] = if h.abs() > 1e-12 {
            (y[i + 1] - y[i]) / h
        } else {
            0.0
        };
    }

    let mut m = vec![0.0f64; n];
    m[0] = delta[0];
    m[n - 1] = delta[n - 2];

    for i in 1..n - 1 {
        if sharp[i] || (z[i] - z[i - 1]).abs() <= 1e-12 || (z[i + 1] - z[i]).abs() <= 1e-12 {
            m[i] = 0.0;
            continue;
        }
        if delta[i - 1] * delta[i] <= 0.0 {
            m[i] = 0.0;
        } else {
            m[i] = 0.5 * (delta[i - 1] + delta[i]);
        }
    }

    // Limitazione Fritsch-Carlson per garantire monotonicità.
    for i in 0..n - 1 {
        if delta[i].abs() < 1e-15 {
            m[i] = 0.0;
            m[i + 1] = 0.0;
        } else {
            let a = m[i] / delta[i];
            let b = m[i + 1] / delta[i];
            let s = a * a + b * b;
            if s > 9.0 {
                let t = 3.0 / s.sqrt();
                m[i] = t * a * delta[i];
                m[i + 1] = t * b * delta[i];
            }
        }
    }
    m
}

/// Valuta spline cubica di Hermite su `[z0, z1]`.
#[inline]
pub fn hermite_eval(z0: f64, z1: f64, y0: f64, y1: f64, m0: f64, m1: f64, z: f64) -> f64 {
    let h = z1 - z0;
    if h.abs() <= 1e-12 {
        return y1;
    }
    let t = ((z - z0) / h).clamp(0.0, 1.0);
    let t2 = t * t;
    let t3 = t2 * t;
    let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
    let h10 = t3 - 2.0 * t2 + t;
    let h01 = -2.0 * t3 + 3.0 * t2;
    let h11 = t3 - t2;
    h00 * y0 + h10 * h * m0 + h01 * y1 + h11 * h * m1
}

/// Campiona un punto su superellisse con `θ = 0` sul lato frontale (`+Y`, D-34).
#[inline]
pub fn superellipse_point(theta: f64, w: f64, d: f64, n: f64, rot: f64) -> [f64; 2] {
    let exp = 2.0 / n.max(1e-3);
    // θ = 0 => sin(θ)=0 (x=0), cos(θ)=1 (y=+d)
    let sx = theta.sin();
    let cy = theta.cos();
    let x0 = sx.signum() * sx.abs().powf(exp) * w;
    let y0 = cy.signum() * cy.abs().powf(exp) * d;
    let cr = rot.cos();
    let sr = rot.sin();
    [x0 * cr - y0 * sr, x0 * sr + y0 * cr]
}

fn eval_spine(spine: &[[f64; 3]], t: f64) -> [f64; 3] {
    if spine.is_empty() {
        return [0.0, 0.0, 0.0];
    }
    if spine.len() == 1 {
        return spine[0];
    }
    let scaled = t.clamp(0.0, 1.0) * (spine.len() - 1) as f64;
    let i = (scaled.floor() as usize).min(spine.len() - 2);
    let f = scaled - i as f64;
    [
        spine[i][0] + (spine[i + 1][0] - spine[i][0]) * f,
        spine[i][1] + (spine[i + 1][1] - spine[i][1]) * f,
        spine[i][2] + (spine[i + 1][2] - spine[i][2]) * f,
    ]
}

fn resample_poly(poly: &[[f64; 2]], count: usize) -> Vec<[f64; 2]> {
    if poly.is_empty() {
        return vec![[0.0, 0.0]; count];
    }
    let m = poly.len();
    let mut cum = vec![0.0f64; m + 1];
    for i in 0..m {
        let a = poly[i];
        let b = poly[(i + 1) % m];
        let d = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        cum[i + 1] = cum[i] + d;
    }
    let total = cum[m];
    if total < 1e-12 {
        return vec![poly[0]; count];
    }
    let mut out = Vec::with_capacity(count);
    for k in 0..count {
        let s = (k as f64 / count as f64) * total;
        let mut idx = 0;
        while idx + 1 < m && cum[idx + 1] < s {
            idx += 1;
        }
        let seg = (cum[idx + 1] - cum[idx]).max(1e-12);
        let u = ((s - cum[idx]) / seg).clamp(0.0, 1.0);
        let a = poly[idx];
        let b = poly[(idx + 1) % m];
        out.push([a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u]);
    }
    out
}

/// Costruisce una mesh chiusa 2-manifold a partire da `BodySpec`.
pub fn build_body_mesh(spec: &BodySpec) -> Result<Mesh, KernelError> {
    validate_body_sections(&spec.sections)?;
    let facets = spec.facets.max(6);
    let secs = &spec.sections;
    let m = secs.len();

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
    let z_max = zs[m - 1];
    let z_span = (z_max - z_min).max(1e-9);

    let mut rings: Vec<Vec<Vec3>> = Vec::new();
    let v_steps = spec.v_steps.max(1);

    for i in 0..m - 1 {
        let dz = zs[i + 1] - zs[i];
        let is_step = dz.abs() <= 1e-12;
        let sub_steps = if is_step { 1 } else { v_steps };

        for st in 0..sub_steps {
            let z = if is_step {
                zs[i + 1]
            } else {
                zs[i] + dz * (st as f64 / sub_steps as f64)
            };
            let t = ((z - z_min) / z_span).clamp(0.0, 1.0);
            let spine_off = spec
                .spine
                .as_ref()
                .map(|sp| eval_spine(sp, t))
                .unwrap_or([0.0, 0.0, z]);

            let (w, d, cw, cd, n, rot) = if is_step {
                (ws[i], ds[i], cws[i], cds[i], ns[i], rots[i])
            } else {
                (
                    hermite_eval(zs[i], zs[i + 1], ws[i], ws[i + 1], mw[i], mw[i + 1], z).max(1e-4),
                    hermite_eval(zs[i], zs[i + 1], ds[i], ds[i + 1], md[i], md[i + 1], z).max(1e-4),
                    hermite_eval(zs[i], zs[i + 1], cws[i], cws[i + 1], mcw[i], mcw[i + 1], z),
                    hermite_eval(zs[i], zs[i + 1], cds[i], cds[i + 1], mcd[i], mcd[i + 1], z),
                    hermite_eval(zs[i], zs[i + 1], ns[i], ns[i + 1], mn[i], mn[i + 1], z).max(0.1),
                    hermite_eval(
                        zs[i],
                        zs[i + 1],
                        rots[i],
                        rots[i + 1],
                        mrot[i],
                        mrot[i + 1],
                        z,
                    ),
                )
            };

            let mut ring = Vec::with_capacity(facets);
            if let Some(poly) = secs[i].poly.as_ref() {
                let res = resample_poly(poly, facets);
                for p in res {
                    let x = if spec.sym { p[0].abs() } else { p[0] };
                    ring.push(Vec3::new(
                        spine_off[0] + cw + x,
                        spine_off[1] + cd + p[1],
                        spine_off[2],
                    ));
                }
            } else {
                for k in 0..facets {
                    let theta = (k as f64 / facets as f64) * TAU;
                    let p = superellipse_point(theta, w, d, n, rot);
                    ring.push(Vec3::new(
                        spine_off[0] + cw + p[0],
                        spine_off[1] + cd + p[1],
                        spine_off[2],
                    ));
                }
            }
            rings.push(ring);
        }
    }

    // Ultimo anello esatto.
    {
        let last = &secs[m - 1];
        let spine_off = spec
            .spine
            .as_ref()
            .map(|sp| eval_spine(sp, 1.0))
            .unwrap_or([0.0, 0.0, last.z]);
        let mut ring = Vec::with_capacity(facets);
        if let Some(poly) = last.poly.as_ref() {
            let res = resample_poly(poly, facets);
            for p in res {
                let x = if spec.sym { p[0].abs() } else { p[0] };
                ring.push(Vec3::new(
                    spine_off[0] + last.cw + x,
                    spine_off[1] + last.cd + p[1],
                    spine_off[2],
                ));
            }
        } else {
            for k in 0..facets {
                let theta = (k as f64 / facets as f64) * TAU;
                let p = superellipse_point(
                    theta,
                    last.w.max(1e-4),
                    last.effective_d().max(1e-4),
                    last.n,
                    last.rot,
                );
                ring.push(Vec3::new(
                    spine_off[0] + last.cw + p[0],
                    spine_off[1] + last.cd + p[1],
                    spine_off[2],
                ));
            }
        }
        rings.push(ring);
    }

    // Costruzione mesh chiusa (pareti laterali + tappi).
    let mut vertices: Vec<Vec3> = Vec::with_capacity(rings.len() * facets + 2);
    for r in &rings {
        vertices.extend_from_slice(r);
    }
    let num_rings = rings.len();
    let mut triangles: Vec<[u32; 3]> = Vec::with_capacity(num_rings * facets * 2);

    for r in 0..num_rings - 1 {
        let base0 = (r * facets) as u32;
        let base1 = ((r + 1) * facets) as u32;
        for k in 0..facets {
            let kn = (k + 1) % facets;
            let a = base0 + k as u32;
            let b = base0 + kn as u32;
            let c = base1 + kn as u32;
            let d = base1 + k as u32;
            triangles.push([a, b, c]);
            triangles.push([a, c, d]);
        }
    }

    // Tappo inferiore.
    let bot_center = {
        let r0 = &rings[0];
        let mut s = [0.0f64; 3];
        for v in r0 {
            s[0] += v.x;
            s[1] += v.y;
            s[2] += v.z;
        }
        let inv = 1.0 / facets as f64;
        let z_off = if spec.caps[0] == CapKind::Round {
            -secs[0].w.min(secs[0].effective_d()) * 0.25
        } else {
            0.0
        };
        let id = vertices.len() as u32;
        vertices.push(Vec3::new(s[0] * inv, s[1] * inv, s[2] * inv + z_off));
        id
    };
    for k in 0..facets {
        let kn = (k + 1) % facets;
        triangles.push([bot_center, kn as u32, k as u32]);
    }

    // Tappo superiore.
    let top_base = ((num_rings - 1) * facets) as u32;
    let top_center = {
        let rl = &rings[num_rings - 1];
        let mut s = [0.0f64; 3];
        for v in rl {
            s[0] += v.x;
            s[1] += v.y;
            s[2] += v.z;
        }
        let inv = 1.0 / facets as f64;
        let z_off = if spec.caps[1] == CapKind::Round {
            secs[m - 1].w.min(secs[m - 1].effective_d()) * 0.25
        } else {
            0.0
        };
        let id = vertices.len() as u32;
        vertices.push(Vec3::new(s[0] * inv, s[1] * inv, s[2] * inv + z_off));
        id
    };
    for k in 0..facets {
        let kn = (k + 1) % facets;
        triangles.push([top_center, top_base + k as u32, top_base + kn as u32]);
    }

    let mut mesh = Mesh::new(vertices, triangles);
    if mesh.signed_volume_mm3() < 0.0 {
        for tri in &mut mesh.triangles {
            tri.swap(1, 2);
        }
    }
    Ok(mesh)
}

/// Punto di profilo 2D `(z, val)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProfilePoint {
    pub z: f64,
    pub val: f64,
}

/// Costruisce una `body` da due silhouette (`front`: half-profile `x >= 0`, `side`: `[y_min, y_max]` o raggio `d`).
/// Errore esplicito se gli intervalli `z` non si sovrappongono.
pub fn build_sil_mesh(
    front_half: &[ProfilePoint],
    side_profile: &[ProfilePoint],
    n: f64,
    facets: usize,
) -> Result<Mesh, KernelError> {
    if front_half.len() < 2 || side_profile.len() < 2 {
        return Err(KernelError::InvalidDimensions(
            "sil richiede almeno 2 punti per profilo front e side",
        ));
    }
    if front_half.iter().any(|p| p.val < 0.0 || !p.val.is_finite()) {
        return Err(KernelError::InvalidDimensions(
            "sil front half-profile richiede valori x >= 0 e finiti",
        ));
    }
    let f_min = front_half.iter().map(|p| p.z).fold(f64::INFINITY, f64::min);
    let f_max = front_half
        .iter()
        .map(|p| p.z)
        .fold(f64::NEG_INFINITY, f64::max);
    let s_min = side_profile
        .iter()
        .map(|p| p.z)
        .fold(f64::INFINITY, f64::min);
    let s_max = side_profile
        .iter()
        .map(|p| p.z)
        .fold(f64::NEG_INFINITY, f64::max);

    let lo = f_min.max(s_min);
    let hi = f_max.min(s_max);
    if lo >= hi {
        return Err(KernelError::Backend(format!(
            "silhouette non sovrapposte: front=[{f_min:.2}, {f_max:.2}], side=[{s_min:.2}, {s_max:.2}]"
        )));
    }

    let sample_profile = |prof: &[ProfilePoint], z: f64| -> f64 {
        let mut sorted = prof.to_vec();
        sorted.sort_by(|a, b| a.z.total_cmp(&b.z));
        if z <= sorted[0].z {
            return sorted[0].val;
        }
        if z >= sorted[sorted.len() - 1].z {
            return sorted[sorted.len() - 1].val;
        }
        for i in 0..sorted.len() - 1 {
            if z >= sorted[i].z && z <= sorted[i + 1].z {
                let dz = (sorted[i + 1].z - sorted[i].z).max(1e-12);
                let t = (z - sorted[i].z) / dz;
                return sorted[i].val + (sorted[i + 1].val - sorted[i].val) * t;
            }
        }
        sorted[0].val
    };

    let mut zs: Vec<f64> = front_half
        .iter()
        .chain(side_profile.iter())
        .map(|p| p.z)
        .filter(|&z| z >= lo && z <= hi)
        .collect();
    zs.push(lo);
    zs.push(hi);
    zs.sort_by(|a, b| a.total_cmp(b));
    zs.dedup_by(|a, b| (*a - *b).abs() < 1e-6);

    let sections: Vec<BodySection> = zs
        .into_iter()
        .map(|z| {
            let w = sample_profile(front_half, z).abs().max(1e-4);
            let d = sample_profile(side_profile, z).abs().max(1e-4);
            let mut s = BodySection::new(z, w);
            s.d = Some(d);
            s.n = if n.is_finite() && n > 0.0 { n } else { 2.0 };
            s
        })
        .collect();

    build_body_mesh(&BodySpec {
        sections,
        facets,
        v_steps: 2,
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t2_body_prototype_b03_head_and_neck() {
        let mut s_neck_bot = BodySection::new(0.0, 22.0);
        s_neck_bot.d = Some(24.0);
        let mut s_neck_top = BodySection::new(28.0, 20.0);
        s_neck_top.d = Some(22.0);
        let mut s_jaw = BodySection::new(40.0, 32.0);
        s_jaw.d = Some(38.0);
        s_jaw.sharp = true;
        let mut s_cheek = BodySection::new(72.0, 40.0);
        s_cheek.d = Some(45.0);
        let mut s_crown = BodySection::new(110.0, 26.0);
        s_crown.d = Some(30.0);

        let mesh = build_body_mesh(&BodySpec {
            sections: vec![s_neck_bot, s_neck_top, s_jaw, s_cheek, s_crown],
            caps: [CapKind::Flat, CapKind::Round],
            facets: 32,
            v_steps: 3,
            ..Default::default()
        })
        .expect("b03 head+neck");
        assert!(
            mesh.check_manifold().is_valid_solid(),
            "B-03 prototype must be closed 2-manifold: {:?}",
            mesh.check_manifold()
        );
        assert!(mesh.signed_volume_mm3() > 0.0);
    }

    #[test]
    fn t2_body_prototype_b10_turned_shaft_with_step() {
        let sections = vec![
            BodySection::new(0.0, 12.0),
            BodySection::new(20.0, 12.0),
            BodySection::new(20.0, 8.0), // gradino (stessa quota z)
            BodySection::new(50.0, 8.0),
        ];
        let mesh = build_body_mesh(&BodySpec {
            sections,
            facets: 24,
            v_steps: 2,
            ..Default::default()
        })
        .expect("b10 shaft");
        assert!(mesh.check_manifold().is_valid_solid());
    }

    #[test]
    fn t2_body_validation_errors_report_line() {
        let bad_z = vec![BodySection::new(10.0, 5.0), BodySection::new(5.0, 5.0)];
        let err = validate_body_sections(&bad_z).unwrap_err();
        assert_eq!(err.line, 2);

        let bad_w = vec![BodySection::new(0.0, 5.0), BodySection::new(10.0, -2.0)];
        let err2 = validate_body_sections(&bad_w).unwrap_err();
        assert_eq!(err2.line, 2);
    }

    #[test]
    fn t2_sil_mirrors_front_and_rejects_disjoint_z() {
        let front = vec![
            ProfilePoint { z: 0.0, val: 10.0 },
            ProfilePoint { z: 20.0, val: 15.0 },
            ProfilePoint { z: 40.0, val: 6.0 },
        ];
        let side = vec![
            ProfilePoint { z: 0.0, val: 8.0 },
            ProfilePoint { z: 20.0, val: 12.0 },
            ProfilePoint { z: 40.0, val: 5.0 },
        ];
        let mesh = build_sil_mesh(&front, &side, 2.0, 24).expect("sil ok");
        assert!(mesh.check_manifold().is_valid_solid());

        let disjoint_side = vec![
            ProfilePoint { z: 50.0, val: 8.0 },
            ProfilePoint { z: 60.0, val: 8.0 },
        ];
        let err = build_sil_mesh(&front, &disjoint_side, 2.0, 24).unwrap_err();
        assert!(err.to_string().contains("non sovrapposte"));
    }
}
