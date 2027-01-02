// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! US-14 / US-03 (D-24): la Card resta entro 3.000 token BPE; `--expand` mostra la forma lunga.

use std::process::Command;

fn run(args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_sloth"))
        .args(args)
        .output()
        .expect("sloth");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn card_fits_the_bpe_budget() {
    let card = run(&["docs", "--card"]);
    assert!(!card.contains("screw_hole"));
    let dir = std::env::temp_dir().join(format!("sloth-card-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("card.sloth");
    std::fs::write(&file, &card).unwrap();
    let out = run(&["tokens", file.to_str().unwrap(), "--format", "json"]);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let n = v["bpe_o200k_base"].as_u64().unwrap();
    assert!(n <= 3000, "Language Card: {n} token BPE");
}

#[test]
fn expand_shows_the_long_form() {
    let dir = std::env::temp_dir().join(format!("sloth-expand-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("e.sloth");
    std::fs::write(
        &file,
        "sloth 2.0;\npart P { box(2).at(5).repeat(3, around: z) }\n",
    )
    .unwrap();
    let out = run(&["check", file.to_str().unwrap(), "--expand"]);
    assert!(
        out.contains("polar_pattern") && out.contains("move"),
        "{out}"
    );
}
