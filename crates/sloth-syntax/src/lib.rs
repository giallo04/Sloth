// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Sintassi di Sloth: lexer (M-02), parser, AST e formatter (M-03).

pub mod ast;
pub mod fmt;
pub mod lexer;
pub mod parser;
pub mod token;

pub use ast::Module;
pub use fmt::format_module;
pub use lexer::{LexOutput, lex, normalize_source};
pub use parser::{ParseOutput, parse_tokens};
pub use token::{Kw, Token, TokenKind};

use sloth_diag::SourceFile;

/// Esegue lo Stadio S1–S2 completo: lessico + parsing con accumulo diagnostici.
pub fn parse(file: &SourceFile) -> ParseOutput {
    let lex_out = lex(file);
    let mut parse_out = parse_tokens(file, &lex_out.tokens);
    let mut diagnostics = lex_out.diagnostics;
    diagnostics.append(&mut parse_out.diagnostics);
    ParseOutput {
        module: parse_out.module,
        diagnostics,
    }
}
