// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Type checker statico, algebra dimensionale e ruoli `body`/`void` (M-05, v1.2).

pub mod sugar;
pub mod types;
pub mod units;

pub use types::{SolidRole, Ty};

use sloth_diag::{Diagnostic, SourceFile};
use sloth_resolve::SymbolTable;
use sloth_syntax::ast::*;
use sloth_units::{Dim, lookup_unit};
use std::collections::{BTreeMap, HashMap};

const FIT_ENUM_VALUES: &[&str] = &["none", "press", "snug", "slide", "loose", "free"];
const FASTENER_SIZES: &[&str] = &["M2", "M2.5", "M3", "M4", "M5", "M6", "M8"];

#[derive(Debug, Clone)]
struct FnSig {
    #[allow(dead_code)]
    params: Vec<(String, Ty, bool /*has_default*/)>,
    ret: Ty,
}

pub struct TypeckOutput {
    pub diagnostics: Vec<Diagnostic>,
}

pub fn typecheck(file: &SourceFile, module: &Module, _symbols: &SymbolTable) -> TypeckOutput {
    let mut tc = TypeChecker {
        f: file,
        scopes: vec![HashMap::new()],
        fns: HashMap::new(),
        diags: Vec::new(),
    };
    tc.check_module(module);
    TypeckOutput {
        diagnostics: tc.diags,
    }
}

struct TypeChecker<'a> {
    f: &'a SourceFile,
    scopes: Vec<HashMap<String, Ty>>,
    fns: HashMap<String, FnSig>,
    diags: Vec<Diagnostic>,
}

impl<'a> TypeChecker<'a> {
    fn diag_span(&self, s: Span) -> sloth_diag::Span {
        self.f.span(s.start as u32, s.end as u32)
    }

    fn err(&mut self, code: &str, msg: impl Into<String>, span: Span) {
        self.diags
            .push(Diagnostic::new(code, msg, self.diag_span(span)));
    }

    fn err_help(&mut self, code: &str, msg: impl Into<String>, help: &str, span: Span) {
        self.diags
            .push(Diagnostic::new(code, msg, self.diag_span(span)).with_help(help));
    }
    fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    fn pop_scope(&mut self) {
        if self.scopes.len() > 1 {
            self.scopes.pop();
        }
    }

    fn define(&mut self, name: String, ty: Ty) {
        if let Some(top) = self.scopes.last_mut() {
            top.insert(name, ty);
        }
    }

    fn lookup(&self, name: &str) -> Option<Ty> {
        for sc in self.scopes.iter().rev() {
            if let Some(t) = sc.get(name) {
                return Some(t.clone());
            }
        }
        None
    }

    fn resolve_type_expr(&self, te: &TypeExpr) -> Ty {
        match &te.kind {
            TypeKind::Named(n) => match n.as_str() {
                "Bool" => Ty::Bool,
                "Int" => Ty::Int,
                "Num" => Ty::Num,
                "Str" => Ty::Str,
                "Length" => Ty::LENGTH,
                "Angle" => Ty::ANGLE,
                "Area" => Ty::AREA,
                "Volume" => Ty::VOLUME,
                "Mass" => Ty::MASS,
                "Dim" => Ty::Dim,
                "Fit" => Ty::Fit,
                "Shape2" => Ty::Shape2,
                "Path2" => Ty::Path2,
                "Path3" => Ty::Path3,
                "Field" => Ty::Field,
                "Color" => Ty::Color,
                "Solid" => Ty::Solid(SolidRole::Body),
                "Frame" => Ty::Frame,
                "BBox" => Ty::BBox,
                "Range" => Ty::Range,
                _ => Ty::Error,
            },
            TypeKind::List(inner) => Ty::List(Box::new(self.resolve_type_expr(inner))),
            TypeKind::Vec2(None) => Ty::Vec2(Dim::LENGTH),
            TypeKind::Vec2(Some(inner)) => match self.resolve_type_expr(inner) {
                Ty::Qty(d) => Ty::Vec2(d),
                Ty::Num | Ty::Int => Ty::Vec2(Dim::NUM),
                _ => Ty::Error,
            },
            TypeKind::Vec3(None) => Ty::Vec3(Dim::LENGTH),
            TypeKind::Vec3(Some(inner)) => match self.resolve_type_expr(inner) {
                Ty::Qty(d) => Ty::Vec3(d),
                Ty::Num | Ty::Int => Ty::Vec3(Dim::NUM),
                _ => Ty::Error,
            },
            TypeKind::Record(fields) => {
                let mut map = BTreeMap::new();
                for (k, v) in fields {
                    map.insert(k.name.clone(), self.resolve_type_expr(v));
                }
                Ty::Record(map)
            }
        }
    }

