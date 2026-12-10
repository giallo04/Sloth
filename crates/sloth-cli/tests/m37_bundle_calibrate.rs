// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-37 / M-17: `sloth docs --bundle` e `sloth calibrate`.

use std::process::Command;

fn sloth(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_sloth"))
        .args(args)
        .output()
        .expect("avvio sloth")
}

#[test]
fn bundle_min_non_vuoto_e_piu_corto_del_full() {
    let min = sloth(&["docs", "--bundle", "min"]);
    let full = sloth(&["docs", "--bundle", "full"]);
    assert!(min.status.success() && full.status.success());
    assert!(!min.stdout.is_empty());
    assert!(full.stdout.len() > min.stdout.len());
    // Budget (~4 byte/token): min entro ~12k token, full entro ~120k token.
    assert!(min.stdout.len() < 48_000, "bundle min troppo grande");
    assert!(full.stdout.len() < 480_000, "bundle full troppo grande");
}

#[test]
fn bundle_sconosciuto_fallisce() {
    let o = sloth(&["docs", "--bundle", "huge"]);
    assert_eq!(o.status.code(), Some(2));
}

#[test]
fn bundle_deterministico() {
    let a = sloth(&["docs", "--bundle", "full"]);
    let b = sloth(&["docs", "--bundle", "full"]);
    assert_eq!(a.stdout, b.stdout);
}

#[test]
fn calibrate_scrive_file_che_passa_check() {
    let dir = std::env::temp_dir().join(format!("sloth_calib_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("calibrate.sloth");
    let o = sloth(&["calibrate", "--out", out.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let src = std::fs::read_to_string(&out).unwrap();
    for part in ["CalibHoles", "CalibPegs", "CalibBridges", "CalibOverhangs"] {
        assert!(src.contains(part), "manca {part}");
    }
    let c = sloth(&["check", out.to_str().unwrap()]);
    assert!(
        c.status.success(),
        "stderr: {}\nstdout: {}",
        String::from_utf8_lossy(&c.stderr),
        String::from_utf8_lossy(&c.stdout)
    );
    let _ = std::fs::remove_dir_all(&dir);
}
