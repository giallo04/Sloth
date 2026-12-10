// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-62: stima (senza meshing) di griglia e triangoli dei nodi `FToSolid`.

use sloth_ir::{IrArena, IrOp};

/// Stima per un singolo `field_to_solid`.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldEstimate {
    pub bbox_min: [f64; 3],
    pub bbox_max: [f64; 3],
    pub cell: f64,
    pub cells: usize,
    pub est_triangles: usize,
    /// `true` se `cells` supera il limite `max_cells` (la build darebbe E5330).
    pub exceeds_limit: bool,
}

/// Fattore triangoli per faccia-cella del bbox (da calibrare con i test).
const TRI_PER_FACE_CELL: f64 = 12.0;

/// Stima tutti i nodi `FToSolid` dell'arena, nell'ordine dei nodi (deterministico).
/// I campi non limitati (field_extent in errore) sono saltati: li segnala la build vera.
pub fn estimate_fields(arena: &IrArena, max_cells: usize) -> Vec<FieldEstimate> {
    let mut out = Vec::new();
    for node in arena.nodes() {
        let IrOp::FToSolid { field, cell, .. } = &node.op else {
            continue;
        };
        let Ok((lo, hi)) = sloth_kernel::field::field_extent(arena, *field) else {
            continue;
        };
        if !(cell.is_finite() && *cell > 0.0) {
            continue;
        }
        let n: [usize; 3] =
            std::array::from_fn(|i| ((hi[i] - lo[i]) / cell).ceil().min(1.0e9) as usize + 3);
        let cells = n[0].saturating_mul(n[1]).saturating_mul(n[2]);
        let r: [usize; 3] =
            std::array::from_fn(|i| ((hi[i] - lo[i]) / cell).ceil().min(1.0e9) as usize);
        let faces = r[0] * r[1] + r[1] * r[2] + r[0] * r[2];
        out.push(FieldEstimate {
            bbox_min: lo,
            bbox_max: hi,
            cell: *cell,
            cells,
            est_triangles: (TRI_PER_FACE_CELL * faces as f64) as usize,
            exceeds_limit: cells > max_cells,
        });
    }
    out
}

/// Stime dei `field_to_solid` di una parte.
#[derive(Debug, Clone, PartialEq)]
pub struct PartEstimate {
    pub name: String,
    pub fields: Vec<FieldEstimate>,
}
