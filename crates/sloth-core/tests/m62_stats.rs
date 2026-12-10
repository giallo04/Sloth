// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-62: tempi per fase (`BuildOutput.stats`).

use sloth_core::{BuildOptions, build_source};

const SRC: &str = "sloth 1.2;\npart A() {\n    box(size: 20mm)\n}\n";

#[test]
fn m62_stats_are_filled_and_consistent() {
    let out = build_source("a.sloth", SRC, &BuildOptions::default());
    assert_eq!(out.exit_code, 0, "{:?}", out.diagnostic_report.diagnostics);
    let s = out.stats;
    assert!(s.total_ms > 0.0);
    assert!(s.front_ms >= 0.0 && s.globals_ms >= 0.0 && s.parts_ms >= 0.0);
    assert!(
        s.front_ms + s.globals_ms + s.parts_ms <= s.total_ms + 1e-3,
        "{s:?}"
    );
}

#[test]
fn m62_stats_do_not_change_the_outputs() {
    let a = build_source("a.sloth", SRC, &BuildOptions::default());
    let b = build_source("a.sloth", SRC, &BuildOptions::default());
    assert_eq!(a.stl_files[0].bytes, b.stl_files[0].bytes);
    assert_eq!(
        a.project_report.to_json_pretty().unwrap(),
        b.project_report.to_json_pretty().unwrap()
    );
}

#[test]
fn m62_failed_build_still_has_stats() {
    let out = build_source(
        "a.sloth",
        "sloth 1.2;\npart A() {\n    nope()\n}\n",
        &BuildOptions::default(),
    );
    assert_eq!(out.exit_code, 1);
    assert!(out.stats.total_ms >= 0.0);
}
