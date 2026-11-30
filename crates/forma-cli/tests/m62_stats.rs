//! M-62: `forma build --stats` stampa i tempi su stderr e non tocca stdout.

use std::path::Path;
use std::process::{Command, Output};

fn run(dir: &Path, stats: bool) -> Output {
    let src = dir.join("a.forma");
    std::fs::write(&src, "forma 1.2;\npart A() {\n    box(size: 20mm)\n}\n").unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_forma"));
    cmd.arg("build").arg(&src).arg("--out").arg(dir.join("out"));
    if stats {
        cmd.arg("--stats");
    }
    cmd.output().unwrap()
}

fn tmp(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("forma_m62_{}_{}", std::process::id(), name));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn stats_flag_prints_phase_timings_to_stderr() {
    let d = tmp("on");
    let out = run(&d, true);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{err}");
    assert!(
        err.contains("stats:") && err.contains("front") && err.contains("total"),
        "{err}"
    );
    assert!(err.contains("part a") || err.contains("triangles"), "{err}");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(!stdout.contains("stats:"), "{stdout}");
}

#[test]
fn without_the_flag_nothing_is_printed() {
    let d = tmp("off");
    let out = run(&d, false);
    assert!(out.status.success());
    assert!(!String::from_utf8_lossy(&out.stderr).contains("stats:"));
}
