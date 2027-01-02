// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Unità implicite di `sloth 2.0;` (RFC A1).
//!
//! Il passo raccoglie i vincoli dimensionali (union-find sui valori numerici), li risolve e
//! riscrive l'AST: i letterali nudi diventano quantità (`5` -> `5mm`) e le espressioni di soli
//! numeri puri usate dove serve una grandezza diventano `espr * 1mm` (regola 7).
//! Type checker ed evaluator vedono quindi un modulo 1.x ordinario.

use sloth_builtins::Kind;
use sloth_diag::{Diagnostic, SourceFile};
use sloth_syntax::ast::*;
use sloth_units::{Dim, lookup_unit};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Dialetto del file che contiene un dato offset (dopo l'espansione degli `use "file"`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileDialect {
    pub id: usize,
    /// Vero nei file `sloth 2.0;`.
    pub implicit: bool,
    /// Unità di lunghezza implicita: `mm` oppure `cm`.
    pub length: &'static str,
}

/// Esito dell'inferenza: cosa riscrivere, per span, e gli errori.
#[derive(Debug, Default)]
pub struct Inferred {
    /// Letterali nudi che prendono un'unità.
    pub literals: HashMap<(usize, usize), &'static str>,
    /// Espressioni pure che vanno moltiplicate per `1<unità>`.
    pub wraps: HashMap<(usize, usize), &'static str>,
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Debug, Clone)]
enum Sh {
    S(usize),
    T(Vec<Sh>),
    L(Box<Sh>),
    R(BTreeMap<String, Sh>),
    /// Lambda: forme dei parametri e del risultato.
    F(Vec<Sh>, Box<Sh>),
    None,
}

#[derive(Debug, Clone)]
struct Var {
    parent: usize,
    dim: Option<Dim>,
    /// La dimensione viene da un suffisso o da un'annotazione, non da un uso.
    hard: bool,
    at: Option<Span>,
    name: Option<String>,
}

/// Espressione il cui valore nasce puro (o dipende dai fattori): può richiedere `* 1mm`.
#[derive(Debug, Clone, Copy)]
struct Node {
    span: Span,
    out: usize,
    /// `(a, b, è una divisione)`; `None` = sempre puro.
    prod: Option<(usize, usize, bool)>,
    /// Per vettore per scalare: quale fattore è la componente (0 = `a`). Non si incarta mai.
    component: Option<u8>,
}

#[derive(Clone)]
struct Binding {
    sh: Sh,
    file: usize,
    /// Nome intrinsecamente puro (variabile di un intervallo).
    pure: bool,
}

/// Parametri (nome, forma, ha un default) e risultato di una `fn` o di un `part`.
type Signature = (Vec<(String, Sh, bool)>, Sh);

struct Infer<'a> {
    f: &'a SourceFile,
    dialect: &'a dyn Fn(usize) -> FileDialect,
    /// Riga, nel file originale, di un offset del sorgente espanso.
    line_of: &'a dyn Fn(usize) -> u32,
    vars: Vec<Var>,
    nodes: Vec<Node>,
    lits: Vec<(Span, usize)>,
    /// (dichiarazione in un altro file, uso, nome, span dell'uso)
    links: Vec<(usize, usize, String, Span)>,
    scopes: Vec<HashMap<String, Binding>>,
    fns: HashMap<String, Signature>,
    reported: HashSet<String>,
    /// Componenti lette da un valore di forma ancora ignota (`v.x` in una lambda).
    proj: HashMap<usize, BTreeMap<String, Sh>>,
    diags: Vec<Diagnostic>,
}

/// Grandezza attesa da un parametro di un builtin, se determinata.
fn param_dim(func: &str, param: &str, kind: Kind) -> Option<Dim> {
    const L: Option<Dim> = Some(Dim::LENGTH);
    const A: Option<Dim> = Some(Dim::ANGLE);
    const N: Option<Dim> = Some(Dim::NUM);
    match (func, param) {
        ("move", "by")
        | ("scale", "center" | "pivot")
        | ("rotate" | "rotate_about", "pivot" | "center")
        | ("twist" | "taper" | "bend" | "shear" | "wave", "center")
        | ("attach", "offset")
        | ("place_on", "offset")
        | ("ffd" | "warp", "bounds")
        | ("box" | "rect" | "pocket" | "rounded_box" | "chamfer_box" | "field_box", "size")
        | ("ellipse", "size")
        | ("polygon", "points" | "holes")
        | ("slot", "w")
        | ("hole" | "counterbore" | "countersink" | "drill", "d")
        | ("hole_at", "at" | "d" | "depth")
        | ("drill", "at" | "depth")
        | ("cut_at", "at")
        | ("field_capsule" | "field_cone", "a" | "b")
        | ("field_tube", "radii")
        | ("pipe", "r_mid")
        | ("field_ellipsoid", "radii")
        | ("metaball", "points" | "radii")
        | ("field_skeleton", "nodes" | "radii")
        | ("in_tol" | "target", "d")
        | ("rotate_to", "about")
        | ("gradient", "p0" | "p1")
        | ("look_at", "target")
        | ("edges", "within_min" | "within_max")
        | ("frame", "origin")
        | ("shift", "by")
        | ("box_with_lid", "inner")
        | ("closest_point", "p")
        | ("ray_cast", "origin")
        | ("hull", "l")
        | ("path" | "spline" | "polyhedron", "points")
        | ("linear_pattern", "step")
        | ("loft", "at") => L,
        ("rotate", "by") => A,
        ("scale", "by")
        | ("taper", "scale_end")
        | ("polar_pattern" | "rotate_about", "axis")
        | ("look_at", "forward" | "up")
        | ("polyhedron", "faces")
        | ("field_skeleton", "edges")
        | ("paint_by_normal", "dir")
        | ("trim" | "mirror" | "clip" | "cut_plane" | "field_plane", "normal")
        | ("frame", "x" | "z")
        | ("path_pattern", "up")
        | ("ray_cast", "dir")
        | ("pipe", "r_at") => N,
        _ => match kind {
            Kind::Length | Kind::LengthList => L,
            Kind::Angle => A,
            Kind::Int | Kind::Num => N,
            _ => None,
        },
    }
}

/// Elementi di una lista, scritta per esteso o costruita.
fn entries(sh: &Sh) -> Vec<Sh> {
    match sh {
        Sh::T(x) => x.clone(),
        Sh::L(e) => vec![(**e).clone()],
        _ => Vec::new(),
    }
}

