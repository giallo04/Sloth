// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Debito CLI: `--help`/`-h` per ogni sottocomando e `sloth help <cmd>`.

use std::process::Command;

fn run(args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_sloth"))
        .args(args)
        .output()
        .expect("avvio sloth");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).to_string(),
    )
}

#[test]
fn build_help_exits_zero_and_lists_flags() {
    for args in [
        &["build", "--help"][..],
        &["build", "-h"],
        &["help", "build"],
    ] {
        let (code, out) = run(args);
        assert_eq!(code, 0, "{args:?}");
        assert!(
            out.contains("--stats") && out.contains("--dry-run"),
            "{args:?}: {out}"
        );
    }
}

#[test]
fn every_subcommand_answers_help() {
    for c in [
        "build", "check", "estimate", "fmt", "tokens", "schema", "builtins", "docs",
    ] {
        let (code, out) = run(&[c, "--help"]);
        assert_eq!(code, 0, "{c}");
        assert!(out.starts_with(&format!("sloth {c}")), "{c}: {out}");
    }
}
