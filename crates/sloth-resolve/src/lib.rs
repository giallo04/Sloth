// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Risoluzione simboli, moduli stdlib, UFCS e controllo cicli di ricorsione (M-04, v1.2).

pub mod builtins;
pub mod symbol;

pub use symbol::{ScopeId, Symbol, SymbolId, SymbolKind, SymbolTable};

use builtins::{ENCLOSURE_EXPORTS, FASTENERS_EXPORTS, PRELUDE_BUILTINS, is_callable_builtin};
use sloth_diag::{Diagnostic, SourceFile};
use sloth_syntax::ast::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub struct ResolveOutput {
    pub table: SymbolTable,
    pub diagnostics: Vec<Diagnostic>,
}

pub fn resolve(file: &SourceFile, module: &Module) -> ResolveOutput {
    let mut r = Resolver {
        f: file,
        table: SymbolTable::new(),
        cur_scope: ScopeId(0),
        diags: Vec::new(),
        call_graph: BTreeMap::new(),
        current_fn: None,
        exportable_lower: HashMap::new(),
    };

    for &b in PRELUDE_BUILTINS {
        let _ = r.table.define(ScopeId(0), b, SymbolKind::Builtin, None);
    }

    r.resolve_module(module);
    r.check_recursion();

    ResolveOutput {
        table: r.table,
        diagnostics: r.diags,
    }
}

struct Resolver<'a> {
    f: &'a SourceFile,
    table: SymbolTable,
    cur_scope: ScopeId,
    diags: Vec<Diagnostic>,
    call_graph: BTreeMap<String, BTreeSet<String>>,
    current_fn: Option<String>,
    exportable_lower: HashMap<String, String>,
}

impl<'a> Resolver<'a> {
    fn diag_span(&self, s: Span) -> sloth_diag::Span {
        self.f.span(s.start as u32, s.end as u32)
    }

    fn err(&mut self, code: &str, msg: impl Into<String>, span: Span) {
        self.diags
            .push(Diagnostic::new(code, msg, self.diag_span(span)));
    }

    fn push_scope(&mut self) {
        self.cur_scope = self.table.new_scope(Some(self.cur_scope));
    }

    fn pop_scope(&mut self) {
        if let Some(parent) = self.table.scopes[self.cur_scope.0 as usize].parent {
            self.cur_scope = parent;
        }
    }

    fn define(&mut self, name: String, kind: SymbolKind, span: Option<Span>) -> Option<SymbolId> {
        let is_prelude = PRELUDE_BUILTINS.contains(&name.as_str());
        if let Some(sp) = span {
            // M-51b: solo `fn`/`part`/`assembly`/`plate` non possono avere il nome di un builtin.
            if is_prelude
                && matches!(
                    kind,
                    SymbolKind::Fn | SymbolKind::Part | SymbolKind::Assembly | SymbolKind::Plate
                )
            {
                self.err(
                    "E3005",
                    format!("cannot redefine prelude symbol `{name}`"),
                    sp,
                );
                return None;
            }
            let existing = self.table.scopes[self.cur_scope.0 as usize]
                .bindings
                .get(&name)
                .copied();
            let shadows_builtin = is_prelude
                && existing.is_some_and(|e| self.table.get(e).kind == SymbolKind::Builtin);
            if existing.is_some() && !shadows_builtin {
                let code = if self.cur_scope == ScopeId(0) {
                    "E3003"
                } else {
                    "E3004"
                };
                self.err(code, format!("duplicate symbol `{name}`"), sp);
                return None;
            }
        }
        if is_prelude && span.is_some() {
            return Some(self.table.define_shadow(self.cur_scope, name, kind, span));
        }
        self.table.define(self.cur_scope, name, kind, span).ok()
    }

    fn lookup(&self, name: &str) -> Option<SymbolId> {
        self.table.lookup(self.cur_scope, name)
    }

    fn is_callable(&self, name: &str) -> bool {
        self.table.lookup_callable(self.cur_scope, name).is_some() || is_callable_builtin(name)
    }