/// Grandezza fissata dal nome del campo in `process` e `print`.
fn field_dim(name: &str) -> Option<Dim> {
    match name {
        "nozzle" | "layer" | "hole_comp" | "capability" | "sag" | "plate_gap" | "build_volume"
        | "max_bridge" | "min_wall" => Some(Dim::LENGTH),
        "overhang" => Some(Dim::ANGLE),
        "density" | "max_colors" | "orient" => Some(Dim::NUM),
        _ => None,
    }
}

impl<'a> Infer<'a> {
    fn var(&mut self) -> usize {
        let i = self.vars.len();
        self.vars.push(Var {
            parent: i,
            dim: None,
            hard: false,
            at: None,
            name: None,
        });
        i
    }

    fn fixed(&mut self, d: Dim, hard: bool, at: Option<Span>) -> usize {
        let v = self.var();
        self.vars[v].dim = Some(d);
        self.vars[v].hard = hard;
        self.vars[v].at = at;
        v
    }

    fn find(&mut self, mut i: usize) -> usize {
        while self.vars[i].parent != i {
            self.vars[i].parent = self.vars[self.vars[i].parent].parent;
            i = self.vars[i].parent;
        }
        i
    }

    fn dim(&mut self, v: usize) -> Option<Dim> {
        let r = self.find(v);
        self.vars[r].dim
    }

    fn line(&self, s: Option<Span>) -> u32 {
        s.map_or(0, |s| (self.line_of)(s.start))
    }

    fn conflict(&mut self, name: String, a: (Dim, Option<Span>), b: (Dim, Option<Span>)) {
        if !self.reported.insert(name.clone()) {
            return;
        }
        let at = b.1.or(a.1).unwrap_or(Span::new(0, 0));
        if !(self.dialect)(at.start).implicit {
            return;
        }
        let msg = format!(
            "`{name}` is used both as {} (line {}) and as {} (line {}): add the unit or use two names",
            english(a.0),
            self.line(a.1),
            english(b.0),
            self.line(b.1),
        );
        let sp = self.f.span(at.start as u32, at.end as u32);
        self.diags.push(Diagnostic::new("E4016", msg, sp));
    }

    fn union(&mut self, a: usize, b: usize) {
        let (a, b) = (self.find(a), self.find(b));
        if a == b {
            return;
        }
        let (x, y) = (self.vars[a].clone(), self.vars[b].clone());
        if let (Some(dx), Some(dy)) = (x.dim, y.dim)
            && dx != dy
        {
            // Segnala solo se è coinvolto un nome il cui tipo viene dagli usi.
            let named = x
                .name
                .clone()
                .filter(|_| !x.hard)
                .or_else(|| y.name.clone().filter(|_| !y.hard));
            if let Some(n) = named {
                self.conflict(n, (dx, x.at), (dy, y.at));
            }
            return;
        }
        self.vars[b].parent = a;
        self.vars[a].dim = x.dim.or(y.dim);
        self.vars[a].hard = x.hard || y.hard;
        self.vars[a].at = x.at.or(y.at);
        self.vars[a].name = x.name.or(y.name);
    }

    fn unify(&mut self, a: &Sh, b: &Sh) {
        match (a, b) {
            (Sh::S(x), Sh::S(y)) => self.union(*x, *y),
            (Sh::T(x), Sh::T(y)) if x.len() == y.len() => {
                for (p, q) in x.iter().zip(y) {
                    self.unify(p, q);
                }
            }
            (Sh::T(x), Sh::L(e)) | (Sh::L(e), Sh::T(x)) => {
                for p in x {
                    self.unify(p, e);
                }
            }
            (Sh::L(x), Sh::L(y)) => self.unify(x, y),
            (Sh::F(p, r), Sh::F(q, t)) => {
                for (a, b) in p.iter().zip(q) {
                    self.unify(a, b);
                }
                self.unify(r, t);
            }
            (Sh::R(x), Sh::R(y)) => {
                for (k, v) in x {
                    if let Some(w) = y.get(k) {
                        self.unify(v, w);
                    }
                }
            }
            (Sh::S(v), Sh::T(x)) | (Sh::T(x), Sh::S(v)) => {
                for (name, sh) in self.proj.get(v).cloned().unwrap_or_default() {
                    if let Some(c) = ["x", "y", "z"].iter().position(|k| *k == name)
                        && let Some(y) = x.get(c)
                    {
                        self.unify(&sh, y);
                    }
                }
            }
            (Sh::S(v), Sh::R(m)) | (Sh::R(m), Sh::S(v)) => {
                for (name, sh) in self.proj.get(v).cloned().unwrap_or_default() {
                    if let Some(y) = m.get(&name) {
                        self.unify(&sh, y);
                    }
                }
            }
            _ => {}
        }
    }

    /// Posizione tipizzata: ogni foglia di `sh` ha grandezza `d`.
    fn demand(&mut self, sh: &Sh, d: Dim, at: Span, hard: bool) {
        match sh {
            Sh::S(v) => {
                let t = self.fixed(d, hard, Some(at));
                self.union(*v, t);
            }
            Sh::T(x) => {
                for p in x {
                    self.demand(p, d, at, hard);
                }
            }
            Sh::L(e) => self.demand(e, d, at, hard),
            Sh::R(m) => {
                for p in m.values() {
                    self.demand(p, d, at, hard);
                }
            }
            Sh::F(..) | Sh::None => {}
        }
    }

    fn scalar(&mut self) -> Sh {
        Sh::S(self.var())
    }

    fn typed(&mut self, d: Dim, at: Span) -> Sh {
        Sh::S(self.fixed(d, true, Some(at)))
    }

    fn vector(&mut self, d: Dim, n: usize, at: Span) -> Sh {
        Sh::T((0..n).map(|_| self.typed(d, at)).collect())
    }

    fn pure(&mut self, span: Span) -> Sh {
        let out = self.var();
        self.nodes.push(Node {
            span,
            out,
            prod: None,
            component: None,
        });
        Sh::S(out)
    }

