// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-45 (Blocco 2): `mate_coaxial`, `mate_coplanar`, `check_interferences`.

use sloth_core::{BuildOptions, build_source};

fn ok(src: &str) {
    let out = build_source("m45_asm.sloth", src, &BuildOptions::default());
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
fn m45_mate_and_check_interferences() {
    ok(r#"sloth 1.2;
part P() {
    let base = box([20mm, 20mm, 6mm]);
    let peg = cylinder(d: 6mm, h: 8mm);
    let placed_peg = mate_coaxial(
        peg,
        frame([0mm, 0mm, 0mm]),
        frame([0mm, 0mm, 6mm])
    );
    let top_cap = mate_coplanar(
        box([14mm, 14mm, 4mm]),
        frame([0mm, 0mm, 4mm]),
        frame([0mm, 0mm, 14mm]),
        gap: 0mm,
        flip: true
    );
    // base (z 0..6), placed_peg (z 6..14), top_cap (z 14..18): nessuna interferenza
    let clean = check_interferences([base, placed_peg, top_cap], tolerance: 0.05mm);
    assert len(clean) == 0, "no interference when mated";

    // Collisione intenzionale
    let colliding = move(box([8mm, 8mm, 8mm]), by: [2mm, 0mm, 2mm]);
    let hits = check_interferences([base, colliding], tolerance: 0.05mm);
    assert len(hits) == 1 && hits[0].volume > 10mm3, "detects overlap";
    union([base, placed_peg, top_cap])
}"#);
}
