// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Suggerimenti di `sloth check`: `SLO-I0002` (catena equivalente) e `SLO-I0003`
//! (tabelle pesanti).

use sloth_diag::{Diagnostic, SourceFile};
use sloth_lower::units::walk_module;
use sloth_syntax::ast::*;
use sloth_syntax::{TokenKind, lex, parse};

const CHAIN: [&str; 4] = ["move", "rotate", "scale", "paint"];
const HEAVY_TABLE: usize = 500;

/// Token lessicali con la regola di `measure_baseline.py` (`1.5mm` ne vale due).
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

/// Forma di confronto: `x.move(a)` e `move(x, a)` coincidono; gli span non contano.
fn shape(e: &Expr) -> String {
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
        if let ExprKind::Call { callee, args } = &mut x.kind
            && let ExprKind::Field { target, field } = &callee.kind
            && CHAIN.contains(&field.name.as_str())
        {
            let first = CallArg {
                name: None,
                span: target.span,
                value: (**target).clone(),
            };
            let name = field.name.clone();
            args.insert(0, first);
            callee.kind = ExprKind::Ident(name);
        }
    });
    strip_spans(&format!("{:?}", m.items[0].kind))
}

fn strip_spans(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find("Span {") {
        out.push_str(&rest[..i]);
        match rest[i..].find('}') {
            Some(j) => rest = &rest[i + j + 1..],
            None => {
                rest = &rest[i..];
                break;
            }
        }
    }
    out.push_str(rest);
    out
}

fn layer(e: &Expr) -> Option<(&str, &[CallArg])> {
    let ExprKind::Call { callee, args } = &e.kind else {
        return None;
    };
    let ExprKind::Ident(name) = &callee.kind else {
        return None;
    };
    (CHAIN.contains(&name.as_str()) && args.first().is_some_and(|a| a.name.is_none()))
        .then_some((name.as_str(), args.as_slice()))
}

fn chain_text(src: &str, e: &Expr) -> Option<String> {
    let mut layers = Vec::new();
    let mut cur = e;
    while let Some((name, args)) = layer(cur) {
        let rest: Vec<&str> = args[1..]
            .iter()
            .map(|a| src.get(a.span.start..a.span.end))
            .collect::<Option<_>>()?;
        layers.push(format!(".{name}({})", rest.join(", ")));
        cur = &args[0].value;
    }
    if layers.len() < 3 {
        return None;
    }
    let base = src.get(cur.span.start..cur.span.end)?;
    let mut out = match cur.kind {
        ExprKind::Binary { .. } | ExprKind::Unary { .. } => format!("({base})"),
        _ => base.to_string(),
    };
    for l in layers.iter().rev() {
        out.push_str(l);
    }
    Some(out)
}

/// `true` se `text` si legge come la stessa espressione di `original`.
fn equivalent(text: &str, original: &Expr) -> bool {
    let sf = SourceFile::new("s", &format!("part P {{ {text} }}"));
    let parsed = parse(&sf);
    if !parsed.diagnostics.is_empty() {
        return false;
    }
    let Some(Item {
        kind: ItemKind::Part { body, .. },
        ..
    }) = parsed.module.items.first()
    else {
        return false;
    };
    body.tail
        .as_ref()
        .is_some_and(|t| shape(t) == shape(original))
}

fn is_table(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Table(_) => true,
        ExprKind::List(v) => v.len() > 1 && v.iter().all(|x| matches!(x.kind, ExprKind::List(_))),
        _ => false,
    }
}

/// Solo gli intervalli non contenuti in altri.
fn outermost(found: &[Expr]) -> impl Iterator<Item = &Expr> {
    found.iter().filter(move |e| {
        !found
            .iter()
            .any(|o| o.span != e.span && o.span.start <= e.span.start && e.span.end <= o.span.end)
    })
}

pub(crate) fn run(sf: &SourceFile) -> Vec<Diagnostic> {
    let mut module = parse(sf).module;
    let shadowed = module.items.iter().any(
        |i| matches!(&i.kind, ItemKind::Fn { name, .. } if CHAIN.contains(&name.name.as_str())),
    );
    let (mut chains, mut tables) = (Vec::new(), Vec::new());
    walk_module(&mut module, &mut |e| {
        if layer(e).is_some() {
            chains.push(e.clone());
        } else if is_table(e) {
            tables.push(e.clone());
        }
    });
    let at = |s: Span| sf.span(s.start as u32, s.end as u32);
    let mut out = Vec::new();
    chains.retain(|e| chain_text(&sf.text, e).is_some());
    if !shadowed {
        // `outermost` prima di contare gli strati: una catena si segnala una volta sola.
        for e in outermost(&chains) {
            if let Some(text) = chain_text(&sf.text, e)
                && equivalent(&text, e)
            {
                out.push(Diagnostic::new(
                    "I0002",
                    format!("nested transforms read better as a chain: `{text}`"),
                    at(e.span),
                ));
            }
        }
    }
    for e in outermost(&tables) {
        let n = sf
            .text
            .get(e.span.start..e.span.end)
            .map_or(0, lexical_tokens);
        if n >= HEAVY_TABLE {
            out.push(Diagnostic::new(
                "I0003",
                format!("this table weighs about {n} tokens: consider `body` or a library file"),
                at(e.span),
            ));
        }
    }
    out
}