    fn resolve_module(&mut self, module: &Module) {
        // Pass 1: registra fn, part, assembly, plate (order-independent)
        for item in &module.items {
            match &item.kind {
                ItemKind::Fn { name, .. } => {
                    self.define(name.name.clone(), SymbolKind::Fn, Some(name.span));
                    self.call_graph.entry(name.name.clone()).or_default();
                }
                ItemKind::Part { name, .. } => {
                    self.check_case_collision(&name.name, name.span);
                    self.define(name.name.clone(), SymbolKind::Part, Some(name.span));
                    self.call_graph.entry(name.name.clone()).or_default();
                }
                ItemKind::Assembly { name, .. } => {
                    self.check_case_collision(&name.name, name.span);
                    self.define(name.name.clone(), SymbolKind::Assembly, Some(name.span));
                    self.call_graph.entry(name.name.clone()).or_default();
                }
                ItemKind::Plate { name, .. } => {
                    self.check_case_collision(&name.name, name.span);
                    self.define(name.name.clone(), SymbolKind::Plate, Some(name.span));
                    self.call_graph.entry(name.name.clone()).or_default();
                }
                _ => {}
            }
        }

        // Pass 2: valuta use, param, const in ordine dall'alto e risolvi corpi
        for item in &module.items {
            match &item.kind {
                ItemKind::Use { source, target } => self.resolve_use(source, target, item.span),
                ItemKind::Meta { fields } | ItemKind::Process { fields } => {
                    for (_, v) in fields {
                        self.resolve_expr(v);
                    }
                }
                ItemKind::Param {
                    name,
                    default,
                    range,
                    ..
                } => {
                    self.resolve_expr(default);
                    if let Some(r) = range {
                        self.resolve_expr(&r.expr);
                        if let Some(st) = &r.step {
                            self.resolve_expr(st);
                        }
                    }
                    self.define(name.name.clone(), SymbolKind::Param, Some(name.span));
                }
                ItemKind::Const { name, value, .. } => {
                    self.resolve_expr(value);
                    self.define(name.name.clone(), SymbolKind::Const, Some(name.span));
                }
                ItemKind::Fn {
                    name, params, body, ..
                }
                | ItemKind::Part { name, params, body } => {
                    self.current_fn = Some(name.name.clone());
                    self.push_scope();
                    for p in params {
                        if let Some(def) = &p.default {
                            self.resolve_expr(def);
                        }
                        self.define(p.name.name.clone(), SymbolKind::FnParam, Some(p.name.span));
                    }
                    self.resolve_block(body);
                    self.pop_scope();
                    self.current_fn = None;
                }
                ItemKind::Assembly { stmts, .. } | ItemKind::Plate { stmts, .. } => {
                    self.push_scope();
                    for s in stmts {
                        self.resolve_stmt(s);
                    }
                    self.pop_scope();
                }
                ItemKind::TopStmt(stmt) => self.resolve_stmt(stmt),
            }
        }
    }

    fn check_case_collision(&mut self, name: &str, span: Span) {
        let lower = name.to_ascii_lowercase();
        if let Some(prev) = self.exportable_lower.get(&lower)
            && prev != name
        {
            self.err(
                "E3006",
                format!("exportable items `{prev}` and `{name}` differ only in ASCII case"),
                span,
            );
        } else {
            self.exportable_lower.insert(lower, name.to_string());
        }
    }

    fn resolve_use(&mut self, source: &UseSource, target: &UseTarget, span: Span) {
        if let UseSource::StdPath(segs) = source
            && segs.len() == 2
            && segs[0].name == "std"
        {
            let exports: Option<&[&str]> = match segs[1].name.as_str() {
                "fasteners" => Some(FASTENERS_EXPORTS),
                "enclosure" => Some(ENCLOSURE_EXPORTS),
                "core" | "shapes" | "ops" | "features" | "measure" | "tolerance" | "pattern" => {
                    Some(&[])
                }
                other => {
                    self.err(
                        "E3403",
                        format!("unknown standard library module `std::{other}`"),
                        span,
                    );
                    return;
                }
            };
            if let Some(list) = exports {
                match target {
                    UseTarget::Glob => {
                        for &sym in list {
                            self.define(sym.to_string(), SymbolKind::Builtin, None);
                        }
                    }
                    UseTarget::List(wanted) => {
                        for w in wanted {
                            if list.contains(&w.name.as_str()) {
                                self.define(w.name.clone(), SymbolKind::Builtin, None);
                            } else {
                                self.err(
                                    "E3001",
                                    format!(
                                        "symbol `{}` not found in `std::{}`",
                                        w.name, segs[1].name
                                    ),
                                    w.span,
                                );
                            }
                        }
                    }
                    UseTarget::Alias(a) => {
                        self.define(a.name.clone(), SymbolKind::Import, Some(a.span));
                    }
                    UseTarget::Module => {
                        self.define(segs[1].name.clone(), SymbolKind::Import, Some(segs[1].span));
                    }
                }
            }
        }
    }

    fn resolve_block(&mut self, block: &Block) {
        self.push_scope();
        for s in &block.stmts {
            self.resolve_stmt(s);
        }
        if let Some(tail) = &block.tail {
            self.resolve_expr(tail);
        }
        self.pop_scope();
    }

