//! M-53: `examples/character_chibi.forma` come criterio di accettazione (colore da campo, 3MF).

use forma_core::{BuildOptions, build_source};

const EXAMPLE: &str = include_str!("../../../examples/character_chibi.forma");

const COLORS: [&str; 6] = [
    "#FFD6B4FF", // pelle
    "#3C2878FF", // capelli
    "#14141EFF", // occhi
    "#E63C3CFF", // maglia
    "#283C8CFF", // pantaloncini
    "#F0F0F0FF", // scarpe
];

fn has(bytes: &[u8], needle: &str) -> bool {
    bytes.windows(needle.len()).any(|w| w == needle.as_bytes())
}

fn opts() -> BuildOptions {
    BuildOptions {
        export_3mf: true,
        ..Default::default()
    }
}

#[test]
fn m53_chibi_builds_without_errors_and_exports_colors() {
    let out = build_source("examples/character_chibi.forma", EXAMPLE, &opts());
    let codes: Vec<String> = out
        .diagnostic_report
        .diagnostics
        .iter()
        .map(|d| d.code.to_string())
        .collect();
    assert!(!codes.iter().any(|c| c.starts_with("FRM-E")), "{codes:?}");
    assert_eq!(out.stl_files.len(), 1);
    assert_eq!(out.extra_files.len(), 1);
    let f = &out.extra_files[0];
    let found: Vec<&str> = COLORS
        .iter()
        .copied()
        .filter(|c| has(&f.bytes, c))
        .collect();
    eprintln!("colori nel 3MF: {}/6 {found:?}", found.len());
    assert!(found.len() >= 4, "colori trovati: {found:?}");
    assert!(!codes.iter().any(|c| c == "FRM-W5344"));
}

#[test]
fn m53_chibi_is_deterministic() {
    let a = build_source("c.forma", EXAMPLE, &opts());
    let b = build_source("c.forma", EXAMPLE, &opts());
    assert_eq!(a.stl_files[0].bytes, b.stl_files[0].bytes);
    assert_eq!(a.extra_files[0].bytes, b.extra_files[0].bytes);
}

const V2: &str = include_str!("../../../examples/character_chibi_v2.forma");
const V3: &str = include_str!("../../../examples/character_chibi_v3.forma");

fn error_codes(out: &forma_core::BuildOutput) -> Vec<String> {
    out.diagnostic_report
        .diagnostics
        .iter()
        .map(|d| d.code.to_string())
        .filter(|c| c.contains("-E"))
        .collect()
}

fn assert_builds_closed(name: &str, src: &str) {
    let out = build_source(name, src, &opts());
    let errs = error_codes(&out);
    assert!(errs.is_empty(), "{name}: {errs:?}");
    assert!(!out.stl_files.is_empty(), "{name}: nessuno STL");
    for bad in ["E9900", "E9901"] {
        assert!(
            !out.diagnostic_report
                .diagnostics
                .iter()
                .any(|d| d.code.contains(bad)),
            "{name}: mesh non chiusa ({bad})"
        );
    }
}

#[test]
fn m53_chibi_v2_checks_and_builds_closed() {
    let chk = forma_core::check_source("examples/character_chibi_v2.forma", V2, false, false);
    assert_eq!(chk.exit_code, 0);
    assert_builds_closed("examples/character_chibi_v2.forma", V2);
}

#[test]
fn m53_chibi_v3_checks_and_builds_closed() {
    let chk = forma_core::check_source("examples/character_chibi_v3.forma", V3, false, false);
    assert_eq!(chk.exit_code, 0);
    assert_builds_closed("examples/character_chibi_v3.forma", V3);
}

#[test]
fn m53_chibi_v2_v3_are_deterministic() {
    for (n, s) in [("v2.forma", V2), ("v3.forma", V3)] {
        let a = build_source(n, s, &opts());
        let b = build_source(n, s, &opts());
        assert_eq!(a.stl_files.len(), b.stl_files.len());
        for (x, y) in a.stl_files.iter().zip(&b.stl_files) {
            assert!(x.bytes == y.bytes, "{n}: STL non deterministico");
        }
    }
}
