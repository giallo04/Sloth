//! M-30/M-33: `lattice`, `displace`, `grow`, `shrink`, `hollow(method: "offset")` end-to-end.
//! I diagnostici DFAM (`-P0`) non riguardano la geometria e si ignorano.

use forma_core::{BuildOptions, build_source};

fn src(body: &str) -> String {
    format!("forma 1.2;\n\npart T() {{\n    {body}\n}}\n")
}

fn errors(source: &str) -> Vec<String> {
    let out = build_source("t.forma", source, &BuildOptions::default());
    out.diagnostic_report
        .diagnostics
        .iter()
        .filter(|d| format!("{:?}", d.severity) == "Error" && !d.code.contains("-P0"))
        .map(|d| format!("{}: {}", d.code, d.message))
        .collect()
}

fn stl(body: &str) -> Vec<(String, Vec<u8>)> {
    let source = src(body);
    let out = build_source("t.forma", &source, &BuildOptions::default());
    let e = errors(&source);
    assert!(e.is_empty(), "errori non DFAM: {e:?}");
    assert!(!out.stl_files.is_empty(), "nessun STL prodotto");
    out.stl_files
        .iter()
        .map(|f| (f.file_name.clone(), f.bytes.clone()))
        .collect()
}

#[test]
fn grow_and_shrink_differ_from_the_source_and_each_other() {
    let g = stl(r#"grow(sphere(d: 10mm), by: 1mm, quality: "draft")"#);
    let s = stl(r#"shrink(sphere(d: 10mm), by: 1mm, quality: "draft")"#);
    assert_ne!(g, s);
    assert_eq!(
        g,
        stl(r#"grow(sphere(d: 10mm), by: 1mm, quality: "draft")"#)
    );
}

#[test]
fn displace_is_reproducible_and_depends_on_seed() {
    let a = r#"displace(sphere(d: 10mm), amp: 0.5mm, scale: 3mm, seed: 1, quality: "draft")"#;
    let b = r#"displace(sphere(d: 10mm), amp: 0.5mm, scale: 3mm, seed: 2, quality: "draft")"#;
    assert_eq!(stl(a), stl(a));
    assert_ne!(stl(a), stl(b));
}

#[test]
fn displace_requires_a_seed() {
    let e = errors(&src(
        r#"displace(sphere(d: 10mm), amp: 0.5mm, scale: 3mm, quality: "draft")"#,
    ));
    assert!(!e.is_empty(), "atteso un errore per seed mancante");
}

#[test]
fn lattice_is_reproducible_and_depends_on_period() {
    let a = r#"lattice(box(12mm), period: 6mm, thickness: 1.2mm, quality: "normal")"#;
    let b = r#"lattice(box(12mm), period: 4mm, thickness: 1.2mm, quality: "normal")"#;
    assert_eq!(stl(a), stl(a));
    assert_ne!(stl(a), stl(b));
}

#[test]
fn hollow_offset_builds_and_differs_from_bbox() {
    let off =
        stl(r#"hollow(box([10mm, 10mm, 10mm]), wall: 2mm, method: "offset", quality: "draft")"#);
    let bbox = stl(r#"hollow(box([10mm, 10mm, 10mm]), wall: 2mm)"#);
    assert_ne!(off, bbox);
}

#[test]
fn hollow_offset_rejects_open() {
    let e = errors(&src(
        r#"hollow(box([10mm, 10mm, 10mm]), wall: 2mm, open: "top", method: "offset")"#,
    ));
    assert!(e.iter().any(|m| m.contains("E5314")), "{e:?}");
}

#[test]
fn hollow_rejects_unknown_method() {
    let e = errors(&src(
        r#"hollow(box([10mm, 10mm, 10mm]), wall: 2mm, method: "shell")"#,
    ));
    assert!(!e.is_empty());
}

#[test]
fn fillet_rounds_corners_and_is_reproducible() {
    let src_box = r#"box([10mm, 10mm, 10mm])"#;
    let convex = r#"fillet(box([10mm, 10mm, 10mm]), r: 1mm, kind: "convex", quality: "draft")"#;
    let concave = r#"fillet(box([10mm, 10mm, 10mm]), r: 1mm, kind: "concave", quality: "draft")"#;
    let both = r#"fillet(box([10mm, 10mm, 10mm]), r: 1mm, kind: "both", quality: "draft")"#;
    let c = stl(convex);
    assert_ne!(c, stl(src_box));
    assert_ne!(c, stl(concave));
    assert_ne!(c, stl(both));
    assert_eq!(c, stl(convex));
}

#[test]
fn fillet_rejects_bad_kind_and_radius() {
    let bad_kind = errors(&src(
        r#"fillet(box([10mm, 10mm, 10mm]), r: 1mm, kind: "round", quality: "draft")"#,
    ));
    assert!(bad_kind.iter().any(|e| e.contains("E4013")), "{bad_kind:?}");
    let bad_r = errors(&src(
        r#"fillet(box([10mm, 10mm, 10mm]), r: 0mm, quality: "draft")"#,
    ));
    assert!(bad_r.iter().any(|e| e.contains("E5332")), "{bad_r:?}");
}
