// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! D-14: emissione `SLO-`, `legacy_code` e `--diag-compat 1`.

use std::process::Command;

fn run(extra: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_sloth"))
        .args(["check", "does-not-exist.sloth", "--format", "json"])
        .args(extra)
        .output()
        .expect("sloth");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn default_is_slo_with_legacy_code() {
    let s = run(&[]);
    assert!(s.contains(r#""code": "SLO-E7002""#), "{s}");
    assert!(s.contains(r#""legacy_code": "FRM-E7002""#), "{s}");
}

#[test]
fn compat_restores_frm() {
    let s = run(&["--diag-compat", "1"]);
    assert!(s.contains(r#""code": "FRM-E7002""#), "{s}");
}
