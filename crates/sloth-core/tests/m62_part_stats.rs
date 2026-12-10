// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-62: `BuildOutput::part_stats` ha una voce per target, con tempo e triangoli.

use sloth_core::{BuildOptions, build_source};

#[test]
fn m62_part_stats_has_one_entry_per_part() {
    let src = "sloth 1.2;\npart A() { box(size: 10mm) }\npart B() { sphere(r: 4mm) }\n";
    let mut opts = BuildOptions::default();
    opts.dfam.set_lenient(true);
    let o = build_source("s.sloth", src, &opts);
    assert!(o.exit_code == 0, "{:?}", o.diagnostic_report.diagnostics);
    assert_eq!(o.part_stats.len(), 2);
    for ps in &o.part_stats {
        assert!(ps.ms >= 0.0 && ps.ms.is_finite());
        assert!(ps.triangles > 0, "{}", ps.name);
    }
    let names: Vec<&str> = o.part_stats.iter().map(|p| p.name.as_str()).collect();
    assert!(
        names.contains(&"A.stl") && names.contains(&"B.stl"),
        "{names:?}"
    );
}

#[test]
fn m62_part_stats_follows_only_filter() {
    let src = "sloth 1.2;\npart A() { box(size: 10mm) }\npart B() { sphere(r: 4mm) }\n";
    let mut opts = BuildOptions::default();
    opts.dfam.set_lenient(true);
    opts.only = Some(["B".to_string()].into_iter().collect());
    let o = build_source("s.sloth", src, &opts);
    assert_eq!(o.part_stats.len(), 1);
}

#[test]
fn m62_part_stats_is_empty_for_dry_runs() {
    let src = "sloth 1.2;\npart A() { box(size: 10mm) }\n";
    let opts = BuildOptions {
        dry_run: true,
        ..Default::default()
    };
    let o = build_source("s.sloth", src, &opts);
    assert!(o.part_stats.is_empty());
}
