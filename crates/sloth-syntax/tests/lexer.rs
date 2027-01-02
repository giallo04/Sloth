// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

use sloth_diag::{Diagnostic, SourceFile, apply_machine_fixes};
use sloth_syntax::{Kw, TokenKind as T, lex, normalize_source};

fn kinds(src: &str) -> Vec<T> {
    let f = SourceFile::new("t.sloth", src);
    let out = lex(&f);
    assert!(
        out.diagnostics.is_empty(),
        "unexpected diagnostics: {:?}",
        out.diagnostics
    );
    let mut k: Vec<T> = out.tokens.into_iter().map(|t| t.kind).collect();
    assert_eq!(k.pop(), Some(T::Eof));
    k
}

fn diags(src: &str) -> Vec<Diagnostic> {
    lex(&SourceFile::new("t.sloth", src)).diagnostics
}

fn codes(src: &str) -> Vec<String> {
    diags(src).into_iter().map(|d| d.code).collect()
}

fn q(value: f64, unit: &'static str) -> T {
    T::Quantity { value, unit }
}

#[test]
fn version_token_is_not_num() {
    assert_eq!(
        kinds("sloth 1.10;"),
        vec![
            T::Keyword(Kw::Sloth),
            T::Version {
                major: 1,
                minor: 10
            },
            T::Semi
        ]
    );
    assert_eq!(kinds("sloth 1.1;")[1], T::Version { major: 1, minor: 1 });
    // fuori da `sloth` è un normale Num
    assert_eq!(kinds("x = 1.10;")[2], T::Num(1.10));
}

#[test]
fn keywords_reserved_and_contextual() {
    let k = kinds("param step copies target while sloth_x");
    assert_eq!(k[0], T::Keyword(Kw::Param));
    assert_eq!(k[1], T::Ident("step".into()));
    assert_eq!(k[2], T::Ident("copies".into()));
    assert_eq!(k[3], T::Ident("target".into()));
    assert_eq!(k[4], T::Reserved("while".into()));
    assert_eq!(k[5], T::Ident("sloth_x".into()));
    assert_eq!(sloth_syntax::token::KEYWORDS.len(), 27);
    // M-61e: `match` e' una keyword (non piu' riservata) e `=>` e' un token
    assert_eq!(kinds("match")[0], T::Keyword(Kw::Match));
    assert_eq!(kinds("=>")[0], T::FatArrow);
}

#[test]
fn numbers_and_quantities() {
    assert_eq!(kinds("12"), vec![T::Int(12)]);
    assert_eq!(kinds("1_000"), vec![T::Int(1000)]);
    assert_eq!(kinds("12.5"), vec![T::Num(12.5)]);
    assert_eq!(kinds("1e3"), vec![T::Num(1000.0)]);
    assert_eq!(kinds("1.5E-2"), vec![T::Num(0.015)]);
    assert_eq!(kinds("12.5mm"), vec![q(12.5, "mm")]);
    assert_eq!(kinds("45deg"), vec![q(45.0, "deg")]);
    assert_eq!(kinds("10mm2"), vec![q(10.0, "mm2")]);
    assert_eq!(kinds("2e3mm"), vec![q(2000.0, "mm")]);
    assert_eq!(kinds("0"), vec![T::Int(0)]);
    // con spazio: due token
    assert_eq!(kinds("12 mm"), vec![T::Int(12), T::Ident("mm".into())]);
}

#[test]
fn exponent_only_if_digit_follows() {
    // `2em`: la `e` non apre un esponente → unità `em` sconosciuta
    assert_eq!(codes("2em"), vec!["SLO-E1004"]);
    assert_eq!(codes("5e"), vec!["SLO-E1004"]);
    assert_eq!(kinds("2e+1"), vec![T::Num(20.0)]);
}

#[test]
fn range_operators_are_not_numbers() {
    assert_eq!(kinds("0..5"), vec![T::Int(0), T::DotDot, T::Int(5)]);
    assert_eq!(kinds("0..=5"), vec![T::Int(0), T::DotDotEq, T::Int(5)]);
    assert_eq!(
        kinds("20mm..=100mm"),
        vec![q(20.0, "mm"), T::DotDotEq, q(100.0, "mm")]
    );
}

#[test]
fn operators() {
    let k = kinds("+ - * / % && || ! == != < <= > >= = : :: . .. ..= , ; ( ) [ ] { } ->");
    use T::*;
    assert_eq!(
        k,
        vec![
            Plus, Minus, Star, Slash, Percent, AndAnd, OrOr, Bang, EqEq, NotEq, Lt, Le, Gt, Ge,
            Assign, Colon, ColonColon, Dot, DotDot, DotDotEq, Comma, Semi, LParen, RParen,
            LBracket, RBracket, LBrace, RBrace, Arrow
        ]
    );
}

