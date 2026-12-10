// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-30: `field_from_solid` end-to-end (compila, deterministico, `auto` = `manifold`).
//! I diagnostici DFAM (`-P0`) non riguardano la geometria e si ignorano.

use sloth_core::{BuildOptions, KernelChoice, build_source};

const SRC: &str = r#"
sloth 1.2;

part Blob() {
    field_to_solid(
        smooth_union(
            field_from_solid(box([10mm, 6mm, 4mm], align: "center")),
            move(field_sphere(r: 4mm), by: [6mm, 0mm, 0mm]),
            k: 3mm
        ),
        quality: "draft"
    )
}
"#;

fn stl(kernel: KernelChoice) -> Vec<(String, Vec<u8>)> {
    let opts = BuildOptions {
        kernel,
        ..Default::default()
    };
    let out = build_source("from_solid.sloth", SRC, &opts);
    let blocking: Vec<String> = out
        .diagnostic_report
        .diagnostics
        .iter()
        .filter(|d| format!("{:?}", d.severity) == "Error" && !d.code.contains("-P0"))
        .map(|d| format!("{}: {}", d.code, d.message))
        .collect();
    assert!(blocking.is_empty(), "errori non DFAM: {blocking:?}");
    assert!(!out.stl_files.is_empty(), "nessun STL prodotto");
    out.stl_files
        .iter()
        .map(|f| (f.file_name.clone(), f.bytes.clone()))
        .collect()
}

#[test]
fn field_from_solid_is_deterministic_across_runs() {
    assert_eq!(stl(KernelChoice::Auto), stl(KernelChoice::Auto));
}

#[cfg(feature = "manifold")]
#[test]
fn field_from_solid_auto_is_alias_of_manifold() {
    assert!(stl(KernelChoice::Auto) == stl(KernelChoice::Manifold));
}
