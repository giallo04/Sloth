// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Grammatica GBNF per la generazione vincolata (M4 US-05).
//!
//! Le parti che il parser possiede (parole chiave, parole riservate, unita') sono lette
//! dalle sue tabelle (`sloth_syntax::token::{KEYWORDS, RESERVED}`, `sloth_units::UNITS`):
//! se il parser cambia, la grammatica cambia con lui. Le regole sintattiche seguono
//! `parser.rs` (precedenze, non-associativita' dei confronti, blocchi con espressione
//! finale). Il test `gbnf_sampling` campiona 1.000 programmi dal *testo* emesso e li passa
//! al front end: almeno il 99% non deve avere errori lessicali o sintattici.
//!
//! Gli identificatori sono costruiti in modo da non poter coincidere con una parola
//! chiave: contengono una cifra, un trattino basso o una maiuscola, oppure sono un nome
//! di builtin (filtrato contro le parole chiave) o una lettera sola.

use sloth_syntax::token::{KEYWORDS, RESERVED};
use sloth_units::UNITS;
use std::fmt::Write as _;

/// Genera la grammatica. `builtins` sono i nomi dei builtin, `modules` i moduli `std::*`.
pub fn gbnf(builtins: &[&str], modules: &[&str]) -> String {
    let reserved = |n: &str| KEYWORDS.iter().any(|(k, _)| *k == n) || RESERVED.contains(&n);
    let mut names: Vec<&str> = builtins
        .iter()
        .copied()
        .filter(|n| !reserved(n) && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
        .collect();
    names.sort_unstable();
    names.dedup();
    let alt = |items: &[&str]| {
        items
            .iter()
            .map(|s| format!("\"{s}\""))
            .collect::<Vec<_>>()
            .join(" | ")
    };
    let mut mods: Vec<&str> = modules
        .iter()
        .filter_map(|m| m.strip_prefix("std::"))
        .collect();
    mods.sort_unstable();
    mods.dedup();
    let mut units: Vec<&str> = UNITS.iter().map(|u| u.name).collect();
    units.sort_unstable();
    units.dedup();

    let mut g = String::new();
    let mut rule = |name: &str, body: &str| {
        let _ = writeln!(g, "{name} ::= {body}");
    };
    rule("root", "header item*");
    rule("header", "\"sloth 1.2;\" ws");
    rule(
        "item",
        "use-item | meta-item | param-item | const-item | fn-item | part-item",
    );
    let use_body = if mods.is_empty() {
        "\"use std::core::*;\" ws".to_string()
    } else {
        "\"use std::\" std-module (\"::*\" | \"\") \";\" ws".to_string()
    };
    rule("use-item", &use_body);
    if !mods.is_empty() {
        rule("std-module", &alt(&mods));
    }
    rule("meta-item", "\"meta \" record \";\" ws");
    rule(
        "param-item",
        "\"param \" ident \": \" type \" = \" expr (\" in \" expr (\" step \" expr)?)? \";\" ws",
    );
    rule(
        "const-item",
        "\"const \" ident (\": \" type)? \" = \" value \";\" ws",
    );
    rule(
        "fn-item",
        "\"fn \" ident \"(\" param-list? \") -> \" type \" \" block ws",
    );
    rule(
        "part-item",
        "\"part \" ident (\"(\" param-list? \")\")? \" \" block ws",
    );
    rule("param-list", "param-decl (\", \" param-decl)*");
    rule("param-decl", "ident \": \" type (\" = \" expr)?");
    rule(
        "type",
        "\"Length\" | \"Angle\" | \"Int\" | \"Num\" | \"Bool\" | \"Str\" | \"Solid\" | \"Vec2\" | \"Vec3\" | \"List<\" type \">\"",
    );
    rule("block", "\"{\" ws stmt* expr ws \"}\"");
    rule("stmt", "(let-stmt | assert-stmt) ws");
    rule(
        "let-stmt",
        "\"let \" ident (\": \" type)? \" = \" value \";\"",
    );
    rule("assert-stmt", "\"assert \" expr \", \" string \";\"");
    rule("value", "expr | record");
    rule("record", "\"{\" ws field (\",\" ws field)* \"}\"");
    rule("field", "ident \": \" value ws");
    rule("expr", "or-expr");
    rule("or-expr", "and-expr (\" || \" and-expr)*");
    rule("and-expr", "eq-expr (\" && \" eq-expr)*");
    // Uguaglianza, confronto e intervallo sono non associativi: un solo livello, al piu' un operatore.
    rule(
        "eq-expr",
        "add-expr ((\" == \" | \" != \" | \" <= \" | \" >= \" | \" < \" | \" > \" | \" ..= \" | \" .. \") add-expr)?",
    );
    rule("add-expr", "mul-expr ((\" + \" | \" - \") mul-expr)*");
    rule(
        "mul-expr",
        "unary-expr ((\" * \" | \" / \" | \" % \") unary-expr)*",
    );
    rule("unary-expr", "\"-\"? postfix-expr");
    rule("postfix-expr", "quantity | primary postfix*");
    rule(
        "postfix",
        "\"(\" arg-list? \")\" | \"[\" expr \"]\" | \".\" ident (\"(\" arg-list? \")\")?",
    );
    rule("arg-list", "arg (\", \" arg)*");
    rule("arg", "(ident \": \")? value");
    rule(
        "primary",
        "string | \"true\" | \"false\" | path | list | \"(\" expr \")\" | if-expr | for-expr",
    );
    rule("path", "ident (\"::\" ident)*");
    rule("list", "\"[\" (expr (\", \" expr)*)? \"]\"");
    rule(
        "if-expr",
        "\"if \" expr \" \" block (\" else \" (if-expr | block))?",
    );
    rule(
        "for-expr",
        "\"for \" ident \" in \" expr (\" where \" expr)? \" \" block",
    );
    rule("quantity", "number unit?");
    rule("number", "[0-9]+ (\".\" [0-9]+)?");
    rule("unit", &alt(&units));
    let builtin = if names.is_empty() {
        "\"box\"".to_string()
    } else {
        alt(&names)
    };
    rule(
        "ident",
        "builtin-name | local-name | type-name | short-name",
    );
    rule("builtin-name", &builtin);
    rule("local-name", "[a-z] [a-z0-9]* [_0-9] [a-z0-9_]*");
    rule("type-name", "[A-Z] [a-zA-Z0-9_]*");
    rule("short-name", "[a-z]");
    rule("string", "\"\\\"\" [a-zA-Z0-9 _.-]* \"\\\"\"");
    rule("ws", "([ \\t\\n])*");
    g
}
