// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

mod common;
use common::eval_source;

#[test]
fn m45_split_with_anchors_creates_cut_frame_and_reattaches() {
    let src = r#"
sloth 1.2;

part SplitReattach() {
    let b = box([20mm, 20mm, 40mm], align: "center");
    let bottom = split(b, 0mm, axis: "z", side: "below", anchors: true);
    let top = split(b, 0mm, axis: "z", side: "above", anchors: true);
    let f_bot = anchor(bottom, "cut");
    let f_top = anchor(top, "cut");
    union([bottom, attach(top, f_bot, from: "cut")])
}
"#;
    let out = eval_source(src).expect("m45 split + anchors + attach must evaluate");
    assert!(!out.solids.is_empty(), "expected exported rejoined solid");
}

#[test]
fn m45_smooth_preserve_edges_keeps_sharp_box_corners_more_than_unconstrained() {
    let src = r#"
sloth 1.2;

part SmoothPreserveEdges() {
    let b = box([20mm, 20mm, 20mm], align: "center");
    let s_free = smooth(b, iterations: 12, lambda: 0.5, method: "taubin", preserve_edges: false);
    let s_sharp = smooth(b, iterations: 12, lambda: 0.5, method: "taubin", preserve_edges: true, angle: 30deg);
    let v_orig = volume(b);
    let v_free = volume(s_free);
    let v_sharp = volume(s_sharp);
    assert abs(v_sharp - v_orig) <= abs(v_free - v_orig) + 1mm * 1mm * 1mm, "preserve_edges must retain more volume";
    s_sharp
}
"#;
    let out = eval_source(src).expect("m45 smooth preserve_edges must evaluate");
    assert!(!out.solids.is_empty(), "expected exported smoothed solid");
}
