// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Cancello di chiusura della mesh (M1): decide se una parte può essere esportata.
//!
//! La regola è stretta (D-03, D-05): nessuna tolleranza sui difetti. Bordi liberi, spigoli
//! non-manifold, auto-intersezioni, triangoli degeneri (area < 1e-9 mm²) e orientamento
//! incoerente o invertito bloccano l'esportazione. Solo `--allow-open-mesh` esporta una mesh
//! difettosa (D-07, `SLO-W9900`); `--lenient` non c'entra mai. Una mesh vuota (`SLO-E9906`)
//! blocca sempre. Il controllo gira sulla mesh finale esportata (BR-06) e usa
//! `sloth_analysis::closure`, con saldatura a 1e-6 mm.

use serde_json::{Value, json};
use sloth_analysis::closure::{ClosureReport, analyze_closure};
use sloth_kernel::Mesh;

/// Tipo di difetto, con codice diagnostico stabile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DefectKind {
    FreeEdges,
    NonManifold,
    SelfIntersections,
    DegenerateTriangles,
    Orientation,
    NoGeometry,
}

impl DefectKind {
    /// Codice stabile (`SLO-E99xx`).
    pub fn code(self) -> &'static str {
        match self {
            DefectKind::FreeEdges => "SLO-E9901",
            DefectKind::NonManifold => "SLO-E9902",
            DefectKind::SelfIntersections => "SLO-E9903",
            DefectKind::DegenerateTriangles => "SLO-E9904",
            DefectKind::Orientation => "SLO-E9905",
            DefectKind::NoGeometry => "SLO-E9906",
        }
    }

    /// Nome nel JSON (`report.json`, dati diagnostici).
    pub fn key(self) -> &'static str {
        match self {
            DefectKind::FreeEdges => "free_edges",
            DefectKind::NonManifold => "non_manifold_edges",
            DefectKind::SelfIntersections => "self_intersections",
            DefectKind::DegenerateTriangles => "degenerate_triangles",
            DefectKind::Orientation => "orientation",
            DefectKind::NoGeometry => "no_geometry",
        }
    }

    fn what(self) -> &'static str {
        match self {
            DefectKind::FreeEdges => "free (open) edges",
            DefectKind::NonManifold => "non-manifold edges",
            DefectKind::SelfIntersections => "self-intersecting triangle pairs",
            DefectKind::DegenerateTriangles => "degenerate triangles (area < 1e-9 mm2)",
            DefectKind::Orientation => "inconsistent or inverted face orientations",
            DefectKind::NoGeometry => "triangles (empty mesh)",
        }
    }
}

/// Un difetto trovato: tipo, numero di elementi e, se nota, la zona (mm).
#[derive(Debug, Clone, PartialEq)]
pub struct Defect {
    pub kind: DefectKind,
    pub count: usize,
    pub position_mm: Option<[f64; 3]>,
}

/// Esito del controllo su una parte.
#[derive(Debug, Clone, PartialEq)]
pub struct GateReport {
    pub closure: ClosureReport,
    pub defects: Vec<Defect>,
}

impl GateReport {
    /// Nessun difetto e almeno un triangolo.
    pub fn is_clean(&self) -> bool {
        self.defects.is_empty()
    }

    /// La mesh è vuota: blocca anche con `--allow-open-mesh`.
    pub fn has_no_geometry(&self) -> bool {
        self.closure.triangles == 0
    }

    /// Chiusura topologica: nessun bordo libero, spigolo non-manifold o orientamento errato.
    pub fn is_closed_manifold(&self) -> bool {
        let c = &self.closure;
        c.triangles > 0
            && c.free_edges == 0
            && c.non_manifold_edges == 0
            && c.incoherent_edges == 0
            && !c.inverted
    }
}

