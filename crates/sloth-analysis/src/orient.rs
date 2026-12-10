// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Orientamento (S9, §13.4): `as-modeled`, vettore «alto», `auto`.

use crate::geom::{self, Tri};
use crate::{DfamParams, base, overhang};
use sloth_kernel::{Mesh, Vec3};
use std::collections::HashMap;

pub type Mat3 = [[f64; 3]; 3];

pub const IDENTITY: Mat3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// Quantizzazione delle normali per il raggruppamento in cluster piani (§13.4).
const NORMAL_QUANT: f64 = 1e-3;
const MAX_CLUSTERS: usize = 12;
const MIN_CLUSTER_FRACTION: f64 = 0.02;

#[derive(Debug, Clone, PartialEq)]
pub enum OrientMode {
    AsModeled,
    /// Direzione del modello che diventa «alto» (+Z).
    Up([f64; 3]),
    Auto,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Orientation {
    /// `"as-modeled"`, `"vector"` o `"auto"`.
    pub mode: String,
    pub rotation: Mat3,
}

fn mat_mul(a: &Mat3, b: &Mat3) -> Mat3 {
    let mut r = [[0.0; 3]; 3];
    for (i, row) in r.iter_mut().enumerate() {
        for (j, cell) in row.iter_mut().enumerate() {
            *cell = (0..3).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    r
}

/// Rotazione minima che porta `normalize(u)` su +Z (Rodrigues). Se `u = −Z`: 180° attorno a X.
pub fn rotation_to_up(u: Vec3) -> Mat3 {
    let u = u.normalize();
    if u.length() < 0.5 {
        return IDENTITY;
    }
    let c = u.z;
    if c > 1.0 - 1e-12 {
        return IDENTITY;
    }
    if c < -1.0 + 1e-12 {
        return [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, -1.0]];
    }
    // k = u × z
    let (k1, k2, k3) = (u.y, -u.x, 0.0);
    let k: Mat3 = [[0.0, -k3, k2], [k3, 0.0, -k1], [-k2, k1, 0.0]];
    let k2m = mat_mul(&k, &k);
    let f = 1.0 / (1.0 + c);
    let mut r = IDENTITY;
    for i in 0..3 {
        for j in 0..3 {
            r[i][j] += k[i][j] + k2m[i][j] * f;
        }
    }
    r
}

pub fn apply_rotation(mesh: &mut Mesh, r: &Mat3) {
    for v in &mut mesh.vertices {
        let (x, y, z) = (v.x, v.y, v.z);
        v.x = r[0][0] * x + r[0][1] * y + r[0][2] * z;
        v.y = r[1][0] * x + r[1][1] * y + r[1][2] * z;
        v.z = r[2][0] * x + r[2][1] * y + r[2][2] * z;
    }
}

/// Punteggio `J = A_sbalzo + 0.5·H − 0.2·√A_appoggio + 1e6·[fuori volume]` (minimo vince).
/// La mesh deve essere già posata (`z_min = 0`).
pub fn score(placed: &Mesh, p: &DfamParams) -> f64 {
    let tris: Vec<Tri> = geom::triangles(placed);
    let a_over = overhang::overhang(placed, &tris, p).area_mm2;
    let a_contact = base::contact_area(&tris);
    let size = placed.aabb().size();
    let out = size.x > p.build_volume[0] + 1e-9
        || size.y > p.build_volume[1] + 1e-9
        || size.z > p.build_volume[2] + 1e-9;
    a_over + 0.5 * size.z - 0.2 * a_contact.sqrt() + if out { 1e6 } else { 0.0 }
}

type NormalKey = (i64, i64, i64);

fn key_normal(k: NormalKey) -> Vec3 {
    Vec3::new(k.0 as f64, k.1 as f64, k.2 as f64).normalize()
}

/// Candidati «normale → −Z», dedotti da 6 assi e dai cluster piani più estesi.
/// Ordine: area di cluster decrescente, poi `(nx, ny, nz)` lessicografico.
fn candidates(mesh: &Mesh) -> Vec<Vec3> {
    let tris = geom::triangles(mesh);
    let total: f64 = tris.iter().map(|t| t.area).sum();
    let mut clusters: HashMap<NormalKey, f64> = HashMap::new();
    for t in &tris {
        if t.area < 1e-12 {
            continue;
        }
        let q = |x: f64| (x / NORMAL_QUANT).round() as i64;
        *clusters
            .entry((q(t.n.x), q(t.n.y), q(t.n.z)))
            .or_insert(0.0) += t.area;
    }
    let mut top: Vec<(NormalKey, f64)> = clusters
        .iter()
        .filter(|&(_, &a)| a >= MIN_CLUSTER_FRACTION * total)
        .map(|(&k, &a)| (k, a))
        .collect();
    top.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    top.truncate(MAX_CLUSTERS);

    let mut cands: Vec<(NormalKey, f64)> = top;
    let step = (1.0 / NORMAL_QUANT).round() as i64;
    for key in [
        (step, 0, 0),
        (-step, 0, 0),
        (0, step, 0),
        (0, -step, 0),
        (0, 0, step),
        (0, 0, -step),
    ] {
        if !cands.iter().any(|(k, _)| *k == key) {
            let area = clusters.get(&key).copied().unwrap_or(0.0);
            cands.push((key, area));
        }
    }
    cands.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    cands.into_iter().map(|(k, _)| key_normal(k)).collect()
}

/// Applica l'orientamento e restituisce la mesh ruotata (non ancora posata) e la rotazione usata.
pub fn orient(mesh: &Mesh, mode: &OrientMode, p: &DfamParams) -> (Mesh, Orientation) {
    let (label, rotation) = match mode {
        OrientMode::AsModeled => ("as-modeled", IDENTITY),
        OrientMode::Up(v) => ("vector", rotation_to_up(Vec3::new(v[0], v[1], v[2]))),
        OrientMode::Auto => ("auto", auto_rotation(mesh, p)),
    };
    let mut out = mesh.clone();
    apply_rotation(&mut out, &rotation);
    (
        out,
        Orientation {
            mode: label.to_string(),
            rotation,
        },
    )
}

fn auto_rotation(mesh: &Mesh, p: &DfamParams) -> Mat3 {
    if mesh.triangles.is_empty() {
        return IDENTITY;
    }
    let mut best: Option<(f64, Mat3)> = None;
    for normal in candidates(mesh) {
        // la normale del candidato deve puntare verso il basso: «up» = −normale
        let rot = rotation_to_up(normal.scale(-1.0));
        let mut m = mesh.clone();
        apply_rotation(&mut m, &rot);
        m.place_on_bed_centered();
        let j = score(&m, p);
        if best.as_ref().is_none_or(|(bj, _)| j < *bj) {
            best = Some((j, rot));
        }
    }
    best.map_or(IDENTITY, |(_, r)| r)
}
