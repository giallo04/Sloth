// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! P0006 (primo strato), P0007 (stabilità), P0008 (componente fluttuante), P0009 (corpi multipli).

use crate::geom::{self, BED_EPS, Tri, UnionFind};
use crate::{DfamParams, Finding, Level};
use sloth_kernel::Mesh;

const MIN_CONTACT_AREA: f64 = 25.0;
const MAX_SLENDERNESS: f64 = 4.0;

/// Triangoli d'appoggio: normale verso il basso e a contatto con il piano.
fn is_contact(t: &Tri) -> bool {
    t.n.z < -0.999 && t.z_max <= BED_EPS
}

pub fn contact_area(tris: &[Tri]) -> f64 {
    tris.iter().filter(|t| is_contact(t)).map(|t| t.area).sum()
}

pub struct FirstLayerOutcome {
    pub findings: Vec<Finding>,
    pub contact_area_mm2: f64,
}

pub fn first_layer(mesh: &Mesh, tris: &[Tri], _p: &DfamParams) -> FirstLayerOutcome {
    let all: Vec<usize> = (0..tris.len()).collect();
    let whole = geom::region_of(tris, &all);
    let contact: Vec<usize> = (0..tris.len()).filter(|&i| is_contact(&tris[i])).collect();
    let area = geom::region_of(tris, &contact).area_mm2;
    let mut findings = Vec::new();

    if contact.is_empty() {
        findings.push(Finding::new(
            "P0006",
            Level::Error,
            "no triangle rests on the print bed: the part has no first layer".to_string(),
            "orient a flat face downward with `print { orient: \"auto\" }` or add a flat base"
                .to_string(),
            whole,
            0.0,
            MIN_CONTACT_AREA,
        ));
        return FirstLayerOutcome {
            findings,
            contact_area_mm2: 0.0,
        };
    }
    if area < MIN_CONTACT_AREA {
        findings.push(Finding::new(
            "P0006",
            Level::Warning,
            format!(
                "first-layer contact area {:.1} mm² is below {:.0} mm²",
                area, MIN_CONTACT_AREA
            ),
            "enlarge the base or add a brim-friendly flat face".to_string(),
            geom::region_of(tris, &contact),
            area,
            MIN_CONTACT_AREA,
        ));
    }

    // P0007 — stabilità
    let pts: Vec<(f64, f64)> = contact
        .iter()
        .flat_map(|&i| [tris[i].a, tris[i].b, tris[i].c])
        .map(|v| (v.x, v.y))
        .collect();
    let hull = geom::convex_hull(pts);
    let com = geom::center_of_mass(mesh);
    let height = tris.iter().map(|t| t.z_max).fold(0.0f64, f64::max);
    let slender = height / area.sqrt();
    let outside = !geom::point_in_convex(&hull, (com.x, com.y), 1e-9);
    if outside || slender > MAX_SLENDERNESS {
        let why = if outside {
            "centre of mass lies outside the contact footprint".to_string()
        } else {
            format!("slenderness H/√A = {slender:.1} exceeds {MAX_SLENDERNESS:.0}")
        };
        findings.push(Finding::new(
            "P0007",
            Level::Warning,
            format!("part may tip over while printing: {why}"),
            "widen the base, lower the part, or reorient it with `print { orient: \"auto\" }`"
                .to_string(),
            whole,
            slender,
            MAX_SLENDERNESS,
        ));
    }

    FirstLayerOutcome {
        findings,
        contact_area_mm2: area,
    }
}

pub struct ComponentsOutcome {
    pub findings: Vec<Finding>,
    pub count: usize,
}

pub fn components(mesh: &Mesh, tris: &[Tri], p: &DfamParams) -> ComponentsOutcome {
    let mut uf = UnionFind::new(mesh.vertices.len());
    for &[a, b, c] in &mesh.triangles {
        uf.union(a as usize, b as usize);
        uf.union(b as usize, c as usize);
    }
    let mut slot = std::collections::HashMap::new();
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for (ti, &[a, _, _]) in mesh.triangles.iter().enumerate() {
        let root = uf.find(a as usize);
        let idx = *slot.entry(root).or_insert_with(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        groups[idx].push(ti);
    }

    let all: Vec<usize> = (0..tris.len()).collect();
    let whole = geom::region_of(tris, &all);
    let mut findings = Vec::new();
    if groups.len() > 1 && p.bodies_single {
        findings.push(Finding::new(
            "P0009",
            Level::Warning,
            format!(
                "part has {} disconnected bodies but `bodies` is \"single\"",
                groups.len()
            ),
            "connect the bodies, or set `print { bodies: \"multiple\" }`".to_string(),
            whole,
            groups.len() as f64,
            1.0,
        ));
    }
    for g in &groups {
        let z_min = g
            .iter()
            .map(|&i| tris[i].z_min)
            .fold(f64::INFINITY, f64::min);
        if z_min > BED_EPS {
            findings.push(Finding::new(
                "P0008",
                Level::Error,
                format!("body floats {z_min:.2} mm above the print bed"),
                "connect it to the part below or lower it to z = 0".to_string(),
                geom::region_of(tris, g),
                z_min,
                BED_EPS,
            ));
        }
    }
    ComponentsOutcome {
        findings,
        count: groups.len(),
    }
}