/// Decisione sull'esportazione di una parte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateDecision {
    /// Mesh senza difetti: si esporta.
    Pass,
    /// Mesh difettosa esportata solo perché è stato passato `--allow-open-mesh` (`SLO-W9900`).
    ExportDefective,
    /// Nessun file per questa parte (e quindi per nessuna: BR-02).
    Block,
}

/// Controlla la mesh finale esportata.
pub fn check_mesh(mesh: &Mesh) -> GateReport {
    let closure = analyze_closure(mesh);
    let mut defects = Vec::new();
    let mut push = |kind, count: usize, position_mm| {
        if count > 0 {
            defects.push(Defect {
                kind,
                count,
                position_mm,
            });
        }
    };
    if closure.triangles == 0 {
        push(DefectKind::NoGeometry, 1, None);
    } else {
        push(
            DefectKind::FreeEdges,
            closure.free_edges,
            closure.free_edge_center,
        );
        push(
            DefectKind::NonManifold,
            closure.non_manifold_edges,
            closure.non_manifold_center,
        );
        push(
            DefectKind::SelfIntersections,
            closure.self_intersections,
            closure.self_intersection_center,
        );
        push(
            DefectKind::DegenerateTriangles,
            closure.degenerate_triangles,
            closure.degenerate_center,
        );
        let orient = closure.incoherent_edges + usize::from(closure.inverted);
        push(DefectKind::Orientation, orient, closure.incoherent_center);
    }
    GateReport { closure, defects }
}

/// Decide in base alle opzioni. `--lenient` non compare: non abilita mai l'esportazione (D-07).
pub fn decide(report: &GateReport, allow_open_mesh: bool) -> GateDecision {
    if report.is_clean() {
        GateDecision::Pass
    } else if report.has_no_geometry() || !allow_open_mesh {
        GateDecision::Block
    } else {
        GateDecision::ExportDefective
    }
}

/// Diagnostica da emettere per una parte: `(codice, messaggio, dati)`.
/// Bloccata: un errore per tipo di difetto (MSG-01, MSG-04). Esportata per scelta: un solo
/// `SLO-W9900` (MSG-03). Nessuna se la mesh è pulita.
pub fn diagnostics(
    part: &str,
    report: &GateReport,
    decision: GateDecision,
) -> Vec<(&'static str, String, Value)> {
    let at = |d: &Defect| match d.position_mm {
        Some([x, y, z]) => format!("defect near ({x:.2}, {y:.2}, {z:.2}) mm"),
        None => "defect zone unknown".to_string(),
    };
    let data = |d: &Defect| {
        json!({
            "part": part,
            "defect": d.kind.key(),
            "count": d.count,
            "position_mm": d.position_mm,
        })
    };
    match decision {
        GateDecision::Pass => Vec::new(),
        GateDecision::Block => report
            .defects
            .iter()
            .map(|d| {
                let msg = if d.kind == DefectKind::NoGeometry {
                    format!(
                        "part `{part}` produced no geometry: no file was exported, not even with --allow-open-mesh"
                    )
                } else {
                    format!(
                        "part `{part}` is not a closed solid ({} {}; {}): no file was exported",
                        d.count,
                        d.kind.what(),
                        at(d)
                    )
                };
                (d.kind.code(), msg, data(d))
            })
            .collect(),
        GateDecision::ExportDefective => {
            let list: Vec<String> = report
                .defects
                .iter()
                .map(|d| format!("{} {}", d.count, d.kind.what()))
                .collect();
            let zone = report
                .defects
                .iter()
                .find_map(|d| d.position_mm)
                .map(|[x, y, z]| format!("; near ({x:.2}, {y:.2}, {z:.2}) mm"))
                .unwrap_or_default();
            let all: Vec<Value> = report.defects.iter().map(data).collect();
            vec![(
                "SLO-W9900",
                format!(
                    "exported a defective mesh for `{part}` at your request ({}{zone}): check it before printing",
                    list.join(", ")
                ),
                json!({ "part": part, "defects": all }),
            )]
        }
    }
}
