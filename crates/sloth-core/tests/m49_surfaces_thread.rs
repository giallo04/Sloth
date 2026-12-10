// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-49 (Blocco 1): `patch` (Coons & Bezier) e `thread` (filettatura ISO/custom).

use sloth_core::{BuildOptions, build_source};

fn ok(src: &str) {
    let out = build_source("m49.sloth", src, &BuildOptions::default());
    assert!(
        !out.diagnostic_report
            .diagnostics
            .iter()
            .any(|d| matches!(d.severity, sloth_diag::Severity::Error)),
        "{:?}",
        out.diagnostic_report.diagnostics
    );
}

#[test]
fn m49_coons_and_bezier_patch() {
    ok(r#"sloth 1.2;
part P() {
    let u0 = path([[0mm, 0mm, 2mm], [5mm, 0mm, 4mm], [10mm, 0mm, 2mm]]);
    let u1 = path([[0mm, 10mm, 2mm], [5mm, 10mm, 4mm], [10mm, 10mm, 2mm]]);
    let v0 = path([[0mm, 0mm, 2mm], [0mm, 5mm, 3mm], [0mm, 10mm, 2mm]]);
    let v1 = path([[10mm, 0mm, 2mm], [10mm, 5mm, 3mm], [10mm, 10mm, 2mm]]);
    let p_coons = patch([u0, u1, v0, v1], thickness: 1.5mm, u_steps: 12, v_steps: 12);
    assert volume(p_coons) > 100mm3, "coons patch volume";

    let bez = patch([
        [[15mm, 0mm, 2mm], [20mm, 0mm, 5mm], [25mm, 0mm, 2mm]],
        [[15mm, 5mm, 3mm], [20mm, 5mm, 7mm], [25mm, 5mm, 3mm]],
        [[15mm, 10mm, 2mm], [20mm, 10mm, 5mm], [25mm, 10mm, 2mm]]
    ], thickness: 1.2mm, u_steps: 10, v_steps: 10);
    assert volume(bez) > 80mm3, "bezier patch volume";

    let base = move(box([40mm, 20mm, 2.6mm]), by: [12mm, 5mm, 0mm]);
    union([base, p_coons, bez])
}"#);
}

#[test]
fn m49_thread_external_and_internal_cutter() {
    ok(r#"sloth 1.2;
part P() {
    let bolt = thread(10mm, pitch: 1.5mm, length: 12mm, segments: 32);
    assert volume(bolt) > 500mm3, "bolt volume";

    let nut_block = move(box([18mm, 18mm, 10mm], align: "center"), by: [22mm, 0mm, 5mm]);
    let tap = move(thread(10mm, pitch: 1.5mm, length: 12mm, internal: true, segments: 32), by: [22mm, 0mm, -1mm]);
    let nut = nut_block - tap;
    assert volume(nut) < volume(nut_block), "internal thread cuts material";

    let base_plate = move(box([44mm, 22mm, 1.5mm]), by: [8mm, 0mm, 0mm]);
    union([base_plate, bolt, nut])
}"#);
}
