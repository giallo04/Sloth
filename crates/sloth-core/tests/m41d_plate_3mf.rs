// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-41d: un `plate` esportato in 3MF produce un solo file con un `<object>` e un `<item>`
//! per ogni copia, con posizioni dal packer.

use sloth_core::{BuildOptions, BuildOutput, build_source};

const SRC: &str = r#"sloth 1.2;
part Cube() { paint(box([10mm, 10mm, 10mm]), color: rgb(255, 0, 0)) }
part Pillar() { paint(cylinder(h: 20mm, d: 6mm), color: rgb(0, 0, 255)) }
plate Print {
    place Cube(), copies: 2;
    place Pillar();
}
"#;

fn opts() -> BuildOptions {
    let mut o = BuildOptions {
        export_3mf: true,
        ..Default::default()
    };
    o.dfam.set_lenient(true);
    o
}

fn model_text(o: &BuildOutput) -> String {
    let f = o
        .extra_files
        .iter()
        .find(|f| f.file_name == "Print.3mf")
        .expect("Print.3mf mancante");
    // l'archivio e' "stored": l'XML compare in chiaro
    String::from_utf8_lossy(&f.bytes).to_string()
}

#[test]
fn m41d_plate_exports_one_3mf_with_one_object_per_copy() {
    let o = build_source("plate.sloth", SRC, &opts());
    assert!(o.exit_code == 0, "{:?}", o.diagnostic_report.diagnostics);
    let xml = model_text(&o);
    assert_eq!(xml.matches("<object ").count(), 3, "2 cubi + 1 pilastro");
    assert_eq!(xml.matches("<item ").count(), 3);
    assert!(
        xml.contains("transform="),
        "le posizioni del piatto sono nel 3MF"
    );
}

#[test]
fn m41d_plate_3mf_keeps_the_colors() {
    let o = build_source("plate.sloth", SRC, &opts());
    let xml = model_text(&o);
    assert!(xml.contains("#FF0000FF"));
    assert!(xml.contains("#0000FFFF"));
}

#[test]
fn m41d_plate_3mf_is_deterministic() {
    let a = build_source("plate.sloth", SRC, &opts());
    let b = build_source("plate.sloth", SRC, &opts());
    assert_eq!(model_text(&a), model_text(&b));
}

#[test]
fn m41d_plate_without_3mf_flag_has_no_extra_file() {
    let mut o = opts();
    o.export_3mf = false;
    let out = build_source("plate.sloth", SRC, &o);
    assert!(out.extra_files.iter().all(|f| f.file_name != "Print.3mf"));
    assert_eq!(out.stl_files.len(), 1);
}
