// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Seconda fase di `sloth fmt --migrate` (RFC A2 e A3): dal testo `sloth 2.0;` già privo di
//! suffissi ridondanti passa a `.at(...)`, `.color(...)` e `#colore`.
//!
//! Si modificano solo gli intervalli di testo interessati, così commenti e impaginazione restano.
//! Ogni passo è verificato: il programma riscritto, dopo le riscritture di `sugar`, deve dare lo
//! stesso albero di prima. Se la verifica fallisce si restituisce il testo di partenza.

use crate::migrate::canonical;
use sloth_diag::SourceFile;
use sloth_syntax::ast::*;
use sloth_syntax::parse;
use sloth_typeck::{sugar, units};
use std::collections::HashSet;

struct Edit {
    start: usize,
    end: usize,
    text: String,
}

fn is_zero(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Int(i) => *i == 0,
        ExprKind::Num(n) => *n == 0.0,
        ExprKind::Quantity { value, .. } => *value == 0.0,
        _ => false,
    }
}

/// Divide il testo tra le parentesi quadre di una lista alle virgole di primo livello.
fn split_items(inner: &str) -> Option<Vec<String>> {
    if inner.contains("//") || inner.contains("/*") {
        return None;
    }
    let (mut depth, mut in_str, mut cur) = (0i32, false, String::new());
    let mut parts = Vec::new();
    for c in inner.chars() {
        match c {
            '"' => in_str = !in_str,
            '(' | '[' | '{' if !in_str => depth += 1,
            ')' | ']' | '}' if !in_str => depth -= 1,
            ',' if !in_str && depth == 0 => {
                parts.push(std::mem::take(&mut cur));
                continue;
            }
            _ => {}
        }
        cur.push(c);
    }
    parts.push(cur);
    let mut parts: Vec<String> = parts.into_iter().map(|p| p.trim().to_string()).collect();
    if parts.last().is_some_and(String::is_empty) {
        parts.pop();
    }
    (depth == 0 && !in_str && parts.iter().all(|p| !p.is_empty())).then_some(parts)
}

fn valid_color(c: &str) -> bool {
    let d = c.strip_prefix('#').unwrap_or("");
    (d.len() == 6 || d.len() == 8) && d.bytes().all(|b| b.is_ascii_hexdigit())
}

fn edits_for(src: &str, m: &mut Module) -> Vec<Edit> {
    let user: HashSet<String> = m
        .items
        .iter()
        .filter_map(|it| match &it.kind {
            ItemKind::Fn { name, .. } => Some(name.name.clone()),
            _ => None,
        })
        .collect();
    let mut out = Vec::new();
    units::walk_module(m, &mut |e| {
        let ExprKind::Call { callee, args } = &e.kind else {
            return;
        };
        match &callee.kind {
            // `x.move(by: [a, b, c])` e `x.paint(color: c)`.
            ExprKind::Field { field, .. } => {
                let name = field.name.as_str();
                if args.len() != 1 {
                    return;
                }
                let arg = &args[0];
                let arg_name = arg.name.as_ref().map(|n| n.name.as_str());
                if name == "move" && arg_name == Some("by") && !user.contains("at") {
                    let ExprKind::List(items) = &arg.value.kind else {
                        return;
                    };
                    let sp = arg.value.span;
                    if items.len() != 3 || !src[sp.start..sp.end].starts_with('[') {
                        return;
                    }
                    let Some(parts) = split_items(&src[sp.start + 1..sp.end - 1]) else {
                        return;
                    };
                    if parts.len() != 3 {
                        return;
                    }
                    let zeros = items.iter().rev().take_while(|i| is_zero(i)).count();
                    let body = if is_zero(&items[0]) && is_zero(&items[1]) && !is_zero(&items[2]) {
                        format!("z: {}", parts[2])
                    } else {
                        // Si tolgono gli zeri finali, ma resta almeno un argomento.
                        parts[..(3 - zeros).max(1)].join(", ")
                    };
                    out.push(Edit {
                        start: field.span.start,
                        end: e.span.end,
                        text: format!("at({body})"),
                    });
                } else if (name == "paint" || name == "material")
                    && matches!(arg_name, None | Some("color"))
                    && !user.contains("color")
                {
                    let t = &src[arg.value.span.start..arg.value.span.end];
                    out.push(Edit {
                        start: field.span.start,
                        end: e.span.end,
                        text: format!("color({t})"),
                    });
                }
            }
            // `hex("#rrggbb")`.
            ExprKind::Ident(n) if n == "hex" && !user.contains("hex") => {
                if let [a] = args.as_slice()
                    && a.name.is_none()
                    && let ExprKind::Str(s) = &a.value.kind
                    && valid_color(s)
                    && src[e.span.start..e.span.end].starts_with("hex")
                {
                    out.push(Edit {
                        start: e.span.start,
                        end: e.span.end,
                        text: s.clone(),
                    });
                }
            }
            _ => {}
        }
    });
    out
}

/// Applica le modifiche non annidate in altre; ritorna `None` se non ce ne sono.
fn apply_once(src: &str, mut edits: Vec<Edit>) -> Option<String> {
    edits.sort_by_key(|e| (e.start, std::cmp::Reverse(e.end)));
    let mut kept: Vec<Edit> = Vec::new();
    for e in edits {
        if kept.last().is_none_or(|k| e.start >= k.end) {
            kept.push(e);
        }
    }
    if kept.is_empty() {
        return None;
    }
    let mut out = String::with_capacity(src.len());
    let mut cur = 0;
    for e in &kept {
        out.push_str(&src[cur..e.start]);
        out.push_str(&e.text);
        cur = e.end;
    }
    out.push_str(&src[cur..]);
    Some(out)
}

/// Forma di confronto: `material` e `paint(color: c)` sono la stessa chiamata di `paint(c)`.
fn normalized(mut m: Module) -> String {
    units::walk_module(&mut m, &mut |e| {
        if let ExprKind::Call { callee, args } = &mut e.kind
            && let ExprKind::Field { field, .. } = &mut callee.kind
            && (field.name == "paint" || field.name == "material")
            && args.len() == 1
        {
            field.name = "paint".into();
            args[0].name = None;
        }
    });
    canonical(m)
}

fn reference(file_name: &str, text: &str) -> Option<String> {
    let sf = SourceFile::new(file_name, text);
    let mut module = parse(&sf).module;
    let diags = sugar::apply(&sf, &mut module, &|_| true);
    diags.is_empty().then(|| normalized(module))
}

/// Testo `sloth 2.0;` con le forme brevi di A2 e A3, o `text` invariato se non è possibile
/// dimostrare che il programma resta lo stesso.
pub(crate) fn shorten(file_name: &str, text: String) -> String {
    let Some(want) = reference(file_name, &text) else {
        return text;
    };
    let mut cur = text.clone();
    for _ in 0..6 {
        let sf = SourceFile::new(file_name, &cur);
        let mut module = parse(&sf).module;
        let Some(next) = apply_once(&cur, edits_for(&cur, &mut module)) else {
            break;
        };
        cur = next;
    }
    if cur != text && reference(file_name, &cur).as_deref() == Some(want.as_str()) {
        cur
    } else {
        text
    }
}
