// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-16b: `--export png` produce l'anteprima PNG, deterministica e valida.

use sloth_core::{BuildOptions, build_source};

fn build(png: bool, body: &str) -> sloth_core::BuildOutput {
    let src = format!("sloth 1.2;\npart P() {{\n{body}\n}}\n");
    let mut opts = BuildOptions::default();
    opts.dfam.set_lenient(true);
    opts.export_png = png;
    build_source("m16b.sloth", &src, &opts)
}

#[test]
fn m16b_png_is_produced_and_deterministic() {
    let a = build(true, "box([10mm, 6mm, 4mm])");
    assert!(a.exit_code == 0);
    let f = a
        .extra_files
        .iter()
        .find(|f| f.file_name == "P.png")
        .expect("P.png mancante");
    assert_eq!(&f.bytes[1..4], b"PNG");
    let b = build(true, "box([10mm, 6mm, 4mm])");
    let g = b
        .extra_files
        .iter()
        .find(|f| f.file_name == "P.png")
        .unwrap();
    assert_eq!(f.bytes, g.bytes);
}

#[test]
fn m16b_no_png_by_default() {
    let a = build(false, "box(5mm)");
    assert!(a.extra_files.iter().all(|f| !f.file_name.ends_with(".png")));
}

#[test]
fn m16b_painted_solid_changes_the_image() {
    let plain = build(true, "box(8mm)");
    let red = build(true, "paint(box(8mm), hex(\"#FF0000\"))");
    let p = |o: &sloth_core::BuildOutput| {
        o.extra_files
            .iter()
            .find(|f| f.file_name == "P.png")
            .unwrap()
            .bytes
            .clone()
    };
    assert_ne!(p(&plain), p(&red));
}
