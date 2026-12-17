// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Albero sintattico astratto (AST) di Sloth v1.2 (§8).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    pub fn join(self, other: Span) -> Span {
        Span {
            start: self.start.min(other.start),
            end: self.end.max(other.end),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ident {
    pub name: String,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocComment {
    pub lines: Vec<String>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Module {
    pub version: Option<(u32, u32, Span)>,
    /// `unit cm;` di `sloth 2.0;` (RFC A1): unità di lunghezza implicita.
    pub unit: Option<Ident>,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub docs: Option<DocComment>,
    pub kind: ItemKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum UseTarget {
    Module,
    Alias(Ident),
    List(Vec<Ident>),
    Glob,
}

#[derive(Debug, Clone, PartialEq)]
pub enum UseSource {
    StdPath(Vec<Ident>),
    FilePath(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParamRange {
    pub expr: Box<Expr>,
    pub step: Option<Box<Expr>>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ItemKind {
    Use {
        source: UseSource,
        target: UseTarget,
    },
    Meta {
        fields: Vec<(Ident, Expr)>,
    },
    Process {
        fields: Vec<(Ident, Expr)>,
    },
    Param {
        name: Ident,
        ty: TypeExpr,
        default: Expr,
        range: Option<ParamRange>,
    },
    Const {
        name: Ident,
        ty: Option<TypeExpr>,
        value: Expr,
    },
    Fn {
        name: Ident,
        params: Vec<ParamDecl>,
        ret_ty: TypeExpr,
        body: Block,
    },
    Part {
        name: Ident,
        params: Vec<ParamDecl>,
        body: Block,
    },
    Assembly {
        name: Ident,
        stmts: Vec<Stmt>,
    },
    Plate {
        name: Ident,
        stmts: Vec<Stmt>,
    },
    TopStmt(Stmt),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParamDecl {
    pub name: Ident,
    pub ty: TypeExpr,
    pub default: Option<Expr>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TypeExpr {
    pub kind: TypeKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TypeKind {
    Named(String),
    List(Box<TypeExpr>),
    Vec2(Option<Box<TypeExpr>>),
    Vec3(Option<Box<TypeExpr>>),
    Record(Vec<(Ident, TypeExpr)>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub stmts: Vec<Stmt>,
    pub tail: Option<Box<Expr>>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StmtKind {
    Let {
        name: Ident,
        ty: Option<TypeExpr>,
        value: Expr,
    },
    Assert {
        cond: Expr,
        msg: Expr,
    },
    Expect {
        cond: Expr,
        msg: Expr,
    },
    Assume {
        text: Expr,
    },
    Inspect {
        label: Expr,
        value: Expr,
    },
    Print {
        fields: Vec<(Ident, Expr)>,
    },
    Instance {
        name: Ident,
        expr: Expr,
    },
    Place {
        expr: Expr,
        copies: Option<Expr>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    And,
    Or,
    Eq,
    NotEq,
    Lt,
    Le,
    Gt,
    Ge,
}

/// Un legame di `for`: `var in iter`, oppure `index, var in iter`.
#[derive(Debug, Clone, PartialEq)]
pub struct ForBind {
    pub index: Option<Ident>,
    pub var: Ident,
    pub iter: Expr,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CallArg {
    pub name: Option<Ident>,
    pub value: Expr,
    pub span: Span,
}

/// Pattern di un braccio di `match` (M-61e).
#[derive(Debug, Clone, PartialEq)]
pub enum PatternKind {
    /// `_`
    Wild,
    /// Nome che lega il valore dello scrutinatore.
    Bind(Ident),
    /// Letterale: Int, Num, Quantity (anche negativi), Str, Bool.
    Lit(Box<Expr>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pattern {
    pub kind: PatternKind,
    pub span: Span,
}

/// `p1 | p2 if guardia => corpo`
#[derive(Debug, Clone, PartialEq)]
pub struct MatchArm {
    pub pats: Vec<Pattern>,
    pub guard: Option<Expr>,
    pub body: Expr,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExprKind {
    /// `match scrutinee { pat => expr, ... }` (M-61e).
    Match {
        scrutinee: Box<Expr>,
        arms: Vec<MatchArm>,
    },
    /// Lambda anonima `|x, y: T| expr` (M-61c); i parametri senza tipo hanno `TypeKind::Named("_")`.
    Lambda {
        params: Vec<ParamDecl>,
        body: Box<Expr>,
    },
    Int(i64),
    Num(f64),
    Quantity {
        value: f64,
        unit: String,
    },
    Bool(bool),
    Str(String),
    /// `#8a6242` (RFC A3): prima del risolutore diventa `hex("#8a6242")`.
    ColorLit(String),
    /// `rows { 1 2 3; 4 5 6 }` (RFC A8): righe di numeri; prima del risolutore diventa una lista di liste.
    Table(Vec<Vec<Expr>>),
    Ident(String),
    Path(Vec<Ident>),
    List(Vec<Expr>),
    Record(Vec<(Ident, Expr)>),
    /// Aggiornamento di record `{ ..base, k: v }` (M-61d): i campi espliciti sovrascrivono quelli di `base`.
    RecordUpdate {
        base: Box<Expr>,
        fields: Vec<(Ident, Expr)>,
    },
    Unary {
        op: UnaryOp,
        expr: Box<Expr>,
    },
    Binary {
        op: BinaryOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    Range {
        start: Box<Expr>,
        end: Box<Expr>,
        inclusive: bool,
    },
    Call {
        callee: Box<Expr>,
        args: Vec<CallArg>,
    },
    Field {
        target: Box<Expr>,
        field: Ident,
    },
    Index {
        target: Box<Expr>,
        index: Box<Expr>,
    },
    If {
        cond: Box<Expr>,
        then_block: Block,
        else_branch: Option<Box<Expr>>,
    },
    /// `for x in L`, `for i, x in L` (indice e elemento) e `for i in A, j in B` (prodotto,
    /// a lista piatta). I legami successivi possono dipendere dai precedenti.
    For {
        binds: Vec<ForBind>,
        filter: Option<Box<Expr>>,
        body: Block,
    },
    Block(Block),
    /// `soft(k) { ... }` (RFC A5): dentro il blocco `+` e `-` diventano booleane lisce di raggio `k`.
    Soft {
        k: Box<Expr>,
        body: Block,
    },
    /// `hard { ... }` (RFC A5): ripristina le booleane nette dentro `soft`.
    Hard(Block),
    /// `sym x { ... }` (RFC A4): prima del risolutore diventa `symmetric(..., axis: "x")`.
    Sym {
        axis: Ident,
        body: Block,
    },
    Error,
}
