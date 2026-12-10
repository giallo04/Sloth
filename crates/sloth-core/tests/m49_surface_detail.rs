// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-49 (Blocco 2): `panel_cut`/`groove_along`, `emboss`/`engrave`, `heightmap` e `stamp`.

use sloth_core::{BuildOptions, build_source};

fn ok(src: &str) {
    let out = build_source("m49b.sloth", src, &BuildOptions::default());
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
fn m49_panel_cut_and_groove_along() {
    ok(r#"sloth 1.2;
part P1() {
    let base = box([16mm, 16mm, 10mm]);
    let line = path([[-8mm, 0mm, 10mm], [8mm, 0mm, 10mm]]);
    let cut = panel_cut(base, line, width: 1.5mm, depth: 1.2mm, bevel: 0.4mm, cell: 0.6mm);
    assert volume(cut) < volume(base), "panel_cut removes material";
    cut
}
part P2() {
    let f = field_box([12mm, 12mm, 8mm]);
    let gf = groove_along(f, path([[-6mm, 0mm, 4mm], [6mm, 0mm, 4mm]]), width: 1.2mm, depth: 0.8mm);
    field_to_solid(move(gf, by: [0mm, 0mm, 4mm]), cell: 0.6mm)
}"#);
}

#[test]
fn m49_emboss_and_engrave() {
    ok(r#"sloth 1.2;
part P1() {
    let blk = box([16mm, 16mm, 8mm]);
    let fr = frame([0mm, 0mm, 8mm]);
    let emb = emboss(blk, circle(d: 6mm), frame: fr, depth: 1.2mm, cell: 0.6mm);
    assert volume(emb) > volume(blk), "emboss adds material";
    emb
}
part P2() {
    let blk = box([16mm, 16mm, 8mm]);
    let fr = frame([0mm, 0mm, 8mm]);
    let eng = engrave(blk, rect([6mm, 6mm]), frame: fr, depth: 1.2mm, cell: 0.6mm);
    assert volume(eng) < volume(blk), "engrave removes material";
    eng
}"#);
}

#[test]
fn m49_heightmap_and_stamp() {
    ok(r#"sloth 1.2;
part P1() {
    let hm = heightmap([
        [0.0, 0.4, 0.0],
        [0.4, 1.0, 0.4],
        [0.0, 0.4, 0.0]
    ], width: 14mm, height: 14mm, depth: 3mm, base: 2mm);
    assert volume(hm) > 14mm * 14mm * 2mm, "heightmap adds relief";
    hm
}
part P2() {
    let blk = box([16mm, 16mm, 8mm]);
    let stamped = stamp(
        blk,
        [[0.0, 1.0], [1.0, 0.0]],
        frame: frame([0mm, 0mm, 8mm]),
        width: 10mm,
        height: 10mm,
        depth: 1.2mm,
        tiling: true,
        cell: 0.6mm
    );
    assert volume(stamped) > volume(blk), "stamp adds relief";
    stamped
}"#);
}
