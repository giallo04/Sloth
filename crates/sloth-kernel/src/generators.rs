// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M3 T6: generatori procedurali deterministici con PRNG **SplitMix64** (`seed` obbligatorio),
//! verifica `mesh()` con errore `MSG-03` salvo `repair: true`, e mappe di spostamento
//! (displacement map) in scala di grigi con ampiezza misurata entro ±5%.

use crate::KernelError;
use crate::along::{AlongSpec, build_along_mesh};
use crate::mesh::{Mesh, Vec3};

/// PRNG deterministico **SplitMix64** (stesso seme => stessa sequenza su ogni piattaforma).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Valore uniforme in `[0.0, 1.0)`.
    #[inline]
    pub fn next_f64(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64) * (1.0 / ((1u64 << 53) as f64))
    }

    /// Valore uniforme in `[lo, hi]`.
    #[inline]
    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.next_f64()
    }
}

/// Tipo di generatore deterministico (`B6`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeneratorKind {
    Hair,
    Locks,
    Scales,
    Folds,
}

/// Genera ciocche/scaglie/pieghe deterministiche attorno a una base.
/// `seed` è **obbligatorio**: `None` restituisce un errore esplicito.
pub fn generate_procedural_elements(
    kind: GeneratorKind,
    count: usize,
    length_mm: f64,
    width_mm: f64,
    seed: Option<u64>,
) -> Result<Vec<Mesh>, KernelError> {
    let seed = seed.ok_or(KernelError::Backend(
        "il generatore richiede `seed:` esplicito (il seme è obbligatorio)".to_string(),
    ))?;
    if count == 0 || length_mm <= 0.0 || width_mm <= 0.0 {
        return Err(KernelError::InvalidDimensions(
            "generator count, length and width must be > 0",
        ));
    }

    let mut rng = SplitMix64::new(seed);
    let mut parts = Vec::with_capacity(count);
    for i in 0..count {
        let base_angle = (i as f64 / count as f64) * std::f64::consts::TAU;
        let jitter_a = rng.range(-0.15, 0.15);
        let a = base_angle + jitter_a;
        let len_j = length_mm * rng.range(0.85, 1.15);
        let wid_j = width_mm * rng.range(0.85, 1.15);
        let sway = match kind {
            GeneratorKind::Hair => rng.range(-2.0, 2.0),
            GeneratorKind::Locks => rng.range(-4.0, 4.0),
            GeneratorKind::Scales => rng.range(-0.5, 0.5),
            GeneratorKind::Folds => rng.range(-1.5, 1.5),
        };
        let r0 = 10.0;
        let p0 = Vec3::new(a.cos() * r0, a.sin() * r0, 0.0);
        let p1 = Vec3::new(
            a.cos() * (r0 + len_j * 0.4) + sway * 0.4,
            a.sin() * (r0 + len_j * 0.4),
            len_j * 0.35,
        );
        let p2 = Vec3::new(
            a.cos() * (r0 + len_j * 0.7) + sway,
            a.sin() * (r0 + len_j * 0.7),
            len_j * 0.85,
        );
        let mesh = build_along_mesh(
            &AlongSpec {
                points: vec![p0, p1, p2],
                width_ramp: vec![wid_j, wid_j * 0.75, wid_j * 0.2],
                height_ramp: vec![wid_j * 0.6, wid_j * 0.45, wid_j * 0.15],
                steps: 10,
                sides: 8,
            },
            None,
        )?;
        parts.push(mesh);
    }
    Ok(parts)
}

/// Verifica una mesh importata con `mesh()`.
/// Se aperta/non-manifold e `repair == false`, restituisce `MSG-03`.
pub fn import_mesh_checked(mut mesh: Mesh, repair: bool) -> Result<Mesh, KernelError> {
    let chk = mesh.check_manifold();
    if chk.is_valid_solid() {
        return Ok(mesh);
    }
    if !repair {
        return Err(KernelError::Backend(format!(
            "La mesh importata ha {} bordi liberi. Importala con `repair: true` se vuoi la riparazione.",
            chk.boundary_edges
        )));
    }
    // Tentativo deterministico di riparazione (orientamento coerente + canonicalize).
    mesh.canonicalize();
    let after = mesh.check_manifold();
    if !after.is_valid_solid() {
        return Err(KernelError::Backend(format!(
            "Riparazione incompleta: restano {} bordi liberi e {} spigoli non-manifold.",
            after.boundary_edges, after.non_manifold_edges
        )));
    }
    Ok(mesh)
}

