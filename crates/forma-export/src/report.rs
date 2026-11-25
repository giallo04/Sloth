//! Schema `report.json` deterministico conforme a Forma v1.2 (§13.2).

use forma_diag::Diagnostic;
use forma_eval::{InspectionRecord, ParamRecord, ProcessInfo, ProcessParams, ToleranceRecord};
use forma_ir::IrArtifact;
use forma_kernel::Mesh;
use serde::Serialize;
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
pub struct PartReport {
    pub name: String,
    pub file: String,
    pub ir_hash: String,
    pub triangles: usize,
    pub bbox: BBoxReport,
    pub volume_mm3: f64,
    pub surface_mm2: f64,
    pub mass_g: f64,
    pub is_closed_manifold: bool,
    pub tolerances: Vec<ToleranceRecord>,
}

impl PartReport {
    pub fn from_mesh(
        artifact: &IrArtifact,
        mesh: &Mesh,
        density_g_cm3: f64,
        tolerances: Vec<ToleranceRecord>,
    ) -> Self {
        let stats = mesh.stats();
        let sz = stats.aabb.size();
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
            is_closed_manifold: stats.manifold.is_closed_manifold,
            tolerances,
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
    pub forma_version: String,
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