    fn check_module(&mut self, module: &Module) {
        // Registra firme di fn e part
        for item in &module.items {
            match &item.kind {
                ItemKind::Fn {
                    name,
                    params,
                    ret_ty,
                    ..
                } => {
                    let ps = params
                        .iter()
                        .map(|p| {
                            (
                                p.name.name.clone(),
                                self.resolve_type_expr(&p.ty),
                                p.default.is_some(),
                            )
                        })
                        .collect();
                    self.fns.insert(
                        name.name.clone(),
                        FnSig {
                            params: ps,
                            ret: self.resolve_type_expr(ret_ty),
                        },
                    );
                }
                ItemKind::Part { name, params, .. } => {
                    let ps = params
                        .iter()
                        .map(|p| {
                            (
                                p.name.name.clone(),
                                self.resolve_type_expr(&p.ty),
                                p.default.is_some(),
                            )
                        })
                        .collect();
                    self.fns.insert(
                        name.name.clone(),
                        FnSig {
                            params: ps,
                            ret: Ty::Solid(SolidRole::Body),
                        },
                    );
                }
                _ => {}
            }
        }

        for item in &module.items {
            match &item.kind {
                ItemKind::Use { .. } | ItemKind::Meta { .. } | ItemKind::Process { .. } => {}
                ItemKind::Param {
                    name,
                    ty,
                    default,
                    range,
                } => {
                    let expected = self.resolve_type_expr(ty);
                    let got = self.check_expr(default);
                    self.expect_type(&expected, &got, default);
                    if let Some(r) = range {
                        match &r.expr.kind {
                            // `a..=b`: gli estremi hanno il tipo dichiarato del param
                            // (Length, Angle, Int, ...), non per forza `Int`.
                            ExprKind::Range { start, end, .. } => {
                                let st = self.check_expr(start);
                                self.expect_type(&expected, &st, start);
                                let et = self.check_expr(end);
                                self.expect_type(&expected, &et, end);
                            }
                            // Lista di valori ammessi: ogni elemento ha il tipo del param.
                            _ => match self.check_expr(&r.expr) {
                                Ty::List(inner) => {
                                    self.expect_type(&expected, &inner, &r.expr);
                                }
                                Ty::Error => {}
                                _ => self.err(
                                    "E4010",
                                    "parameter range must be `a..=b` or a list",
                                    r.span,
                                ),
                            },
                        }
                        if let Some(st) = &r.step {
                            let st_ty = self.check_expr(st);
                            self.expect_type(&expected, &st_ty, st);
                        }
                    }
                    self.define(name.name.clone(), expected);
                }
                ItemKind::Const { name, ty, value } => {
                    let got = self.check_expr(value);
                    let final_ty = if let Some(ann) = ty {
                        let exp = self.resolve_type_expr(ann);
                        self.expect_type(&exp, &got, value);
                        exp
                    } else {
                        got
                    };
                    self.define(name.name.clone(), final_ty);
                }
                ItemKind::Fn {
                    params,
                    ret_ty,
                    body,
                    ..
                } => {
                    let exp_ret = self.resolve_type_expr(ret_ty);
                    self.push_scope();
                    for p in params {
                        let pty = self.resolve_type_expr(&p.ty);
                        if let Some(def) = &p.default {
                            let dty = self.check_expr(def);
                            self.expect_type(&pty, &dty, def);
                        }
                        self.define(p.name.name.clone(), pty);
                    }
                    let body_ty = self.check_block(body);
                    if let Some(tail) = &body.tail {
                        self.expect_type(&exp_ret, &body_ty, tail);
                    }
                    self.pop_scope();
                }
                ItemKind::Part { params, body, .. } => {
                    self.push_scope();
                    for p in params {
                        let pty = self.resolve_type_expr(&p.ty);
                        if let Some(def) = &p.default {
                            let dty = self.check_expr(def);
                            self.expect_type(&pty, &dty, def);
                        }
                        self.define(p.name.name.clone(), pty);
                    }
                    let body_ty = self.check_block(body);
                    if let Some(tail) = &body.tail {
                        match body_ty {
                            Ty::Solid(SolidRole::Body) | Ty::Field | Ty::Error => {}
                            Ty::Solid(SolidRole::Void) => {
                                self.err(
                                    "E4202",
                                    "`part` cannot return a `void` cutter solid",
                                    tail.span,
                                );
                            }
                            other => {
                                self.err(
                                    "E4010",
                                    format!(
                                        "expected `Solid(body)` as `part` result, found `{other}`"
                                    ),
                                    tail.span,
                                );
                            }
                        }
                    }
                    self.pop_scope();
                }
                ItemKind::Assembly { stmts, .. } | ItemKind::Plate { stmts, .. } => {
                    self.push_scope();
                    for s in stmts {
                        self.check_stmt(s);
                    }
                    self.pop_scope();
                }
                ItemKind::TopStmt(s) => self.check_stmt(s),
            }
        }
    }

    fn check_block(&mut self, block: &Block) -> Ty {
        self.push_scope();
        for s in &block.stmts {
            self.check_stmt(s);
        }
        let res = if let Some(tail) = &block.tail {
            self.check_expr(tail)
        } else {
            Ty::Error
        };
        self.pop_scope();
        res
    }

    fn check_stmt(&mut self, stmt: &Stmt) {
        match &stmt.kind {
            StmtKind::Let { name, ty, value } => {
                let got = self.check_expr(value);
                let final_ty = if let Some(ann) = ty {
                    let exp = self.resolve_type_expr(ann);
                    self.expect_type(&exp, &got, value);
                    exp
                } else {
                    got
                };
                self.define(name.name.clone(), final_ty);
            }
            StmtKind::Assert { cond, msg } | StmtKind::Expect { cond, msg } => {
                let cty = self.check_expr(cond);
                self.expect_type(&Ty::Bool, &cty, cond);
                let mty = self.check_expr(msg);
                self.expect_type(&Ty::Str, &mty, msg);
            }
            StmtKind::Assume { text } => {
                let tty = self.check_expr(text);
                self.expect_type(&Ty::Str, &tty, text);
            }
            StmtKind::Inspect { label, value } => {
                let lty = self.check_expr(label);
                self.expect_type(&Ty::Str, &lty, label);
                let _ = self.check_expr(value);
            }
            StmtKind::Print { fields } => {
                for (_, v) in fields {
                    let _ = self.check_expr(v);
                }
            }
            StmtKind::Instance { name, expr } => {
                let ety = self.check_expr(expr);
                if !ety.is_solid() && !matches!(ety, Ty::Error) {
                    self.err(
                        "E4010",
                        format!("`instance` requires a `Solid`, found `{ety}`"),
                        expr.span,
                    );
                }
                self.define(name.name.clone(), ety);
            }
            StmtKind::Place { expr, copies } => {
                let ety = self.check_expr(expr);
                if !ety.is_solid() && !matches!(ety, Ty::Error) {
                    self.err(
                        "E4010",
                        format!("`place` requires a `Solid`, found `{ety}`"),
                        expr.span,
                    );
                }
                if let Some(c) = copies {
                    let cty = self.check_expr(c);
                    self.expect_type(&Ty::Int, &cty, c);
                }
            }
        }
    }

    fn expect_type(&mut self, expected: &Ty, got: &Ty, expr: &Expr) {
        let is_zero = matches!(expr.kind, ExprKind::Int(0));
        if got.can_coerce_to(expected, is_zero) {
            if matches!(expected, Ty::Fit)
                && let ExprKind::Str(ref s) = expr.kind
                && !FIT_ENUM_VALUES.contains(&s.as_str())
            {
                self.err(
                    "E4013",
                    format!(
                        "invalid `Fit` value `\"{s}\"`; expected one of {}",
                        FIT_ENUM_VALUES.join(", ")
                    ),
                    expr.span,
                );
            }
            return;
        }

        // Caso speciale E4012: numero nudo dove si attende Length/Angle/Area/Volume/Mass
        if let Ty::Qty(dim) = expected
            && matches!(got, Ty::Int | Ty::Num)
        {
            let unit_hint = match *dim {
                Dim::LENGTH => Some("mm"),
                Dim::ANGLE => Some("deg"),
                Dim::AREA => Some("mm2"),
                Dim::VOLUME => Some("mm3"),
                Dim::MASS => Some("g"),
                _ => None,
            };
            let mut d = Diagnostic::new(
                "E4012",
                format!("bare number without unit where `{expected}` is expected"),
                self.diag_span(expr.span),
            );
            if let Some(u) = unit_hint {
                let fix = Diagnostic::machine_fix(
                    format!("insert `{u}`"),
                    &self.f.name,
                    expr.span.end as u32,
                    expr.span.end as u32,
                    u,
                );
                d = d
                    .with_help(format!("add a unit suffix, e.g. `{u}`"))
                    .with_fix(fix);
            }
            self.diags.push(d);
            return;
        }

        // Lista/array di numeri nudi dove si attende Vec3<Length> o Vec2<Length>
        if matches!(expected, Ty::Vec2(Dim::LENGTH) | Ty::Vec3(Dim::LENGTH))
            && let ExprKind::List(ref elems) = expr.kind
        {
            let mut emitted_4012 = false;
            for el in elems {
                if matches!(el.kind, ExprKind::Int(i) if i != 0)
                    || matches!(el.kind, ExprKind::Num(_))
                {
                    emitted_4012 = true;
                    let fix = Diagnostic::machine_fix(
                        "insert `mm`",
                        &self.f.name,
                        el.span.end as u32,
                        el.span.end as u32,
                        "mm",
                    );
                    self.diags.push(
                        Diagnostic::new(
                            "E4012",
                            "bare number without unit where `Length` is expected",
                            self.diag_span(el.span),
                        )
                        .with_help("add `mm` after the number")
                        .with_fix(fix),
                    );
                }
            }
            if emitted_4012 {
                return;
            }
        }

        self.err(
            "E4010",
            format!("expected `{expected}`, found `{got}`"),
            expr.span,
        );
    }

