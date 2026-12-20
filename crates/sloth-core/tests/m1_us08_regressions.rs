// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M1 US-08 AC-01: i modelli che producevano mesh aperte (D-17) ora danno parti chiuse, senza
//! alcun difetto di chiusura. Causa radice: `Mesh::stitch_t_junctions` spezzava il solo
//! triangolo adiacente quando l'apice di uno sliver cadeva a meno di 2e-4 mm dal lato
//! condiviso, aprendo un bordo libero in una mesh già chiusa.

use sloth_core::dfam::DfamConfig;
use sloth_core::{BuildOptions, build_source};
use std::path::Path;

fn assert_closed(rel: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel);
    let src = std::fs::read_to_string(&path).unwrap();
    let mut dfam = DfamConfig::default();
    dfam.set_lenient(true); // i difetti DFAM (parte sospesa) non c'entrano con la chiusura
    let opts = BuildOptions {
        allow_open_mesh: false,
        dfam,
        ..BuildOptions::default()
    };
    let out = build_source(rel, &src, &opts);
    let blocked: Vec<_> = out
        .diagnostic_report
        .diagnostics
        .iter()
        .filter(|d| d.code.starts_with("SLO-"))
        .map(|d| d.code.clone())
        .collect();
    assert!(blocked.is_empty(), "{rel}: {blocked:?}");
    assert!(!out.project_report.parts.is_empty(), "{rel}");
    for p in &out.project_report.parts {
        assert!(p.is_closed_manifold, "{rel}: {}", p.name);
        assert_eq!(p.defects, Default::default(), "{rel}: {}", p.name);
    }
    assert!(!out.stl_files.is_empty(), "{rel}");
}

#[test]
fn m1_us08_ac01_mech_statue_is_closed() {
    assert_closed("examples/mech_statue.sloth");
}

#[test]
fn m1_us08_ac01_pinguino_nodi_is_closed() {
    assert_closed("tests/regressions/open_mesh/pinguino_nodi.sloth");
}

#[test]
fn m1_us08_cappello_ciocche_is_closed() {
    assert_closed("tests/regressions/open_mesh/cappello_ciocche.sloth");
}

/// B-12: il reticolo con parete graduata aveva ~300 bordi liberi e auto-intersezioni. La
/// canonicalizzazione ora non apre mai una mesh chiusa (se la cucitura la apre, si rifà senza).
#[test]
fn m1_us08_b12_reticolo_parete_is_closed() {
    assert_closed("tests/regressions/open_mesh/reticolo_parete.sloth");
}