    fn type_shape(&mut self, te: &TypeExpr) -> Sh {
        let at = te.span;
        match &te.kind {
            TypeKind::Named(n) => match n.as_str() {
                "Length" => self.typed(Dim::LENGTH, at),
                "Angle" => self.typed(Dim::ANGLE, at),
                "Int" | "Num" => self.typed(Dim::NUM, at),
                "Area" => self.typed(Dim::AREA, at),
                "Volume" => self.typed(Dim::VOLUME, at),
                "Mass" => self.typed(Dim::MASS, at),
                _ => Sh::None,
            },
            TypeKind::List(inner) => Sh::L(Box::new(self.type_shape(inner))),
            TypeKind::Vec2(inner) | TypeKind::Vec3(inner) => {
                let n = if matches!(te.kind, TypeKind::Vec2(_)) {
                    2
                } else {
                    3
                };
                match inner {
                    Some(t) => {
                        let parts = (0..n).map(|_| self.type_shape(t)).collect();
                        Sh::T(parts)
                    }
                    None => self.vector(Dim::LENGTH, n, at),
                }
            }
            TypeKind::Record(fields) => {
                let mut m = BTreeMap::new();
                for (k, v) in fields {
                    let s = self.type_shape(v);
                    m.insert(k.name.clone(), s);
                }
                Sh::R(m)
            }
        }
    }

    fn file_of(&self, s: Span) -> usize {
        (self.dialect)(s.start).id
    }

    fn define(&mut self, name: &str, sh: Sh, at: Span, pure: bool) {
        if let Sh::S(v) = sh {
            let r = self.find(v);
            if self.vars[r].name.is_none() {
                self.vars[r].name = Some(name.to_string());
            }
        }
        let file = self.file_of(at);
        if let Some(top) = self.scopes.last_mut() {
            top.insert(name.to_string(), Binding { sh, file, pure });
        }
    }

    fn lookup(&self, name: &str) -> Option<Binding> {
        self.scopes.iter().rev().find_map(|s| s.get(name)).cloned()
    }

    /// Copia di una forma dichiarata in un altro file: il tipo va solo verso l'uso.
    fn import(&mut self, decl: &Sh, name: &str, at: Span) -> Sh {
        match decl {
            Sh::S(d) => {
                let u = self.var();
                self.links.push((*d, u, name.to_string(), at));
                Sh::S(u)
            }
            Sh::T(x) => Sh::T(x.iter().map(|p| self.import(p, name, at)).collect()),
            Sh::L(e) => Sh::L(Box::new(self.import(e, name, at))),
            Sh::R(m) => Sh::R(
                m.iter()
                    .map(|(k, v)| (k.clone(), self.import(v, name, at)))
                    .collect(),
            ),
            Sh::F(p, r) => Sh::F(p.clone(), Box::new(self.import(r, name, at))),
            Sh::None => Sh::None,
        }
    }

    fn element(&mut self, sh: &Sh) -> Sh {
        match sh {
            Sh::L(e) => (**e).clone(),
            Sh::T(x) => {
                for i in 1..x.len() {
                    self.unify(&x[0], &x[i]);
                }
                x.first().cloned().unwrap_or(Sh::None)
            }
            _ => Sh::None,
        }
    }

    fn product(&mut self, a: &Sh, b: &Sh, div: bool, span: Span, component: Option<u8>) -> Sh {
        match (a, b) {
            (Sh::S(x), Sh::S(y)) => {
                let out = self.var();
                self.nodes.push(Node {
                    span,
                    out,
                    prod: Some((*x, *y, div)),
                    component,
                });
                Sh::S(out)
            }
            // Vettore per scalare: una componente alla volta.
            (Sh::T(x), Sh::S(_)) => Sh::T(
                x.iter()
                    .map(|p| self.product(p, b, div, span, Some(0)))
                    .collect(),
            ),
            (Sh::S(_), Sh::T(y)) => Sh::T(
                y.iter()
                    .map(|q| self.product(a, q, div, span, Some(1)))
                    .collect(),
            ),
            _ => Sh::None,
        }
    }

    fn block(&mut self, b: &Block) -> Sh {
        self.scopes.push(HashMap::new());
        for s in &b.stmts {
            self.stmt(s);
        }
        let out = b.tail.as_ref().map_or(Sh::None, |t| self.expr(t));
        self.scopes.pop();
        out
    }

    fn fields(&mut self, fields: &[(Ident, Expr)]) {
        for (k, v) in fields {
            let sh = self.expr(v);
            if let Some(d) = field_dim(&k.name) {
                self.demand(&sh, d, v.span, false);
            }
        }
    }

    fn binding(&mut self, name: &Ident, ty: Option<&TypeExpr>, value: &Expr) {
        let got = self.expr(value);
        let sh = match ty {
            Some(t) => {
                let want = self.type_shape(t);
                self.unify(&want, &got);
                want
            }
            None => got,
        };
        self.define(&name.name, sh, name.span, false);
    }

    fn stmt(&mut self, s: &Stmt) {
        match &s.kind {
            StmtKind::Let { name, ty, value } => self.binding(name, ty.as_ref(), value),
            StmtKind::Assert { cond, msg } | StmtKind::Expect { cond, msg } => {
                self.expr(cond);
                self.expr(msg);
            }
            StmtKind::Assume { text } => {
                self.expr(text);
            }
            StmtKind::Inspect { label, value } => {
                self.expr(label);
                self.expr(value);
            }
            StmtKind::Print { fields } => self.fields(fields),
            StmtKind::Instance { name, expr } => {
                let sh = self.expr(expr);
                self.define(&name.name, sh, name.span, false);
            }
            StmtKind::Place { expr, copies } => {
                self.expr(expr);
                if let Some(c) = copies {
                    let sh = self.expr(c);
                    self.demand(&sh, Dim::NUM, c.span, false);
                }
            }
        }
    }