    fn check_expr(&mut self, expr: &Expr) -> Ty {
        match &expr.kind {
            ExprKind::Int(_) => Ty::Int,
            ExprKind::Num(_) => Ty::Num,
            ExprKind::Quantity { unit, .. } => lookup_unit(unit)
                .map(|u| Ty::Qty(u.dim))
                .unwrap_or(Ty::Error),
            ExprKind::Bool(_) => Ty::Bool,
            ExprKind::Str(_) => Ty::Str,
            ExprKind::ColorLit(_) => Ty::Color,
            ExprKind::Table(_) => Ty::Error,
            ExprKind::Error => Ty::Error,
            ExprKind::Ident(name) => match name.as_str() {
                "PI" | "TAU" => Ty::Num,
                _ => self.lookup(name).unwrap_or(Ty::Error),
            },
            ExprKind::Path(_) => Ty::Error,
            ExprKind::List(elems) => {
                if elems.is_empty() {
                    self.err(
                        "E4090",
                        "empty list requires an explicit type annotation",
                        expr.span,
                    );
                    return Ty::Error;
                }
                let tys: Vec<Ty> = elems.iter().map(|e| self.check_expr(e)).collect();
                if (tys.len() == 2 || tys.len() == 3)
                    && tys
                        .iter()
                        .all(|t| matches!(t, Ty::Qty(_) | Ty::Int | Ty::Num | Ty::Error))
                    && tys
                        .iter()
                        .any(|t| matches!(t, Ty::Qty(_) | Ty::Int | Ty::Num))
                {
                    let dim = tys
                        .iter()
                        .find_map(|t| match t {
                            Ty::Qty(d) => Some(*d),
                            _ => None,
                        })
                        .unwrap_or(Dim::NUM);
                    let qty_dims: Vec<Dim> = tys
                        .iter()
                        .filter_map(|t| match t {
                            Ty::Qty(d) => Some(*d),
                            _ => None,
                        })
                        .collect();
                    if qty_dims.iter().any(|d| *d != dim) {
                        self.err(
                            "E4001",
                            "list literal mixes quantities of different dimensions (e.g. a length and an angle)",
                            expr.span,
                        );
                        return Ty::Error;
                    }
                    return if tys.len() == 2 {
                        Ty::Vec2(dim)
                    } else {
                        Ty::Vec3(dim)
                    };
                }
                Ty::List(Box::new(tys[0].clone()))
            }
            ExprKind::Record(fields) => {
                let mut map = BTreeMap::new();
                for (k, v) in fields {
                    map.insert(k.name.clone(), self.check_expr(v));
                }
                Ty::Record(map)
            }
            ExprKind::RecordUpdate { base, fields } => {
                let bt = self.check_expr(base);
                if matches!(
                    bt,
                    Ty::Int
                        | Ty::Num
                        | Ty::Bool
                        | Ty::Qty(_)
                        | Ty::List(_)
                        | Ty::Vec2(_)
                        | Ty::Vec3(_)
                        | Ty::Range
                        | Ty::BBox
                ) {
                    self.err(
                        "E4014",
                        format!(
                            "cannot spread a `{bt}` in `{{ ..base }}`: the base must be a record"
                        ),
                        base.span,
                    );
                }
                let mut upd = BTreeMap::new();
                for (k, v) in fields {
                    upd.insert(k.name.clone(), self.check_expr(v));
                }
                match bt {
                    Ty::Record(mut map) => {
                        map.extend(upd);
                        Ty::Record(map)
                    }
                    _ => Ty::Error,
                }
            }
            ExprKind::Unary { op, expr: inner } => {
                let t = self.check_expr(inner);
                match op {
                    UnaryOp::Neg => t,
                    UnaryOp::Not => {
                        self.expect_type(&Ty::Bool, &t, inner);
                        Ty::Bool
                    }
                }
            }
            ExprKind::Binary { op, lhs, rhs } => self.check_binary(*op, lhs, rhs, expr.span),
            ExprKind::Range { start, end, .. } => {
                let st = self.check_expr(start);
                let et = self.check_expr(end);
                self.expect_type(&Ty::Int, &st, start);
                self.expect_type(&Ty::Int, &et, end);
                Ty::Range
            }
            ExprKind::Call { callee, args } => self.check_call(callee, args, expr.span),
            ExprKind::Field { target, field } => {
                let tt = self.check_expr(target);
                match tt {
                    Ty::Vec2(d) if matches!(field.name.as_str(), "x" | "y") => Ty::Qty(d),
                    Ty::Vec3(d) if matches!(field.name.as_str(), "x" | "y" | "z") => Ty::Qty(d),
                    Ty::BBox => match field.name.as_str() {
                        "min" | "max" | "size" | "center" => Ty::Vec3(Dim::LENGTH),
                        _ => {
                            self.err(
                                "E4040",
                                format!("unknown BBox field `{}`", field.name),
                                field.span,
                            );
                            Ty::Error
                        }
                    },
                    Ty::Dim => match field.name.as_str() {
                        "nominal" | "plus" | "minus" | "lo" | "hi" | "target" => Ty::LENGTH,
                        _ => {
                            self.err(
                                "E4040",
                                format!("unknown Dim field `{}`", field.name),
                                field.span,
                            );
                            Ty::Error
                        }
                    },
                    Ty::Record(map) => map.get(&field.name).cloned().unwrap_or_else(|| {
                        self.err(
                            "E4040",
                            format!("unknown record field `{}`", field.name),
                            field.span,
                        );
                        Ty::Error
                    }),
                    Ty::Error => Ty::Error,
                    _ => {
                        self.err(
                            "E4040",
                            format!("cannot access field `{}` on `{tt}`", field.name),
                            field.span,
                        );
                        Ty::Error
                    }
                }
            }
            ExprKind::Index { target, index } => {
                let tt = self.check_expr(target);
                let it = self.check_expr(index);
                self.expect_type(&Ty::Int, &it, index);
                match tt {
                    Ty::List(inner) => *inner,
                    Ty::Vec2(d) | Ty::Vec3(d) => Ty::Qty(d),
                    Ty::Error => Ty::Error,
                    _ => {
                        self.err("E4010", format!("cannot index `{tt}`"), target.span);
                        Ty::Error
                    }
                }
            }
            ExprKind::If {
                cond,
                then_block,
                else_branch,
            } => {
                let ct = self.check_expr(cond);
                self.expect_type(&Ty::Bool, &ct, cond);
                let tt = self.check_block(then_block);
                if let Some(eb) = else_branch {
                    let et = self.check_expr(eb);
                    if tt == Ty::Int && et == Ty::Num {
                        Ty::Num
                    } else {
                        tt
                    }
                } else {
                    tt
                }
            }
            ExprKind::For {
                binds,
                filter,
                body,
            } => {
                self.push_scope();
                for b in binds {
                    let it = self.check_expr(&b.iter);
                    let elem_ty = match it {
                        Ty::Range => Ty::Int,
                        Ty::List(inner) => *inner,
                        Ty::Vec2(d) | Ty::Vec3(d) => Ty::Qty(d),
                        Ty::Path2 => Ty::Vec2(sloth_units::Dim::LENGTH),
                        Ty::Path3 => Ty::Vec3(sloth_units::Dim::LENGTH),
                        _ => Ty::Error,
                    };
                    if let Some(ix) = &b.index {
                        self.define(ix.name.clone(), Ty::Int);
                    }
                    self.define(b.var.name.clone(), elem_ty);
                }
                if let Some(flt) = filter {
                    let ft = self.check_expr(flt);
                    self.expect_type(&Ty::Bool, &ft, flt);
                }
                let bt = self.check_block(body);
                self.pop_scope();
                Ty::List(Box::new(bt))
            }
            ExprKind::Block(b) => self.check_block(b),
            ExprKind::Soft { k, body } => {
                let kt = self.check_expr(k);
                self.expect_type(&Ty::Qty(Dim::LENGTH), &kt, k);
                self.check_block(body)
            }
            ExprKind::Hard(body) => self.check_block(body),
            ExprKind::Sym { body, .. } => self.check_block(body),
            // Match (M-61e): il tipo e' quello dei bracci se concordano, altrimenti opaco.
            ExprKind::Match { scrutinee, arms } => {
                let st = self.check_expr(scrutinee);
                let mut result: Option<Ty> = None;
                for arm in arms {
                    self.push_scope();
                    for p in &arm.pats {
                        match &p.kind {
                            sloth_syntax::ast::PatternKind::Bind(id) => {
                                self.define(id.name.clone(), st.clone());
                            }
                            sloth_syntax::ast::PatternKind::Lit(e) => {
                                self.check_expr(e);
                            }
                            sloth_syntax::ast::PatternKind::Wild => {}
                        }
                    }
                    if let Some(g) = &arm.guard {
                        let gt = self.check_expr(g);
                        self.expect_type(&Ty::Bool, &gt, g);
                    }
                    let bt = self.check_expr(&arm.body);
                    self.pop_scope();
                    result = Some(match result {
                        None => bt,
                        Some(r) => {
                            if r == bt {
                                r
                            } else {
                                Ty::Error
                            }
                        }
                    });
                }
                {
                    use sloth_syntax::ast::{ExprKind as K, PatternKind as P};
                    let catch_all = arms.iter().any(|a| {
                        a.guard.is_none()
                            && a.pats
                                .iter()
                                .any(|p| matches!(p.kind, P::Wild | P::Bind(_)))
                    });
                    let has_bool = |v: bool| {
                        arms.iter().any(|a| {
                            a.guard.is_none()
                                && a.pats.iter().any(|p| {
                                    matches!(&p.kind, P::Lit(e) if matches!(e.kind, K::Bool(b) if b == v))
                                })
                        })
                    };
                    if !arms.is_empty() && !catch_all && !(has_bool(true) && has_bool(false)) {
                        self.err(
                            "E4015",
                            "non-exhaustive `match`: add a final `_` arm",
                            expr.span,
                        );
                    }
                }
                result.unwrap_or(Ty::Error)
            }
            // Lambda (M-61c): tipo opaco; i parametri sono `Ty::Error` (silenzioso).
            ExprKind::Lambda { params, body } => {
                self.push_scope();
                for p in params {
                    self.define(p.name.name.clone(), Ty::Error);
                }
                self.check_expr(body);
                self.pop_scope();
                Ty::Error
            }
        }
    }

