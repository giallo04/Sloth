// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Costruttori di nodi AST per le riscritture. Tutti prendono lo span del sorgente
//! che li ha generati, così le diagnostiche puntano al testo scritto dall'utente.

use sloth_syntax::ast::*;

pub(crate) fn ex(kind: ExprKind, span: Span) -> Expr {
    Expr { kind, span }
}

pub(crate) fn id(name: &str, sp: Span) -> Expr {
    ex(ExprKind::Ident(name.to_string()), sp)
}

pub(crate) fn ident(name: &str, span: Span) -> Ident {
    Ident {
        name: name.to_string(),
        span,
    }
}

pub(crate) fn int(v: i64, sp: Span) -> Expr {
    ex(ExprKind::Int(v), sp)
}

pub(crate) fn num(v: f64, sp: Span) -> Expr {
    ex(ExprKind::Num(v), sp)
}

pub(crate) fn mm(v: f64, sp: Span) -> Expr {
    ex(
        ExprKind::Quantity {
            value: v,
            unit: "mm".to_string(),
        },
        sp,
    )
}

pub(crate) fn deg(v: f64, sp: Span) -> Expr {
    ex(
        ExprKind::Quantity {
            value: v,
            unit: "deg".to_string(),
        },
        sp,
    )
}

pub(crate) fn string(s: &str, sp: Span) -> Expr {
    ex(ExprKind::Str(s.to_string()), sp)
}

pub(crate) fn list(items: Vec<Expr>, sp: Span) -> Expr {
    ex(ExprKind::List(items), sp)
}

pub(crate) fn bin(op: BinaryOp, lhs: Expr, rhs: Expr) -> Expr {
    let span = lhs.span;
    ex(
        ExprKind::Binary {
            op,
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
        },
        span,
    )
}

pub(crate) fn member(target: Expr, name: &str) -> Expr {
    let span = target.span;
    ex(
        ExprKind::Field {
            target: Box::new(target),
            field: ident(name, span),
        },
        span,
    )
}

pub(crate) fn pos(value: Expr) -> CallArg {
    CallArg {
        name: None,
        span: value.span,
        value,
    }
}

pub(crate) fn named(name: &str, value: Expr) -> CallArg {
    CallArg {
        name: Some(ident(name, value.span)),
        span: value.span,
        value,
    }
}

pub(crate) fn call(name: &str, args: Vec<CallArg>, sp: Span) -> Expr {
    ex(
        ExprKind::Call {
            callee: Box::new(id(name, sp)),
            args,
        },
        sp,
    )
}

/// `bbox(target).<corner>.<axis>`.
pub(crate) fn bbox_at(target: &Expr, corner: &str, axis: &str) -> Expr {
    let b = call("bbox", vec![pos(target.clone())], target.span);
    member(member(b, corner), axis)
}

/// Valore dell'argomento con nome `name`.
pub(crate) fn find<'a>(args: &'a [CallArg], name: &str) -> Option<&'a Expr> {
    args.iter()
        .find(|a| a.name.as_ref().is_some_and(|n| n.name == name))
        .map(|a| &a.value)
}

/// Toglie e restituisce l'argomento con nome `name`.
pub(crate) fn take(args: &mut Vec<CallArg>, name: &str) -> Option<Expr> {
    let i = args
        .iter()
        .position(|a| a.name.as_ref().is_some_and(|n| n.name == name))?;
    Some(args.remove(i).value)
}

/// Indice dell'`n`-esimo argomento posizionale.
pub(crate) fn positional(args: &[CallArg], n: usize) -> Option<usize> {
    args.iter()
        .enumerate()
        .filter(|(_, a)| a.name.is_none())
        .nth(n)
        .map(|(i, _)| i)
}

/// `b@t` (nodo di rampa).
pub(crate) fn ramp_node(e: &Expr) -> Option<(&Expr, &Expr)> {
    let ExprKind::Call { callee, args } = &e.kind else {
        return None;
    };
    match (&callee.kind, args.as_slice()) {
        (ExprKind::Ident(n), [v, t]) if n == "@" => Some((&v.value, &t.value)),
        _ => None,
    }
}
