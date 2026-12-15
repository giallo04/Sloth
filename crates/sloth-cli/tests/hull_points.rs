// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! `hull` accetta anche una lista di punti `Vec3<Length>` e produce un solido convesso chiuso.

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
fn hull_of_cube_points_has_cube_volume() {
    // otto vertici + un punto interno e uno sulla faccia: il volume resta 10x10x10
    let s = build(
        "hull([[0mm,0mm,0mm],[10mm,0mm,0mm],[0mm,10mm,0mm],[10mm,10mm,0mm],\
         [0mm,0mm,10mm],[10mm,0mm,10mm],[0mm,10mm,10mm],[10mm,10mm,10mm],\
         [5mm,5mm,5mm],[5mm,5mm,10mm]])",
        "hullpts_cube",
    );
    assert!(!s.contains("E4010") && !s.contains("E5310"), "{s}");
    assert!(s.contains("\"volume_mm3\": 1000"), "volume inatteso: {s}");
}

#[test]
fn hull_of_stacked_rings_is_a_closed_solid() {
    // tre anelli a quote diverse (tronco rigonfio), come le sezioni di una testa
    let mut pts = Vec::new();
    for (z, r) in [(0.0_f64, 8.0_f64), (6.0, 10.0), (12.0, 6.0)] {
        for k in 0..16 {
            let a = k as f64 * std::f64::consts::TAU / 16.0;
            pts.push(format!("[{:.3}mm,{:.3}mm,{z}mm]", r * a.cos(), r * a.sin()));
        }
    }
    let s = build(&format!("hull([{}])", pts.join(",")), "hullpts_rings");
    assert!(!s.contains("E5310") && !s.contains("E9900"), "{s}");
    assert!(s.contains("\"volume_mm3\""), "{s}");
}

#[test]
fn hull_of_coplanar_points_is_rejected() {
    let s = build(
        "hull([[0mm,0mm,0mm],[10mm,0mm,0mm],[0mm,10mm,0mm],[10mm,10mm,0mm]])",
        "hullpts_flat",
    );
    assert!(s.contains("E5310"), "{s}");
}

#[test]
fn hull_of_bare_number_points_suggests_units() {
    let s = build("hull([[0,0,0],[10,0,0],[0,10,0],[0,0,10]])", "hullpts_bare");
    assert!(s.contains("mm"), "{s}");
}
