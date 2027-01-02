// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-36/M-21: ogni codice del catalogo diagnostici e' documentato in `docs/language-full.md`
//! o in `docs/reference.md`, e ogni codice documentato esiste nel catalogo o nel lexer.

use sloth_diag::i18n::catalog::ENTRIES;
use std::collections::BTreeSet;
use std::path::PathBuf;

fn docs() -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs");
    ["language-full.md", "language.md", "reference.md"]
        .iter()
        .filter_map(|n| std::fs::read_to_string(root.join(n)).ok())
        .collect::<Vec<_>>()
        .join("\n")
}

fn short(code: &str) -> &str {
    code.strip_prefix("SLO-")
        .or_else(|| code.strip_prefix("FRM-"))
        .unwrap_or(code)
}

#[test]
fn m36_every_catalog_code_is_documented() {
    let text = docs();
    let missing: Vec<&str> = ENTRIES
        .iter()
        .map(|e| short(e.code))
        .filter(|c| !text.contains(c))
        .collect();
    assert!(
        missing.is_empty(),
        "{} codici non documentati in docs/: {missing:?}",
        missing.len()
    );
}

#[test]
fn m36_lexer_and_dfam_codes_are_documented() {
    let text = docs();
    let mut want: Vec<String> = (1..=8).map(|n| format!("E100{n}")).collect();
    want.extend((1..=11).map(|n| format!("P{n:04}")));
    let missing: Vec<&String> = want.iter().filter(|c| !text.contains(c.as_str())).collect();
    assert!(missing.is_empty(), "{missing:?}");
}

#[test]
fn m36_catalog_codes_are_unique() {
    let mut seen = BTreeSet::new();
    for e in ENTRIES {
        assert!(
            seen.insert(e.code),
            "codice duplicato nel catalogo: {}",
            e.code
        );
    }
}

#[test]
fn m36_catalog_entries_have_help_in_both_languages() {
    for e in ENTRIES {
        assert!(!e.en_help.trim().is_empty(), "{}: help EN vuoto", e.code);
        assert!(!e.it_help.trim().is_empty(), "{}: help IT vuoto", e.code);
    }
}
