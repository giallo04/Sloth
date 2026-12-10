// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-45 (Blocco 1): `separate_components`, `fill_hole`/`cap`, `repair_mesh`, `bridge`, `wrap`, `minkowski`.

use sloth_core::{BuildOptions, build_source};

fn ok(src: &str) {
    let out = build_source("m45_topo.sloth", src, &BuildOptions::default());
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
fn m45_separate_components_repair_and_fill_hole() {
    ok(r#"sloth 1.2;
part P() {
    let a = box([6mm, 6mm, 6mm]);
    let b = move(box([6mm, 6mm, 6mm]), by: [12mm, 0mm, 0mm]);
    let both = union([a, b]);
    let parts = separate_components(both);
    assert len(parts) == 2, "2 components";
    let r0 = repair_mesh(parts[0]);
    let r1 = cap(fill_hole(parts[1]));
    assert volume(r0) > 100mm3 && volume(r1) > 100mm3, "valid repaired solids";
    let base = move(box([22mm, 10mm, 2mm]), by: [6mm, 0mm, 0mm]);
    union([base, r0, r1])
}"#);
}

#[test]
fn m45_bridge_wrap_and_minkowski() {
    ok(r#"sloth 1.2;
part P1() {
    let a = box([6mm, 6mm, 6mm]);
    let b = move(box([6mm, 6mm, 6mm]), by: [14mm, 0mm, 0mm]);
    let pair = union([a, b]);
    let bridged = bridge(pair, [3mm, 0mm, 3mm], [11mm, 0mm, 3mm], r: 2mm, steps: 6);
    assert component_count(bridged) == 1, "bridge connects two bodies";
    bridged
}
part P2() {
    let w = wrap(box([8mm, 8mm, 8mm]), offset: 0.5mm, cell: 0.6mm);
    assert volume(w) > volume(box([8mm, 8mm, 8mm])), "wrap with positive offset expands";
    trim(w, normal: [0, 0, -1], offset: 0mm, keep: "below")
}
part P3() {
    let m = minkowski(box([6mm, 6mm, 6mm]), sphere(d: 3mm, align: "center"), cell: 0.6mm);
    assert volume(m) > volume(box([6mm, 6mm, 6mm])), "minkowski expands";
    move(m, by: [0mm, 0mm, 1.5mm])
}"#);
}
