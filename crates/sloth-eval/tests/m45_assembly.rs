// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

mod common;
use common::eval_source;

#[test]
fn m45_mate_coaxial_and_coplanar_align_parts_without_interference() {
    let src = r#"
sloth 1.2;

part AssemblyTest() {
    let base = box([40mm, 40mm, 10mm], align: "center");
    let peg = cylinder(d: 10mm, h: 20mm, align: "center");
    let peg_aligned = mate_coaxial(peg, anchor(peg, "bottom"), anchor(base, "top"), offset: 0mm);
    let peg_seated = mate_coplanar(peg_aligned, anchor(peg_aligned, "bottom"), anchor(base, "top"), gap: 0.1mm, flip: true);
    let hits = check_interferences([base, peg_seated], tolerance: 0.01mm);
    assert len(hits) == 0, "expected zero interferences";
    union([base, move(peg_seated, by: [0mm, 0mm, -0.2mm])])
}
"#;
    let out = eval_source(src)
        .expect("m45 assembly coaxial + coplanar + check_interferences must evaluate");
    assert!(!out.solids.is_empty(), "expected exported assembly solid");
}

#[test]
fn m45_check_interferences_detects_overlapping_solids() {
    let src = r#"
sloth 1.2;

part OverlapTest() {
    let a = box([20mm, 20mm, 20mm], align: "center");
    let b = move(box([20mm, 20mm, 20mm], align: "center"), by: [5mm, 0mm, 0mm]);
    let hits = check_interferences([a, b], tolerance: 0.01mm);
    assert len(hits) == 1, "expected 1 interference";
    a
}
"#;
    let out = eval_source(src).expect("m45 check_interferences overlap detection must evaluate");
    assert!(!out.solids.is_empty());
}