    fn resolve_stmt(&mut self, stmt: &Stmt) {
        match &stmt.kind {
            StmtKind::Let { name, value, .. } => {
                self.resolve_expr(value);
                self.define(name.name.clone(), SymbolKind::Local, Some(name.span));
            }
            StmtKind::Assert { cond, msg } | StmtKind::Expect { cond, msg } => {
                self.resolve_expr(cond);
                self.resolve_expr(msg);
            }
            StmtKind::Assume { text } => self.resolve_expr(text),
            StmtKind::Inspect { label, value } => {
                self.resolve_expr(label);
                self.resolve_expr(value);
            }
            StmtKind::Print { fields } => {
                for (_, v) in fields {
                    self.resolve_expr(v);
                }
            }
            StmtKind::Instance { name, expr } => {
                self.resolve_expr(expr);
                self.define(name.name.clone(), SymbolKind::Local, Some(name.span));
            }
            StmtKind::Place { expr, copies } => {
                self.resolve_expr(expr);
                if let Some(c) = copies {
                    self.resolve_expr(c);
                }
            }
        }
    }

    fn resolve_expr(&mut self, expr: &Expr) {
        match &expr.kind {
            ExprKind::Int(_)
            | ExprKind::Num(_)
            | ExprKind::Quantity { .. }
            | ExprKind::Bool(_)
            | ExprKind::Str(_)
            | ExprKind::ColorLit(_)
            | ExprKind::Table(_)
            | ExprKind::Error => {}
            ExprKind::Ident(name) => {
                if let Some(id) = self.lookup(name) {
                    self.table.resolutions.insert(expr.span.start as u32, id);
                } else {
                    self.report_undefined(name, expr.span, false);
                }
            }
            ExprKind::Path(segs) => {
                if let Some(first) = segs.first() {
                    if let Some(id) = self.lookup(&first.name) {
                        self.table.resolutions.insert(first.span.start as u32, id);
                    } else {
                        self.report_undefined(&first.name, first.span, false);
                    }
                }
            }
            ExprKind::List(elems) => {
                for e in elems {
                    self.resolve_expr(e);
                }
            }
            ExprKind::Record(fields) => {
                for (_, v) in fields {
                    self.resolve_expr(v);
                }
            }
            ExprKind::RecordUpdate { base, fields } => {
                self.resolve_expr(base);
                for (_, v) in fields {
                    self.resolve_expr(v);
                }
            }
            ExprKind::Unary { expr: inner, .. } => self.resolve_expr(inner),
            ExprKind::Binary { lhs, rhs, .. }
            | ExprKind::Range {
                start: lhs,
                end: rhs,
                ..
            } => {
                self.resolve_expr(lhs);
                self.resolve_expr(rhs);
            }
            ExprKind::Call { callee, args } => {
                match &callee.kind {
                    ExprKind::Ident(fn_name) => {
                        if let Some(id) = self.table.lookup_callable(self.cur_scope, fn_name) {
                            self.table.resolutions.insert(callee.span.start as u32, id);
                            if let Some(ref caller) = self.current_fn
                                && self.call_graph.contains_key(fn_name)
                            {
                                self.call_graph
                                    .entry(caller.clone())
                                    .or_default()
                                    .insert(fn_name.clone());
                            }
                        } else if !is_callable_builtin(fn_name) {
                            // M-61c: una variabile che contiene una funzione (lambda) e' chiamabile.
                            if let Some(id) = self.table.lookup(self.cur_scope, fn_name) {
                                self.table.resolutions.insert(callee.span.start as u32, id);
                            } else {
                                self.report_undefined(fn_name, callee.span, true);
                            }
                        }
                    }
                    // UFCS: `x.f(a)` -> risolve `x` e verifica che `f` sia una funzione in scope
                    ExprKind::Field { target, field } => {
                        self.resolve_expr(target);
                        if let Some(id) = self.table.lookup_callable(self.cur_scope, &field.name) {
                            self.table.resolutions.insert(field.span.start as u32, id);
                        }
                        if !self.is_callable(&field.name) {
                            self.report_undefined(&field.name, field.span, true);
                        } else if let Some(ref caller) = self.current_fn
                            && self.call_graph.contains_key(&field.name)
                        {
                            self.call_graph
                                .entry(caller.clone())
                                .or_default()
                                .insert(field.name.clone());
                        }
                    }
                    _ => self.resolve_expr(callee),
                }
                for a in args {
                    self.resolve_expr(&a.value);
                }
            }
            ExprKind::Field { target, .. } => self.resolve_expr(target),
            ExprKind::Index { target, index } => {
                self.resolve_expr(target);
                self.resolve_expr(index);
            }
            ExprKind::If {
                cond,
                then_block,
                else_branch,
            } => {
                self.resolve_expr(cond);
                self.resolve_block(then_block);
                if let Some(eb) = else_branch {
                    self.resolve_expr(eb);
                }
            }
            ExprKind::For {
                binds,
                filter,
                body,
            } => {
                self.push_scope();
                for b in binds {
                    self.resolve_expr(&b.iter);
                    if let Some(ix) = &b.index {
                        self.define(ix.name.clone(), SymbolKind::ForVar, Some(ix.span));
                    }
                    self.define(b.var.name.clone(), SymbolKind::ForVar, Some(b.var.span));
                }
                if let Some(flt) = filter {
                    self.resolve_expr(flt);
                }
                self.resolve_block(body);
                self.pop_scope();
            }
            ExprKind::Block(b) => self.resolve_block(b),
            ExprKind::Soft { k, body } => {
                self.resolve_expr(k);
                self.resolve_block(body);
            }
            ExprKind::Hard(body) => self.resolve_block(body),
            ExprKind::Sym { body, .. } => self.resolve_block(body),
            ExprKind::Match { scrutinee, arms } => {
                self.resolve_expr(scrutinee);
                for arm in arms {
                    self.push_scope();
                    for p in &arm.pats {
                        if let sloth_syntax::ast::PatternKind::Bind(id) = &p.kind {
                            self.define(id.name.clone(), SymbolKind::Param, Some(id.span));
                        }
                    }
                    if let Some(g) = &arm.guard {
                        self.resolve_expr(g);
                    }
                    self.resolve_expr(&arm.body);
                    self.pop_scope();
                }
            }
            ExprKind::Lambda { params, body } => {
                self.push_scope();
                for p in params {
                    self.define(p.name.name.clone(), SymbolKind::Param, Some(p.name.span));
                }
                self.resolve_expr(body);
                self.pop_scope();
            }
        }
    }

