// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-38: classificazione delle mesh non chiuse (E9900 / W9900 / W9902).

use sloth_core::open_mesh_code;
use sloth_kernel::ManifoldCheck;

fn chk(closed: bool, boundary: usize, non_manifold: usize) -> ManifoldCheck {
    ManifoldCheck {
        is_closed_manifold: closed,
        boundary_edges: boundary,
        non_manifold_edges: non_manifold,
        is_outward_oriented: true,
        defect_center: None,
    }
}

#[test]
fn closed_mesh_has_no_code() {
    assert_eq!(open_mesh_code(&chk(true, 0, 0), 100, false), None);
    assert_eq!(open_mesh_code(&chk(true, 0, 0), 100, true), None);
}

#[test]
fn few_boundary_edges_is_w9900_regardless_of_flag() {
    assert_eq!(
        open_mesh_code(&chk(false, 32, 0), 100, false),
        Some("W9900")
    );
    assert_eq!(open_mesh_code(&chk(false, 32, 0), 100, true), Some("W9900"));
}

#[test]
fn many_boundary_edges_is_e9900_without_flag() {
    assert_eq!(
        open_mesh_code(&chk(false, 33, 0), 100, false),
        Some("E9900")
    );
}

#[test]
fn non_manifold_edges_is_e9900_without_flag() {
    assert_eq!(open_mesh_code(&chk(false, 2, 1), 100, false), Some("E9900"));
}

#[test]
fn flag_turns_e9900_into_w9902() {
    assert_eq!(open_mesh_code(&chk(false, 33, 0), 100, true), Some("W9902"));
    assert_eq!(open_mesh_code(&chk(false, 2, 1), 100, true), Some("W9902"));
}

#[test]
fn empty_mesh_stays_e9900_even_with_flag() {
    assert_eq!(open_mesh_code(&chk(false, 0, 0), 0, true), Some("E9900"));
    assert_eq!(open_mesh_code(&chk(false, 0, 0), 0, false), Some("E9900"));
}
