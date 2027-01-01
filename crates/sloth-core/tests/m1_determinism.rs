// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Regressione: la canonicalizzazione apriva mesh chiuse, in modo diverso a ogni esecuzione
//! (alberi 4242, 5205, 6858 e 7614 del fuzzer M1).

use sloth_core::{BuildOptions, build_source};

#[test]
fn fuzz_tree_4242_stays_closed_on_every_run() {
    assert_closed(
        r#"sloth 2.0;
part Fuzz() {
    ((intersection([(sphere(r: 4.4mm) + cylinder(r: 9.4mm, h: 5.8mm)), (box([4.7mm, 18.6mm, 14.1mm]) - cylinder(r: 9.3mm, h: 15.4mm))]) - ((box([6.2mm, 10.1mm, 10.9mm]) + cylinder(r: 5.6mm, h: 7.9mm)) - (cylinder(r: 8.8mm, h: 8.7mm) - box([10mm, 13.1mm, 6.7mm]))))).move([1.7mm, 1.7mm, 3.5mm])
}
"#,
    );
}

#[test]
fn fuzz_tree_5205_stays_closed_on_every_run() {
    assert_closed(
        r#"sloth 2.0;
part Fuzz() {
    ((box([12mm, 9.4mm, 13.6mm]) - cylinder(r: 6mm, h: 14.7mm)) - (sphere(r: 3.2mm)).move([7.4mm, 4.3mm, -7.9mm]))
}
"#,
    );
}

#[test]
fn fuzz_tree_6858_stays_closed_on_every_run() {
    assert_closed(
        r#"sloth 2.0;
part Fuzz() {
    (field_to_solid(smooth_union(field_sphere(r: 6.9mm), field_sphere(r: 4.9mm).move(by: [5.5mm, 0mm, 0mm]), k: 1mm), quality: "draft") + ((bend(cylinder(r: 8.6mm, h: 19.4mm), angle: 50.2deg, over: 20.1mm, quality: "draft") - (box([8mm, 7.5mm, 5.5mm]) - cylinder(r: 4mm, h: 18.9mm)))).move([-7.2mm, 7.8mm, -0.3mm]))
}
"#,
    );
}

#[test]
fn fuzz_tree_7614_stays_closed_on_every_run() {
    assert_closed(
        r#"sloth 2.0;
part Fuzz() {
    (intersection([box([19.3mm, 4.3mm, 16.3mm]), box([4.6mm, 8mm, 7.1mm])]) - cylinder(r: 2.3mm, h: 6.2mm))
}
"#,
    );
}

fn assert_closed(source: &str) {
    let build = || build_source("fuzz.sloth", source, &BuildOptions::default());
    let first = build();
    for _ in 0..10 {
        let out = build();
        assert!(
            !out.diagnostic_report
                .diagnostics
                .iter()
                .any(|d| d.code.starts_with("SLO-E99")),
            "{:?}",
            out.diagnostic_report.diagnostics
        );
        assert_eq!(out.stl_files.len(), 1);
        assert_eq!(out.stl_files[0].bytes, first.stl_files[0].bytes);
    }
}
