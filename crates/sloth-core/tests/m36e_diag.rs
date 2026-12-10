// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-36e: `W5301` per stampante sconosciuta, `help` di `E2001` (versione).

use sloth_core::{BuildOptions, build_source};

fn diags(src: &str) -> Vec<(String, String, String)> {
    build_source("t.sloth", src, &BuildOptions::default())
        .diagnostic_report
        .diagnostics
        .iter()
        .map(|d| (d.code.clone(), d.message.clone(), d.help.clone()))
        .collect()
}

fn src(process: &str) -> String {
    format!("sloth 1.2;\n{process}\npart A() {{\n    box([10mm, 10mm, 10mm])\n}}\n")
}

#[test]
fn unknown_printer_warns() {
    let d = diags(&src(r#"process { printer: "ender-3" };"#));
    assert!(
        d.iter()
            .any(|(c, m, _)| c.contains("W5301") && m.contains("ender-3")),
        "{d:?}"
    );
}

#[test]
fn known_printers_do_not_warn() {
    for p in sloth_eval::KNOWN_PRINTERS {
        let d = diags(&src(&format!(r#"process {{ printer: "{p}" }};"#)));
        assert!(!d.iter().any(|(c, _, _)| c.contains("W5301")), "{p}: {d:?}");
    }
}

#[test]
fn incompatible_pragma_version_has_help() {
    let d = diags("sloth 2.0;\npart A() {\n    box([10mm, 10mm, 10mm])\n}\n");
    let e = d
        .iter()
        .find(|(c, m, _)| c.contains("E2001") && m.contains("incompatible"))
        .unwrap_or_else(|| panic!("{d:?}"));
    assert!(e.2.contains("1.2"), "{e:?}");
}
