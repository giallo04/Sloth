// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! G-9: `numero / solido` da E4001 con un help che indica `scale`.

use std::process::Command;

#[test]
fn number_divided_by_solid_has_scale_hint() {
    let dir = std::env::temp_dir().join(format!("sloth_g9_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let src = dir.join("a.sloth");
    std::fs::write(
        &src,
        "sloth 1.2;\n\npart A {\n    2 / box([10mm, 10mm, 5mm])\n}\n",
    )
    .unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_sloth"))
        .args(["check", src.to_str().unwrap(), "--format", "json"])
        .output()
        .unwrap();
    let s = format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    let _ = std::fs::remove_dir_all(&dir);
    assert!(s.contains("E4001"), "manca E4001: {s}");
    assert!(s.contains("scale(s, by"), "help senza scale: {s}");
}
