// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Formatter canonico idempotente per Sloth v1.2 (§7.10).

use crate::ast::*;
use std::fmt::Write as _;

pub fn format_module(module: &Module) -> String {
    let mut out = String::new();
    if let Some((maj, min, _)) = module.version {
        let _ = writeln!(out, "sloth {maj}.{min};");
    }
    if let Some(u) = &module.unit {
        let _ = writeln!(out, "unit {};", u.name);
    }
    for item in &module.items {
        out.push('\n');
        fmt_item(&mut out, item);
    }
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

fn fmt_item(out: &mut String, item: &Item) {
    if let Some(docs) = &item.docs {
        for line in &docs.lines {
            let _ = writeln!(out, "///{line}");
        }
    }
    match &item.kind {
        ItemKind::Use { source, target } => {
            out.push_str("use ");
            match source {
                UseSource::StdPath(segs) => {
                    let names: Vec<_> = segs.iter().map(|i| i.name.as_str()).collect();
                    out.push_str(&names.join("::"));
                }
                UseSource::FilePath(p) => {
                    let _ = write!(out, "\"{p}\"");
                }
            }
            match target {
                UseTarget::Module => {}
                UseTarget::Alias(a) => {
                    let _ = write!(out, " as {}", a.name);
                }
                UseTarget::Glob => out.push_str("::*"),
                UseTarget::List(list) => {
                    let names: Vec<_> = list.iter().map(|i| i.name.as_str()).collect();
                    let _ = write!(out, "::{{{}}}", names.join(", "));
                }
            }
            out.push_str(";\n");
        }
        ItemKind::Meta { fields } => {
            out.push_str("meta ");
            fmt_record(out, fields, 0);
            out.push_str(";\n");
        }
        ItemKind::Process { fields } => {
            out.push_str("process ");
            fmt_record(out, fields, 0);
            out.push_str(";\n");
        }
        ItemKind::Param {
            name,
            ty,
            default,
            range,
        } => {
            let _ = write!(out, "param {}: {} = ", name.name, fmt_type(ty));
            fmt_expr(out, default, 0);
            if let Some(r) = range {
                out.push_str(" in ");
                fmt_expr(out, &r.expr, 0);
                if let Some(st) = &r.step {
                    out.push_str(" step ");
                    fmt_expr(out, st, 0);
                }
            }
            out.push_str(";\n");
        }
        ItemKind::Const { name, ty, value } => {
            out.push_str("const ");
            out.push_str(&name.name);
            if let Some(t) = ty {
                let _ = write!(out, ": {}", fmt_type(t));
            }
            out.push_str(" = ");
            fmt_expr(out, value, 0);
            out.push_str(";\n");
        }
        ItemKind::Fn {
            name,
            params,
            ret_ty,
            body,
        } => {
            let _ = write!(
                out,
                "fn {}({}) -> {} ",
                name.name,
                fmt_params(params),
                fmt_type(ret_ty)
            );
            fmt_block(out, body, 0);
            out.push('\n');
        }
        ItemKind::Part { name, params, body } => {
            if params.is_empty() {
                let _ = write!(out, "part {} ", name.name);
            } else {
                let _ = write!(out, "part {}({}) ", name.name, fmt_params(params));
            }
            fmt_block(out, body, 0);
            out.push('\n');
        }
        ItemKind::Assembly { name, stmts } => {
            let _ = writeln!(out, "assembly {} {{", name.name);
            for s in stmts {
                fmt_stmt(out, s, 1);
            }
            out.push_str("}\n");
        }
        ItemKind::Plate { name, stmts } => {
            let _ = writeln!(out, "plate {} {{", name.name);
            for s in stmts {
                fmt_stmt(out, s, 1);
            }
            out.push_str("}\n");
        }
        ItemKind::TopStmt(s) => fmt_stmt(out, s, 0),
    }
}

fn fmt_params(params: &[ParamDecl]) -> String {
    params
        .iter()
        .map(|p| {
            let mut s = format!("{}: {}", p.name.name, fmt_type(&p.ty));
            if let Some(def) = &p.default {
                s.push_str(" = ");
                fmt_expr(&mut s, def, 0);
            }
            s
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn fmt_type(ty: &TypeExpr) -> String {
    match &ty.kind {
        TypeKind::Named(n) => n.clone(),
        TypeKind::List(inner) => format!("List<{}>", fmt_type(inner)),
        TypeKind::Vec2(None) => "Vec2".to_string(),
        TypeKind::Vec2(Some(t)) => format!("Vec2<{}>", fmt_type(t)),
        TypeKind::Vec3(None) => "Vec3".to_string(),
        TypeKind::Vec3(Some(t)) => format!("Vec3<{}>", fmt_type(t)),
        TypeKind::Record(fields) => {
            let inner = fields
                .iter()
                .map(|(k, v)| format!("{}: {}", k.name, fmt_type(v)))
                .collect::<Vec<_>>()
                .join(", ");
            format!("{{ {inner} }}")
        }
    }
}

fn fmt_block(out: &mut String, block: &Block, indent: usize) {
    out.push_str("{\n");
    for s in &block.stmts {
        fmt_stmt(out, s, indent + 1);
    }
    if let Some(tail) = &block.tail {
        out.push_str(&"    ".repeat(indent + 1));
        fmt_expr(out, tail, indent + 1);
        out.push('\n');
    }
    out.push_str(&"    ".repeat(indent));
    out.push('}');
}

fn fmt_stmt(out: &mut String, stmt: &Stmt, indent: usize) {
    out.push_str(&"    ".repeat(indent));
    match &stmt.kind {
        StmtKind::Let { name, ty, value } => {
            out.push_str("let ");
            out.push_str(&name.name);
            if let Some(t) = ty {
                let _ = write!(out, ": {}", fmt_type(t));
            }
            out.push_str(" = ");
            fmt_expr(out, value, indent);
            out.push_str(";\n");
        }
        StmtKind::Assert { cond, msg } => {
            out.push_str("assert ");
            fmt_expr(out, cond, indent);
            out.push_str(", ");
            fmt_expr(out, msg, indent);
            out.push_str(";\n");
        }
        StmtKind::Expect { cond, msg } => {
            out.push_str("expect ");
            fmt_expr(out, cond, indent);
            out.push_str(", ");
            fmt_expr(out, msg, indent);
            out.push_str(";\n");
        }
        StmtKind::Assume { text } => {
            out.push_str("assume ");
            fmt_expr(out, text, indent);
            out.push_str(";\n");
        }
        StmtKind::Inspect { label, value } => {
            out.push_str("inspect ");
            fmt_expr(out, label, indent);
            out.push_str(", ");
            fmt_expr(out, value, indent);
            out.push_str(";\n");
        }
        StmtKind::Print { fields } => {
            out.push_str("print ");
            fmt_record(out, fields, indent);
            out.push_str(";\n");
        }
        StmtKind::Instance { name, expr } => {
            let _ = write!(out, "instance {} = ", name.name);
            fmt_expr(out, expr, indent);
            out.push_str(";\n");
        }
        StmtKind::Place { expr, copies } => {
            out.push_str("place ");
            fmt_expr(out, expr, indent);
            if let Some(c) = copies {
                out.push_str(", copies: ");
                fmt_expr(out, c, indent);
            }
            out.push_str(";\n");
        }
    }
}

/// Come `fmt_expr`, ma racchiude fra parentesi un record: nell'header di `match`/guardia
/// e come corpo di un braccio un `{` aprirebbe un blocco (o darebbe E2011).
fn fmt_expr_paren_record(out: &mut String, e: &Expr, indent: usize) {
    if matches!(e.kind, ExprKind::Record(_) | ExprKind::RecordUpdate { .. }) {
        out.push('(');
        fmt_expr(out, e, indent);
        out.push(')');
    } else {
        fmt_expr(out, e, indent);
    }
}

fn fmt_record(out: &mut String, fields: &[(Ident, Expr)], indent: usize) {
    out.push_str("{ ");
    for (i, (k, v)) in fields.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        let _ = write!(out, "{}: ", k.name);
        fmt_expr(out, v, indent);
    }
    out.push_str(" }");
}

fn fmt_lambda_ty(out: &mut String, ty: &crate::ast::TypeExpr) {
    use crate::ast::TypeKind;
    match &ty.kind {
        TypeKind::Named(n) => out.push_str(n),
        TypeKind::List(t) => {
            out.push_str("List<");
            fmt_lambda_ty(out, t);
            out.push('>');
        }
        TypeKind::Vec2(t) | TypeKind::Vec3(t) => {
            out.push_str(if matches!(&ty.kind, TypeKind::Vec2(_)) {
                "Vec2"
            } else {
                "Vec3"
            });
            if let Some(t) = t {
                out.push('<');
                fmt_lambda_ty(out, t);
                out.push('>');
            }
        }
        TypeKind::Record(fields) => {
            out.push_str("{ ");
            for (i, (k, t)) in fields.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                let _ = write!(out, "{}: ", k.name);
                fmt_lambda_ty(out, t);
            }
            out.push_str(" }");
        }
    }
}

fn fmt_expr(out: &mut String, expr: &Expr, indent: usize) {
    match &expr.kind {
        ExprKind::Int(i) => {
            let _ = write!(out, "{i}");
        }
        ExprKind::Num(n) => {
            let _ = write!(out, "{n}");
        }
        ExprKind::Quantity { value, unit } => {
            let _ = write!(out, "{value}{unit}");
        }
        ExprKind::Bool(b) => {
            let _ = write!(out, "{b}");
        }
        ExprKind::Str(s) => {
            let _ = write!(out, "\"{s}\"");
        }
        ExprKind::ColorLit(c) => out.push_str(c),
        ExprKind::Table(rows) => {
            let line = |out: &mut String, row: &[Expr]| {
                for (i, c) in row.iter().enumerate() {
                    if i > 0 {
                        out.push(' ');
                    }
                    fmt_expr(out, c, indent);
                }
            };
            if rows.len() <= 2 {
                out.push_str("rows { ");
                for (i, r) in rows.iter().enumerate() {
                    if i > 0 {
                        out.push_str("; ");
                    }
                    line(out, r);
                }
                out.push_str(" }");
            } else {
                out.push_str("rows {\n");
                for r in rows {
                    out.push_str(&"    ".repeat(indent + 1));
                    line(out, r);
                    out.push_str(";\n");
                }
                out.push_str(&"    ".repeat(indent));
                out.push('}');
            }
        }
        ExprKind::Ident(n) => out.push_str(n),
        ExprKind::Lambda { params, body } => {
            out.push('|');
            for (i, p) in params.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                out.push_str(&p.name.name);
                if !matches!(&p.ty.kind, crate::ast::TypeKind::Named(n) if n == "_") {
                    out.push_str(": ");
                    fmt_lambda_ty(out, &p.ty);
                }
            }
            out.push_str("| ");
            fmt_expr(out, body, indent);
        }
        ExprKind::Path(segs) => {
            let names: Vec<_> = segs.iter().map(|i| i.name.as_str()).collect();
            out.push_str(&names.join("::"));
        }
        ExprKind::List(elems) => {
            out.push('[');
            for (i, e) in elems.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                fmt_expr(out, e, indent);
            }
            out.push(']');
        }
        ExprKind::Match { scrutinee, arms } => {
            out.push_str("match ");
            fmt_expr_paren_record(out, scrutinee, indent);
            out.push_str(" { ");
            for (i, arm) in arms.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                for (j, p) in arm.pats.iter().enumerate() {
                    if j > 0 {
                        out.push_str(" | ");
                    }
                    match &p.kind {
                        crate::ast::PatternKind::Wild => out.push('_'),
                        crate::ast::PatternKind::Bind(id) => out.push_str(&id.name),
                        crate::ast::PatternKind::Lit(e) => fmt_expr(out, e, indent),
                    }
                }
                if let Some(g) = &arm.guard {
                    out.push_str(" if ");
                    fmt_expr_paren_record(out, g, indent);
                }
                out.push_str(" => ");
                fmt_expr_paren_record(out, &arm.body, indent);
            }
            out.push_str(" }");
        }
        ExprKind::Record(fields) => fmt_record(out, fields, indent),
        ExprKind::RecordUpdate { base, fields } => {
            out.push_str("{ ..");
            fmt_expr(out, base, indent);
            for (k, v) in fields {
                let _ = write!(out, ", {}: ", k.name);
                fmt_expr(out, v, indent);
            }
            out.push_str(" }");
        }
        ExprKind::Unary { op, expr } => {
            out.push(match op {
                UnaryOp::Neg => '-',
                UnaryOp::Not => '!',
            });
            fmt_expr(out, expr, indent);
        }
        ExprKind::Binary { op, lhs, rhs } => {
            fmt_expr(out, lhs, indent);
            let sym = match op {
                BinaryOp::Add => " + ",
                BinaryOp::Sub => " - ",
                BinaryOp::Mul => " * ",
                BinaryOp::Div => " / ",
                BinaryOp::Rem => " % ",
                BinaryOp::And => " && ",
                BinaryOp::Or => " || ",
                BinaryOp::Eq => " == ",
                BinaryOp::NotEq => " != ",
                BinaryOp::Lt => " < ",
                BinaryOp::Le => " <= ",
                BinaryOp::Gt => " > ",
                BinaryOp::Ge => " >= ",
            };
            out.push_str(sym);
            fmt_expr(out, rhs, indent);
        }
        ExprKind::Range {
            start,
            end,
            inclusive,
        } => {
            fmt_expr(out, start, indent);
            out.push_str(if *inclusive { "..=" } else { ".." });
            fmt_expr(out, end, indent);
        }
        ExprKind::Call { callee, args }
            if args.len() == 2
                && matches!(&callee.kind, ExprKind::Ident(n) if matches!(n.as_str(), "&" | "|" | "@")) =>
        {
            let ExprKind::Ident(op) = &callee.kind else {
                return;
            };
            for (i, a) in args.iter().enumerate() {
                if i == 1 {
                    if op == "@" {
                        out.push('@');
                    } else {
                        out.push(' ');
                        out.push_str(op);
                        out.push(' ');
                    }
                }
                let nested = matches!(&a.value.kind, ExprKind::Binary { .. })
                    || matches!(&a.value.kind, ExprKind::Call { callee, .. }
                        if matches!(&callee.kind, ExprKind::Ident(n) if matches!(n.as_str(), "&" | "|")));
                if nested {
                    out.push('(');
                }
                fmt_expr(out, &a.value, indent);
                if nested {
                    out.push(')');
                }
            }
        }
        ExprKind::Call { callee, args } => {
            fmt_expr(out, callee, indent);
            out.push('(');
            for (i, a) in args.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                if let Some(n) = &a.name {
                    let _ = write!(out, "{}: ", n.name);
                }
                fmt_expr(out, &a.value, indent);
            }
            out.push(')');
        }
        ExprKind::Field { target, field } => {
            fmt_expr(out, target, indent);
            let _ = write!(out, ".{}", field.name);
        }
        ExprKind::Index { target, index } => {
            fmt_expr(out, target, indent);
            out.push('[');
            fmt_expr(out, index, indent);
            out.push(']');
        }
        ExprKind::If {
            cond,
            then_block,
            else_branch,
        } => {
            out.push_str("if ");
            fmt_expr(out, cond, indent);
            out.push(' ');
            fmt_block(out, then_block, indent);
            if let Some(eb) = else_branch {
                out.push_str(" else ");
                fmt_expr(out, eb, indent);
            }
        }
        ExprKind::For {
            binds,
            filter,
            body,
        } => {
            out.push_str("for ");
            for (n, b) in binds.iter().enumerate() {
                if n > 0 {
                    out.push_str(", ");
                }
                if let Some(ix) = &b.index {
                    let _ = write!(out, "{}, ", ix.name);
                }
                let _ = write!(out, "{} in ", b.var.name);
                fmt_expr(out, &b.iter, indent);
            }
            if let Some(flt) = filter {
                out.push_str(" where ");
                fmt_expr(out, flt, indent);
            }
            out.push(' ');
            fmt_block(out, body, indent);
        }
        ExprKind::Block(b) => fmt_block(out, b, indent),
        ExprKind::Soft { k, body } => {
            out.push_str("soft(");
            fmt_expr(out, k, indent);
            out.push_str(") ");
            fmt_block(out, body, indent);
        }
        ExprKind::Hard(body) => {
            out.push_str("hard ");
            fmt_block(out, body, indent);
        }
        ExprKind::Sym { axis, body } => {
            out.push_str("sym ");
            out.push_str(&axis.name);
            out.push(' ');
            fmt_block(out, body, indent);
        }
        ExprKind::Error => out.push_str("<error>"),
    }
}
