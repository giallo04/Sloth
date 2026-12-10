// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! `revolve`, `sweep` e `loft` accettano profili con parti che si toccano in un punto:
//! i pezzi sono ingranditi di 0,005 mm e uniti, senza mesh aperte.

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

fn volume(s: &str) -> f64 {
    let key = "\"volume_mm3\":";
    let i = s.find(key).unwrap_or_else(|| panic!("volume assente: {s}"));
    let rest = s[i + key.len()..].trim_start();
    let end = rest
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == 'e' || c == 'E'))
        .unwrap();
    rest[..end].parse().unwrap()
}

fn assert_clean(s: &str) {
    for bad in ["E5314", "E6105", "E9900", "W9900"] {
        assert!(!s.contains(bad), "{bad} in: {s}");
    }
}

const TOUCH: &str = "let a = rect([4mm, 4mm]);\n    let b = move(rect([4mm, 4mm]), by: [4mm, 4mm]);\n    let p = a + b;\n    ";

#[test]
fn revolve_of_touching_parts_is_closed() {
    let s = build(
        "let a = move(rect([4mm, 4mm]), by: [10mm, 0mm]);\n    let b = move(rect([4mm, 4mm]), by: [14mm, 4mm]);\n    revolve(a + b)",
        "rev_touch",
    );
    assert_clean(&s);
    let v = volume(&s);
    assert!((2400.0..2440.0).contains(&v), "volume {v}");
}

#[test]
fn sweep_of_touching_parts_is_closed() {
    let s = build(
        &format!("{TOUCH}sweep(p, path([[0mm, 0mm, 0mm], [0mm, 0mm, 20mm]]))"),
        "swp_touch",
    );
    assert_clean(&s);
    let v = volume(&s);
    assert!((638.0..650.0).contains(&v), "volume {v}");
}

#[test]
fn loft_of_touching_parts_is_closed() {
    let s = build(&format!("{TOUCH}loft([p, p], h: 10mm)"), "lof_touch");
    assert_clean(&s);
    let v = volume(&s);
    assert!((318.0..326.0).contains(&v), "volume {v}");
}
