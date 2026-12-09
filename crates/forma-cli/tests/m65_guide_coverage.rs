//! M-65: ogni builtin del registro deve comparire (parola intera) in `docs/language-full.md`,
//! e il conteggio dichiarato nella guida deve coincidere con quello del registro.

use std::path::PathBuf;
use std::process::Command;

fn guide_path() -> PathBuf {
    let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    loop {
        let p = dir.join("docs").join("language-full.md");
        if p.exists() {
            return p;
        }
        if !dir.pop() {
            panic!("docs/language-full.md non trovato risalendo da CARGO_MANIFEST_DIR");
        }
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn contains_word(text: &str, word: &str) -> bool {
    let mut start = 0;
    while let Some(i) = text[start..].find(word) {
        let a = start + i;
        let b = a + word.len();
        let before_ok = text[..a].chars().next_back().map_or(true, |c| !is_word(c));
        let after_ok = text[b..].chars().next().map_or(true, |c| !is_word(c));
        if before_ok && after_ok {
            return true;
        }
        start = b;
    }
    false
}

fn registry_names() -> Vec<String> {
    let out = Command::new(env!("CARGO_BIN_EXE_forma"))
        .args(["builtins", "--json"])
        .output()
        .expect("impossibile eseguire `forma builtins --json`");
    assert!(out.status.success(), "`forma builtins --json` e' fallito");
    let v: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("JSON del registro non valido");
    let list = v["builtins"]
        .as_array()
        .expect("manca la chiave `builtins` (array)");
    list.iter()
        .map(|e| {
            e.as_str()
                .or_else(|| e["name"].as_str())
                .unwrap_or_else(|| panic!("voce senza nome: {e}"))
                .to_string()
        })
        .collect()
}

#[test]
fn every_registry_builtin_is_in_the_guide() {
    let guide = std::fs::read_to_string(guide_path()).expect("guida non leggibile");
    let names = registry_names();
    let missing: Vec<&String> = names.iter().filter(|n| !contains_word(&guide, n)).collect();
    assert!(
        missing.is_empty(),
        "{} builtin del registro assenti da language-full.md: {:?}",
        missing.len(),
        missing
    );
}

#[test]
fn guide_declares_the_registry_count() {
    let guide = std::fs::read_to_string(guide_path()).expect("guida non leggibile");
    let n = registry_names().len();
    let needle = format!("{n} builtin");
    assert!(
        guide.contains(&needle),
        "la guida non contiene «{needle}»: aggiornare il conteggio (registro = {n})"
    );
}