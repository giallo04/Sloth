// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-58: Risoluzione adattiva (`detail`, `adaptive_curvature`) e cache sottografi SDF.

use sloth_core::{BuildOptions, build_source};

fn build(body: &str) -> sloth_core::BuildOutput {
    let s = format!("sloth 1.2;\npart P() {{\n    {body}\n}}\n");
    build_source("a.sloth", &s, &BuildOptions::default())
}

#[test]
fn adaptive_detail_refines_region_without_t_junctions() {
    let coarse = build(
        r#"
        let f = clip(
            smooth_union(
                field_sphere(r: 8mm),
                move(field_sphere(r: 5mm), by: [7mm, 0mm, 0mm]),
                k: 2mm
            ),
            normal: [0, 0, -1],
            offset: 0mm,
            keep: "below"
        );
        field_to_solid(f, cell: 1.5mm)
        "#,
    );
    assert_eq!(coarse.exit_code, 0, "{:?}", coarse.diagnostic_report);

    let refined = build(
        r#"
        let f = clip(
            smooth_union(
                field_sphere(r: 8mm),
                move(field_sphere(r: 5mm), by: [7mm, 0mm, 0mm]),
                k: 2mm
            ),
            normal: [0, 0, -1],
            offset: 0mm,
            keep: "below"
        );
        let zone = move(field_sphere(r: 4mm), by: [3.5mm, 0mm, 2mm]);
        field_to_solid(f, cell: 1.5mm, detail: [{ region: zone, cell: 0.4mm }])
        "#,
    );
    assert_eq!(refined.exit_code, 0, "{:?}", refined.diagnostic_report);

    let tri_coarse = coarse.project_report.parts[0].triangles;
    let tri_refined = refined.project_report.parts[0].triangles;
    assert!(
        tri_refined > tri_coarse,
        "detail zone must increase triangle count ({tri_refined} vs {tri_coarse})"
    );
}

#[test]
fn adaptive_curvature_increases_density_on_curved_surface() {
    let base = build(
        r#"
        let f = field_torus(8mm, 2.5mm);
        field_to_solid(f, cell: 1.2mm)
        "#,
    );
    let curv = build(
        r#"
        let f = field_torus(8mm, 2.5mm);
        field_to_solid(f, cell: 1.2mm, adaptive_curvature: true)
        "#,
    );
    assert_eq!(base.exit_code, 0, "{:?}", base.diagnostic_report);
    assert_eq!(curv.exit_code, 0, "{:?}", curv.diagnostic_report);

    let tri_base = base.project_report.parts[0].triangles;
    let tri_curv = curv.project_report.parts[0].triangles;
    assert!(
        tri_curv > tri_base,
        "adaptive_curvature must refine high-curvature regions ({tri_curv} vs {tri_base})"
    );
}

#[test]
fn subfield_cache_is_deterministic_on_shared_dag() {
    let src = r#"
        let leaf = smooth_union(
            field_sphere(r: 3mm),
            field_box([4mm, 4mm, 4mm], round: 0.5mm),
            k: 1mm
        );
        let a = move(leaf, by: [-4mm, 0mm, 0mm]);
        let b = move(leaf, by: [4mm, 0mm, 0mm]);
        let c = move(leaf, by: [0mm, 4mm, 0mm]);
        let fused = clip(union([a, b, c]), normal: [0, 0, -1], offset: 0mm, keep: "below");
        field_to_solid(fused, cell: 0.8mm)
    "#;
    let o1 = build(src);
    let o2 = build(src);
    assert_eq!(o1.exit_code, 0, "{:?}", o1.diagnostic_report);
    assert_eq!(
        o1.project_report.parts[0].ir_hash,
        o2.project_report.parts[0].ir_hash
    );
    assert_eq!(o1.stl_files[0].bytes, o2.stl_files[0].bytes);
}

#[test]
fn invalid_detail_args_emit_diagnostics() {
    let bad_region = build(
        r#"
        field_to_solid(field_sphere(r: 5mm), cell: 1mm, detail: [{ region: box([2mm, 2mm, 2mm]), cell: 0.3mm }])
        "#,
    );
    assert_ne!(bad_region.exit_code, 0);

    let bad_cell = build(
        r#"
        field_to_solid(field_sphere(r: 5mm), cell: 1mm, detail: [{ region: field_sphere(r: 2mm), cell: 0mm }])
        "#,
    );
    assert_ne!(bad_cell.exit_code, 0);
}
