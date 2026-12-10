// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! G-6 per i Field: un token di ancora sconosciuto elenca i token validi.

use std::process::Command;

#[test]
fn field_unknown_anchor_lists_valid_tokens() {
    let dir = std::env::temp_dir().join(format!("sloth_g6f_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let src = dir.join("a.sloth");
    std::fs::write(
        &src,
        "sloth 1.2;\n\npart A {\n    let f = field_sphere(r: 5mm);\n    let a = anchor(f, \"nope\");\n    field_to_solid(f, quality: \"draft\")\n}\n",
    )
    .unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_sloth"))
        .args([
            "build",
            src.to_str().unwrap(),
            "--out",
            dir.join("out").to_str().unwrap(),
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    let s = format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    let _ = std::fs::remove_dir_all(&dir);
    assert!(s.contains("unknown anchor token"), "manca l'errore: {s}");
    assert!(s.contains("valid tokens"), "manca l'elenco dei token: {s}");
}
