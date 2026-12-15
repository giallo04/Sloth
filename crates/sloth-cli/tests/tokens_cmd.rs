// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M0: `sloth tokens` conta i token lessicali con la regola di `scripts/measure_baseline.py`.

use std::path::PathBuf;
use std::process::Command;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sloth_tokens_{}_{}", std::process::id(), name));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn run(args: &[&str]) -> (i32, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_sloth"))
        .args(args)
        .output()
        .expect("avvio sloth");
    (
        o.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&o.stdout).to_string(),
        String::from_utf8_lossy(&o.stderr).to_string(),
    )
}

const SRC: &str =
    "sloth 1.2;\n// commento\nfn a() -> Solid {\n    box(size: 1.5mm)\n}\npart P() {\n    a()\n}\n";

#[test]
fn counts_file_and_items() {
    let d = tmp("items");
    let f = d.join("a.sloth");
    std::fs::write(&f, SRC).unwrap();
    let (code, out, _) = run(&["tokens", f.to_str().unwrap(), "--items"]);
    assert_eq!(code, 0);
    assert!(out.contains("fn a") && out.contains("part P"), "{out}");
}

#[test]
fn json_output_has_total_and_directory_recursion() {
    let d = tmp("json");
    std::fs::create_dir_all(d.join("sub")).unwrap();
    std::fs::write(d.join("a.sloth"), SRC).unwrap();
    std::fs::write(d.join("sub").join("b.sloth"), SRC).unwrap();
    std::fs::write(d.join("note.txt"), "ignorato").unwrap();
    let (code, out, _) = run(&["tokens", d.to_str().unwrap(), "--format", "json"]);
    assert_eq!(code, 0);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["files"].as_array().unwrap().len(), 2);
    let each = v["files"][0]["tokens"].as_u64().unwrap();
    assert_eq!(v["total"].as_u64().unwrap(), each * 2);
}

#[test]
fn missing_input_and_bad_flag_are_usage_errors() {
    assert_eq!(run(&["tokens"]).0, 2);
    assert_eq!(run(&["tokens", "--nope"]).0, 2);
    assert_eq!(run(&["tokens", "/nonexistent/x.sloth"]).0, 4);
}