    fn report_undefined(&mut self, name: &str, span: Span, is_call: bool) {
        let code = if is_call { "E3002" } else { "E3001" };
        let mut best: Option<(usize, String)> = None;
        for cand in self.table.visible_names(self.cur_scope) {
            let d = levenshtein(name, cand);
            if d <= 2 && best.as_ref().is_none_or(|(bd, _)| d < *bd) {
                best = Some((d, cand.to_string()));
            }
        }
        let mut diag = Diagnostic::new(
            code,
            format!(
                "undefined {} `{name}`",
                if is_call { "function" } else { "name" }
            ),
            self.diag_span(span),
        );
        if name == "difference" {
            diag = diag.with_help("use `-` or `a - union([...])` instead of `difference()`");
        } else if name == "translate" {
            diag = diag.with_help("use `move(solid, [x, y, z])` instead of `translate`");
        } else if let Some((_, suggestion)) = best {
            let fix = Diagnostic::machine_fix(
                format!("replace with `{suggestion}`"),
                &self.f.name,
                span.start as u32,
                span.end as u32,
                suggestion.clone(),
            );
            diag = diag
                .with_help(format!("did you mean `{suggestion}`?"))
                .with_fix(fix);
        }
        self.diags.push(diag);
    }

    /// Verifica l'aciclicità del grafo delle chiamate (§7.1, ADR-05 -> E3101).
    fn check_recursion(&mut self) {
        let nodes: Vec<String> = self.call_graph.keys().cloned().collect();
        for start in &nodes {
            let mut visited = BTreeSet::new();
            let mut path = vec![start.clone()];
            if self.find_cycle(start, start, &mut visited, &mut path) {
                let sp = self
                    .table
                    .lookup(ScopeId(0), start)
                    .and_then(|id| self.table.get(id).decl_span)
                    .unwrap_or(Span::new(0, 0));
                self.err(
                    "E3101",
                    format!("recursion is forbidden in Sloth: {}", path.join(" -> ")),
                    sp,
                );
                break;
            }
        }
    }

    fn find_cycle(
        &self,
        start: &str,
        cur: &str,
        visited: &mut BTreeSet<String>,
        path: &mut Vec<String>,
    ) -> bool {
        let Some(callees) = self.call_graph.get(cur) else {
            return false;
        };
        for next in callees {
            if next == start {
                path.push(next.clone());
                return true;
            }
            if visited.insert(next.clone()) {
                path.push(next.clone());
                if self.find_cycle(start, next, visited, path) {
                    return true;
                }
                path.pop();
            }
        }
        false
    }
}

fn levenshtein(a: &str, b: &str) -> usize {
    let b_chars: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b_chars.len()).collect();
    for (i, ac) in a.chars().enumerate() {
        let mut cur = vec![i + 1];
        for (j, &bc) in b_chars.iter().enumerate() {
            let cost = usize::from(ac != bc);
            cur.push((prev[j + 1] + 1).min(cur[j] + 1).min(prev[j] + cost));
        }
        prev = cur;
    }
    prev[b_chars.len()]
}
