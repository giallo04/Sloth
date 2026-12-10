// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-65: ogni builtin del registro compare (per parola intera) in `docs/language-full.md`,
//! e il conteggio dichiarato nella guida coincide con quello del registro.

use std::collections::BTreeSet;

const GUIDE: &str = include_str!("../../../docs/language-full.md");

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn contains_word(text: &str, word: &str) -> bool {
    let mut from = 0;
    while let Some(pos) = text[from..].find(word) {
        let start = from + pos;
        let end = start + word.len();
        let before_ok = text[..start]
            .chars()
            .next_back()
            .is_none_or(|c| !is_word(c));
        let after_ok = text[end..].chars().next().is_none_or(|c| !is_word(c));
        if before_ok && after_ok {
            return true;
        }
        from = start + text[start..].chars().next().map_or(1, char::len_utf8);
    }
    false
}

fn registry_names() -> BTreeSet<String> {
    let json = sloth_builtins::docs::registry_json(None).expect("registry_json");
    let v: serde_json::Value = serde_json::from_str(&json).expect("json valido");
    v["builtins"]
        .as_array()
        .expect("campo builtins")
        .iter()
        .filter_map(|b| b["name"].as_str().map(str::to_string))
        .collect()
}

#[test]
fn contains_word_matches_whole_words_only() {
    assert!(contains_word("usa `box(` qui", "box"));
    assert!(contains_word("box", "box"));
    assert!(!contains_word("rounded_box e boxes", "box"));
    assert!(contains_word("rounded_box e box.", "box"));
}

#[test]
fn m65_every_registry_builtin_is_in_the_guide() {
    let names = registry_names();
    assert!(
        names.len() >= 200,
        "registro troppo piccolo: {}",
        names.len()
    );
    let missing: Vec<&String> = names.iter().filter(|n| !contains_word(GUIDE, n)).collect();
    assert!(
        missing.is_empty(),
        "builtin assenti da docs/language-full.md: {missing:?}"
    );
}

#[test]
fn m65_guide_declares_the_registry_count() {
    let n = registry_names().len();
    let needle = format!("{n} builtin");
    assert!(
        GUIDE.contains(&needle),
        "la guida non contiene «{needle}»: aggiornare il conteggio (registro = {n})"
    );
}
