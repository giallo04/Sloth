//! M-38: flag `--dfam` e `--lenient` del CLI (parsing e accettazione).

use std::path::{Path, PathBuf};
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_forma");

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("forma_m38_{}_{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn write_src(dir: &Path) -> PathBuf {
    let p = dir.join("t.forma");
    std::fs::write(
        &p,
        "forma 1.2;\n\npart T() {\n    box([10mm, 10mm, 10mm], align: \"bottom\")\n}\n",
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
