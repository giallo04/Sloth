// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Lexer scritto a mano (ADR-07). Accumula tutti gli errori E1xxx e prosegue.

use crate::token::{KEYWORDS, Kw, RESERVED, Token, TokenKind};
use sloth_diag::{Diagnostic, SourceFile};
use sloth_units::{lookup_unit, suggest_unit};

pub struct LexOutput {
    pub tokens: Vec<Token>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Normalizzazione dello Stadio S1: BOM ignorato, `CRLF` → `LF`.
pub fn normalize_source(text: &str) -> String {
    text.strip_prefix('\u{feff}')
        .unwrap_or(text)
        .replace("\r\n", "\n")
}

/// Massimo intero esatto in binary64 (`Int` = 53 bit).
const MAX_INT: u64 = 1 << 53;

pub fn lex(file: &SourceFile) -> LexOutput {
    let mut lx = Lexer {
        f: file,
        src: &file.text,
        b: file.text.as_bytes(),
        i: 0,
        out: Vec::new(),
        diags: Vec::new(),
        expect_version: false,
    };
    lx.run();
    LexOutput {
        tokens: lx.out,
        diagnostics: lx.diags,
    }
}

struct Lexer<'a> {
    f: &'a SourceFile,
    src: &'a str,
    b: &'a [u8],
    i: usize,
    out: Vec<Token>,
    diags: Vec<Diagnostic>,
    expect_version: bool,
}

