// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! P0002 (sbalzo) e P0003 (ponte), §12.

use crate::geom::{self, BED_EPS, Tri};
use crate::{DfamParams, Finding, Level};
use sloth_kernel::Mesh;

/// Soglia tra sbalzo e ponte (gradi dalla verticale).
const BRIDGE_DEG: f64 = 80.0;
/// Area minima di una regione di sbalzo che produce diagnostico (mm²).
const MIN_OVERHANG_AREA: f64 = 4.0;

pub struct OverhangOutcome {
    pub findings: Vec<Finding>,
    /// Area totale delle regioni che producono un diagnostico (P0002 + P0003), mm².
    pub area_mm2: f64,
}

/// Angolo dalla verticale di un triangolo con normale `n`: muro 0°, soffitto 90°.
fn alpha_deg(nz: f64) -> f64 {
    (-nz).clamp(-1.0, 1.0).asin().to_degrees()
}

pub fn overhang(mesh: &Mesh, tris: &[Tri], p: &DfamParams) -> OverhangOutcome {
    let n = tris.len();
    let mut over = vec![false; n];
    let mut bridge = vec![false; n];
    for (i, t) in tris.iter().enumerate() {
        if t.n.z >= 0.0 || t.z_max <= BED_EPS {
            continue;
        }
        let a = alpha_deg(t.n.z);
        if a >= BRIDGE_DEG {
            bridge[i] = true;
        } else if a > p.overhang_deg {
            over[i] = true;
        }
    }
    let level = if p.supports_forbid {
        Level::Error
    } else {
        Level::Warning
    };
    let mut findings = Vec::new();
    let mut area_total = 0.0;

    for idxs in geom::group_regions(mesh, &over) {
        let region = geom::region_of(tris, &idxs);
        if region.area_mm2 < MIN_OVERHANG_AREA {
            continue;
        }
        let worst = idxs
            .iter()
            .map(|&i| alpha_deg(tris[i].n.z))
            .fold(0.0f64, f64::max);
        area_total += region.area_mm2;
        findings.push(Finding::new(
            "P0002",
            level,
            format!(
                "overhang of {:.0}° exceeds the {:.0}° limit over {:.1} mm²",
                worst, p.overhang_deg, region.area_mm2
            ),
            "reorient with `print { orient: \"auto\" }`, add a `chamfer_box` at the base, or allow supports"
                .to_string(),
            region,
            worst,
            p.overhang_deg,
        ));
    }

    for idxs in geom::group_regions(mesh, &bridge) {
        let region = geom::region_of(tris, &idxs);
        let pts: Vec<(f64, f64)> = idxs
            .iter()
            .flat_map(|&i| [tris[i].a, tris[i].b, tris[i].c])
            .map(|v| (v.x, v.y))
            .collect();
        let span = geom::min_rect_short_side(&geom::convex_hull(pts));
        if span <= p.max_bridge {
            continue;
        }
        area_total += region.area_mm2;
        findings.push(Finding::new(
            "P0003",
            level,
            format!(
                "bridge spanning {:.1} mm exceeds the {:.1} mm limit",
                span, p.max_bridge
            ),
            "shorten the span, add a support pillar, or reorient with `print { orient: \"auto\" }`"
                .to_string(),
            region,
            span,
            p.max_bridge,
        ));
    }

    OverhangOutcome {
        findings,
        area_mm2: area_total,
    }
}