    /// `path`/`spline`: un numero nudo diverso da zero in un punto letterale e' `E4012`
    /// (con fix `mm`), come per `box`. Lo zero nudo resta ammesso.
    fn check_point_units(&mut self, points: &Expr) {
        fn is_bare(e: &Expr) -> bool {
            match &e.kind {
                ExprKind::Int(i) => *i != 0,
                ExprKind::Num(_) => true,
                ExprKind::Unary {
                    op: UnaryOp::Neg,
                    expr: inner,
                } => is_bare(inner),
                _ => false,
            }
        }
        let ExprKind::List(elems) = &points.kind else {
            return;
        };
        for el in elems {
            let ExprKind::List(comps) = &el.kind else {
                continue;
            };
            for c in comps {
                if !is_bare(c) {
                    continue;
                }
                let fix = Diagnostic::machine_fix(
                    "insert `mm`",
                    &self.f.name,
                    c.span.end as u32,
                    c.span.end as u32,
                    "mm",
                );
                self.diags.push(
                    Diagnostic::new(
                        "E4012",
                        "bare number without unit where `Length` is expected",
                        self.diag_span(c.span),
                    )
                    .with_help("add `mm` after the number")
                    .with_fix(fix),
                );
            }
        }
    }

    fn check_binary(&mut self, op: BinaryOp, lhs: &Expr, rhs: &Expr, span: Span) -> Ty {
        let lt = self.check_expr(lhs);
        let rt = self.check_expr(rhs);
        if matches!(lt, Ty::Error) || matches!(rt, Ty::Error) {
            return Ty::Error;
        }
        match op {
            BinaryOp::Add => match (&lt, &rt) {
                (Ty::Field, Ty::Field) => Ty::Field,
                (Ty::Solid(SolidRole::Body), Ty::Solid(SolidRole::Body))
                | (Ty::Solid(SolidRole::Body), Ty::Field)
                | (Ty::Field, Ty::Solid(SolidRole::Body)) => Ty::Solid(SolidRole::Body),
                (Ty::Solid(SolidRole::Void), Ty::Solid(SolidRole::Void)) => {
                    Ty::Solid(SolidRole::Void)
                }
                (Ty::Solid(SolidRole::Body), Ty::Solid(SolidRole::Void))
                | (Ty::Solid(SolidRole::Void), Ty::Solid(SolidRole::Body)) => {
                    self.diags.push(
                        Diagnostic::new(
                            "E4201",
                            "cannot add (`+`) a `void` cutter to a `body` solid",
                            self.diag_span(span),
                        )
                        .with_help("use `-` to subtract the cutter from the body"),
                    );
                    Ty::Error
                }
                (Ty::Shape2, Ty::Shape2) => Ty::Shape2,
                (Ty::Str, Ty::Str) => Ty::Str,
                (Ty::Int, Ty::Int) => Ty::Int,
                (Ty::Int, Ty::Num) | (Ty::Num, Ty::Int) | (Ty::Num, Ty::Num) => Ty::Num,
                (Ty::Qty(d1), Ty::Qty(d2)) if d1 == d2 => Ty::Qty(*d1),
                (Ty::Vec2(d1), Ty::Vec2(d2)) if d1 == d2 => Ty::Vec2(*d1),
                (Ty::Vec3(d1), Ty::Vec3(d2)) if d1 == d2 => Ty::Vec3(*d1),
                (Ty::List(a), Ty::List(b)) if a == b => Ty::List(a.clone()),
                _ => {
                    self.err(
                        "E4001",
                        format!("incompatible operands for `+`: `{lt}` and `{rt}`"),
                        span,
                    );
                    Ty::Error
                }
            },
            BinaryOp::Sub => match (&lt, &rt) {
                (Ty::Field, Ty::Field) => Ty::Field,
                (Ty::Solid(SolidRole::Body), Ty::Solid(_))
                | (Ty::Solid(SolidRole::Body), Ty::Field)
                | (Ty::Field, Ty::Solid(SolidRole::Body)) => Ty::Solid(SolidRole::Body),
                (Ty::Solid(SolidRole::Void), Ty::Solid(_)) => Ty::Solid(SolidRole::Void),
                (Ty::Shape2, Ty::Shape2) => Ty::Shape2,
                (Ty::Int, Ty::Int) => Ty::Int,
                (Ty::Int, Ty::Num) | (Ty::Num, Ty::Int) | (Ty::Num, Ty::Num) => Ty::Num,
                (Ty::Qty(d1), Ty::Qty(d2)) if d1 == d2 => Ty::Qty(*d1),
                (Ty::Vec2(d1), Ty::Vec2(d2)) if d1 == d2 => Ty::Vec2(*d1),
                (Ty::Vec3(d1), Ty::Vec3(d2)) if d1 == d2 => Ty::Vec3(*d1),
                _ => {
                    self.err(
                        "E4001",
                        format!("incompatible operands for `-`: `{lt}` and `{rt}`"),
                        span,
                    );
                    Ty::Error
                }
            },
            BinaryOp::Mul => match (&lt, &rt) {
                (Ty::Int, Ty::Int) => Ty::Int,
                (Ty::Int, Ty::Num) | (Ty::Num, Ty::Int) | (Ty::Num, Ty::Num) => Ty::Num,
                (Ty::Qty(d), Ty::Int | Ty::Num) | (Ty::Int | Ty::Num, Ty::Qty(d)) => Ty::Qty(*d),
                (Ty::Qty(d1), Ty::Qty(d2)) => match d1.checked_mul(*d2) {
                    Ok(d) => Ty::from_dim(d),
                    Err(_) => {
                        self.err("E4003", "dimension exponent out of range", span);
                        Ty::Error
                    }
                },
                (Ty::Vec3(d), Ty::Qty(q)) | (Ty::Qty(q), Ty::Vec3(d)) => match d.checked_mul(*q) {
                    Ok(r) => Ty::Vec3(r),
                    Err(_) => {
                        self.err("E4003", "dimension exponent out of range", span);
                        Ty::Error
                    }
                },
                (Ty::Vec2(d), Ty::Qty(q)) | (Ty::Qty(q), Ty::Vec2(d)) => match d.checked_mul(*q) {
                    Ok(r) => Ty::Vec2(r),
                    Err(_) => {
                        self.err("E4003", "dimension exponent out of range", span);
                        Ty::Error
                    }
                },
                (Ty::Vec3(d), Ty::Int | Ty::Num) | (Ty::Int | Ty::Num, Ty::Vec3(d)) => Ty::Vec3(*d),
                (Ty::Vec2(d), Ty::Int | Ty::Num) | (Ty::Int | Ty::Num, Ty::Vec2(d)) => Ty::Vec2(*d),
                (Ty::Solid(_), Ty::Int | Ty::Num) | (Ty::Int | Ty::Num, Ty::Solid(_)) => {
                    self.err_help(
                        "E4001",
                        format!("cannot multiply `{lt}` and `{rt}`"),
                        "solids cannot be multiplied by a number: use `scale(s, by: 2)` to resize, or `move`/`rotate` to reposition",
                        span,
                    );
                    Ty::Error
                }
                _ => {
                    self.err("E4001", format!("cannot multiply `{lt}` and `{rt}`"), span);
                    Ty::Error
                }
            },
            BinaryOp::Div => match (&lt, &rt) {
                (Ty::Int | Ty::Num, Ty::Int | Ty::Num) => Ty::Num,
                (Ty::Qty(d), Ty::Int | Ty::Num) => Ty::Qty(*d),
                (Ty::Qty(d1), Ty::Qty(d2)) => match d1.checked_div(*d2) {
                    Ok(d) => Ty::from_dim(d),
                    Err(_) => {
                        self.err("E4003", "dimension exponent out of range", span);
                        Ty::Error
                    }
                },
                (Ty::Vec3(d), Ty::Qty(q)) => match d.checked_div(*q) {
                    Ok(r) => Ty::Vec3(r),
                    Err(_) => {
                        self.err("E4003", "dimension exponent out of range", span);
                        Ty::Error
                    }
                },
                (Ty::Vec2(d), Ty::Qty(q)) => match d.checked_div(*q) {
                    Ok(r) => Ty::Vec2(r),
                    Err(_) => {
                        self.err("E4003", "dimension exponent out of range", span);
                        Ty::Error
                    }
                },
                (Ty::Vec3(d), Ty::Int | Ty::Num) => Ty::Vec3(*d),
                (Ty::Vec2(d), Ty::Int | Ty::Num) => Ty::Vec2(*d),
                (Ty::Int | Ty::Num, Ty::Solid(_)) => {
                    self.err_help(
                        "E4001",
                        format!("cannot divide `{lt}` by `{rt}`"),
                        "a number cannot be divided by a solid: there is no such operation; use `scale(s, by: 2)` to resize a solid",
                        span,
                    );
                    Ty::Error
                }
                (Ty::Solid(_), Ty::Int | Ty::Num) => {
                    self.err_help(
                        "E4001",
                        format!("cannot divide `{lt}` by `{rt}`"),
                        "solids cannot be divided by a number: use `scale(s, by: 0.5)` to shrink",
                        span,
                    );
                    Ty::Error
                }
                _ => {
                    self.err("E4001", format!("cannot divide `{lt}` by `{rt}`"), span);
                    Ty::Error
                }
            },
            BinaryOp::Rem => {
                if lt == rt {
                    lt
                } else {
                    self.err("E4001", "incompatible operands for `%`", span);
                    Ty::Error
                }
            }
            BinaryOp::And | BinaryOp::Or => {
                self.expect_type(&Ty::Bool, &lt, lhs);
                self.expect_type(&Ty::Bool, &rt, rhs);
                Ty::Bool
            }
            BinaryOp::Eq
            | BinaryOp::NotEq
            | BinaryOp::Lt
            | BinaryOp::Le
            | BinaryOp::Gt
            | BinaryOp::Ge => {
                if lt != rt
                    && !matches!(
                        (&lt, &rt),
                        (Ty::Int, Ty::Num)
                            | (Ty::Num, Ty::Int)
                            | (Ty::Qty(Dim::NUM), Ty::Num | Ty::Int)
                            | (Ty::Num | Ty::Int, Ty::Qty(Dim::NUM))
                    )
                {
                    self.err("E4001", format!("cannot compare `{lt}` with `{rt}`"), span);
                }
                Ty::Bool
            }
        }
    }

