//! M-35: `examples/vase_handle.forma` end-to-end (revolve + pipe + blend).
//!
//! Rapidi (circa 4 s in release): entrano nel gate.
//! I diagnostici DFAM (`-P0`) non riguardano la geometria e si ignorano.

use forma_core::{BuildOptions, build_source};

const EXAMPLE: &str = include_str!("../../../examples/vase_handle.forma");

fn build() -> Vec<(String, Vec<u8>)> {
    let out = build_source(
        "examples/vase_handle.forma",
        EXAMPLE,
        &BuildOptions::default(),
    );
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
fn vase_handle_builds_without_geometry_errors() {
    // Un mesh non chiuso o capovolto darebbe E9900/E9901 (bloccanti).
    let stl = build();
    assert!(stl.iter().all(|(_, b)| b.len() > 84));
}

#[test]
fn vase_handle_is_deterministic() {
    assert_eq!(build(), build());
}
