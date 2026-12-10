// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-35: `examples/bone_bracket.sloth` end-to-end (campi + lattice + taglio).
//!
//! Test LENTI (griglia 0.8 mm, ~130k triangoli): `#[ignore]`. Eseguirli in release:
//! `cargo test --release -p sloth-core --test m35_bone_bracket -- --ignored`
//! I diagnostici DFAM (`FRM-P*`) sono declassati a warning: qui conta la geometria.

use sloth_core::dfam::DfamConfig;
use sloth_core::{BuildOptions, KernelChoice, build_source};

const EXAMPLE: &str = include_str!("../../../examples/bone_bracket.sloth");

struct Built {
    stl: Vec<(String, Vec<u8>)>,
    ir_hashes: Vec<String>,
    codes: Vec<String>,
}

fn lenient_dfam() -> DfamConfig {
    let mut c = DfamConfig::new();
    for n in 1..=10 {
        c.set(&format!("P{n:04}"), "warning").unwrap();
    }
    c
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

fn build(kernel: KernelChoice) -> Built {
    let opts = BuildOptions {
        kernel,
        dfam: lenient_dfam(),
        ..Default::default()
    };
    let out = build_source("examples/bone_bracket.sloth", EXAMPLE, &opts);
    let codes: Vec<String> = out
        .diagnostic_report
        .diagnostics
        .iter()
        .map(|d| d.code.to_string())
        .collect();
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
        codes,
    }
}

#[test]
#[ignore = "lento: eseguire in release con --ignored"]
fn bone_bracket_is_closed_outward_and_valid() {
    let b = build(KernelChoice::Auto);
    for bad in ["E9900", "E9901", "W9900"] {
        assert!(
            !b.codes.iter().any(|c| c.contains(bad)),
            "mesh non valida: {bad} in {:?}",
            b.codes
        );
    }
    for (name, bytes) in &b.stl {
        assert!(bytes.len() > 84, "{name}: STL troppo corto");
        let n = u32::from_le_bytes(bytes[80..84].try_into().unwrap());
        assert!(n > 10_000, "{name}: solo {n} triangoli");
    }
}

#[test]
#[ignore = "lento: eseguire in release con --ignored"]
fn bone_bracket_is_deterministic_across_runs() {
    let a = build(KernelChoice::Auto);
    let b = build(KernelChoice::Auto);
    assert_eq!(a.ir_hashes, b.ir_hashes, "hash IR diversi fra due run");
    assert_eq!(a.stl, b.stl, "STL diversi fra due run");
}

#[test]
#[ignore = "lento: eseguire in release con --ignored"]
fn bone_bracket_is_a_single_connected_body() {
    let b = build(KernelChoice::Auto);
    assert!(
        !b.codes.iter().any(|c| c.contains("P0009")),
        "corpi disconnessi: {:?}",
        b.codes
    );
    assert!(
        !b.codes.iter().any(|c| c.contains("P0008")),
        "regioni che galleggiano: {:?}",
        b.codes
    );
}
