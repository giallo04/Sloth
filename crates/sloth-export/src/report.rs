// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Schema `report.json` deterministico conforme a Sloth v1.2 (§13.2).

use serde::Serialize;
use sloth_diag::Diagnostic;
use sloth_eval::{InspectionRecord, ParamRecord, ProcessInfo, ProcessParams, ToleranceRecord};
use sloth_ir::IrArtifact;
use sloth_kernel::Mesh;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize)]
pub struct ProcessReport {
    pub printer: String,
    pub material: String,
    pub nozzle: f64,
    pub layer: f64,
    pub quality: String,
    pub density_g_cm3: f64,
}

impl ProcessReport {
    pub fn from_eval(info: &ProcessInfo, params: &ProcessParams) -> Self {
        Self {
            printer: info.printer.clone(),
            material: info.material.clone(),
            nozzle: info.nozzle,
            layer: info.layer,
            quality: info.quality.clone(),
            density_g_cm3: params.density_g_cm3,
        }
    }
}

impl Default for ProcessReport {
    fn default() -> Self {
        Self {
            printer: "bambu-a1".to_string(),
            material: "pla".to_string(),
            nozzle: 0.4,
            layer: 0.2,
            quality: "standard".to_string(),
            density_g_cm3: 1.24,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct BBoxReport {
    pub min: [f64; 3],
    pub max: [f64; 3],
    pub size: [f64; 3],
}

#[derive(Debug, Clone, Serialize)]
pub struct OrientationReport {
    pub mode: String,
    pub rotation: [[f64; 3]; 3],
}

impl Default for OrientationReport {
    fn default() -> Self {
        Self {
            mode: "as-modeled".to_string(),
            rotation: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        }
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct DfamReport {
    pub contact_area_mm2: f64,
    pub components: usize,
    pub min_wall_mm: f64,
    pub overhang_area_mm2: f64,
}

/// Statistiche per colore (regione) di una parte (M-43).
#[derive(Debug, Clone, Serialize)]
pub struct ColorStat {
    pub rgba: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub area_mm2: f64,
    pub volume_mm3: f64,
}

/// Una voce per ogni regione colore distinta (regione 0 esclusa), in ordine di `rgba`.
pub fn color_stats(mesh: &Mesh) -> Vec<ColorStat> {
    let mut ids: Vec<u32> = mesh.regions.iter().copied().filter(|&r| r != 0).collect();
    ids.sort_unstable();
    ids.dedup();
    ids.into_iter()
        .map(|r| ColorStat {
            rgba: r,
            name: mesh.name_of_region(r).map(str::to_string),
            area_mm2: mesh.area_of_region(r),
            volume_mm3: mesh.volume_of_region(r),
        })
        .collect()
}

/// Conteggio dei difetti di chiusura per tipo (M1 US-07 AC-01).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct DefectCounts {
    pub free_edges: usize,
    pub non_manifold_edges: usize,
    pub self_intersections: usize,
    pub degenerate_triangles: usize,
    pub orientation: usize,
}

fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Debug, Clone, Serialize)]
pub struct PartReport {
    pub name: String,
    pub file: String,
    pub ir_hash: String,
    pub triangles: usize,
    pub bbox: BBoxReport,
    pub volume_mm3: f64,
    pub surface_mm2: f64,
    pub mass_g: f64,
    pub center_of_mass: [f64; 3],
    pub is_closed_manifold: bool,
    /// Difetti di chiusura per tipo (tutti 0 per una parte esportabile).
    pub defects: DefectCounts,
    /// `true` solo se la mesh difettosa è uscita per `--allow-open-mesh` (D-07).
    #[serde(skip_serializing_if = "is_false")]
    pub exported_defective: bool,
    pub orientation: OrientationReport,
    pub tolerances: Vec<ToleranceRecord>,
    pub dfam: DfamReport,
    /// Area e volume per colore; omesso se la parte non ha colori.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub colors: Vec<ColorStat>,
    /// Nomi dei file extra scritti con --export (3mf, obj, mtl, ply); omesso se vuoto.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub extra_files: Vec<String>,
}

impl PartReport {
    pub fn from_mesh(
        artifact: &IrArtifact,
        mesh: &Mesh,
        density_g_cm3: f64,
        tolerances: Vec<ToleranceRecord>,
        orientation: OrientationReport,
        dfam: DfamReport,
    ) -> Self {
        let stats = mesh.stats();
        let sz = stats.aabb.size();
        let ct = stats.aabb.center();
        Self {
            name: artifact.name.clone(),
            file: format!("{}.stl", artifact.name),
            ir_hash: artifact.root_hash.to_hex(),
            triangles: stats.triangle_count,
            bbox: BBoxReport {
                min: [stats.aabb.min.x, stats.aabb.min.y, stats.aabb.min.z],
                max: [stats.aabb.max.x, stats.aabb.max.y, stats.aabb.max.z],
                size: [sz.x, sz.y, sz.z],
            },
            volume_mm3: stats.volume_mm3,
            surface_mm2: stats.area_mm2,
            mass_g: (stats.volume_mm3 / 1000.0) * density_g_cm3,
            center_of_mass: [ct.x, ct.y, ct.z],
            is_closed_manifold: stats.manifold.is_closed_manifold,
            defects: DefectCounts::default(),
            exported_defective: false,
            orientation,
            tolerances,
            dfam,
            colors: color_stats(mesh),
            extra_files: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct LimitsReport {
    pub max_steps_used: usize,
    pub peak_triangles: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProjectReport {
    pub sloth_version: String,
    pub meta: BTreeMap<String, String>,
    pub process: ProcessReport,
    pub params: Vec<ParamRecord>,
    pub assumptions: Vec<String>,
    pub inspections: Vec<InspectionRecord>,
    pub parts: Vec<PartReport>,
    pub diagnostics: Vec<Diagnostic>,
    pub limits: LimitsReport,
}

impl ProjectReport {
    pub fn to_json_pretty(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }
}
