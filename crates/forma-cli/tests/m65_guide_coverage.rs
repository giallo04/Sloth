//! M-65: ogni builtin del registro compare (per parola intera) in `docs/language-full.md`.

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

#[test]
fn contains_word_matches_whole_words_only() {
    assert!(contains_word("usa `box(` qui", "box"));
    assert!(contains_word("box", "box"));
    assert!(!contains_word("rounded_box e boxes", "box"));
    assert!(contains_word("rounded_box e box.", "box"));
}

#[test]
fn m65_every_registry_builtin_is_in_the_guide() {
    let json = forma_builtins::docs::registry_json(None).expect("registry_json");
    let v: serde_json::Value = serde_json::from_str(&json).expect("json valido");
    let names: BTreeSet<&str> = v["builtins"]
        .as_array()
        .expect("campo builtins")
        .iter()
        .filter_map(|b| b["name"].as_str())
        .collect();
    assert!(
        names.len() >= 200,
        "registro troppo piccolo: {}",
        names.len()
    );
    let missing: Vec<&str> = names
        .iter()
        .copied()
        .filter(|n| !contains_word(GUIDE, n))
        .collect();
    assert!(
        missing.is_empty(),
        "builtin assenti da docs/language-full.md: {missing:?}"
    );
}
