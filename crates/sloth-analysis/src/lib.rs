// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Analisi DFAM (§12), orientamento (§13.4) e disposizione `plate` (§13.5) di Sloth.
//!
//! Il crate lavora solo su [`sloth_kernel::Mesh`]: nessuna dipendenza da evaluator o diagnostici.
//! I risultati ([`Finding`]) vengono convertiti in `Diagnostic` da `sloth-core`.
//! Tutti gli algoritmi sono deterministici (ordini fissi, nessun `HashMap` che influenzi l'output).

pub mod base;
pub mod bvh;
pub mod closure;
pub mod colors;
pub mod geom;
pub mod orient;
pub mod overhang;
pub mod plate;
pub mod thin;

use sloth_kernel::Mesh;

/// Gravità di un rilievo. La conversione in `sloth_diag::Severity` e gli override di
/// `sloth.toml [dfam]` (`off|info|warning|error`) sono responsabilità di `sloth-core`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Error,
    Warning,
}

/// Regione interessata: bbox e area (mm, mm²).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Region {
    pub min: [f64; 3],
    pub max: [f64; 3],
    pub area_mm2: f64,
}

/// Un rilievo DFAM. `code` è senza prefisso `FRM-` (`"P0002"`).
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    pub code: &'static str,
    pub level: Level,
    pub message: String,
    pub help: String,
    pub region: Region,
    /// Valore misurato (unità dipendente dalla regola: gradi, mm, mm², rapporto).
    pub measured: f64,
    pub threshold: f64,
}

impl Finding {
    pub fn new(
        code: &'static str,
        level: Level,
        message: String,
        help: String,
        region: Region,
        measured: f64,
        threshold: f64,
    ) -> Self {
        Self {
            code,
            level,
            message,
            help,
            region,
            measured,
            threshold,
        }
    }
}

/// Soglie di analisi (già risolte da profilo, materiale e `print { … }`).
#[derive(Debug, Clone, PartialEq)]
pub struct DfamParams {
    pub build_volume: [f64; 3],
    pub nozzle: f64,
    /// Massimo sbalzo dalla verticale, gradi.
    pub overhang_deg: f64,
    pub max_bridge: f64,
    /// Default `2 · nozzle`.
    pub min_wall: f64,
    /// Default `nozzle`.
    pub min_gap: f64,
    /// `supports: "forbid"`: sbalzi e ponti diventano errori.
    pub supports_forbid: bool,
    /// `bodies: "single"`.
    pub bodies_single: bool,
    /// Massimo numero di colori distinti (P0011); `None` = nessun limite.
    pub max_colors: Option<u32>,
}

impl DfamParams {
    pub fn new(build_volume: [f64; 3], nozzle: f64, overhang_deg: f64, max_bridge: f64) -> Self {
        Self {
            build_volume,
            nozzle,
            overhang_deg,
            max_bridge,
            min_wall: 2.0 * nozzle,
            min_gap: nozzle,
            supports_forbid: false,
            bodies_single: true,
            max_colors: None,
        }
    }
}

/// Campi del blocco `dfam` di `report.json` (§13.2).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct DfamSummary {
    pub contact_area_mm2: f64,
    pub components: usize,
    /// Spessore minimo misurato; `0.0` se nessuna misura è disponibile.
    pub min_wall_mm: f64,
    pub overhang_area_mm2: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DfamResult {
    pub findings: Vec<Finding>,
    pub summary: DfamSummary,
}

/// Esegue P0001–P0010 su una mesh **già orientata e posata** (§13.4).
pub fn analyze(mesh: &Mesh, p: &DfamParams) -> DfamResult {
    if mesh.triangles.is_empty() {
        return DfamResult::default();
    }
    let tris = geom::triangles(mesh);
    let bvh = bvh::Bvh::build(&tris);
    let all: Vec<usize> = (0..tris.len()).collect();
    let whole = geom::region_of(&tris, &all);
    let mut findings = Vec::new();

    // P0001 — volume di stampa
    let size = mesh.aabb().size();
    let dims = [size.x, size.y, size.z];
    if let Some(ax) = (0..3).find(|&ax| dims[ax] > p.build_volume[ax] + 1e-9) {
        findings.push(Finding::new(
            "P0001",
            Level::Error,
            format!(
                "oriented bounding box {:.1} × {:.1} × {:.1} mm exceeds the build volume {:.0} × {:.0} × {:.0} mm",
                dims[0], dims[1], dims[2], p.build_volume[0], p.build_volume[1], p.build_volume[2]
            ),
            "reduce the part, split it into several parts, or choose a printer with a larger build volume"
                .to_string(),
            whole,
            dims[ax],
            p.build_volume[ax],
        ));
    }

    // P0002 / P0003 — sbalzi e ponti
    let oh = overhang::overhang(mesh, &tris, p);
    findings.extend(oh.findings);

    // P0004 / P0005 — pareti sottili e fessure strette
    let th = thin::thin_and_gap(mesh, &tris, &bvh, p);
    findings.extend(th.findings);

    // P0006 / P0007 — primo strato e stabilità
    let fl = base::first_layer(mesh, &tris, p);
    findings.extend(fl.findings);

    // P0008 / P0009 — componenti
    let comp = base::components(mesh, &tris, p);
    findings.extend(comp.findings);

    // P0010 — budget triangoli
    if tris.len() > 1_000_000 {
        findings.push(Finding::new(
            "P0010",
            Level::Warning,
            format!("mesh has {} triangles (budget 1000000)", tris.len()),
            "lower the tessellation detail or simplify curved features".to_string(),
            whole,
            tris.len() as f64,
            1_000_000.0,
        ));
    }

    // P0011 - numero di colori (cambi filamento/AMS)
    if let Some(max) = p.max_colors {
        let n = colors::color_count(mesh).count;
        if n > max {
            findings.push(Finding::new(
                "P0011",
                Level::Warning,
                format!("part uses {n} colors (limit {max})"),
                "merge similar colors or raise `max_colors`".to_string(),
                whole,
                f64::from(n),
                f64::from(max),
            ));
        }
    }

    findings.sort_by(|a, b| a.code.cmp(b.code));
    DfamResult {
        findings,
        summary: DfamSummary {
            contact_area_mm2: fl.contact_area_mm2,
            components: comp.count,
            min_wall_mm: th.min_wall_mm,
            overhang_area_mm2: oh.area_mm2,
        },
    }
}
