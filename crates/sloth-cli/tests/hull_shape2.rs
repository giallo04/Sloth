// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! `hull` accetta `Shape2`; verifica anche `extrude` su profili 2D le cui componenti si toccano in un punto.

use std::process::Command;

fn build(body: &str, tag: &str) -> String {
    let dir = std::env::temp_dir().join(format!("sloth_{tag}_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let src = dir.join("a.sloth");
    std::fs::write(&src, format!("sloth 1.2;\n\npart A {{\n    {body}\n}}\n")).unwrap();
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
    s
}

#[test]
fn hull_of_two_rects_has_expected_volume() {
    // due quadrati 10x10 a distanza 20: inviluppo 30x10, spessore 2 -> 600 mm3
    let s = build(
        "extrude(hull([rect([10mm, 10mm]), move(rect([10mm, 10mm]), by: [20mm, 0mm])]), h: 2mm)",
        "hull2",
    );
    assert!(!s.contains("E4010"), "{s}");
    assert!(s.contains("\"volume_mm3\": 600"), "volume inatteso: {s}");
}

#[test]
fn union_of_touching_differences_is_valid() {
    // Le due differenze si toccano lungo uno spigolo verticale: `extrude` le separa con
    // `split_components` evitando `E6105`/`E9900`. Lungo lo spigolo condiviso Manifold puo'
    // emettere al piu' `FRM-W9900` (<= 32 boundary edges, safe for slicing), con piccola
    // oscillazione del volume (229..232 mm3) tra piattaforme.
    let s = build(
        "let a = rect([10mm, 10mm]);\n    let b = move(circle(d: 8mm), by: [6mm, 0mm]);\n    extrude((a - b) + (b - a), h: 2mm)",
        "xor2d",
    );
    assert!(!s.contains("E6105"), "{s}");
    assert!(!s.contains("E9900"), "{s}");
    let v: serde_json::Value = serde_json::from_str(&s).unwrap_or_else(|e| panic!("{e}: {s}"));
    let vol = v["parts"][0]["volume_mm3"]
        .as_f64()
        .unwrap_or_else(|| panic!("volume_mm3 mancante: {s}"));
    assert!(
        (225.0..=235.0).contains(&vol),
        "volume inatteso ({vol} mm3): {s}"
    );
}
