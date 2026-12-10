// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-38: flag `--dfam` e `--lenient` del CLI (parsing e accettazione).

use std::path::{Path, PathBuf};
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_sloth");

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sloth_m38_{}_{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn write_src(dir: &Path) -> PathBuf {
    let p = dir.join("t.sloth");
    std::fs::write(
        &p,
        "sloth 1.2;\n\npart T() {\n    box([10mm, 10mm, 10mm], align: \"bottom\")\n}\n",
    )
    .unwrap();
    p
}

fn has_stl(dir: &Path) -> bool {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return false;
    };
    rd.flatten().any(|e| {
        let p = e.path();
        if p.is_dir() {
            has_stl(&p)
        } else {
            p.extension().is_some_and(|x| x == "stl")
        }
    })
}

fn run(dir: &Path, extra: &[&str]) -> i32 {
    let src = write_src(dir);
    let out = dir.join("out");
    let status = Command::new(BIN)
        .current_dir(dir)
        .arg("build")
        .arg(&src)
        .arg("--out")
        .arg(&out)
        .args(extra)
        .output()
        .expect("avvio del binario")
        .status;
    status.code().unwrap_or(-1)
}

#[test]
fn dfam_flag_rejects_invalid_severity() {
    let d = tmp("sev");
    assert_eq!(run(&d, &["--dfam", "P0002=bogus"]), 3);
}

#[test]
fn dfam_flag_rejects_unknown_code() {
    let d = tmp("code");
    assert_eq!(run(&d, &["--dfam", "P0099=off"]), 3);
}

#[test]
fn dfam_flag_requires_code_equals_value() {
    let d = tmp("fmt");
    assert_eq!(run(&d, &["--dfam", "P0002"]), 2);
}

#[test]
fn dfam_flag_requires_an_argument() {
    let d = tmp("missing");
    let src = write_src(&d);
    let code = Command::new(BIN)
        .current_dir(&d)
        .arg("build")
        .arg(&src)
        .arg("--dfam")
        .output()
        .expect("avvio del binario")
        .status
        .code();
    assert_eq!(code, Some(2));
}

#[test]
fn dfam_flag_accepts_valid_override_and_builds() {
    let d = tmp("ok");
    assert_eq!(run(&d, &["--dfam", "P0002=off"]), 0);
    assert!(has_stl(&d.join("out")), "nessun STL scritto");
}

#[test]
fn lenient_builds_and_writes_stl() {
    let d = tmp("lenient");
    assert_eq!(run(&d, &["--lenient"]), 0);
    assert!(has_stl(&d.join("out")), "nessun STL scritto");
}

const FLOATING_SRC: &str = "sloth 1.2;\n\npart T() {\n    union([\n        box([10mm, 10mm, 10mm], align: \"bottom\"),\n        move(box([10mm, 10mm, 10mm], align: \"bottom\"), by: [0mm, 0mm, 20mm])\n    ])\n}\n";

fn run_floating(dir: &Path, extra: &[&str]) -> i32 {
    let src = dir.join("f.sloth");
    std::fs::write(&src, FLOATING_SRC).unwrap();
    Command::new(BIN)
        .current_dir(dir)
        .arg("build")
        .arg(&src)
        .arg("--out")
        .arg(dir.join("out"))
        .args(extra)
        .output()
        .expect("avvio del binario")
        .status
        .code()
        .unwrap_or(-1)
}

#[test]
fn floating_body_fails_without_lenient() {
    let d = tmp("float_strict");
    assert_eq!(run_floating(&d, &[]), 1);
    assert!(!has_stl(&d.join("out")), "STL scritto nonostante l'errore");
}

#[test]
fn floating_body_builds_with_lenient() {
    let d = tmp("float_lenient");
    assert_eq!(run_floating(&d, &["--lenient"]), 0);
    assert!(has_stl(&d.join("out")), "nessun STL scritto");
}

#[test]
fn explicit_dfam_override_beats_lenient() {
    let d = tmp("float_override");
    assert_eq!(run_floating(&d, &["--lenient", "--dfam", "P0008=error"]), 1);
    assert!(!has_stl(&d.join("out")));
}

#[test]
fn allow_open_mesh_flag_is_accepted() {
    let d = tmp("open_mesh");
    assert_eq!(run(&d, &["--allow-open-mesh"]), 0);
    assert!(has_stl(&d.join("out")), "nessun STL scritto");
}