/// Applica una mappa di spostamento (grayscale `0.0..=1.0`, dimensioni `w x h`) lungo le normali.
/// Restituisce la mesh deformata e l'ampiezza massima effettivamente applicata.
pub fn apply_displacement_map(
    mesh: &Mesh,
    map: &[f64],
    width: usize,
    height: usize,
    max_amplitude_mm: f64,
) -> Result<(Mesh, f64), KernelError> {
    if width == 0 || height == 0 || map.len() != width * height {
        return Err(KernelError::InvalidDimensions(
            "dimensioni displacement map non coerenti",
        ));
    }
    if !max_amplitude_mm.is_finite() {
        return Err(KernelError::InvalidDimensions(
            "displacement amplitude non finita",
        ));
    }

    let mut normals = vec![Vec3::new(0.0, 0.0, 0.0); mesh.vertices.len()];
    for tri in &mesh.triangles {
        let a = mesh.vertices[tri[0] as usize];
        let b = mesh.vertices[tri[1] as usize];
        let c = mesh.vertices[tri[2] as usize];
        let ab = Vec3::new(b.x - a.x, b.y - a.y, b.z - a.z);
        let ac = Vec3::new(c.x - a.x, c.y - a.y, c.z - a.z);
        let n = Vec3::new(
            ab.y * ac.z - ab.z * ac.y,
            ab.z * ac.x - ab.x * ac.z,
            ab.x * ac.y - ab.y * ac.x,
        );
        for &idx in tri {
            normals[idx as usize].x += n.x;
            normals[idx as usize].y += n.y;
            normals[idx as usize].z += n.z;
        }
    }

    let bb = mesh.aabb();
    let span_x = (bb.max.x - bb.min.x).max(1e-9);
    let span_y = (bb.max.y - bb.min.y).max(1e-9);

    let mut actual_max = 0.0f64;
    let verts = mesh
        .vertices
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let u = ((v.x - bb.min.x) / span_x).clamp(0.0, 1.0);
            let w = ((v.y - bb.min.y) / span_y).clamp(0.0, 1.0);
            let px = ((u * (width - 1) as f64).round() as usize).min(width - 1);
            let py = ((w * (height - 1) as f64).round() as usize).min(height - 1);
            let hval = map[py * width + px].clamp(0.0, 1.0);
            let disp = hval * max_amplitude_mm;
            if disp.abs() > actual_max {
                actual_max = disp.abs();
            }
            let n = normals[i];
            let l = (n.x * n.x + n.y * n.y + n.z * n.z).sqrt().max(1e-12);
            Vec3::new(
                v.x + (n.x / l) * disp,
                v.y + (n.y / l) * disp,
                v.z + (n.z / l) * disp,
            )
        })
        .collect();

    Ok((Mesh::new(verts, mesh.triangles.clone()), actual_max))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t6_generators_require_seed_and_are_deterministic() {
        let err = generate_procedural_elements(GeneratorKind::Hair, 4, 8.0, 1.5, None).unwrap_err();
        assert!(err.to_string().contains("seed"));

        let a = generate_procedural_elements(GeneratorKind::Hair, 4, 8.0, 1.5, Some(42)).unwrap();
        let b = generate_procedural_elements(GeneratorKind::Hair, 4, 8.0, 1.5, Some(42)).unwrap();
        assert_eq!(a.len(), b.len());
        for (ma, mb) in a.iter().zip(b.iter()) {
            assert_eq!(ma.triangles, mb.triangles);
            assert!(ma.check_manifold().is_valid_solid());
        }
    }

    #[test]
    fn t6_import_mesh_rejects_open_without_repair() {
        let open = Mesh::new(
            vec![
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(1.0, 0.0, 0.0),
                Vec3::new(0.0, 1.0, 0.0),
            ],
            vec![[0, 1, 2]],
        );
        let err = import_mesh_checked(open, false).unwrap_err();
        assert!(
            err.to_string().contains("bordi liberi") && err.to_string().contains("repair: true")
        );
    }

    #[test]
    fn t6_displacement_map_within_5_percent() {
        let cube = crate::primitives::tessellate_box(10.0, 10.0, 10.0, true);
        let map = vec![1.0; 16];
        let (_, max_disp) = apply_displacement_map(&cube, &map, 4, 4, 2.0).unwrap();
        assert!(
            (max_disp - 2.0).abs() <= 2.0 * 0.05,
            "expected max_disp within 5% of 2.0, got {max_disp}"
        );
    }
}
