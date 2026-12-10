// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-48c: famiglie TPMS di `lattice` (`kind`).

use sloth_core::{BuildOptions, BuildOutput, build_source};

fn build(body: &str) -> BuildOutput {
    let src = format!("sloth 1.2;\npart P() {{\n{body}\n}}\n");
    build_source("m48c.sloth", &src, &BuildOptions::default())
}

fn diags(o: &BuildOutput) -> Vec<String> {
    o.diagnostic_report
        .diagnostics
        .iter()
        .map(|d| format!("{}: {}", d.code, d.message))
        .collect()
}

#[test]
fn m48c_all_kinds_build_without_errors() {
    for kind in ["gyroid", "schwarz-p", "diamond"] {
        let o = build(&format!(
            r#"
            let l = lattice(box(10mm), period: 5mm, thickness: 1mm, kind: "{kind}", quality: "draft");
            assert volume(l) > 0mm3, "lattice has material";
            l"#
        ));
        let errs: Vec<String> = diags(&o)
            .into_iter()
            .filter(|s| s.starts_with("FRM-E"))
            .collect();
        assert!(errs.is_empty(), "{kind}: {errs:?}");
    }
}

#[test]
fn m48c_unknown_kind_is_e4013() {
    let o = build(r#"lattice(box(10mm), period: 5mm, thickness: 1mm, kind: "cubic")"#);
    assert!(
        diags(&o).iter().any(|s| s.contains("E4013")),
        "{:?}",
        diags(&o)
    );
}
