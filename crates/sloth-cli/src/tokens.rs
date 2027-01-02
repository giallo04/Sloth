// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! `sloth tokens`: costo in token lessicali di sorgenti `.sloth`.
//!
//! La regola e' quella di `scripts/measure_baseline.py` (M0): si tolgono i commenti `//`,
//! poi ogni identificatore, numero, stringa o carattere di punteggiatura vale un token
//! (`1.5mm` = 2 token: `1.5`, `mm`). Il conteggio per elemento di primo livello permette di
//! vedere dove si concentra il costo di un file.

use std::path::{Path, PathBuf};

/// Una voce di primo livello (`fn`, `part`, `let`, `param`, ...) con il suo costo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub name: String,
    pub tokens: usize,
    /// Testo senza commenti `//`, per il conteggio BPE.
    pub text: String,
}

fn strip_line_comments(src: &str) -> String {
    src.lines()
        .map(|l| l.find("//").map_or(l, |i| &l[..i]))
        .collect::<Vec<_>>()
        .join("\n")
}

fn is_ident_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_'
}

fn is_ident(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Conta i token di un testo gia' privato dei commenti.
fn count_clean(s: &str) -> usize {
    let cs: Vec<char> = s.chars().collect();
    let mut i = 0;
    let mut n = 0;
    while i < cs.len() {
        let c = cs[i];
        if c.is_whitespace() {
            i += 1;
        } else if is_ident_start(c) {
            while i < cs.len() && is_ident(cs[i]) {
                i += 1;
            }
            n += 1;
        } else if c.is_ascii_digit() {
            while i < cs.len() && cs[i].is_ascii_digit() {
                i += 1;
            }
            if i < cs.len() && cs[i] == '.' {
                i += 1;
                while i < cs.len() && cs[i].is_ascii_digit() {
                    i += 1;
                }
            }
            n += 1;
        } else if c == '"' {
            // stringa chiusa: un token; altrimenti il `"` e' punteggiatura
            match cs[i + 1..].iter().position(|&x| x == '"') {
                Some(p) => i += p + 2,
                None => i += 1,
            }
            n += 1;
        } else {
            i += 1;
            n += 1;
        }
    }
    n
}

/// Token lessicali di un sorgente, commenti esclusi.
pub fn count_tokens(src: &str) -> usize {
    count_clean(&strip_line_comments(src))
}

fn item_name(text: &str) -> String {
    let mut words = text
        .split(|c: char| !is_ident(c) && c != '.')
        .filter(|w| !w.is_empty());
    let first = words.next().unwrap_or("?");
    match first {
        "fn" | "part" | "let" | "param" | "const" | "module" | "use" | "struct" | "enum" => {
            match words.next() {
                Some(w) => format!("{first} {w}"),
                None => first.to_string(),
            }
        }
        other => other.to_string(),
    }
}

/// Divide il sorgente negli elementi di primo livello e ne conta i token.
/// Un elemento finisce con `}` (piu' un eventuale `;`) o con `;` a profondita' zero.
pub fn items(src: &str) -> Vec<Item> {
    let clean = strip_line_comments(src);
    let cs: Vec<char> = clean.chars().collect();
    let mut out = Vec::new();
    let (mut start, mut i, mut depth) = (0usize, 0usize, 0i32);
    let flush = |from: usize, to: usize, out: &mut Vec<Item>| {
        let text: String = cs[from..to].iter().collect();
        if text.trim().is_empty() {
            return;
        }
        out.push(Item {
            name: item_name(&text),
            tokens: count_clean(&text),
            text,
        });
    };
    while i < cs.len() {
        match cs[i] {
            '"' => {
                if let Some(p) = cs[i + 1..].iter().position(|&x| x == '"') {
                    i += p + 1;
                }
            }
            '{' | '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            '}' => {
                depth -= 1;
                if depth <= 0 {
                    depth = 0;
                    let mut j = i + 1;
                    while j < cs.len() && cs[j].is_whitespace() {
                        j += 1;
                    }
                    if j < cs.len() && cs[j] == ';' {
                        i = j;
                    }
                    flush(start, i + 1, &mut out);
                    start = i + 1;
                }
            }
            ';' if depth == 0 => {
                flush(start, i + 1, &mut out);
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    flush(start, cs.len(), &mut out);
    out
}

/// Tabelle `rows { ... }`: riga di inizio (da 1) e testo.
pub fn tables(src: &str) -> Vec<(usize, String)> {
    let clean = strip_line_comments(src);
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(p) = clean[from..].find("rows") {
        let start = from + p;
        from = start + 4;
        let standalone = !clean[..start].chars().next_back().is_some_and(is_ident);
        if !standalone || !clean[from..].trim_start().starts_with('{') {
            continue;
        }
        if let Some(end) = clean[from..].find('}') {
            let line = clean[..start].matches('\n').count() + 1;
            out.push((line, clean[start..from + end + 1].to_string()));
            from += end + 1;
        }
    }
    out
}

/// Raccoglie i `.sloth` di un percorso (file singolo o cartella, ricorsivo, ordinato).
pub fn collect_files(path: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    if path.is_dir() {
        let mut entries: Vec<PathBuf> = std::fs::read_dir(path)?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .collect();
        entries.sort();
        for e in entries {
            if e.is_dir() || e.extension().is_some_and(|x| x == "sloth") {
                collect_files(&e, out)?;
            }
        }
    } else {
        out.push(path.to_path_buf());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_like_the_baseline_script() {
        // box ( size : 1.5 mm ) ;  -> 8 token
        assert_eq!(count_tokens("box(size: 1.5mm);"), 8);
        assert_eq!(count_tokens("[0mm,-33mm,41mm]"), 11);
        assert_eq!(count_tokens("let s = \"a b\"; // commento ignorato"), 5);
        assert_eq!(count_tokens("// solo commento"), 0);
    }

    #[test]
    fn finds_rows_tables() {
        let t = tables("let a = 1;\nlet t = rows { 1 2; 3 4 };\nlet rows_n = 2;\n");
        assert_eq!(t, vec![(2, "rows { 1 2; 3 4 }".to_string())]);
    }

    #[test]
    fn splits_top_level_items() {
        let src =
            "sloth 1.2;\nfn a() -> Solid {\n  box(1mm)\n}\nlet t = [1, 2, 3];\npart P() { a() }\n";
        let it = items(src);
        let names: Vec<&str> = it.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["sloth", "fn a", "let t", "part P"]);
        let total: usize = it.iter().map(|i| i.tokens).sum();
        assert_eq!(total, count_tokens(src));
    }

    #[test]
    fn closing_brace_semicolon_stays_in_the_item() {
        let it = items("let x = { 1 };\nlet y = 2;\n");
        assert_eq!(it.len(), 2);
        assert_eq!(it[0].name, "let x");
    }
}