    fn check_call(&mut self, callee: &Expr, args: &[CallArg], span: Span) -> Ty {
        // Estrai nome funzione e argomento implicito UFCS se presente
        let (fn_name, ufcs_receiver): (String, Option<Ty>) = match &callee.kind {
            ExprKind::Ident(n) => (n.clone(), None),
            ExprKind::Field { target, field } => {
                let recv = self.check_expr(target);
                (field.name.clone(), Some(recv))
            }
            _ => {
                let _ = self.check_expr(callee);
                for a in args {
                    let _ = self.check_expr(&a.value);
                }
                return Ty::Error;
            }
        };

        let mut arg_tys = Vec::with_capacity(args.len() + usize::from(ufcs_receiver.is_some()));
        if let Some(ref recv) = ufcs_receiver {
            arg_tys.push((None, recv.clone(), None));
        }
        for a in args {
            let t = self.check_expr(&a.value);
            arg_tys.push((a.name.as_ref().map(|i| i.name.clone()), t, Some(&a.value)));
        }

        // Controllo firme builtin v1.2 (§9)
        match fn_name.as_str() {
            "box" => {
                if let Some((_, got, Some(expr))) = bound_arg(&fn_name, &arg_tys, "size")
                    && !matches!(
                        got,
                        Ty::Vec3(Dim::LENGTH) | Ty::Qty(Dim::LENGTH) | Ty::Error
                    )
                {
                    self.expect_type(&Ty::Vec3(Dim::LENGTH), got, expr);
                }
                Ty::Solid(SolidRole::Body)
            }
            "cylinder" | "sphere" | "circle" | "ngon" => {
                // `d`/`r` insieme o assenti: vincolo ONE_OF del registro (E5313).
                if matches!(fn_name.as_str(), "circle" | "ngon") {
                    Ty::Shape2
                } else {
                    Ty::Solid(SolidRole::Body)
                }
            }
            "extrude" | "revolve" => {
                if let Some((_, got, Some(expr))) = bound_arg(&fn_name, &arg_tys, "profile") {
                    self.expect_type(&Ty::Shape2, got, expr);
                }
                Ty::Solid(SolidRole::Body)
            }
            "torus" | "capsule" | "polyhedron" | "mesh" | "rounded_box" | "chamfer_box"
            | "hollow" | "standoff" | "rib" | "split" => Ty::Solid(SolidRole::Body),
            "offset" => {
                // overload per tipo: Solid -> Solid, Path2 -> Path2, altrimenti Shape2
                let operand = arg_tys
                    .iter()
                    .find(|(n, _, _)| n.is_none() || matches!(n.as_deref(), Some("shape")));
                match operand {
                    Some((_, Ty::Solid(_), _)) => Ty::Solid(SolidRole::Body),
                    Some((_, Ty::Path2, _)) => Ty::Path2,
                    _ => Ty::Shape2,
                }
            }
            "rect" | "ellipse" | "polygon" | "slot2d" | "round2" | "fillet2d" | "chamfer2d"
            | "minkowski2d" | "voronoi2d" | "hatch" | "text2d" | "project" => Ty::Shape2,
            "svg_path" => Ty::Path2,
            "slice" => {
                // overload: lista (l, from, to) oppure solido (s, z | plane)
                let operand = arg_tys
                    .iter()
                    .find(|(n, _, _)| n.is_none() || matches!(n.as_deref(), Some("l" | "s")));
                match operand {
                    Some((_, Ty::List(inner), _)) => Ty::List(inner.clone()),
                    _ => Ty::Shape2,
                }
            }
            "hole" | "slot" | "pocket" | "counterbore" | "countersink" | "screw_hole"
            | "nut_trap" | "heat_insert_hole" | "cutter" => {
                if let Some((_, got, Some(expr))) =
                    arg_tys.iter().find(|(n, _, _)| n.as_deref() == Some("fit"))
                {
                    self.expect_type(&Ty::Fit, got, expr);
                }
                Ty::Solid(SolidRole::Void)
            }
            "drill" | "cut_at" => {
                if let Some((_, got, Some(expr))) =
                    arg_tys.iter().find(|(n, _, _)| n.as_deref() == Some("fit"))
                {
                    self.expect_type(&Ty::Fit, got, expr);
                }
                Ty::Solid(SolidRole::Body)
            }
            "move" | "rotate" | "rotate_about" | "scale" | "mirror" | "symmetric" | "to_frame"
            | "attach" | "place_on" | "ground" | "rotate_to" | "look_at" | "trim"
            | "with_anchor" | "instances" | "linear_pattern" | "grid_pattern" | "polar_pattern" => {
                let param = if matches!(fn_name.as_str(), "attach" | "place_on") {
                    "child"
                } else if fn_name == "instances" {
                    "target"
                } else {
                    "s"
                };
                bound_arg(&fn_name, &arg_tys, param)
                    .map(|(_, t, _)| t.clone())
                    .unwrap_or(Ty::Error)
            }
            "anchors" => Ty::List(Box::new(Ty::Str)),
            "has_anchor" => Ty::Bool,
            "union" | "hull" | "intersection" => {
                if fn_name == "hull"
                    && let Some((_, Ty::List(inner), _)) = arg_tys.first()
                    && matches!(**inner, Ty::Vec3(_))
                {
                    if let Some((_, _, Some(expr))) = bound_arg(&fn_name, &arg_tys, "l") {
                        self.check_point_units(expr);
                    }
                    Ty::Solid(SolidRole::Body)
                } else if let Some((_, Ty::List(inner), _)) = arg_tys.first() {
                    (**inner).clone()
                } else {
                    Ty::Solid(SolidRole::Body)
                }
            }
            "path" | "spline" => {
                if let Some((_, _, Some(expr))) = bound_arg(&fn_name, &arg_tys, "points") {
                    self.check_point_units(expr);
                }
                path_ty(&arg_tys)
            }
            "sweep" => {
                if let Some((_, got, Some(expr))) = bound_arg(&fn_name, &arg_tys, "profile") {
                    self.expect_type(&Ty::Shape2, got, expr);
                }
                if let Some((_, got, Some(expr))) = bound_arg(&fn_name, &arg_tys, "path")
                    && !matches!(got, Ty::Path2 | Ty::Path3 | Ty::Error)
                {
                    self.err(
                        "E4010",
                        format!("expected `Path2` or `Path3`, found `{got}`"),
                        expr.span,
                    );
                }
                Ty::Solid(SolidRole::Body)
            }
            "loft" => Ty::Solid(SolidRole::Body),
            "pipe" => {
                if let Some((_, got, Some(expr))) = bound_arg(&fn_name, &arg_tys, "path")
                    && !matches!(got, Ty::Path2 | Ty::Path3 | Ty::Error)
                {
                    self.err(
                        "E4010",
                        format!("expected `Path2` or `Path3`, found `{got}`"),
                        expr.span,
                    );
                }
                Ty::Solid(SolidRole::Body)
            }
            "field_sphere"
            | "field_box"
            | "field_cylinder"
            | "field_torus"
            | "field_capsule"
            | "field_plane"
            | "field_noise"
            | "field_worley"
            | "field_ellipsoid"
            | "field_cone"
            | "field_tube"
            | "path_pattern"
            | "scatter"
            | "smooth_union"
            | "smooth_intersection"
            | "smooth_difference"
            | "field_from_solid"
            | "edges"
            | "clip"
            | "cut_plane"
            | "inflate"
            | "crease"
            | "pinch"
            | "metaball"
            | "skin_path"
            | "field_skeleton"
            | "curve_deform" => Ty::Field,
            "rgb" | "hex" | "mix" | "oklch" => Ty::Color,
            "palette" => Ty::List(Box::new(Ty::Color)),
            "paint" | "material" | "paint_decal" | "paint_where" | "gradient"
            | "paint_by_normal" | "paint_cavity" | "paint_curvature" | "paint_noise"
            | "paint_worley" => {
                if matches!(arg_tys.first(), Some((_, Ty::Field, _))) {
                    Ty::Field
                } else {
                    Ty::Solid(SolidRole::Body)
                }
            }
            "field_to_solid" | "blend" | "refine" | "smooth" | "simplify" | "remesh"
            | "thicken" | "fillet" | "variable_fillet" | "patch" | "thread" | "heightmap"
            | "fill_hole" | "cap" | "repair_mesh" | "bridge" | "wrap" | "minkowski"
            | "mate_coaxial" | "mate_coplanar" | "lattice" | "displace" | "chamfer" | "draft" => {
                Ty::Solid(SolidRole::Body)
            }
            "separate_components" => Ty::List(Box::new(Ty::Solid(SolidRole::Body))),
            "check_interferences" => {
                let mut fields = std::collections::BTreeMap::new();
                fields.insert("a".into(), Ty::Int);
                fields.insert("b".into(), Ty::Int);
                fields.insert("volume".into(), Ty::VOLUME);
                Ty::List(Box::new(Ty::Record(fields)))
            }
            "armature" => Ty::Record(std::collections::BTreeMap::from([(
                "bones".into(),
                Ty::List(Box::new(Ty::Error)),
            )])),
            "twist" | "taper" | "bend" | "shear" | "wave" | "grow" | "shrink" | "ffd" | "warp"
            | "pose" | "panel_cut" | "groove_along" | "emboss" | "engrave" | "stamp"
            | "hex_pattern" | "spherical_pattern" => {
                if matches!(arg_tys.first(), Some((_, Ty::Field, _))) {
                    Ty::Field
                } else {
                    Ty::Solid(SolidRole::Body)
                }
            }
            "scatter_surface" => Ty::List(Box::new(Ty::Frame)),
            "surface_pattern" => {
                if matches!(arg_tys.get(1), Some((_, Ty::Field, _))) {
                    Ty::Field
                } else {
                    Ty::Solid(SolidRole::Body)
                }
            }
            "arc" => Ty::Path2,
            "helix" => Ty::Path3,
            "reverse" => match arg_tys.first() {
                Some((_, Ty::List(el), _)) => Ty::List(el.clone()),
                Some((_, Ty::Path3, _)) => Ty::Path3,
                _ => Ty::Path2,
            },
            "resample" | "trim_path" | "offset_path" => match arg_tys.first() {
                Some((_, Ty::Path3, _)) => Ty::Path3,
                _ => Ty::Path2,
            },
            "split_path" => {
                let pty = match arg_tys.first() {
                    Some((_, Ty::Path3, _)) => Ty::Path3,
                    _ => Ty::Path2,
                };
                Ty::List(Box::new(pty))
            }
            "point_at" => match arg_tys.first() {
                Some((_, Ty::Path3, _)) => Ty::Vec3(Dim::LENGTH),
                _ => Ty::Vec2(Dim::LENGTH),
            },
            "tangent_at" => match arg_tys.first() {
                Some((_, Ty::Path3, _)) => Ty::Vec3(Dim::NUM),
                _ => Ty::Vec2(Dim::NUM),
            },
            "path_length" => Ty::LENGTH,
            "bbox" => Ty::BBox,
            "anchor" | "frame" | "shift" => Ty::Frame,
            "volume" | "overlap_volume" => Ty::VOLUME,
            "area" => Ty::AREA,
            "mass" => Ty::MASS,
            "min_distance" | "distance_between" | "min_wall" | "fit_gap" | "hole_comp"
            | "process_capability" | "target" => Ty::LENGTH,
            "section_area" => Ty::AREA,
            "project_path" => Ty::Path3,
            "center_of_mass" => Ty::Vec3(Dim::LENGTH),
            "no_overlap" | "contains" | "intersects" | "in_tol" => Ty::Bool,
            "component_count" | "floor" | "ceil" | "round" | "sign" | "len" => Ty::Int,
            "closest_point" => Ty::Record(std::collections::BTreeMap::from([
                ("point".into(), Ty::Vec3(Dim::LENGTH)),
                ("distance".into(), Ty::LENGTH),
                ("signed_distance".into(), Ty::LENGTH),
                ("normal".into(), Ty::Vec3(Dim::NUM)),
            ])),
            "ray_cast" => Ty::Record(std::collections::BTreeMap::from([
                ("hit".into(), Ty::Bool),
                ("distance".into(), Ty::LENGTH),
                ("point".into(), Ty::Vec3(Dim::LENGTH)),
                ("normal".into(), Ty::Vec3(Dim::NUM)),
            ])),
            "inertia_tensor" => Ty::Record(std::collections::BTreeMap::from([
                ("mass".into(), Ty::Num),
                ("volume".into(), Ty::VOLUME),
                ("center_of_mass".into(), Ty::Vec3(Dim::LENGTH)),
                ("Ixx".into(), Ty::Num),
                ("Iyy".into(), Ty::Num),
                ("Izz".into(), Ty::Num),
                ("Ixy".into(), Ty::Num),
                ("Ixz".into(), Ty::Num),
                ("Iyz".into(), Ty::Num),
            ])),
            "balance_check" => Ty::Record(std::collections::BTreeMap::from([
                ("balanced".into(), Ty::Bool),
                ("center_of_mass".into(), Ty::Vec3(Dim::LENGTH)),
                ("projected_com".into(), Ty::Vec2(Dim::LENGTH)),
                ("margin".into(), Ty::LENGTH),
                ("support_area".into(), Ty::AREA),
            ])),
            "tol" => {
                let has_pm = arg_tys.iter().any(|(n, _, _)| n.as_deref() == Some("pm"));
                let has_plus_minus = arg_tys
                    .iter()
                    .any(|(n, _, _)| matches!(n.as_deref(), Some("plus" | "minus")));
                if has_pm && has_plus_minus {
                    self.err(
                        "E4051",
                        "`tol` cannot combine `pm` with `plus` or `minus`",
                        span,
                    );
                }
                Ty::Dim
            }
            "fastener" => {
                if let Some((_, _, Some(expr))) = arg_tys.first()
                    && let ExprKind::Str(ref sz) = expr.kind
                    && !FASTENER_SIZES.contains(&sz.as_str())
                {
                    self.err(
                        "E4020",
                        format!(
                            "unknown fastener size `{sz}`; supported: {}",
                            FASTENER_SIZES.join(", ")
                        ),
                        expr.span,
                    );
                }
                let mut f = BTreeMap::new();
                for k in [
                    "d",
                    "clear_close",
                    "clear_normal",
                    "clear_loose",
                    "head_d",
                    "head_h",
                    "nut_af",
                    "nut_h",
                    "tap_d",
                    "insert_d",
                    "insert_depth",
                ] {
                    f.insert(k.to_string(), Ty::LENGTH);
                }
                Ty::Record(f)
            }
            "box_with_lid" => {
                let mut f = BTreeMap::new();
                f.insert("base".to_string(), Ty::Solid(SolidRole::Body));
                f.insert("lid".to_string(), Ty::Solid(SolidRole::Body));
                f.insert("lid_closed".to_string(), Ty::Solid(SolidRole::Body));
                Ty::Record(f)
            }
            "vec2" | "vec3" => {
                let d = arg_tys
                    .iter()
                    .find_map(|(_, t, _)| match t {
                        Ty::Qty(dim) => Some(*dim),
                        _ => None,
                    })
                    .unwrap_or(Dim::NUM);
                if fn_name == "vec2" {
                    Ty::Vec2(d)
                } else {
                    Ty::Vec3(d)
                }
            }
            "dot" => match (arg_tys.first(), arg_tys.get(1)) {
                (
                    Some((_, Ty::Vec2(a) | Ty::Vec3(a), _)),
                    Some((_, Ty::Vec2(b) | Ty::Vec3(b), _)),
                ) => a.checked_mul(*b).map_or(Ty::Error, Ty::from_dim),
                _ => Ty::Num,
            },
            "norm" | "distance" => match arg_tys.first() {
                Some((_, Ty::Vec2(d) | Ty::Vec3(d), _)) => Ty::from_dim(*d),
                _ => Ty::Num,
            },
            "sin" | "cos" | "tan" | "rand" => Ty::Num,
            "asin" | "acos" | "atan" | "atan2" | "angle_between" => Ty::ANGLE,
            "str" => Ty::Str,
            "min" | "max" if matches!(arg_tys.first(), Some((_, Ty::Vec2(_) | Ty::Vec3(_), _))) => {
                match arg_tys.first() {
                    Some((_, Ty::Vec2(d) | Ty::Vec3(d), _)) => Ty::from_dim(*d),
                    _ => Ty::Error,
                }
            }
            "concat" | "sort"
                if matches!(arg_tys.first(), Some((_, Ty::Vec2(_) | Ty::Vec3(_), _))) =>
            {
                match arg_tys.first() {
                    Some((_, Ty::Vec2(d) | Ty::Vec3(d), _)) => Ty::List(Box::new(Ty::from_dim(*d))),
                    _ => Ty::Error,
                }
            }
            "min" | "max" if matches!(arg_tys.first(), Some((_, Ty::List(_), _))) => {
                match arg_tys.first() {
                    Some((_, Ty::List(inner), _)) => (**inner).clone(),
                    _ => Ty::Error,
                }
            }
            "concat" | "sort" => arg_tys
                .first()
                .map(|(_, t, _)| t.clone())
                .unwrap_or(Ty::Error),
            "flatten" => match arg_tys.first() {
                Some((_, Ty::List(inner), _)) => match &**inner {
                    Ty::List(t) => Ty::List(t.clone()),
                    other => Ty::List(Box::new(other.clone())),
                },
                _ => Ty::Error,
            },
            "zip" | "enumerate" => Ty::List(Box::new(Ty::List(Box::new(Ty::Error)))),
            "polar" => match arg_tys.first() {
                Some((_, Ty::Qty(d), _)) => Ty::Vec2(*d),
                _ => Ty::Error,
            },
            "cylindrical" => match arg_tys.first() {
                Some((_, Ty::Qty(d), _)) => Ty::Vec3(*d),
                _ => Ty::Error,
            },
            "abs" | "min" | "max" | "clamp" | "round_to" | "lerp" => arg_tys
                .first()
                .map(|(_, t, _)| t.clone())
                .unwrap_or(Ty::Num),
            "range" | "linspace" => {
                let elem = arg_tys
                    .first()
                    .map(|(_, t, _)| t.clone())
                    .unwrap_or(Ty::LENGTH);
                Ty::List(Box::new(elem))
            }
            _ => {
                if let Some(sig) = self.fns.get(&fn_name).cloned() {
                    sig.ret
                } else {
                    Ty::Error
                }
            }
        }
    }
}