    fn expr(&mut self, e: &Expr) -> Sh {
        match &e.kind {
            ExprKind::Int(_) | ExprKind::Num(_) => {
                let v = self.var();
                self.lits.push((e.span, v));
                Sh::S(v)
            }
            ExprKind::Quantity { unit, .. } => match lookup_unit(unit) {
                Some(u) => self.typed(u.dim, e.span),
                None => Sh::None,
            },
            ExprKind::Bool(_)
            | ExprKind::Str(_)
            | ExprKind::ColorLit(_)
            | ExprKind::Table(_)
            | ExprKind::Path(_)
            | ExprKind::Error => Sh::None,
            ExprKind::Ident(n) => {
                if n == "PI" || n == "TAU" {
                    return self.pure(e.span);
                }
                match self.lookup(n) {
                    Some(b) if b.pure => self.pure(e.span),
                    Some(b) if b.file != self.file_of(e.span) => self.import(&b.sh, n, e.span),
                    Some(b) => {
                        // La riga dell'uso serve al messaggio di conflitto.
                        if let Sh::S(v) = b.sh {
                            let r = self.find(v);
                            if self.vars[r].dim.is_none() {
                                self.vars[r].at = Some(e.span);
                            }
                        }
                        b.sh
                    }
                    None => Sh::None,
                }
            }
            ExprKind::List(el) => Sh::T(el.iter().map(|x| self.expr(x)).collect()),
            ExprKind::Record(f) => Sh::R(
                f.iter()
                    .map(|(k, v)| (k.name.clone(), self.expr(v)))
                    .collect(),
            ),
            ExprKind::RecordUpdate { base, fields } => {
                let b = self.expr(base);
                let mut m = match b {
                    Sh::R(m) => m,
                    _ => BTreeMap::new(),
                };
                for (k, v) in fields {
                    let s = self.expr(v);
                    if let Some(old) = m.get(&k.name).cloned() {
                        self.unify(&old, &s);
                    }
                    m.insert(k.name.clone(), s);
                }
                Sh::R(m)
            }
            ExprKind::Unary { op, expr } => {
                let s = self.expr(expr);
                match op {
                    UnaryOp::Neg => s,
                    UnaryOp::Not => Sh::None,
                }
            }
            ExprKind::Binary { op, lhs, rhs } => {
                let a = self.expr(lhs);
                let b = self.expr(rhs);
                match op {
                    BinaryOp::Add | BinaryOp::Sub | BinaryOp::Rem => {
                        self.unify(&a, &b);
                        if matches!(a, Sh::None) { b } else { a }
                    }
                    BinaryOp::Eq
                    | BinaryOp::NotEq
                    | BinaryOp::Lt
                    | BinaryOp::Le
                    | BinaryOp::Gt
                    | BinaryOp::Ge => {
                        self.unify(&a, &b);
                        Sh::None
                    }
                    BinaryOp::Mul => self.product(&a, &b, false, e.span, None),
                    BinaryOp::Div => self.product(&a, &b, true, e.span, None),
                    BinaryOp::And | BinaryOp::Or => Sh::None,
                }
            }
            ExprKind::Range { start, end, .. } => {
                for x in [start, end] {
                    let s = self.expr(x);
                    self.demand(&s, Dim::NUM, x.span, false);
                }
                Sh::None
            }
            ExprKind::Call { callee, args } => self.call(callee, args, e.span),
            ExprKind::Field { target, field } => {
                let t = self.expr(target);
                match t {
                    Sh::R(m) => m.get(&field.name).cloned().unwrap_or(Sh::None),
                    Sh::T(x) => {
                        let i = match field.name.as_str() {
                            "x" => 0,
                            "y" => 1,
                            _ => 2,
                        };
                        x.get(i).cloned().unwrap_or(Sh::None)
                    }
                    Sh::L(e) => *e,
                    Sh::S(v) => {
                        if let Some(sh) = self.proj.get(&v).and_then(|m| m.get(&field.name)) {
                            return sh.clone();
                        }
                        let sh = self.scalar();
                        self.proj
                            .entry(v)
                            .or_default()
                            .insert(field.name.clone(), sh.clone());
                        sh
                    }
                    _ => self.scalar(),
                }
            }
            ExprKind::Index { target, index } => {
                let t = self.expr(target);
                let i = self.expr(index);
                self.demand(&i, Dim::NUM, index.span, false);
                match (&t, &index.kind) {
                    (Sh::T(x), ExprKind::Int(k)) => x.get(*k as usize).cloned().unwrap_or(Sh::None),
                    _ => self.element(&t),
                }
            }
            ExprKind::If {
                cond,
                then_block,
                else_branch,
            } => {
                self.expr(cond);
                let t = self.block(then_block);
                if let Some(eb) = else_branch {
                    let f = self.expr(eb);
                    self.unify(&t, &f);
                }
                t
            }
            ExprKind::For {
                binds,
                filter,
                body,
            } => {
                self.scopes.push(HashMap::new());
                for b in binds {
                    let it = self.expr(&b.iter);
                    let range = matches!(b.iter.kind, ExprKind::Range { .. });
                    let el = self.element(&it);
                    if let Some(ix) = &b.index {
                        self.define(&ix.name, Sh::None, ix.span, true);
                    }
                    self.define(&b.var.name, el, b.var.span, range);
                }
                if let Some(f) = filter {
                    self.expr(f);
                }
                let out = self.block(body);
                self.scopes.pop();
                Sh::L(Box::new(out))
            }
            ExprKind::Block(b) => self.block(b),
            ExprKind::Soft { k, body } => {
                let ks = self.expr(k);
                self.demand(&ks, Dim::LENGTH, k.span, false);
                self.block(body)
            }
            ExprKind::Hard(body) => self.block(body),
            ExprKind::Sym { body, .. } => self.block(body),
            ExprKind::Match { scrutinee, arms } => {
                let s = self.expr(scrutinee);
                let mut out = Sh::None;
                for arm in arms {
                    self.scopes.push(HashMap::new());
                    for p in &arm.pats {
                        match &p.kind {
                            PatternKind::Bind(id) => {
                                self.define(&id.name, s.clone(), id.span, false);
                            }
                            PatternKind::Lit(l) => {
                                let ls = self.expr(l);
                                self.unify(&s, &ls);
                            }
                            PatternKind::Wild => {}
                        }
                    }
                    if let Some(g) = &arm.guard {
                        self.expr(g);
                    }
                    let b = self.expr(&arm.body);
                    if matches!(out, Sh::None) {
                        out = b;
                    } else {
                        self.unify(&out, &b);
                    }
                    self.scopes.pop();
                }
                out
            }
            ExprKind::Lambda { params, body } => {
                let (p, r) = self.lambda(params, body, &[]);
                Sh::F(p, Box::new(r))
            }
        }
    }

