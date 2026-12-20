// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M1: criteri del cancello di chiusura che non si raggiungono da un sorgente `.sloth`
//! (il kernel rifiuta già le mesh aperte con `E6105`): si provano sulla mesh finale.

use sloth_core::gate::{self, Defect, DefectKind, GateDecision, GateReport};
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

#[test]
fn m1_us01_ac02_a_few_free_edges_block_without_tolerance() {
    let mut m = cube();
    m.triangles.pop(); // 3 spigoli liberi: la vecchia soglia di 32 li tollerava
    let r = gate::check_mesh(&m);
    assert_eq!(r.closure.free_edges, 3);
    assert_eq!(gate::decide(&r, false), GateDecision::Block);
    let d = gate::diagnostics("P", &r, GateDecision::Block);
    assert_eq!(d[0].0, "SLO-E9901");
}

#[test]
fn m1_us01_ac03_each_defect_kind_has_its_own_stable_code() {
    let codes: Vec<&str> = [
        DefectKind::FreeEdges,
        DefectKind::NonManifold,
        DefectKind::SelfIntersections,
        DefectKind::DegenerateTriangles,
        DefectKind::Orientation,
        DefectKind::NoGeometry,
    ]
    .iter()
    .map(|k| k.code())
    .collect();
    assert_eq!(
        codes,
        [
            "SLO-E9901",
            "SLO-E9902",
            "SLO-E9903",
            "SLO-E9904",
            "SLO-E9905",
            "SLO-E9906"
        ]
    );
}

#[test]
fn m1_us01_ac03_degenerate_triangle_blocks_with_e9904() {
    let mut m = cube();
    let n = m.vertices.len() as u32;
    m.vertices.push(Vec3::new(20.0, 20.0, 20.0));
    m.vertices.push(Vec3::new(20.0 + 1e-6, 20.0, 20.0));
    m.vertices.push(Vec3::new(20.0, 20.0 + 1e-6, 20.0));
    m.triangles.push([n, n + 1, n + 2]);
    let r = gate::check_mesh(&m);
    assert!(
        r.defects
            .iter()
            .any(|d| d.kind == DefectKind::DegenerateTriangles)
    );
    assert_eq!(gate::decide(&r, false), GateDecision::Block);
}

#[test]
fn m1_us02_ac02_unknown_position_is_stated_not_invented() {
    let report = GateReport {
        closure: Default::default(),
        defects: vec![Defect {
            kind: DefectKind::FreeEdges,
            count: 4,
            position_mm: None,
        }],
    };
    let d = gate::diagnostics("P", &report, GateDecision::Block);
    assert!(d[0].1.contains("zone unknown"), "{}", d[0].1);
    assert!(d[0].2["position_mm"].is_null());
}

#[test]
fn m1_us06_ac02_empty_geometry_blocks_even_with_allow_open_mesh() {
    let r = gate::check_mesh(&Mesh::default());
    assert_eq!(gate::decide(&r, true), GateDecision::Block);
    let d = gate::diagnostics("P", &r, GateDecision::Block);
    assert_eq!(d[0].0, "SLO-E9906");
    assert!(d[0].1.contains("allow-open-mesh"));
}
