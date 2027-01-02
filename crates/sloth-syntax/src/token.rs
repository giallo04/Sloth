// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Token del lessico Sloth (spec §6.3, §8.2).

/// Le 27 parole chiave (§6.3). `step` e `copies` sono contestuali e restano identificatori.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kw {
    Sloth,
    Use,
    As,
    Meta,
    Process,
    Param,
    Const,
    Fn,
    Part,
    Assembly,
    Plate,
    Instance,
    Place,
    Print,
    Let,
    If,
    Else,
    For,
    In,
    Where,
    Assert,
    Expect,
    Assume,
    Inspect,
    Match,
    True,
    False,
}

pub const KEYWORDS: &[(&str, Kw)] = &[
    ("sloth", Kw::Sloth),
    ("use", Kw::Use),
    ("as", Kw::As),
    ("meta", Kw::Meta),
    ("process", Kw::Process),
    ("param", Kw::Param),
    ("const", Kw::Const),
    ("fn", Kw::Fn),
    ("part", Kw::Part),
    ("assembly", Kw::Assembly),
    ("plate", Kw::Plate),
    ("instance", Kw::Instance),
    ("place", Kw::Place),
    ("print", Kw::Print),
    ("let", Kw::Let),
    ("if", Kw::If),
    ("else", Kw::Else),
    ("for", Kw::For),
    ("in", Kw::In),
    ("where", Kw::Where),
    ("assert", Kw::Assert),
    ("expect", Kw::Expect),
    ("assume", Kw::Assume),
    ("inspect", Kw::Inspect),
    ("match", Kw::Match),
    ("true", Kw::True),
    ("false", Kw::False),
];

/// Parole riservate: errore se usate come identificatori (§6.3).
pub const RESERVED: &[&str] = &[
    "struct", "enum", "while", "loop", "import", "export", "pub", "mut", "type", "return", "break",
    "continue", "yield",
];

impl Kw {
    pub fn as_str(self) -> &'static str {
        KEYWORDS
            .iter()
            .find(|(_, k)| *k == self)
            .map_or("?", |(s, _)| s)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    Ident(String),
    Keyword(Kw),
    /// Parola riservata usata dove serve un identificatore: la segnala il parser.
    Reserved(String),
    /// Intero a 53 bit.
    Int(i64),
    Num(f64),
    /// Numero immediatamente seguito da un'unità nota (`12.5mm`); `value` è nell'unità scritta.
    Quantity {
        value: f64,
        unit: &'static str,
    },
    /// `MAJOR.MINOR` subito dopo `sloth`; confronto come interi (`1.10` ≠ `1.1`).
    Version {
        major: u32,
        minor: u32,
    },
    Str(String),
    /// `#8a6242`: letterale di colore di `sloth 2.0;` (RFC A3), con il `#`; la validità la controlla `sugar`.
    ColorLit(String),
    /// `/// …` senza lo `///` e senza uno spazio iniziale.
    DocComment(String),
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    AndAnd,
    OrOr,
    Pipe,
    /// `&` fra selettori (O2).
    Amp,
    /// `@` nei nodi di rampa `b@.4` (O1).
    At,
    Bang,
    EqEq,
    NotEq,
    Lt,
    Le,
    Gt,
    Ge,
    Assign,
    Colon,
    ColonColon,
    Dot,
    DotDot,
    DotDotEq,
    Comma,
    Semi,
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    Arrow,
    /// `=>` (M-61e, bracci di `match`).
    FatArrow,
    Eof,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    /// Offset in byte, `[start, end)`.
    pub start: u32,
    pub end: u32,
}