    fn lambda(&mut self, params: &[ParamDecl], body: &Expr, args: &[Sh]) -> (Vec<Sh>, Sh) {
        self.scopes.push(HashMap::new());
        let mut shapes = Vec::new();
        for (i, p) in params.iter().enumerate() {
            let want = self.type_shape(&p.ty);
            let got = args.get(i).cloned();
            let sh = match (want, got) {
                (Sh::None, Some(g)) => g,
                (Sh::None, None) => self.scalar(),
                (w, Some(g)) => {
                    self.unify(&w, &g);
                    w
                }
                (w, None) => w,
            };
            shapes.push(sh.clone());
            self.define(&p.name.name, sh, p.name.span, false);
        }
        let out = self.expr(body);
        self.scopes.pop();
        (shapes, out)
    }

    fn call(&mut self, callee: &Expr, args: &[CallArg], span: Span) -> Sh {
        let (name, recv): (String, Option<&Expr>) = match &callee.kind {
            ExprKind::Ident(n) => (n.clone(), None),
            ExprKind::Field { target, field } => (field.name.clone(), Some(target)),
            _ => {
                self.expr(callee);
                for a in args {
                    self.expr(&a.value);
                }
                return Sh::None;
            }
        };
        let mut names: Vec<Option<&str>> = Vec::new();
        let mut exprs: Vec<&Expr> = Vec::new();
        if let Some(r) = recv {
            names.push(None);
            exprs.push(r);
        }
        for a in args {
            names.push(a.name.as_ref().map(|i| i.name.as_str()));
            exprs.push(&a.value);
        }

        // `map`/`filter`/`fold`: i parametri della lambda prendono la forma degli elementi.
        if matches!(name.as_str(), "map" | "filter" | "fold") {
            let list = exprs.first().map_or(Sh::None, |x| self.expr(x));
            let el = self.element(&list);
            let init = if name == "fold" {
                exprs.get(1).map(|x| self.expr(x))
            } else {
                None
            };
            let out = match exprs.last().map(|x| &x.kind) {
                Some(ExprKind::Lambda { params, body }) => {
                    let a = match &init {
                        Some(i) => vec![i.clone(), el.clone()],
                        None => vec![el.clone()],
                    };
                    self.lambda(params, body, &a).1
                }
                // Lambda passata per nome.
                _ => match exprs.last().map(|x| self.expr(x)) {
                    Some(Sh::F(p, r)) => {
                        let a = init.iter().cloned().chain([el.clone()]);
                        for (p, a) in p.iter().zip(a) {
                            self.unify(p, &a);
                        }
                        *r
                    }
                    _ => Sh::None,
                },
            };
            return match (name.as_str(), init) {
                ("map", _) => Sh::L(Box::new(out)),
                ("fold", Some(i)) => {
                    self.unify(&i, &out);
                    i
                }
                _ => list,
            };
        }

        let shapes: Vec<Sh> = exprs
            .iter()
            .map(|x| match &x.kind {
                // La funzione di `warp` riceve un punto.
                ExprKind::Lambda { params, body } if name == "warp" => {
                    let point = self.vector(Dim::LENGTH, 3, x.span);
                    let (p, r) = self.lambda(params, body, &[point]);
                    Sh::F(p, Box::new(r))
                }
                _ => self.expr(x),
            })
            .collect();
        let at = |i: usize| exprs[i].span;

        // Chiamata di una lambda legata a un nome.
        if recv.is_none()
            && let Some(b) = self.lookup(&name)
            && let Sh::F(params, ret) = b.sh
        {
            for (p, a) in params.iter().zip(&shapes) {
                self.unify(p, a);
            }
            return if b.file == self.file_of(span) {
                *ret
            } else {
                self.import(&ret, &name, span)
            };
        }

        if let Some((params, ret)) = self.fns.get(&name).cloned()
            && sloth_builtins::find_all(&name).next().is_none()
        {
            let mut k = 0;
            for (i, n) in names.iter().enumerate() {
                let p = match n {
                    Some(n) => params.iter().find(|p| p.0 == *n),
                    None => {
                        k += 1;
                        params.get(k - 1)
                    }
                };
                if let Some(p) = p {
                    self.unify(&p.1, &shapes[i]);
                }
            }
            return ret;
        }

        let bound = sloth_builtins::find_all(&name).find_map(|s| {
            sloth_builtins::bind_positions(s, &names)
                .ok()
                .map(|slots| (s.params.unwrap_or(&[]), slots))
        });
        // Forma dell'argomento legato al parametro `p`.
        let mut by_name: HashMap<&str, usize> = HashMap::new();
        if let Some((params, slots)) = &bound {
            for (p, slot) in params.iter().zip(slots) {
                if let Some(i) = *slot {
                    by_name.insert(p.name, i);
                    if let Some(d) = param_dim(&name, p.name, p.kind) {
                        self.demand(&shapes[i], d, at(i), false);
                    }
                }
            }
        }
        let arg = |p: &str| by_name.get(p).map(|&i| shapes[i].clone());
        let first = shapes.first().cloned().unwrap_or(Sh::None);
        let same = |me: &mut Self, list: &[&str]| -> Sh {
            let got: Vec<Sh> = list.iter().filter_map(|p| arg(p)).collect();
            for i in 1..got.len() {
                me.unify(&got[0], &got[i]);
            }
            got.first().cloned().unwrap_or(Sh::None)
        };

        match name.as_str() {
            "armature" => {
                if let Some(bones) = arg("bones") {
                    for bone in entries(&bones) {
                        match bone {
                            Sh::R(m) => {
                                for k in ["a", "b"] {
                                    if let Some(v) = m.get(k) {
                                        self.demand(v, Dim::LENGTH, span, false);
                                    }
                                }
                            }
                            point => self.demand(&point, Dim::LENGTH, span, false),
                        }
                    }
                }
                Sh::None
            }
            "pose" => {
                if let Some(pose) = arg("pose") {
                    let list: Vec<Sh> = match &pose {
                        Sh::R(m) => m.values().cloned().collect(),
                        other => entries(other),
                    };
                    for entry in list {
                        let Sh::R(m) = entry else { continue };
                        for (k, d) in [
                            ("rotate", Dim::ANGLE),
                            ("move", Dim::LENGTH),
                            ("pivot", Dim::LENGTH),
                        ] {
                            if let Some(v) = m.get(k) {
                                self.demand(v, d, span, false);
                            }
                        }
                    }
                }
                first
            }
            "warp" => {
                if let Some(Sh::F(_, r)) = arg("f") {
                    self.demand(&r, Dim::LENGTH, span, false);
                }
                first
            }
            "abs" => first,
            "min" | "max" => {
                if arg("b").is_some() {
                    same(self, &["a", "b"])
                } else {
                    self.element(&first)
                }
            }
            "clamp" => same(self, &["x", "lo", "hi"]),
            "lerp" => same(self, &["a", "b"]),
            "round_to" => same(self, &["x", "step"]),
            "atan2" => {
                same(self, &["y", "x"]);
                self.typed(Dim::ANGLE, span)
            }
            "range" => {
                let s = same(self, &["start", "stop", "step"]);
                Sh::L(Box::new(s))
            }
            "linspace" => {
                let s = same(self, &["start", "stop"]);
                if let Some(n) = arg("step") {
                    self.demand(&n, Dim::NUM, span, false);
                }
                Sh::L(Box::new(s))
            }
            "vec2" | "vec3" => Sh::T(shapes.clone()),
            "polar" => {
                let r = arg("r").unwrap_or(Sh::None);
                Sh::T(vec![r.clone(), r])
            }
            "cylindrical" => {
                let r = arg("r").unwrap_or(Sh::None);
                let z = arg("z").unwrap_or_else(|| r.clone());
                Sh::T(vec![r.clone(), r, z])
            }
            "norm" => self.element(&first),
            "distance" => {
                same(self, &["a", "b"]);
                self.element(&first)
            }
            "reverse" | "sort" | "slice" => first,
            "concat" => same(self, &["a", "b"]),
            "flatten" => Sh::L(Box::new(self.element(&first))),
            "sum" => self.element(&first),
            "asin" | "acos" | "atan" | "angle_between" => self.typed(Dim::ANGLE, span),
            "sin" | "cos" | "tan" | "rand" | "floor" | "ceil" | "round" | "sign" | "len"
            | "component_count" => self.pure(span),
            "path_length" | "min_distance" | "distance_between" | "min_wall" | "fit_gap"
            | "hole_comp" | "process_capability" => self.typed(Dim::LENGTH, span),
            "center_of_mass" => self.vector(Dim::LENGTH, 3, span),
            "bbox" => {
                let m = ["min", "max", "size", "center"]
                    .iter()
                    .map(|k| (k.to_string(), self.vector(Dim::LENGTH, 3, span)))
                    .collect();
                Sh::R(m)
            }
            "fastener" => {
                let m = [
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
                ]
                .iter()
                .map(|k| (k.to_string(), self.typed(Dim::LENGTH, span)))
                .collect();
                Sh::R(m)
            }
            "move" | "rotate" | "scale" | "mirror" | "paint" => first,
            _ => Sh::None,
        }
    }

