// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Cancello di chiusura della mesh (M1): classifica l'esito del controllo prima dell'esportazione.
//!
//! Stato: la regola è ancora quella di M-38 (fino a 32 bordi liberi e nessuno spigolo non-manifold
//! danno `W9900`). D-03 la elimina; cambiarla è una modifica di comportamento e non fa parte di
//! D-57. Qui la regola ha ora un solo posto da cambiare.

/// Massimo di bordi liberi che M-38 ancora esporta con avviso `W9900` (D-03 lo porta a 0).
pub const MAX_WARN_BOUNDARY_EDGES: usize = 32;

/// Classifica l'esito del controllo di chiusura della mesh.
/// `None` = mesh chiusa; `W9900` = pochi bordi aperti (sicura per lo slicing);
/// `W9902` = mesh aperta esportata per scelta (`allow_open_mesh`); `E9900` = errore.
/// Una mesh vuota resta sempre `E9900`.
pub fn open_mesh_code(
    chk: &sloth_kernel::ManifoldCheck,
    triangles: usize,
    allow_open_mesh: bool,
) -> Option<&'static str> {
    if chk.is_closed_manifold {
        return None;
    }
    if triangles == 0 {
        return Some("E9900");
    }
    if chk.non_manifold_edges == 0 && chk.boundary_edges <= MAX_WARN_BOUNDARY_EDGES {
        return Some("W9900");
    }
    if allow_open_mesh {
        Some("W9902")
    } else {
        Some("E9900")
    }
}
