// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-35 (parziale): determinismo end-to-end del layer Field.
//!
//! I diagnostici DFAM (`FRM-P*`) riguardano la stampabilita' e non la geometria: qui si
//! ignorano. Qualsiasi altro errore fa fallire il test.

use sloth_core::{BuildOptions, KernelChoice, build_source};

const EXAMPLE: &str = include_str!("../../../examples/blob_field.sloth");

/// Solo campo, senza booleane: mesh confrontabili fra kernel diversi (decisione 5).
const PURE_FIELD: &str = r#"
sloth 1.2;

part Blob() {
    field_to_solid(
        smooth_union(
            field_sphere(r: 6mm),
            move(field_sphere(r: 6mm), by: [8mm, 0mm, 0mm]),
            k: 4mm
        ),
        quality: "draft"
    )
}
"#;

struct Built {
    stl: Vec<(String, Vec<u8>)>,
    ir_hashes: Vec<String>,
}

fn collect_hashes(v: &serde_json::Value, out: &mut Vec<String>) {
    match v {
        serde_json::Value::Object(m) => {
            for (k, x) in m {
                if k == "ir_hash" {
                    if let Some(s) = x.as_str() {
                        out.push(s.to_string());
                    }
                } else {
                    collect_hashes(x, out);
                }
            }
        }
        serde_json::Value::Array(a) => a.iter().for_each(|x| collect_hashes(x, out)),
        _ => {}
    }
}

fn build(name: &str, src: &str, kernel: KernelChoice) -> Built {
    let opts = BuildOptions {
        kernel,
        ..Default::default()
    };
    let out = build_source(name, src, &opts);
    let blocking: Vec<String> = out
        .diagnostic_report
        .diagnostics
        .iter()
        .filter(|d| format!("{:?}", d.severity) == "Error" && !d.code.contains("-P0"))
        .map(|d| format!("{}: {}", d.code, d.message))
        .collect();
    assert!(blocking.is_empty(), "errori non DFAM: {blocking:?}");
    assert!(!out.stl_files.is_empty(), "nessun STL prodotto");
    let report = serde_json::to_value(&out.project_report).expect("report serializzabile");
    let mut ir_hashes = Vec::new();
    collect_hashes(&report, &mut ir_hashes);
    assert!(!ir_hashes.is_empty(), "nessun ir_hash nel report");
    Built {
        stl: out
            .stl_files
            .iter()
            .map(|f| (f.file_name.clone(), f.bytes.clone()))
            .collect(),
        ir_hashes,
    }
}

#[test]
fn blob_field_example_is_deterministic_across_runs() {
    let a = build("examples/blob_field.sloth", EXAMPLE, KernelChoice::Auto);
    let b = build("examples/blob_field.sloth", EXAMPLE, KernelChoice::Auto);
    assert_eq!(a.ir_hashes, b.ir_hashes);
    assert_eq!(a.stl, b.stl);
}

#[test]
fn pure_field_is_deterministic_across_runs() {
    let a = build("blob.sloth", PURE_FIELD, KernelChoice::Auto);
    let b = build("blob.sloth", PURE_FIELD, KernelChoice::Auto);
    assert_eq!(a.ir_hashes, b.ir_hashes);
    assert_eq!(a.stl, b.stl);
}

#[cfg(feature = "manifold")]
#[test]
fn pure_field_auto_is_alias_of_manifold() {
    let f = build("blob.sloth", PURE_FIELD, KernelChoice::Auto);
    let m = build("blob.sloth", PURE_FIELD, KernelChoice::Manifold);
    assert_eq!(f.ir_hashes, m.ir_hashes, "l'IR non dipende dal kernel");
    for ((nf, bf), (nm, bm)) in f.stl.iter().zip(m.stl.iter()) {
        assert_eq!(nf, nm);
        assert!(
            bf == bm,
            "STL diverso fra auto e manifold per {nf}: {} vs {} byte",
            bf.len(),
            bm.len()
        );
    }
}
