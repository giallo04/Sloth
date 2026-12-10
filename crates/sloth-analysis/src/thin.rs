// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! P0004 (parete sottile) e P0005 (fessura stretta), §12.

use crate::bvh::Bvh;
use crate::geom::{self, Tri};
use crate::{DfamParams, Finding, Level};
use sloth_kernel::{Mesh, Vec3};

/// Spostamento del punto di partenza del raggio (mm).
const NUDGE: f64 = 1e-4;
/// Area massima di un sotto-triangolo di campionamento (mm²).
const SAMPLE_AREA: f64 = 4.0;
/// Area minima di una regione che produce diagnostico (mm²).
const MIN_REGION_AREA: f64 = 1.0;
const MAX_DEPTH: u32 = 10;

pub struct ThinOutcome {
    pub findings: Vec<Finding>,
    /// Spessore minimo misurato su tutti i campioni; `0.0` se nessuna misura.
    pub min_wall_mm: f64,
}

fn subdivide(a: Vec3, b: Vec3, c: Vec3, depth: u32, out: &mut Vec<Vec3>) {
    let area = 0.5 * b.sub(a).cross(c.sub(a)).length();
    if area <= SAMPLE_AREA || depth >= MAX_DEPTH {
        out.push(a.add(b).add(c).scale(1.0 / 3.0));
        return;
    }
    let ab = a.add(b).scale(0.5);
    let bc = b.add(c).scale(0.5);
    let ca = c.add(a).scale(0.5);
    subdivide(a, ab, ca, depth + 1, out);
    subdivide(ab, b, bc, depth + 1, out);
    subdivide(ca, bc, c, depth + 1, out);
    subdivide(ab, bc, ca, depth + 1, out);
}

pub fn thin_and_gap(mesh: &Mesh, tris: &[Tri], bvh: &Bvh<'_>, p: &DfamParams) -> ThinOutcome {
    let n = tris.len();
    let mut thin_min = vec![f64::INFINITY; n];
    let mut gap_min = vec![f64::INFINITY; n];
    let mut global_min = f64::INFINITY;

    for (i, t) in tris.iter().enumerate() {
        if t.area < 1e-9 {
            continue;
        }
        let mut samples = Vec::new();
        subdivide(t.a, t.b, t.c, 0, &mut samples);
        let inward = t.n.scale(-1.0);
        for s in samples {
            // parete: raggio verso l'interno
            if let Some((d, j)) = bvh.first_hit(s.add(inward.scale(NUDGE)), inward, f64::INFINITY) {
                if t.n.dot(tris[j].n) < -0.5 {
                    global_min = global_min.min(d);
                    if d < p.min_wall {
                        thin_min[i] = thin_min[i].min(d);
                    }
                }
            }
            // fessura: raggio verso l'esterno
            if let Some((t_hit, j)) = bvh.first_hit(s.add(t.n.scale(NUDGE)), t.n, p.min_gap) {
                let d = t_hit + NUDGE;
                if t.n.dot(tris[j].n) < -0.9 && d > NUDGE && d < p.min_gap {
                    gap_min[i] = gap_min[i].min(d);
                }
            }
        }
    }

    let mut findings = Vec::new();
    for idxs in geom::group_regions(
        mesh,
        &thin_min.iter().map(|d| d.is_finite()).collect::<Vec<_>>(),
    ) {
        let region = geom::region_of(tris, &idxs);
        if region.area_mm2 < MIN_REGION_AREA {
            continue;
        }
        let measured = idxs
            .iter()
            .map(|&i| thin_min[i])
            .fold(f64::INFINITY, f64::min);
        findings.push(Finding::new(
            "P0004",
            Level::Warning,
            format!(
                "wall thickness {:.2} mm is below the {:.2} mm minimum over {:.1} mm²",
                measured, p.min_wall, region.area_mm2
            ),
            format!(
                "increase the wall to at least {:.1} mm (e.g. raise `wall`)",
                p.min_wall
            ),
            region,
            measured,
            p.min_wall,
        ));
    }
    for idxs in geom::group_regions(
        mesh,
        &gap_min.iter().map(|d| d.is_finite()).collect::<Vec<_>>(),
    ) {
        let region = geom::region_of(tris, &idxs);
        if region.area_mm2 < MIN_REGION_AREA {
            continue;
        }
        let measured = idxs
            .iter()
            .map(|&i| gap_min[i])
            .fold(f64::INFINITY, f64::min);
        findings.push(Finding::new(
            "P0005",
            Level::Warning,
            format!(
                "gap of {:.2} mm between facing surfaces is below the {:.2} mm minimum over {:.1} mm²",
                measured, p.min_gap, region.area_mm2
            ),
            format!(
                "widen the gap to at least {:.1} mm or merge the surfaces",
                p.min_gap
            ),
            region,
            measured,
            p.min_gap,
        ));
    }

    ThinOutcome {
        findings,
        min_wall_mm: if global_min.is_finite() {
            global_min
        } else {
            0.0
        },
    }
}
