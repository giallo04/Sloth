// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-37: ogni ricetta `docs/cookbook/*.sloth` compila senza errori e rispetta il file
//! gemello `.expect` (una direttiva `chiave: valore` per riga):
//!   mode: stl|3mf        modalita' di export (default 3mf)
//!   stl: N               numero di STL
//!   3mf: N               numero di file extra (3MF)
//!   3mf-has: TESTO       TESTO compare in almeno un file extra
//!   warning: CODICE      il diagnostico c'e'
//!   no-warning: CODICE   il diagnostico non c'e'

use sloth_core::{BuildOptions, build_source};
use std::path::PathBuf;

fn cookbook_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/cookbook")
}

fn has(bytes: &[u8], needle: &str) -> bool {
    bytes.windows(needle.len()).any(|w| w == needle.as_bytes())
}

#[test]
fn cookbook_recipes_compile_and_match_expectations() {
    let dir = cookbook_dir();
    let mut recipes: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "sloth"))
        .collect();
    recipes.sort();
    assert!(!recipes.is_empty(), "nessuna ricetta in docs/cookbook");

    let mut problems: Vec<String> = Vec::new();
    for path in &recipes {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let src = std::fs::read_to_string(path).unwrap();
        let expect_path = path.with_extension("expect");
        let Ok(expect) = std::fs::read_to_string(&expect_path) else {
            problems.push(format!("{name}: manca il file .expect"));
            continue;
        };
        let directives: Vec<(String, String)> = expect
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .filter_map(|l| l.split_once(':'))
            .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
            .collect();

        let stl_only = directives.iter().any(|(k, v)| k == "mode" && v == "stl");
        let opts = BuildOptions {
            export_3mf: !stl_only,
            ..Default::default()
        };
        let out = build_source(&name, &src, &opts);
        let codes: Vec<String> = out
            .diagnostic_report
            .diagnostics
            .iter()
            .map(|d| d.code.to_string())
            .collect();
        if codes.iter().any(|c| c.starts_with("FRM-E")) {
            problems.push(format!("{name}: errori {codes:?}"));
            continue;
        }
        for (k, v) in &directives {
            match k.as_str() {
                "mode" => {}
                "stl" => {
                    let n: usize = v.parse().unwrap();
                    if out.stl_files.len() != n {
                        problems.push(format!("{name}: stl {} != {n}", out.stl_files.len()));
                    }
                }
                "3mf" => {
                    let n: usize = v.parse().unwrap();
                    if out.extra_files.len() != n {
                        problems.push(format!("{name}: 3mf {} != {n}", out.extra_files.len()));
                    }
                }
                "3mf-has" => {
                    if !out.extra_files.iter().any(|f| has(&f.bytes, v)) {
                        problems.push(format!("{name}: il 3MF non contiene {v}"));
                    }
                }
                "warning" => {
                    if !codes.iter().any(|c| c == v) {
                        problems.push(format!("{name}: manca {v} (trovati {codes:?})"));
                    }
                }
                "no-warning" => {
                    if codes.iter().any(|c| c == v) {
                        problems.push(format!("{name}: {v} non atteso"));
                    }
                }
                other => problems.push(format!("{name}: direttiva sconosciuta `{other}`")),
            }
        }
        let again = build_source(&name, &src, &opts);
        let same_stl = out
            .stl_files
            .iter()
            .zip(&again.stl_files)
            .all(|(a, b)| a.bytes == b.bytes);
        let same_extra = out
            .extra_files
            .iter()
            .zip(&again.extra_files)
            .all(|(a, b)| a.bytes == b.bytes);
        if !(same_stl && same_extra) {
            problems.push(format!("{name}: build non deterministica"));
        }
    }
    assert!(problems.is_empty(), "\n{}\n", problems.join("\n"));
}