fn is_ident_start(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_'
}
fn is_ident_cont(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

impl Lexer<'_> {
    fn peek(&self, n: usize) -> u8 {
        self.b.get(self.i + n).copied().unwrap_or(0)
    }
    fn at_end(&self) -> bool {
        self.i >= self.b.len()
    }
    fn push(&mut self, kind: TokenKind, start: usize, end: usize) {
        self.out.push(Token {
            kind,
            start: start as u32,
            end: end as u32,
        });
    }
    fn err(&mut self, d: Diagnostic) {
        self.diags.push(d);
    }
    fn span(&self, s: usize, e: usize) -> sloth_diag::Span {
        self.f.span(s as u32, e as u32)
    }

    fn run(&mut self) {
        while !self.at_end() {
            let c = self.b[self.i];
            match c {
                b' ' | b'\t' | b'\n' | b'\r' => self.i += 1,
                b'/' if self.peek(1) == b'/' => self.line_comment(),
                b'/' if self.peek(1) == b'*' => self.block_comment(),
                b'"' => self.string(),
                b'#' if self.peek(1).is_ascii_alphanumeric() => self.color_lit(),
                b'0'..=b'9' => self.number(),
                _ if is_ident_start(c) => self.ident(),
                0 => {
                    let s = self.i;
                    self.i += 1;
                    self.err(
                        Diagnostic::new("E1001", "NUL byte in source", self.span(s, s + 1))
                            .with_help("remove the NUL byte"),
                    );
                }
                _ => self.punct(),
            }
        }
        let n = self.b.len();
        self.push(TokenKind::Eof, n, n);
    }

    /// `#` seguito da lettere e cifre: un letterale di colore (RFC A3). Il formato lo controlla `sugar`.
    fn color_lit(&mut self) {
        let s = self.i;
        let mut e = s + 1;
        while e < self.b.len() && self.b[e].is_ascii_alphanumeric() {
            e += 1;
        }
        self.push(TokenKind::ColorLit(self.src[s..e].to_string()), s, e);
        self.i = e;
    }

    fn line_comment(&mut self) {
        let s = self.i;
        let mut e = s;
        while e < self.b.len() && self.b[e] != b'\n' {
            e += 1;
        }
        if self.b[s..e].starts_with(b"///") {
            let text = &self.src[s + 3..e];
            let text = text
                .strip_prefix(' ')
                .unwrap_or(text)
                .trim_end_matches('\r');
            self.push(TokenKind::DocComment(text.to_string()), s, e);
        }
        self.i = e;
    }

    fn block_comment(&mut self) {
        let s = self.i;
        let mut j = s + 2;
        while j < self.b.len() {
            if self.b[j] == b'*' && self.b.get(j + 1) == Some(&b'/') {
                self.i = j + 2;
                return;
            }
            j += 1;
        }
        self.i = self.b.len();
        let end = self.b.len();
        let fix =
            Diagnostic::machine_fix("append `*/`", &self.f.name, end as u32, end as u32, "*/");
        self.err(
            Diagnostic::new(
                "E1008",
                "unterminated block comment",
                self.span(s, (s + 2).min(end)),
            )
            .with_help("block comments are not nestable; close with `*/`")
            .with_fix(fix),
        );
    }

    fn ident(&mut self) {
        let s = self.i;
        while !self.at_end() && is_ident_cont(self.b[self.i]) {
            self.i += 1;
        }
        let word = &self.src[s..self.i];
        let kind = if let Some((_, k)) = KEYWORDS.iter().find(|(w, _)| *w == word) {
            if *k == Kw::Sloth {
                self.expect_version = true;
            }
            TokenKind::Keyword(*k)
        } else if RESERVED.contains(&word) {
            TokenKind::Reserved(word.to_string())
        } else {
            TokenKind::Ident(word.to_string())
        };
        self.push(kind, s, self.i);
    }

    /// Cifre con `_` ammesso solo tra due cifre. Ritorna `(testo senza _, fine)`.
    fn digits(&self, mut j: usize) -> (String, usize) {
        let mut t = String::new();
        loop {
            while j < self.b.len() && self.b[j].is_ascii_digit() {
                t.push(self.b[j] as char);
                j += 1;
            }
            if j + 1 < self.b.len() && self.b[j] == b'_' && self.b[j + 1].is_ascii_digit() {
                j += 1;
            } else {
                return (t, j);
            }
        }
    }

    fn number(&mut self) {
        let s = self.i;
        if std::mem::take(&mut self.expect_version) && self.try_version(s) {
            return;
        }
        let (int_txt, mut j) = self.digits(s);
        let mut txt = int_txt.clone();
        let mut is_num = false;

        if self.b.get(j) == Some(&b'.') && self.b.get(j + 1).is_some_and(u8::is_ascii_digit) {
            let (frac, k) = self.digits(j + 1);
            txt.push('.');
            txt.push_str(&frac);
            j = k;
            is_num = true;
        } else if self.b.get(j) == Some(&b'.') && self.b.get(j + 1) != Some(&b'.') {
            // `5.` (E1006): consuma il punto, fix `5.0`
            let dot = j;
            self.i = j + 1;
            let fix = Diagnostic::machine_fix(
                "write `5.0`",
                &self.f.name,
                (dot + 1) as u32,
                (dot + 1) as u32,
                "0",
            );
            self.err(
                Diagnostic::new(
                    "E1006",
                    "malformed number: digits required after the decimal point",
                    self.span(s, dot + 1),
                )
                .with_help("write the fractional part explicitly, e.g. `5.0`")
                .with_fix(fix),
            );
            self.push(TokenKind::Num(int_txt.parse().unwrap_or(0.0)), s, dot + 1);
            return;
        }
        // esponente: conta solo se seguito da cifra o da segno+cifra
        if matches!(self.b.get(j), Some(b'e' | b'E')) {
            let sign = usize::from(matches!(self.b.get(j + 1), Some(b'+' | b'-')));
            if self.b.get(j + 1 + sign).is_some_and(u8::is_ascii_digit) {
                let (exp, k) = self.digits(j + 1 + sign);
                txt.push('e');
                if sign == 1 {
                    txt.push(self.b[j + 1] as char);
                }
                txt.push_str(&exp);
                j = k;
                is_num = true;
            }
        }
        let num_end = j;
        // unità adiacente: massima sequenza [A-Za-z][A-Za-z0-9]*
        let mut unit_end = j;
        if self.b.get(j).is_some_and(u8::is_ascii_alphabetic) {
            while unit_end < self.b.len() && self.b[unit_end].is_ascii_alphanumeric() {
                unit_end += 1;
            }
        }
        self.i = unit_end;

        // valore numerico
        let value: f64;
        let mut ok = true;
        if is_num {
            value = txt.parse::<f64>().unwrap_or(f64::INFINITY);
            if !value.is_finite() {
                ok = false;
            }
        } else {
            match txt.parse::<u64>() {
                Ok(v) if v <= MAX_INT => value = v as f64,
                _ => {
                    value = 0.0;
                    ok = false;
                }
            }
        }
        if !ok {
            self.err(
                Diagnostic::new(
                    "E1006",
                    "malformed number: value out of range",
                    self.span(s, num_end),
                )
                .with_help("integers are limited to 53 bits; numbers must be finite"),
            );
        }

        let base = if is_num {
            TokenKind::Num(value)
        } else {
            TokenKind::Int(value as i64)
        };
        if unit_end > num_end {
            let uname = &self.src[num_end..unit_end];
            if let Some(u) = lookup_unit(uname) {
                self.push(
                    TokenKind::Quantity {
                        value,
                        unit: u.name,
                    },
                    s,
                    unit_end,
                );
                return;
            }
            let mut d = Diagnostic::new(
                "E1004",
                format!("unknown unit `{uname}`"),
                self.span(num_end, unit_end),
            );
            if let Some(sug) = suggest_unit(uname) {
                d = d.with_help(format!("did you mean `{sug}`?")).with_fix(
                    Diagnostic::machine_fix(
                        format!("replace with `{sug}`"),
                        &self.f.name,
                        num_end as u32,
                        unit_end as u32,
                        sug,
                    ),
                );
            } else {
                d = d
                    .with_help("known units: um mm cm m inch deg rad turn mm2 cm2 mm3 cm3 ml g kg");
            }
            self.err(d);
        }
        self.push(base, s, num_end);
    }

    fn try_version(&mut self, s: usize) -> bool {
        let (maj, j) = self.digits_plain(s);
        if self.b.get(j) != Some(&b'.') || !self.b.get(j + 1).is_some_and(u8::is_ascii_digit) {
            return false;
        }
        let (min, k) = self.digits_plain(j + 1);
        match (maj.parse::<u32>(), min.parse::<u32>()) {
            (Ok(major), Ok(minor)) => {
                self.i = k;
                self.push(TokenKind::Version { major, minor }, s, k);
                true
            }
            _ => false,
        }
    }

    fn digits_plain(&self, mut j: usize) -> (String, usize) {
        let st = j;
        while j < self.b.len() && self.b[j].is_ascii_digit() {
            j += 1;
        }
        (self.src[st..j].to_string(), j)
    }

    fn string(&mut self) {
        let s = self.i;
        let mut j = s + 1;
        let mut val = String::new();
        loop {
            match self.b.get(j) {
                None | Some(b'\n') => {
                    let mut end = j;
                    if end > s && self.b.get(end - 1) == Some(&b'\r') {
                        end -= 1;
                    }
                    self.i = j;
                    let fix = Diagnostic::machine_fix(
                        "append `\"` at end of line",
                        &self.f.name,
                        end as u32,
                        end as u32,
                        "\"",
                    );
                    self.err(
                        Diagnostic::new(
                            "E1003",
                            "unterminated string",
                            self.span(s, end.max(s + 1)),
                        )
                        .with_help("strings are single-line; close with `\"`")
                        .with_fix(fix),
                    );
                    self.push(TokenKind::Str(val), s, end);
                    return;
                }
                Some(b'"') => {
                    self.i = j + 1;
                    self.push(TokenKind::Str(val), s, j + 1);
                    return;
                }
                Some(0) => {
                    self.err(
                        Diagnostic::new("E1001", "NUL byte in source", self.span(j, j + 1))
                            .with_help("remove the NUL byte"),
                    );
                    j += 1;
                }
                Some(b'\\') => j = self.escape(j, &mut val),
                Some(_) => {
                    let ch = self.src[j..].chars().next().unwrap_or('\u{fffd}');
                    val.push(ch);
                    j += ch.len_utf8();
                }
            }
        }
    }

    /// `j` punta al `\`. Ritorna la posizione successiva all'escape.
    fn escape(&mut self, j: usize, val: &mut String) -> usize {
        let bad = |this: &mut Self, end: usize, what: &str| {
            this.err(
                Diagnostic::new(
                    "E1005",
                    format!("invalid string escape {what}"),
                    this.span(j, end),
                )
                .with_help("valid escapes: \\\\ \\\" \\n \\t \\u{HHHH}"),
            );
            end
        };
        match self.b.get(j + 1) {
            Some(b'\\') => {
                val.push('\\');
                j + 2
            }
            Some(b'"') => {
                val.push('"');
                j + 2
            }
            Some(b'n') => {
                val.push('\n');
                j + 2
            }
            Some(b't') => {
                val.push('\t');
                j + 2
            }
            Some(b'u') if self.b.get(j + 2) == Some(&b'{') => {
                let mut k = j + 3;
                while self.b.get(k).is_some_and(u8::is_ascii_hexdigit) {
                    k += 1;
                }
                let hex = &self.src[j + 3..k];
                if self.b.get(k) == Some(&b'}') && !hex.is_empty() && hex.len() <= 6 {
                    if let Some(c) = u32::from_str_radix(hex, 16).ok().and_then(char::from_u32) {
                        val.push(c);
                        return k + 1;
                    }
                    return bad(self, k + 1, "(not a Unicode scalar value)");
                }
                let end = if self.b.get(k) == Some(&b'}') {
                    k + 1
                } else {
                    k
                };
                bad(self, end, "(expected `\\u{HHHH}`)")
            }
            Some(&c) if c != b'\n' && c != 0 => {
                let ch = self.src[j + 1..].chars().next().unwrap_or('\u{fffd}');
                let end = j + 1 + ch.len_utf8();
                bad(self, end, &format!("`\\{ch}`"))
            }
            _ => bad(self, j + 1, "(dangling backslash)"),
        }
    }

    fn punct(&mut self) {
        use TokenKind as T;
        let s = self.i;
        let c = self.b[s];
        let c1 = self.peek(1);
        let c2 = self.peek(2);
        let (kind, len) = match (c, c1, c2) {
            (b'.', b'.', b'=') => (T::DotDotEq, 3),
            (b'.', b'.', _) => (T::DotDot, 2),
            (b'.', d, _) if d.is_ascii_digit() => return self.leading_dot(),
            (b'.', _, _) => (T::Dot, 1),
            (b'+', b'+', _)
            | (b'+', b'=', _)
            | (b'-', b'=', _)
            | (b'*', b'=', _)
            | (b'/', b'=', _)
            | (b'%', b'=', _) => {
                return self.bad_op(s, 2, "`++` and compound assignment do not exist: values are immutable; bind a new `let`");
            }
            (b'+', _, _) => (T::Plus, 1),
            (b'-', b'>', _) => (T::Arrow, 2),
            (b'-', _, _) => (T::Minus, 1),
            (b'*', _, _) => (T::Star, 1),
            (b'/', _, _) => (T::Slash, 1),
            (b'%', _, _) => (T::Percent, 1),
            (b'&', b'&', _) => (T::AndAnd, 2),
            (b'&', _, _) => {
                return self.bad_op(
                    s,
                    1,
                    "there is no `&`: use `intersection([a, b])`, or `&&` for booleans",
                );
            }
            (b'|', b'|', _) => (T::OrOr, 2),
            (b'|', _, _) => (T::Pipe, 1),
            (b'^', _, _) => return self.bad_op(s, 1, "there is no `^`: use `pow(x, n)`"),
            (b'!', b'=', _) => (T::NotEq, 2),
            (b'!', _, _) => (T::Bang, 1),
            (b'=', b'=', _) => (T::EqEq, 2),
            (b'=', b'>', _) => (T::FatArrow, 2),
            (b'=', _, _) => (T::Assign, 1),
            (b'<', b'=', _) => (T::Le, 2),
            (b'<', _, _) => (T::Lt, 1),
            (b'>', b'=', _) => (T::Ge, 2),
            (b'>', _, _) => (T::Gt, 1),
            (b':', b':', _) => (T::ColonColon, 2),
            (b':', _, _) => (T::Colon, 1),
            (b',', _, _) => (T::Comma, 1),
            (b';', _, _) => (T::Semi, 1),
            (b'(', _, _) => (T::LParen, 1),
            (b')', _, _) => (T::RParen, 1),
            (b'[', _, _) => (T::LBracket, 1),
            (b']', _, _) => (T::RBracket, 1),
            (b'{', _, _) => (T::LBrace, 1),
            (b'}', _, _) => (T::RBrace, 1),
            _ => {
                let ch = self.src[s..].chars().next().unwrap_or('\u{fffd}');
                let e = s + ch.len_utf8();
                self.i = e;
                let shown = if ch.is_control() {
                    format!("U+{:04X}", ch as u32)
                } else {
                    format!("`{ch}`")
                };
                self.err(
                    Diagnostic::new("E1002", format!("invalid character {shown}"), self.span(s, e))
                        .with_help("remove the character; identifiers are ASCII, other text belongs in strings and comments"),
                );
                return;
            }
        };
        self.i = s + len;
        self.push(kind, s, s + len);
    }

    fn bad_op(&mut self, s: usize, len: usize, help: &str) {
        self.i = s + len;
        let text = &self.src[s..s + len];
        self.err(
            Diagnostic::new(
                "E1007",
                format!("operator `{text}` does not exist in Sloth"),
                self.span(s, s + len),
            )
            .with_help(help),
        );
    }

    /// `.5` (E1006): consuma il punto e le cifre; fix `0.5`.
    fn leading_dot(&mut self) {
        let s = self.i;
        let (frac, j) = self.digits(s + 1);
        self.i = j;
        let fix = Diagnostic::machine_fix("write `0.5`", &self.f.name, s as u32, s as u32, "0");
        self.err(
            Diagnostic::new(
                "E1006",
                "malformed number: digits required before the decimal point",
                self.span(s, j),
            )
            .with_help("write the integer part explicitly, e.g. `0.5`")
            .with_fix(fix),
        );
        self.push(
            TokenKind::Num(format!("0.{frac}").parse().unwrap_or(0.0)),
            s,
            j,
        );
    }
}
