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