    fn module(&mut self, m: &Module) {
        for item in &m.items {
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
                            let s = self.type_shape(&p.ty);
                            (p.name.name.clone(), s, p.default.is_some())
                        })
                        .collect();
                    let ret = self.type_shape(ret_ty);
                    self.fns.insert(name.name.clone(), (ps, ret));
                }
                ItemKind::Part { name, params, .. } => {
                    let ps = params
                        .iter()
                        .map(|p| {
                            let s = self.type_shape(&p.ty);
                            (p.name.name.clone(), s, p.default.is_some())
                        })
                        .collect();
                    self.fns.insert(name.name.clone(), (ps, Sh::None));
                }
                _ => {}
            }
        }
        // Prima i valori di primo livello: `fn` e `part` possono citarli da ovunque.
        for item in &m.items {
            match &item.kind {
                ItemKind::Const { name, ty, value } => self.binding(name, ty.as_ref(), value),
                ItemKind::Param {
                    name,
                    ty,
                    default,
                    range,
                } => {
                    let want = self.type_shape(ty);
                    let d = self.expr(default);
                    self.unify(&want, &d);
                    if let Some(r) = range {
                        match &r.expr.kind {
                            ExprKind::Range { start, end, .. } => {
                                for x in [start, end] {
                                    let s = self.expr(x);
                                    self.unify(&want, &s);
                                }
                            }
                            _ => {
                                if let ExprKind::List(el) = &r.expr.kind {
                                    for x in el {
                                        let s = self.expr(x);
                                        self.unify(&want, &s);
                                    }
                                }
                            }
                        }
                        if let Some(st) = &r.step {
                            let s = self.expr(st);
                            self.unify(&want, &s);
                        }
                    }
                    self.define(&name.name, want, name.span, false);
                }
                _ => {}
            }
        }
        for item in &m.items {
            match &item.kind {
                ItemKind::Use { .. } | ItemKind::Const { .. } | ItemKind::Param { .. } => {}
                ItemKind::Meta { fields } | ItemKind::Process { fields } => self.fields(fields),
                ItemKind::Fn {
                    name, params, body, ..
                }
                | ItemKind::Part {
                    name, params, body, ..
                } => {
                    let (ps, ret) = self.fns[&name.name].clone();
                    self.scopes.push(HashMap::new());
                    for (p, (_, sh, _)) in params.iter().zip(&ps) {
                        if let Some(d) = &p.default {
                            let s = self.expr(d);
                            self.unify(sh, &s);
                        }
                        self.define(&p.name.name, sh.clone(), p.name.span, false);
                    }
                    let got = self.block(body);
                    self.unify(&ret, &got);
                    self.scopes.pop();
                }
                ItemKind::Assembly { stmts, .. } | ItemKind::Plate { stmts, .. } => {
                    self.scopes.push(HashMap::new());
                    for s in stmts {
                        self.stmt(s);
                    }
                    self.scopes.pop();
                }
                ItemKind::TopStmt(s) => self.stmt(s),
            }
        }
    }

    fn set(&mut self, v: usize, d: Dim) -> bool {
        let r = self.find(v);
        if self.vars[r].dim.is_some() {
            return false;
        }
        self.vars[r].dim = Some(d);
        true
    }

    fn solve(&mut self) {
        loop {
            let mut changed = false;
            for i in 0..self.links.len() {
                let (d, u) = (self.links[i].0, self.links[i].1);
                if let Some(x) = self.dim(d) {
                    changed |= self.set(u, x);
                }
            }
            for i in 0..self.nodes.len() {
                let Node { out, prod, .. } = self.nodes[i];
                let Some((a, b, div)) = prod else { continue };
                let (da, db) = (self.dim(a), self.dim(b));
                if let (Some(x), Some(y)) = (da, db) {
                    let r = if div {
                        x.checked_div(y)
                    } else {
                        x.checked_mul(y)
                    };
                    // Un prodotto puro non fissa nulla: potrebbe servire `* 1mm`.
                    if let Ok(r) = r
                        && r != Dim::NUM
                    {
                        changed |= self.set(out, r);
                    }
                } else if let Some(o) = self.dim(out) {
                    // Un fattore ha già la grandezza del risultato: l'altro è puro.
                    if da == Some(o) {
                        changed |= self.set(b, Dim::NUM);
                    } else if db == Some(o) && !div {
                        changed |= self.set(a, Dim::NUM);
                    }
                }
            }
            if changed {
                continue;
            }
            // Vettore per scalare: l'unità va sulla componente, o sullo scalare se è pura.
            for i in 0..self.nodes.len() {
                let n = self.nodes[i];
                let (Some((a, b, _)), Some(side)) = (n.prod, n.component) else {
                    continue;
                };
                let Some(o @ (Dim::LENGTH | Dim::ANGLE)) = self.dim(n.out) else {
                    continue;
                };
                let (c, k) = if side == 0 { (a, b) } else { (b, a) };
                match (self.dim(c), self.dim(k)) {
                    (None, None | Some(Dim::NUM)) => changed |= self.set(c, o),
                    (Some(Dim::NUM), None) => changed |= self.set(k, o),
                    _ => {}
                }
                if changed {
                    break;
                }
            }
            if changed {
                continue;
            }
            // Fermo: i fattori senza altri indizi sono puri, a partire dalle foglie.
            let pending: HashSet<usize> = {
                let outs: Vec<usize> = self
                    .nodes
                    .iter()
                    .filter(|n| n.prod.is_some())
                    .map(|n| n.out)
                    .collect();
                let mut set = HashSet::new();
                for o in outs {
                    let r = self.find(o);
                    if self.vars[r].dim.is_none() {
                        set.insert(r);
                    }
                }
                set
            };
            let mut leaf = None;
            let mut any = None;
            for i in 0..self.nodes.len() {
                let Some((a, b, _)) = self.nodes[i].prod else {
                    continue;
                };
                for v in [a, b] {
                    let r = self.find(v);
                    if self.vars[r].dim.is_none() {
                        any = any.or(Some(r));
                        if !pending.contains(&r) {
                            leaf = leaf.or(Some(r));
                        }
                    }
                }
            }
            match leaf.or(any) {
                Some(v) => {
                    self.set(v, Dim::NUM);
                }
                None => break,
            }
        }
    }

    /// Grandezza che il nodo produce da sé, prima di un eventuale `* 1mm`.
    fn natural(&mut self, n: Node) -> Option<Dim> {
        match n.prod {
            None => Some(Dim::NUM),
            Some((a, b, div)) => {
                let x = self.dim(a).unwrap_or(Dim::NUM);
                let y = self.dim(b).unwrap_or(Dim::NUM);
                if div {
                    x.checked_div(y).ok()
                } else {
                    x.checked_mul(y).ok()
                }
            }
        }
    }

    fn unit_for(&self, d: Option<Dim>, fd: FileDialect) -> Option<&'static str> {
        match d {
            Some(Dim::LENGTH) => Some(fd.length),
            Some(Dim::ANGLE) => Some("deg"),
            _ => None,
        }
    }

    fn finish(mut self) -> Inferred {
        self.solve();
        let mut out = Inferred::default();
        for i in 0..self.lits.len() {
            let (span, v) = self.lits[i];
            let fd = (self.dialect)(span.start);
            let d = self.dim(v);
            if fd.implicit
                && let Some(u) = self.unit_for(d, fd)
            {
                out.literals.insert((span.start, span.end), u);
            }
        }
        for i in 0..self.nodes.len() {
            let n = self.nodes[i];
            let fd = (self.dialect)(n.span.start);
            let d = self.dim(n.out);
            if fd.implicit
                && n.component.is_none()
                && self.natural(n) == Some(Dim::NUM)
                && let Some(u) = self.unit_for(d, fd)
            {
                out.wraps.insert((n.span.start, n.span.end), u);
            }
        }
        for (decl, used, name, at) in std::mem::take(&mut self.links) {
            let want = self.dim(used);
            if matches!(want, Some(Dim::LENGTH | Dim::ANGLE))
                && (self.dialect)(at.start).implicit
                && matches!(self.dim(decl), None | Some(Dim::NUM))
                && self.reported.insert(name.clone())
            {
                let u = if want == Some(Dim::ANGLE) {
                    "deg"
                } else {
                    "mm"
                };
                let sp = self.f.span(at.start as u32, at.end as u32);
                // MSG-04: proponi il valore scritto nella dichiarazione, se è un letterale.
                let root = self.find(decl);
                let lit = (0..self.lits.len()).find_map(|i| {
                    let (span, v) = self.lits[i];
                    (self.find(v) == root).then_some(span)
                });
                let fix = lit.map_or_else(
                    || format!("add `{u}`"),
                    |l| format!("write `{}{u}`", &self.f.text[l.start..l.end]),
                );
                self.diags.push(Diagnostic::new(
                    "E4017",
                    format!(
                        "`{name}` has no unit: {fix} where it is declared, or annotate its type"
                    ),
                    sp,
                ));
            }
        }
        out.diagnostics = self.diags;
        out
    }
}