/// `path`/`spline`: `Path3` se i punti sono `Vec3`, altrimenti `Path2`.
fn path_ty(arg_tys: &[(Option<String>, Ty, Option<&Expr>)]) -> Ty {
    match arg_tys.first() {
        Some((_, Ty::List(inner), _)) if matches!(**inner, Ty::Vec3(_)) => Ty::Path3,
        _ => Ty::Path2,
    }
}

/// Argomento che la firma del registro assegna al parametro `param`, con le stesse regole
/// dei builtin (i posizionali si contano fra i soli posizionali). `None` se la chiamata non
/// si lega: l'errore lo darà l'evaluator (E5311, E5312, E5313, E5315).
fn bound_arg<'a, 'e>(
    fn_name: &str,
    arg_tys: &'a [(Option<String>, Ty, Option<&'e Expr>)],
    param: &str,
) -> Option<&'a (Option<String>, Ty, Option<&'e Expr>)> {
    let sig = sloth_builtins::find(fn_name)?;
    let idx = sig.params?.iter().position(|p| p.name == param)?;
    let names: Vec<Option<&str>> = arg_tys.iter().map(|(n, _, _)| n.as_deref()).collect();
    let slots = sloth_builtins::bind_any(fn_name, &names).ok()?;
    let ai = (*slots.get(idx)?)?;
    arg_tys.get(ai)
}
