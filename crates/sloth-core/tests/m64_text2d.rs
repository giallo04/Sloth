// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-64: `text2d` (rendering deterministico di font vettoriale in Shape2 + extrude/engrave).

use sloth_core::{BuildOptions, build_source};

fn ok(src: &str) {
    let out = build_source("m64.sloth", src, &BuildOptions::default());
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
fn m64_text2d_extrude_and_engrave() {
    ok(r#"sloth 1.2;
part P1() {
    let t = text2d("AB12", size: 8mm, align: "center");
    assert area(t) > 20mm2, "text2d non-empty area";
    let base = move(box([36mm, 14mm, 2mm]), by: [0mm, 0mm, 0mm]);
    let letters = move(extrude(t, 2mm), by: [0mm, 0mm, 2mm]);
    union([base, letters])
}
part P2() {
    let blk = box([34mm, 14mm, 6mm]);
    let t = text2d("OK", size: 6mm, align: "center");
    let eng = engrave(blk, t, frame: frame([0mm, 0mm, 6mm]), depth: 0.8mm, cell: 0.5mm);
    assert volume(eng) < volume(blk), "engrave text removes material";
    eng
}"#);
}