fn english(d: Dim) -> &'static str {
    match d {
        Dim::LENGTH => "a length",
        Dim::ANGLE => "an angle",
        Dim::NUM => "a pure number",
        _ => "another quantity",
    }
}

/// Raccoglie e risolve i vincoli. Non modifica il modulo.
pub fn infer(
    f: &SourceFile,
    module: &Module,
    dialect: &dyn Fn(usize) -> FileDialect,
    line_of: &dyn Fn(usize) -> u32,
) -> Inferred {
    let mut inf = Infer {
        f,
        dialect,
        line_of,
        vars: Vec::new(),
        nodes: Vec::new(),
        lits: Vec::new(),
        links: Vec::new(),
        scopes: vec![HashMap::new()],
        fns: HashMap::new(),
        proj: HashMap::new(),
        reported: HashSet::new(),
        diags: Vec::new(),
    };
    inf.module(module);
    inf.finish()
}

/// Scrive nell'AST le unità e i `* 1mm` trovati da [`infer`].
pub fn apply(module: &mut Module, inferred: &Inferred) {
    walk_module(module, &mut |e| {
        let key = (e.span.start, e.span.end);
        match e.kind {
            ExprKind::Int(i) => {
                if let Some(u) = inferred.literals.get(&key) {
                    e.kind = ExprKind::Quantity {
                        value: i as f64,
                        unit: (*u).to_string(),
                    };
                }
            }
            ExprKind::Num(n) => {
                if let Some(u) = inferred.literals.get(&key) {
                    e.kind = ExprKind::Quantity {
                        value: n,
                        unit: (*u).to_string(),
                    };
                }
            }
            _ => {
                if let Some(u) = inferred.wraps.get(&key) {
                    let span = e.span;
                    let inner = std::mem::replace(&mut e.kind, ExprKind::Error);
                    e.kind = ExprKind::Binary {
                        op: BinaryOp::Mul,
                        lhs: Box::new(Expr { kind: inner, span }),
                        rhs: Box::new(Expr {
                            kind: ExprKind::Quantity {
                                value: 1.0,
                                unit: (*u).to_string(),
                            },
                            span,
                        }),
                    };
                }
            }
        }
    });
}

