// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M0 US-03: `sloth serve` avvia `sloth-serve` come processo separato.
//!
//! Il binario `sloth` viene agganciato (hard link, altrimenti copia) in una
//! cartella temporanea privata: cosi' la ricerca "accanto al binario" non trova
//! mai un vero `sloth-serve` compilato nel workspace.

use std::path::{Path, PathBuf};
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_sloth");

fn sandbox(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sloth_m0_us03_{}_{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn isolated_sloth(dir: &Path) -> PathBuf {
    let name = if cfg!(windows) { "sloth.exe" } else { "sloth" };
    let dst = dir.join(name);
    if std::fs::hard_link(BIN, &dst).is_err() {
        std::fs::copy(BIN, &dst).expect("copia del binario sloth");
    }
    dst
}

#[test]
fn m0_us03_ac02_missing_binary_exits_127_with_msg01() {
    let dir = sandbox("missing");
    let empty_path = dir.join("vuota");
    std::fs::create_dir_all(&empty_path).unwrap();
    let sloth = isolated_sloth(&dir);

    let out = Command::new(&sloth)
        .args(["serve", "file.sloth"])
        .env("PATH", &empty_path)
        .output()
        .expect("avvio sloth");

    assert_eq!(out.status.code(), Some(127));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("sloth-serve non trovato (cercato in"), "{err}");
    assert!(
        err.contains("cargo build --release -p sloth-serve"),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn m0_us03_ac01_forwards_arguments_and_exit_code() {
    use std::os::unix::fs::PermissionsExt;

    let dir = sandbox("forward");
    let sloth = isolated_sloth(&dir);
    let log = dir.join("args.txt");
    let fake = dir.join("sloth-serve");
    std::fs::write(
        &fake,
        format!(
            "#!/bin/sh\nfor a in \"$@\"; do printf '%s\\n' \"$a\" >> '{}'; done\nexit 7\n",
            log.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();

    let out = Command::new(&sloth)
        .args(["serve", "file.sloth", "--port", "4242"])
        .env("PATH", dir.join("vuota"))
        .output()
        .expect("avvio sloth");

    assert_eq!(out.status.code(), Some(7), "il codice di uscita si propaga");
    let seen = std::fs::read_to_string(&log).expect("il finto sloth-serve e' partito");
    assert_eq!(
        seen.lines().collect::<Vec<_>>(),
        ["file.sloth", "--port", "4242"],
        "gli argomenti dopo `serve` passano invariati"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn m0_us03_br04_sloth_cli_does_not_depend_on_the_studio() {
    let manifest =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"))
            .expect("Cargo.toml di sloth-cli");
    let deps: Vec<&str> = manifest
        .split("[dependencies]")
        .nth(1)
        .expect("sezione [dependencies]")
        .split("\n[")
        .next()
        .unwrap()
        .lines()
        .filter_map(|l| l.split('=').next())
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .collect();
    for d in &deps {
        assert!(
            !matches!(*d, "sloth-serve" | "tokio" | "axum" | "hyper"),
            "BR-04: `sloth serve` non deve aggiungere dipendenze, trovata `{d}`"
        );
    }
}
