// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-38, aggiornato al contratto D-03/D-05/D-07 (M1): nessuna soglia di difetti tollerati.
//! Il vecchio limite di 32 bordi liberi (`W9900`) non esiste più: anche un solo difetto blocca.

use sloth_core::gate::{self, DefectKind, GateDecision};
use sloth_kernel::{Mesh, Vec3};

fn cube() -> Mesh {
    let mut m = Mesh::default();
    for &(x, y, z) in &[
        (0., 0., 0.),
        (1., 0., 0.),
        (1., 1., 0.),
        (0., 1., 0.),
        (0., 0., 1.),
        (1., 0., 1.),
        (1., 1., 1.),
        (0., 1., 1.),
    ] {
        m.vertices.push(Vec3::new(x * 10.0, y * 10.0, z * 10.0));
    }
    m.triangles = vec![
        [0, 2, 1],
        [0, 3, 2],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [1, 2, 6],
        [1, 6, 5],
        [2, 3, 7],
        [2, 7, 6],
        [3, 0, 4],
        [3, 4, 7],
    ];
    m
}

fn kinds(m: &Mesh) -> Vec<DefectKind> {
    gate::check_mesh(m).defects.iter().map(|d| d.kind).collect()
}

#[test]
fn closed_mesh_passes_with_and_without_flag() {
    let r = gate::check_mesh(&cube());
    assert!(r.is_clean() && r.is_closed_manifold());
    assert_eq!(gate::decide(&r, false), GateDecision::Pass);
    assert_eq!(gate::decide(&r, true), GateDecision::Pass);
    assert!(gate::diagnostics("P", &r, GateDecision::Pass).is_empty());
}

#[test]
fn a_single_missing_face_blocks_without_tolerance() {
    // 3 spigoli liberi (meno di 32): con D-03 blocca comunque.
    let mut m = cube();
    m.triangles.pop();
    assert_eq!(kinds(&m), [DefectKind::FreeEdges]);
    let r = gate::check_mesh(&m);
    assert_eq!(gate::decide(&r, false), GateDecision::Block);
    let d = gate::diagnostics("P", &r, GateDecision::Block);
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].0, "SLO-E9901");
    assert!(d[0].1.contains("near ("), "{}", d[0].1);
}

#[test]
fn non_manifold_edge_is_e9902() {
    let mut m = cube();
    // Terza faccia sullo spigolo 0-1.
    m.vertices.push(Vec3::new(5.0, -10.0, -10.0));
    m.triangles.push([0, 1, 8]);
    assert!(kinds(&m).contains(&DefectKind::NonManifold));
    assert_eq!(DefectKind::NonManifold.code(), "SLO-E9902");
}

#[test]
fn inverted_mesh_is_e9905() {
    let mut m = cube();
    for t in &mut m.triangles {
        t.swap(1, 2);
    }
    assert_eq!(kinds(&m), [DefectKind::Orientation]);
    assert_eq!(DefectKind::Orientation.code(), "SLO-E9905");
}

#[test]
fn flag_exports_a_defective_mesh_with_w9900() {
    let mut m = cube();
    m.triangles.pop();
    let r = gate::check_mesh(&m);
    assert_eq!(gate::decide(&r, true), GateDecision::ExportDefective);
    let d = gate::diagnostics("P", &r, GateDecision::ExportDefective);
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].0, "SLO-W9900");
}

#[test]
fn empty_mesh_blocks_even_with_the_flag() {
    let r = gate::check_mesh(&Mesh::default());
    assert!(r.has_no_geometry());
    assert_eq!(gate::decide(&r, true), GateDecision::Block);
    assert_eq!(gate::decide(&r, false), GateDecision::Block);
    let d = gate::diagnostics("P", &r, GateDecision::Block);
    assert_eq!(d[0].0, "SLO-E9906");
}