#[test]
fn strings_and_escapes() {
    assert_eq!(kinds(r#""a\n\t\\\"b""#), vec![T::Str("a\n\t\\\"b".into())]);
    assert_eq!(kinds(r#""\u{e8}""#), vec![T::Str("è".into())]);
    assert_eq!(kinds("\"città\""), vec![T::Str("città".into())]);
}

#[test]
fn comments() {
    assert_eq!(
        kinds("a // x\nb"),
        vec![T::Ident("a".into()), T::Ident("b".into())]
    );
    assert_eq!(
        kinds("a /* x\ny */ b"),
        vec![T::Ident("a".into()), T::Ident("b".into())]
    );
    assert_eq!(kinds("/**/ a"), vec![T::Ident("a".into())]);
    assert_eq!(
        kinds("/// doc here\nparam"),
        vec![T::DocComment("doc here".into()), T::Keyword(Kw::Param)]
    );
    // i block comment non annidano: il primo `*/` chiude
    assert_eq!(kinds("/* a /* b */ c"), vec![T::Ident("c".into())]);
}

#[test]
fn spans_are_byte_offsets() {
    let f = SourceFile::new("t.sloth", "let è = 1");
    let out = lex(&f);
    assert_eq!(out.diagnostics.len(), 1);
    assert_eq!(out.diagnostics[0].span.start.offset, 4);
    assert_eq!(out.diagnostics[0].span.end.offset, 6);
    assert_eq!(out.diagnostics[0].span.start.col, 5);
    // il lexer prosegue dopo l'errore
    assert_eq!(out.tokens.last().unwrap().kind, T::Eof);
    assert!(out.tokens.iter().any(|t| t.kind == T::Int(1)));
}

#[test]
fn e1001_nul() {
    assert_eq!(codes("a\0b"), vec!["SLO-E1001"]);
    assert_eq!(codes("\"a\0b\""), vec!["SLO-E1001"]);
}

#[test]
fn e1002_invalid_char() {
    assert_eq!(codes("a @ b"), vec!["SLO-E1002"]);
    assert_eq!(codes("a \u{1} b"), vec!["SLO-E1002"]);
    assert_eq!(codes("l'è"), vec!["SLO-E1002", "SLO-E1002"]);
}

#[test]
fn e1003_unterminated_string_has_machine_fix() {
    let src = "let s = \"abc;\nlet t = 1;";
    let d = diags(src);
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].code, "SLO-E1003");
    let fixed = apply_machine_fixes("t.sloth", src, &d);
    assert_eq!(fixed, "let s = \"abc;\"\nlet t = 1;");
    assert!(diags(&fixed).is_empty());
    // fine file senza newline
    assert_eq!(codes("\"abc"), vec!["SLO-E1003"]);
}

#[test]
fn e1004_unknown_unit_fix() {
    let src = "10mn + 2in";
    let d = diags(src);
    assert_eq!(d.len(), 2);
    assert_eq!(d[0].help, "did you mean `mm`?");
    assert_eq!(d[1].help, "did you mean `inch`?");
    let fixed = apply_machine_fixes("t.sloth", src, &d);
    assert_eq!(fixed, "10mm + 2inch");
    assert!(diags(&fixed).is_empty());
    // nessun suggerimento → nessun fix
    let d = diags("5qqqqqq");
    assert_eq!(d[0].code, "SLO-E1004");
    assert!(d[0].fixes.is_empty());
}

#[test]
fn e1005_bad_escapes() {
    assert_eq!(codes(r#""\q""#), vec!["SLO-E1005"]);
    assert_eq!(codes(r#""\u12""#), vec!["SLO-E1005"]);
    assert_eq!(codes(r#""\u{}""#), vec!["SLO-E1005"]);
    assert_eq!(codes(r#""\u{110000}""#), vec!["SLO-E1005"]);
    assert_eq!(codes(r#""\u{D800}""#), vec!["SLO-E1005"]);
}

#[test]
fn e1006_malformed_numbers_fix() {
    let src = "let a = .5; let b = 5.;";
    let d = diags(src);
    assert_eq!(
        d.iter().map(|x| x.code.as_str()).collect::<Vec<_>>(),
        vec!["SLO-E1006", "SLO-E1006"]
    );
    let fixed = apply_machine_fixes("t.sloth", src, &d);
    assert_eq!(fixed, "let a = 0.5; let b = 5.0;");
    assert!(diags(&fixed).is_empty());
    // intero oltre 53 bit
    assert_eq!(codes("9007199254740993"), vec!["SLO-E1006"]);
    assert!(diags("9007199254740992").is_empty());
    // esponente che sfora f64
    assert_eq!(codes("1e999"), vec!["SLO-E1006"]);
}

#[test]
fn e1007_nonexistent_operators() {
    for (src, needle) in [
        // `&` e' il token Amp (selettori O2): fuori da `edges:`/`faces:` lo rifiuta `sloth-lower`.
        ("a ^ b", "pow"),
        ("a++", "immutable"),
        ("a += 1", "immutable"),
        // `|` e' il token Pipe (lambda, M-61c): l'uso binario lo rifiuta il parser (m61c_lambda).
    ] {
        let d = diags(src);
        assert_eq!(d[0].code, "SLO-E1007", "{src}");
        assert!(d[0].help.contains(needle), "{src}: {}", d[0].help);
    }
    // `&&` e `||` restano validi
    assert!(diags("a && b || c").is_empty());
}

#[test]
fn e1008_unterminated_block_comment() {
    let src = "a /* never";
    let d = diags(src);
    assert_eq!(d[0].code, "SLO-E1008");
    assert_eq!(apply_machine_fixes("t.sloth", src, &d), "a /* never*/");
}

#[test]
fn normalize_bom_and_crlf() {
    assert_eq!(normalize_source("\u{feff}a\r\nb\r\n"), "a\nb\n");
}

/// Fixture `tests/diag/<code>/bad.sloth`: il codice atteso compare, `expected.json` coincide
/// (si rigenera con `UPDATE_EXPECT=1`) e, dove esistono fix machine, applicarli rimuove il codice.
#[test]
fn diag_fixtures() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/diag");
    let mut n = 0;
    let mut dirs: Vec<_> = std::fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    dirs.sort();
    for dir in dirs {
        let code = dir.file_name().unwrap().to_str().unwrap().to_string();
        if !code.starts_with("E1") {
            continue;
        }
        let raw = std::fs::read(dir.join("bad.sloth")).unwrap();
        let text = normalize_source(&String::from_utf8(raw).unwrap());
        let file = SourceFile::new("bad.sloth", text.clone());
        let d = lex(&file).diagnostics;
        let full = format!("SLO-{code}");
        assert!(
            d.iter().any(|x| x.code == full),
            "{code}: codice non emesso"
        );
        assert!(
            d.iter().all(|x| !x.help.is_empty()),
            "{code}: help vuoto (NFR-08)"
        );
        let json =
            serde_json::to_string_pretty(&sloth_diag::Report::new(d.clone())).unwrap() + "\n";
        let exp = dir.join("expected.json");
        if std::env::var("UPDATE_EXPECT").is_ok() {
            std::fs::write(&exp, &json).unwrap();
        }
        assert_eq!(
            std::fs::read_to_string(&exp).unwrap(),
            json,
            "{code}: expected.json diverso"
        );
        let fixed = apply_machine_fixes("bad.sloth", &text, &d);
        if d.iter().any(|x| !x.fixes.is_empty()) {
            let after = lex(&SourceFile::new("bad.sloth", fixed)).diagnostics;
            assert!(
                after.iter().all(|x| x.code != full),
                "{code}: il fix non rimuove il codice"
            );
        }
        n += 1;
    }
    assert_eq!(n, 8);
}

/// Fuzz deterministico (generatore LCG): nessun panic, span sempre validi e ordinati.
#[test]
fn fuzz_no_panic() {
    let alphabet: Vec<&str> = vec![
        "a",
        "Z",
        "_",
        "0",
        "1",
        "9",
        ".",
        "..",
        "..=",
        "e",
        "E",
        "+",
        "-",
        "*",
        "/",
        "//",
        "/*",
        "*/",
        "///",
        "\"",
        "\\",
        "u{",
        "}",
        "{",
        "(",
        ")",
        "[",
        "]",
        ",",
        ";",
        ":",
        "::",
        "&",
        "|",
        "^",
        "!",
        "=",
        "<",
        ">",
        " ",
        "\n",
        "\t",
        "\r",
        "\0",
        "è",
        "€",
        "\u{1F600}",
        "mm",
        "deg",
        "sloth ",
        "1.0",
        "_",
        "5.",
        ".5",
    ];
    let mut state: u64 = 0x9E3779B97F4A7C15;
    for _ in 0..3000 {
        let mut s = String::new();
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let len = (state >> 33) % 40;
        for _ in 0..len {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            s.push_str(alphabet[((state >> 33) as usize) % alphabet.len()]);
        }
        let f = SourceFile::new("f.sloth", s.clone());
        let out = lex(&f);
        let mut last = 0;
        for t in &out.tokens {
            assert!(t.start <= t.end && t.end as usize <= s.len(), "{s:?}");
            assert!(
                s.is_char_boundary(t.start as usize) && s.is_char_boundary(t.end as usize),
                "{s:?}"
            );
            assert!(t.start >= last, "{s:?}");
            last = t.end;
        }
        for d in &out.diagnostics {
            assert!(
                d.span.start.offset <= d.span.end.offset && d.span.end.offset as usize <= s.len(),
                "{s:?}"
            );
            for fx in &d.fixes {
                for e in &fx.edits {
                    assert!(
                        e.start.offset <= e.end.offset && e.end.offset as usize <= s.len(),
                        "{s:?}"
                    );
                    assert!(
                        s.is_char_boundary(e.start.offset as usize)
                            && s.is_char_boundary(e.end.offset as usize),
                        "{s:?}"
                    );
                }
            }
        }
        assert_eq!(out.tokens.last().unwrap().kind, T::Eof);
    }
}
