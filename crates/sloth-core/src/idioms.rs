// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! `sloth idioms`: ricerca deterministica di chiamate clonate (stesso albero a meno dei
//! letterali), ordinate per `token × occorrenze`. Un file che non si legge è nominato e
//! saltato (US-13 AC-04).

use sloth_diag::SourceFile;
use sloth_lower::units::walk_module;
use sloth_syntax::ast::*;
use sloth_syntax::{TokenKind, format_module, lex, normalize_source, parse};
use std::collections::BTreeMap;

/// Costo minimo, in token, di un'occorrenza.
const MIN_TOKENS: usize = 6;

#[derive(Debug, Clone, PartialEq)]
pub struct Idiom {
    /// Forma con i letterali sostituiti da `_`.
    pub shape: String,
    pub count: usize,
    /// Token della prima occorrenza.
    pub tokens: usize,
    pub explicit_args: usize,
    pub example_file: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct IdiomReport {
    pub idioms: Vec<Idiom>,
    /// `(file, motivo)`.
    pub skipped: Vec<(String, String)>,
    /// Mediana degli argomenti espliciti per chiamata, sull'intero corpus.
    pub median_args: f64,
}

fn lexical_tokens(text: &str) -> usize {
    lex(&SourceFile::new("t", text))
        .tokens
        .iter()
        .map(|t| match t.kind {
            TokenKind::Eof | TokenKind::DocComment(_) => 0,
            TokenKind::Quantity { .. } => 2,
            _ => 1,
        })
        .sum()
}

fn anonymous(e: &Expr) -> String {
    let mut m = Module {
        version: None,
        unit: None,
        items: vec![Item {
            docs: None,
            span: e.span,
            kind: ItemKind::TopStmt(Stmt {
                span: e.span,
                kind: StmtKind::Assume { text: e.clone() },
            }),
        }],
    };
    walk_module(&mut m, &mut |x| {
        if matches!(
            x.kind,
            ExprKind::Int(_)
                | ExprKind::Num(_)
                | ExprKind::Quantity { .. }
                | ExprKind::Str(_)
                | ExprKind::ColorLit(_)
        ) {
            x.kind = ExprKind::Ident("_".into());
        }
    });
    let text = format_module(&m);
    let text = text.trim();
    let text = text.strip_prefix("assume ").unwrap_or(text);
    text.trim_end_matches(';').to_string()
}

fn median(v: &mut [usize]) -> f64 {
    v.sort_unstable();
    let n = v.len();
    match n {
        0 => 0.0,
        _ if n % 2 == 1 => v[n / 2] as f64,
        _ => (v[n / 2 - 1] + v[n / 2]) as f64 / 2.0,
    }
}

/// `files` sono coppie `(nome, sorgente)`, nell'ordine in cui vanno lette.
pub fn mine(files: &[(String, String)]) -> IdiomReport {
    let mut found: BTreeMap<String, Idiom> = BTreeMap::new();
    let mut report = IdiomReport::default();
    let mut arg_counts = Vec::new();
    for (name, raw) in files {
        let text = normalize_source(raw);
        let sf = SourceFile::new(name, &text);
        let parsed = parse(&sf);
        if let Some(d) = parsed.diagnostics.iter().find(|d| d.code.contains("-E")) {
            report.skipped.push((name.clone(), d.message.clone()));
            continue;
        }
        let mut module = parsed.module;
        walk_module(&mut module, &mut |e| {
            let ExprKind::Call { args, .. } = &e.kind else {
                return;
            };
            arg_counts.push(args.len());
            let tokens = text
                .get(e.span.start..e.span.end)
                .map_or(0, lexical_tokens);
            if tokens < MIN_TOKENS {
                return;
            }
            let shape = anonymous(e);
            found
                .entry(shape.clone())
                .and_modify(|i| i.count += 1)
                .or_insert_with(|| Idiom {
                    shape,
                    count: 1,
                    tokens,
                    explicit_args: args.len(),
                    example_file: name.clone(),
                });
        });
    }
    report.idioms = found.into_values().filter(|i| i.count > 1).collect();
    // `sort_by` è stabile e la mappa è ordinata: a parità di costo decide la forma.
    report
        .idioms
        .sort_by(|a, b| (b.tokens * b.count).cmp(&(a.tokens * a.count)));
    report.median_args = median(&mut arg_counts);
    report
}