/// Visita in post-ordine di tutte le espressioni del modulo.
pub fn walk_module(m: &mut Module, f: &mut dyn FnMut(&mut Expr)) {
    for item in &mut m.items {
        match &mut item.kind {
            ItemKind::Use { .. } => {}
            ItemKind::Meta { fields } | ItemKind::Process { fields } => {
                for (_, e) in fields {
                    walk(e, f);
                }
            }
            ItemKind::Param { default, range, .. } => {
                walk(default, f);
                if let Some(r) = range {
                    walk(&mut r.expr, f);
                    if let Some(s) = &mut r.step {
                        walk(s, f);
                    }
                }
            }
            ItemKind::Const { value, .. } => walk(value, f),
            ItemKind::Fn { params, body, .. } | ItemKind::Part { params, body, .. } => {
                for p in params {
                    if let Some(d) = &mut p.default {
                        walk(d, f);
                    }
                }
                walk_block(body, f);
            }
            ItemKind::Assembly { stmts, .. } | ItemKind::Plate { stmts, .. } => {
                for s in stmts {
                    walk_stmt(s, f);
                }
            }
            ItemKind::TopStmt(s) => walk_stmt(s, f),
        }
    }
}

fn walk_block(b: &mut Block, f: &mut dyn FnMut(&mut Expr)) {
    for s in &mut b.stmts {
        walk_stmt(s, f);
    }
    if let Some(t) = &mut b.tail {
        walk(t, f);
    }
}

fn walk_stmt(s: &mut Stmt, f: &mut dyn FnMut(&mut Expr)) {
    match &mut s.kind {
        StmtKind::Let { value, .. } => walk(value, f),
        StmtKind::Assert { cond, msg } | StmtKind::Expect { cond, msg } => {
            walk(cond, f);
            walk(msg, f);
        }
        StmtKind::Assume { text } => walk(text, f),
        StmtKind::Inspect { label, value } => {
            walk(label, f);
            walk(value, f);
        }
        StmtKind::Print { fields } => {
            for (_, e) in fields {
                walk(e, f);
            }
        }
        StmtKind::Instance { expr, .. } => walk(expr, f),
        StmtKind::Place { expr, copies } => {
            walk(expr, f);
            if let Some(c) = copies {
                walk(c, f);
            }
        }
    }
}

fn walk(e: &mut Expr, f: &mut dyn FnMut(&mut Expr)) {
    match &mut e.kind {
        ExprKind::Int(_)
        | ExprKind::Num(_)
        | ExprKind::Quantity { .. }
        | ExprKind::Bool(_)
        | ExprKind::Str(_)
        | ExprKind::ColorLit(_)
        | ExprKind::Ident(_)
        | ExprKind::Path(_)
        | ExprKind::Error => {}
        ExprKind::Table(rows) => rows.iter_mut().flatten().for_each(|x| walk(x, f)),
        ExprKind::List(v) => v.iter_mut().for_each(|x| walk(x, f)),
        ExprKind::Record(v) => v.iter_mut().for_each(|x| walk(&mut x.1, f)),
        ExprKind::RecordUpdate { base, fields } => {
            walk(base, f);
            fields.iter_mut().for_each(|x| walk(&mut x.1, f));
        }
        ExprKind::Unary { expr, .. } => walk(expr, f),
        ExprKind::Binary { lhs, rhs, .. } => {
            walk(lhs, f);
            walk(rhs, f);
        }
        ExprKind::Range { start, end, .. } => {
            walk(start, f);
            walk(end, f);
        }
        ExprKind::Call { callee, args } => {
            walk(callee, f);
            args.iter_mut().for_each(|a| walk(&mut a.value, f));
        }
        ExprKind::Field { target, .. } => walk(target, f),
        ExprKind::Index { target, index } => {
            walk(target, f);
            walk(index, f);
        }
        ExprKind::If {
            cond,
            then_block,
            else_branch,
        } => {
            walk(cond, f);
            walk_block(then_block, f);
            if let Some(x) = else_branch {
                walk(x, f);
            }
        }
        ExprKind::For {
            binds,
            filter,
            body,
        } => {
            for b in binds {
                walk(&mut b.iter, f);
            }
            if let Some(x) = filter {
                walk(x, f);
            }
            walk_block(body, f);
        }
        ExprKind::Block(b) => walk_block(b, f),
        ExprKind::Soft { k, body } => {
            walk(k, f);
            walk_block(body, f);
        }
        ExprKind::Hard(body) => walk_block(body, f),
        ExprKind::Sym { body, .. } => walk_block(body, f),
        ExprKind::Match { scrutinee, arms } => {
            walk(scrutinee, f);
            for a in arms {
                for p in &mut a.pats {
                    if let PatternKind::Lit(l) = &mut p.kind {
                        walk(l, f);
                    }
                }
                if let Some(g) = &mut a.guard {
                    walk(g, f);
                }
                walk(&mut a.body, f);
            }
        }
        ExprKind::Lambda { params, body } => {
            for p in params {
                if let Some(d) = &mut p.default {
                    walk(d, f);
                }
            }
            walk(body, f);
        }
    }
    f(e);
}
