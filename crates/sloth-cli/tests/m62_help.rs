// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Debito CLI: `--help`/`-h` per ogni sottocomando e `sloth help <cmd>`.

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

#[path = "../src/cli_spec.rs"]
mod cli_spec;
use cli_spec::COMMANDS;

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

fn run_stderr(args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_sloth"))
        .args(args)
        .output()
        .expect("avvio sloth");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stderr).to_string(),
    )
}

fn root_file(rel: &str) -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join(rel);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

/// Flag letterali del parsing: stringhe `"-x"` / `"--xxx"` di `src/main.rs`, fuori dai test.
fn parsing_flags() -> BTreeSet<String> {
    let src = root_file("src/main.rs");
    let code = src.split("#[cfg(test)]").next().unwrap();
    let mut flags = BTreeSet::new();
    let b = code.as_bytes();
    let mut i = 0;
    while i + 1 < b.len() {
        if b[i] == b'"' && b[i + 1] == b'-' {
            let mut j = i + 1;
            while j < b.len() && (b[j] == b'-' || b[j].is_ascii_alphanumeric()) {
                j += 1;
            }
            if j < b.len() && b[j] == b'"' && j - i - 1 > 1 {
                flags.insert(code[i + 1..j].to_string());
            }
            i = j;
        } else {
            i += 1;
        }
    }
    flags
}

fn declared_flags() -> BTreeSet<String> {
    let mut set = BTreeSet::new();
    for c in COMMANDS {
        for o in c.options {
            for t in o.flags.split(|ch: char| ch == ',' || ch.is_whitespace()) {
                if t.starts_with('-') && t.len() > 1 {
                    set.insert(t.to_string());
                }
            }
        }
    }
    set
}

#[test]
fn m62_help_is_generated_from_commands() {
    for c in COMMANDS {
        let (code, out) = run(&[c.name, "--help"]);
        assert_eq!(code, 0, "{}", c.name);
        assert_eq!(Some(out), cli_spec::render_help(c.name), "{}", c.name);
    }
}

#[test]
fn m62_top_level_help_lists_every_command() {
    let (code, err) = run_stderr(&["--help"]);
    assert_eq!(code, 0);
    assert!(err.contains(&cli_spec::usage_lines()), "{err}");
    for c in COMMANDS {
        assert!(
            err.contains(c.synopsis),
            "manca `{}` in `sloth --help`",
            c.name
        );
    }
}

#[test]
fn m62_docs_cli_md_mentions_every_command_and_flag() {
    let docs = root_file("../../docs/cli.md");
    for c in COMMANDS {
        assert!(
            docs.contains(&format!("`sloth {}", c.name)),
            "docs/cli.md non cita il comando `{}`",
            c.name
        );
        for f in c.long_flags() {
            assert!(docs.contains(f), "docs/cli.md non cita {f} (`{}`)", c.name);
        }
    }
}

/// US-04 AC-02: un'opzione nel parsing ma non nella definizione fa fallire il test.
#[test]
fn m62_every_parsed_flag_is_declared() {
    let declared = declared_flags();
    let global = ["--help", "-h", "--version", "-V", "--diag-compat"];
    let missing: Vec<_> = parsing_flags()
        .into_iter()
        .filter(|f| !declared.contains(f) && !global.contains(&f.as_str()))
        .collect();
    assert!(
        missing.is_empty(),
        "opzioni nel parsing ma non in cli_spec::COMMANDS: {missing:?}"
    );
}

#[test]
fn m62_every_declared_flag_is_parsed() {
    let parsed = parsing_flags();
    let stale: Vec<_> = declared_flags()
        .into_iter()
        .filter(|f| !parsed.contains(f))
        .collect();
    assert!(
        stale.is_empty(),
        "opzioni in cli_spec::COMMANDS ma assenti dal parsing: {stale:?}"
    );
}
