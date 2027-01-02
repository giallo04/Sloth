// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Parser ricorsivo discesivo + Pratt conforme a Sloth v1.2 (§8).

use crate::ast::*;
use crate::lexer::lex;
use crate::token::{Kw, Token, TokenKind};
use sloth_diag::{Diagnostic, SourceFile};

const RESERVED_KEYWORDS: &[&str] = &[
    "struct", "enum", "while", "loop", "import", "export", "pub", "mut", "type", "return", "break",
    "continue", "yield",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BlockContext {
    PartBody,
    AssemblyBody,
    PlateBody,
    ValueBlock,
}

pub struct ParseOutput {
    pub module: Module,
    pub diagnostics: Vec<Diagnostic>,
}

pub fn parse(file: &SourceFile) -> ParseOutput {
    let lex_out = lex(file);
    let mut out = parse_tokens(file, &lex_out.tokens);
    let mut diagnostics = lex_out.diagnostics;
    diagnostics.append(&mut out.diagnostics);
    ParseOutput {
        module: out.module,
        diagnostics,
    }
}

pub fn parse_tokens(file: &SourceFile, tokens: &[Token]) -> ParseOutput {
    let mut p = Parser {
        f: file,
        tokens,
        pos: 0,
        diags: Vec::new(),
        depth: 0,
    };
    let module = p.parse_module();
    ParseOutput {
        module,
        diagnostics: p.diags,
    }
}

struct Parser<'a> {
    f: &'a SourceFile,
    tokens: &'a [Token],
    pos: usize,
    diags: Vec<Diagnostic>,
    depth: usize,
}

impl<'a> Parser<'a> {
    fn cur(&self) -> &Token {
        self.tokens
            .get(self.pos)
            .unwrap_or_else(|| self.tokens.last().expect("EOF token"))
    }

    fn peek_kind(&self, offset: usize) -> &TokenKind {
        self.tokens
            .get(self.pos + offset)
            .map(|t| &t.kind)
            .unwrap_or(&TokenKind::Eof)
    }

    fn prev_span(&self) -> Span {
        if self.pos > 0 {
            let t = &self.tokens[self.pos - 1];
            Span::new(t.start as usize, t.end as usize)
        } else {
            Span::new(0, 0)
        }
    }

    fn cur_span(&self) -> Span {
        let t = self.cur();
        Span::new(t.start as usize, t.end as usize)
    }

    fn diag_span(&self, s: Span) -> sloth_diag::Span {
        self.f.span(s.start as u32, s.end as u32)
    }

    fn bump(&mut self) -> Token {
        let t = self.cur().clone();
        if !matches!(t.kind, TokenKind::Eof) {
            self.pos += 1;
        }
        t
    }

    fn at(&self, kind: &TokenKind) -> bool {
        &self.cur().kind == kind
    }

    fn at_kw(&self, kw: Kw) -> bool {
        matches!(self.cur().kind, TokenKind::Keyword(k) if k == kw)
    }

    fn eat(&mut self, kind: &TokenKind) -> bool {
        if self.at(kind) {
            self.bump();
            true
        } else {
            false
        }
    }

    fn eat_kw(&mut self, kw: Kw) -> bool {
        if self.at_kw(kw) {
            self.bump();
            true
        } else {
            false
        }
    }

    fn err(&mut self, code: &str, msg: impl Into<String>, span: Span) {
        self.diags
            .push(Diagnostic::new(code, msg, self.diag_span(span)));
    }

    fn expect_semi(&mut self) {
        if self.eat(&TokenKind::Semi) {
            return;
        }
        let prev = self.prev_span();
        let fix = Diagnostic::machine_fix(
            "insert `;`",
            &self.f.name,
            prev.end as u32,
            prev.end as u32,
            ";",
        );
        self.diags.push(
            Diagnostic::new("E2002", "expected `;`", self.diag_span(self.cur_span()))
                .with_help("terminate the statement with `;`")
                .with_fix(fix),
        );
    }

    fn expect_closing(&mut self, kind: TokenKind, open_span: Span, label: &str) {
        if self.eat(&kind) {
            return;
        }
        self.diags.push(
            Diagnostic::new(
                "E2003",
                format!("unclosed delimiter, expected `{label}`"),
                self.diag_span(self.cur_span()),
            )
            .with_label(self.diag_span(open_span), "opening delimiter here")
            .with_help(format!("add `{label}` to close the block")),
        );
    }

    fn synchronize_item(&mut self) {
        while !matches!(self.cur().kind, TokenKind::Eof) {
            if self.eat(&TokenKind::Semi) {
                return;
            }
            if matches!(
                self.cur().kind,
                TokenKind::Keyword(
                    Kw::Use
                        | Kw::Meta
                        | Kw::Process
                        | Kw::Param
                        | Kw::Const
                        | Kw::Fn
                        | Kw::Part
                        | Kw::Assembly
                        | Kw::Plate
                        | Kw::Assert
                        | Kw::Expect
                        | Kw::Assume
                )
            ) {
                return;
            }
            self.bump();
        }
    }

    fn parse_ident(&mut self, allow_contextual: bool) -> Option<Ident> {
        let sp = self.cur_span();
        match &self.cur().kind {
            TokenKind::Ident(name) => {
                let n = name.clone();
                self.bump();
                if RESERVED_KEYWORDS.contains(&n.as_str()) {
                    self.err(
                        "E2004",
                        format!("`{n}` is a reserved keyword and cannot be used as an identifier"),
                        sp,
                    );
                }
                if n.len() > 64 {
                    self.err(
                        "E2005",
                        format!("identifier `{n}` exceeds 64 characters"),
                        sp,
                    );
                }
                Some(Ident { name: n, span: sp })
            }
            TokenKind::Reserved(name) => {
                let n = name.clone();
                self.bump();
                self.err(
                    "E2004",
                    format!("`{n}` is a reserved keyword and cannot be used as an identifier"),
                    sp,
                );
                Some(Ident { name: n, span: sp })
            }
            TokenKind::Keyword(kw) => {
                let n = kw.as_str().to_string();
                self.bump();
                self.err(
                    "E2004",
                    format!("`{n}` is a reserved keyword and cannot be used as an identifier"),
                    sp,
                );
                Some(Ident { name: n, span: sp })
            }
            _ => {
                let _ = allow_contextual;
                self.err("E2001", "expected identifier", sp);
                None
            }
        }
    }

    fn collect_doc_comments(&mut self) -> Option<DocComment> {
        let mut lines = Vec::new();
        let mut span: Option<Span> = None;
        while let TokenKind::DocComment(text) = &self.cur().kind {
            let sp = self.cur_span();
            lines.push(text.clone());
            span = Some(span.map_or(sp, |s| s.join(sp)));
            self.bump();
        }
        span.map(|s| DocComment { lines, span: s })
    }

    fn parse_module(&mut self) -> Module {
        let mut version = None;
        if self.eat_kw(Kw::Sloth) {
            let v_span = self.cur_span();
            if let TokenKind::Version { major, minor } = self.cur().kind {
                self.bump();
                version = Some((major, minor, v_span));
            } else {
                self.err(
                    "E2001",
                    "expected version number `MAJOR.MINOR` after `sloth`",
                    v_span,
                );
            }
            self.expect_semi();
        } else {
            let sp = Span::new(0, 0);
            let fix = Diagnostic::machine_fix(
                "insert `sloth 1.2;` header",
                &self.f.name,
                0,
                0,
                "sloth 1.2;\n",
            );
            self.diags.push(
                Diagnostic::new(
                    "E2001",
                    "missing `sloth MAJOR.MINOR;` declaration at start of file",
                    self.diag_span(sp),
                )
                .with_help("add `sloth 1.2;` as the first statement")
                .with_fix(fix),
            );
        }

        let unit = self.parse_unit_pragma(version);

        let mut items = Vec::new();
        while !matches!(self.cur().kind, TokenKind::Eof) {
            let docs = self.collect_doc_comments();
            if matches!(self.cur().kind, TokenKind::Eof) {
                if let Some(d) = docs {
                    self.err("W2001", "dangling doc comment with no item", d.span);
                }
                break;
            }
            if let Some(item) = self.parse_item(docs) {
                items.push(item);
            } else {
                self.synchronize_item();
            }
        }

        Module {
            version,
            unit,
            items,
        }
    }

    /// `unit mm;` o `unit cm;`, solo subito dopo l'intestazione `sloth 2.0;`.
    fn parse_unit_pragma(&mut self, version: Option<(u32, u32, Span)>) -> Option<Ident> {
        if !matches!(&self.cur().kind, TokenKind::Ident(n) if n == "unit") {
            return None;
        }
        let start = self.cur_span();
        self.bump();
        let name = self.parse_ident(false)?;
        self.expect_semi();
        if !matches!(version, Some((2, _, _))) {
            self.err("E2006", "`unit` requires `sloth 2.0;`", start);
            return None;
        }
        if name.name != "mm" && name.name != "cm" {
            self.err("E2006", "`unit` accepts only `mm` or `cm`", name.span);
            return None;
        }
        Some(name)
    }

    fn parse_item(&mut self, docs: Option<DocComment>) -> Option<Item> {
        let start = docs.as_ref().map_or_else(|| self.cur_span(), |d| d.span);
        match &self.cur().kind {
            TokenKind::Keyword(Kw::Use) => {
                self.bump();
                let source = if let TokenKind::Str(p) = &self.cur().kind {
                    let s = p.clone();
                    self.bump();
                    UseSource::FilePath(s)
                } else {
                    let mut path = vec![self.parse_ident(false)?];
                    while self.at(&TokenKind::ColonColon)
                        && matches!(self.peek_kind(1), TokenKind::Ident(_))
                    {
                        self.bump();
                        path.push(self.parse_ident(false)?);
                    }
                    UseSource::StdPath(path)
                };
                let target = if self.eat_kw(Kw::As) {
                    UseTarget::Alias(self.parse_ident(false)?)
                } else if self.eat(&TokenKind::ColonColon) {
                    if self.eat(&TokenKind::Star) {
                        UseTarget::Glob
                    } else if self.eat(&TokenKind::LBrace) {
                        let open = self.prev_span();
                        let mut list = Vec::new();
                        while !self.at(&TokenKind::RBrace) && !self.at(&TokenKind::Eof) {
                            list.push(self.parse_ident(false)?);
                            if !self.eat(&TokenKind::Comma) {
                                break;
                            }
                        }
                        self.expect_closing(TokenKind::RBrace, open, "}");
                        UseTarget::List(list)
                    } else {
                        self.err(
                            "E2001",
                            "expected `*` or `{...}` after `::`",
                            self.cur_span(),
                        );
                        return None;
                    }
                } else {
                    UseTarget::Module
                };
                self.expect_semi();
                Some(Item {
                    docs,
                    kind: ItemKind::Use { source, target },
                    span: start.join(self.prev_span()),
                })
            }
            TokenKind::Keyword(Kw::Meta) => {
                self.bump();
                let fields = self.parse_record_fields()?;
                self.expect_semi();
                Some(Item {
                    docs,
                    kind: ItemKind::Meta { fields },
                    span: start.join(self.prev_span()),
                })
            }
            TokenKind::Keyword(Kw::Process) => {
                self.bump();
                let fields = self.parse_record_fields()?;
                self.expect_semi();
                Some(Item {
                    docs,
                    kind: ItemKind::Process { fields },
                    span: start.join(self.prev_span()),
                })
            }
            TokenKind::Keyword(Kw::Param) => {
                self.bump();
                let name = self.parse_ident(false)?;
                if !self.eat(&TokenKind::Colon) {
                    self.err(
                        "E2001",
                        "expected `:` after parameter name",
                        self.cur_span(),
                    );
                    return None;
                }
                let ty = self.parse_type()?;
                if !self.eat(&TokenKind::Assign) {
                    self.err(
                        "E2001",
                        "expected `=` and default value for `param`",
                        self.cur_span(),
                    );
                    return None;
                }
                let default = self.parse_expr(0, false)?;
                let range = if self.eat_kw(Kw::In) {
                    let r_start = self.cur_span();
                    let r_expr = self.parse_expr(0, false)?;
                    let step = if matches!(&self.cur().kind, TokenKind::Ident(s) if s == "step") {
                        self.bump();
                        Some(Box::new(self.parse_expr(0, false)?))
                    } else {
                        None
                    };
                    let r_end = self.prev_span();
                    Some(ParamRange {
                        expr: Box::new(r_expr),
                        step,
                        span: r_start.join(r_end),
                    })
                } else {
                    None
                };
                self.expect_semi();
                Some(Item {
                    docs,
                    kind: ItemKind::Param {
                        name,
                        ty,
                        default,
                        range,
                    },
                    span: start.join(self.prev_span()),
                })
            }
            TokenKind::Keyword(Kw::Const) => {
                self.bump();
                let name = self.parse_ident(false)?;
                let ty = if self.eat(&TokenKind::Colon) {
                    Some(self.parse_type()?)
                } else {
                    None
                };
                if !self.eat(&TokenKind::Assign) {
                    self.err(
                        "E2001",
                        "expected `=` in `const` declaration",
                        self.cur_span(),
                    );
                    return None;
                }
                let value = self.parse_expr(0, false)?;
                self.expect_semi();
                Some(Item {
                    docs,
                    kind: ItemKind::Const { name, ty, value },
                    span: start.join(self.prev_span()),
                })
            }
            TokenKind::Keyword(Kw::Fn) => {
                self.bump();
                let name = self.parse_ident(false)?;
                let params = self.parse_param_list()?;
                if !self.eat(&TokenKind::Arrow) {
                    self.err(
                        "E2001",
                        "expected `-> ReturnType` in `fn` signature",
                        self.cur_span(),
                    );
                    return None;
                }
                let ret_ty = self.parse_type()?;
                let body = self.parse_block(BlockContext::ValueBlock)?;
                Some(Item {
                    docs,
                    kind: ItemKind::Fn {
                        name,
                        params,
                        ret_ty,
                        body,
                    },
                    span: start.join(self.prev_span()),
                })
            }
            TokenKind::Keyword(Kw::Part) => {
                self.bump();
                let name = self.parse_ident(false)?;
                let params = if self.at(&TokenKind::LParen) {
                    self.parse_param_list()?
                } else {
                    Vec::new()
                };
                let body = self.parse_block(BlockContext::PartBody)?;
                Some(Item {
                    docs,
                    kind: ItemKind::Part { name, params, body },
                    span: start.join(self.prev_span()),
                })
            }
            TokenKind::Keyword(Kw::Assembly) => {
                self.bump();
                let name = self.parse_ident(false)?;
                let blk = self.parse_block(BlockContext::AssemblyBody)?;
                Some(Item {
                    docs,
                    kind: ItemKind::Assembly {
                        name,
                        stmts: blk.stmts,
                    },
                    span: start.join(self.prev_span()),
                })
            }
            TokenKind::Keyword(Kw::Plate) => {
                self.bump();
                let name = self.parse_ident(false)?;
                let blk = self.parse_block(BlockContext::PlateBody)?;
                Some(Item {
                    docs,
                    kind: ItemKind::Plate {
                        name,
                        stmts: blk.stmts,
                    },
                    span: start.join(self.prev_span()),
                })
            }
            TokenKind::Keyword(Kw::Assert | Kw::Expect | Kw::Assume) => {
                let stmt = self.parse_stmt(BlockContext::ValueBlock)?;
                Some(Item {
                    docs,
                    kind: ItemKind::TopStmt(stmt),
                    span: start.join(self.prev_span()),
                })
            }
            _ => {
                self.err("E2001", "expected top-level item", self.cur_span());
                None
            }
        }
    }

    fn parse_param_list(&mut self) -> Option<Vec<ParamDecl>> {
        if !self.eat(&TokenKind::LParen) {
            self.err("E2001", "expected `(`", self.cur_span());
            return None;
        }
        let open = self.prev_span();
        let mut params = Vec::new();
        while !self.at(&TokenKind::RParen) && !self.at(&TokenKind::Eof) {
            let name = self.parse_ident(false)?;
            if !self.eat(&TokenKind::Colon) {
                self.err(
                    "E2001",
                    "expected `:` after parameter name",
                    self.cur_span(),
                );
                return None;
            }
            let ty = self.parse_type()?;
            let default = if self.eat(&TokenKind::Assign) {
                Some(self.parse_expr(0, false)?)
            } else {
                None
            };
            let span = name.span.join(self.prev_span());
            params.push(ParamDecl {
                name,
                ty,
                default,
                span,
            });
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect_closing(TokenKind::RParen, open, ")");
        Some(params)
    }

    fn parse_type(&mut self) -> Option<TypeExpr> {
        let start = self.cur_span();
        if self.eat(&TokenKind::LBrace) {
            let open = self.prev_span();
            let mut fields = Vec::new();
            while !self.at(&TokenKind::RBrace) && !self.at(&TokenKind::Eof) {
                let fname = self.parse_ident(false)?;
                if !self.eat(&TokenKind::Colon) {
                    self.err("E2001", "expected `:` in record type", self.cur_span());
                    return None;
                }
                let fty = self.parse_type()?;
                fields.push((fname, fty));
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
            self.expect_closing(TokenKind::RBrace, open, "}");
            return Some(TypeExpr {
                kind: TypeKind::Record(fields),
                span: start.join(self.prev_span()),
            });
        }
        let id = self.parse_ident(false)?;
        let kind = match id.name.as_str() {
            "List" => {
                if !self.eat(&TokenKind::Lt) {
                    self.err("E2001", "expected `<Type>` after `List`", self.cur_span());
                    return None;
                }
                let inner = self.parse_type()?;
                if !self.eat(&TokenKind::Gt) {
                    self.err("E2001", "expected `>` closing `List<...>`", self.cur_span());
                    return None;
                }
                TypeKind::List(Box::new(inner))
            }
            "Vec2" => {
                let inner = if self.eat(&TokenKind::Lt) {
                    let t = self.parse_type()?;
                    if !self.eat(&TokenKind::Gt) {
                        self.err("E2001", "expected `>` closing `Vec2<...>`", self.cur_span());
                        return None;
                    }
                    Some(Box::new(t))
                } else {
                    None
                };
                TypeKind::Vec2(inner)
            }
            "Vec3" => {
                let inner = if self.eat(&TokenKind::Lt) {
                    let t = self.parse_type()?;
                    if !self.eat(&TokenKind::Gt) {
                        self.err("E2001", "expected `>` closing `Vec3<...>`", self.cur_span());
                        return None;
                    }
                    Some(Box::new(t))
                } else {
                    None
                };
                TypeKind::Vec3(inner)
            }
            _ => TypeKind::Named(id.name),
        };
        Some(TypeExpr {
            kind,
            span: start.join(self.prev_span()),
        })
    }

    fn parse_block(&mut self, ctx: BlockContext) -> Option<Block> {
        if self.depth >= 64 {
            self.err(
                "E2060",
                "maximum nesting depth (64) exceeded",
                self.cur_span(),
            );
            return None;
        }
        if !self.eat(&TokenKind::LBrace) {
            self.err("E2001", "expected `{`", self.cur_span());
            return None;
        }
        let open = self.prev_span();
        self.depth += 1;
        let mut stmts = Vec::new();
        let mut tail = None;
        let mut print_count = 0usize;

        while !self.at(&TokenKind::RBrace) && !self.at(&TokenKind::Eof) {
            let is_stmt_kw = matches!(
                self.cur().kind,
                TokenKind::Keyword(
                    Kw::Let
                        | Kw::Assert
                        | Kw::Expect
                        | Kw::Assume
                        | Kw::Inspect
                        | Kw::Print
                        | Kw::Instance
                        | Kw::Place
                )
            );
            if is_stmt_kw {
                if let Some(stmt) = self.parse_stmt(ctx) {
                    if matches!(stmt.kind, StmtKind::Print { .. }) {
                        print_count += 1;
                        if ctx != BlockContext::PartBody {
                            self.err(
                                "E2040",
                                "`print` is only allowed directly inside a `part` body",
                                stmt.span,
                            );
                        } else if print_count > 1 {
                            self.err(
                                "E2041",
                                "at most one `print` block is allowed per `part`",
                                stmt.span,
                            );
                        }
                    }
                    stmts.push(stmt);
                } else {
                    while !self.at(&TokenKind::Semi)
                        && !self.at(&TokenKind::RBrace)
                        && !self.at(&TokenKind::Eof)
                    {
                        self.bump();
                    }
                    self.eat(&TokenKind::Semi);
                }
            } else {
                let expr = self.parse_expr(0, false)?;
                if self.eat(&TokenKind::Semi) {
                    self.err(
                        "E2020",
                        "unused expression value; values are immutable — bind it with `let` or return it without `;`",
                        expr.span,
                    );
                } else if self.at(&TokenKind::RBrace) {
                    if matches!(ctx, BlockContext::AssemblyBody | BlockContext::PlateBody) {
                        self.err(
                            "E2031",
                            "`assembly` and `plate` blocks cannot end with a value expression",
                            expr.span,
                        );
                    } else {
                        tail = Some(Box::new(expr));
                    }
                } else {
                    self.expect_semi();
                }
            }
        }

        self.depth -= 1;
        self.expect_closing(TokenKind::RBrace, open, "}");
        if tail.is_none() && matches!(ctx, BlockContext::ValueBlock | BlockContext::PartBody) {
            self.err(
                "E2030",
                "block must end with a value expression",
                open.join(self.prev_span()),
            );
        }

        Some(Block {
            stmts,
            tail,
            span: open.join(self.prev_span()),
        })
    }

    fn parse_stmt(&mut self, ctx: BlockContext) -> Option<Stmt> {
        let start = self.cur_span();
        match &self.cur().kind {
            TokenKind::Keyword(Kw::Let) => {
                self.bump();
                let name = self.parse_ident(false)?;
                let ty = if self.eat(&TokenKind::Colon) {
                    Some(self.parse_type()?)
                } else {
                    None
                };
                if !self.eat(&TokenKind::Assign) {
                    self.err("E2001", "expected `=` in `let` statement", self.cur_span());
                    return None;
                }
                let value = self.parse_expr(0, false)?;
                self.expect_semi();
                Some(Stmt {
                    kind: StmtKind::Let { name, ty, value },
                    span: start.join(self.prev_span()),
                })
            }
            TokenKind::Keyword(Kw::Assert) => {
                self.bump();
                let cond = self.parse_expr(0, false)?;
                if !self.eat(&TokenKind::Comma) {
                    self.err(
                        "E2001",
                        "expected `, \"message\"` in `assert` statement",
                        self.cur_span(),
                    );
                    return None;
                }
                let msg = self.parse_expr(0, false)?;
                self.expect_semi();
                Some(Stmt {
                    kind: StmtKind::Assert { cond, msg },
                    span: start.join(self.prev_span()),
                })
            }
            TokenKind::Keyword(Kw::Expect) => {
                self.bump();
                let cond = self.parse_expr(0, false)?;
                if !self.eat(&TokenKind::Comma) {
                    self.err(
                        "E2001",
                        "expected `, \"message\"` in `expect` statement",
                        self.cur_span(),
                    );
                    return None;
                }
                let msg = self.parse_expr(0, false)?;
                self.expect_semi();
                Some(Stmt {
                    kind: StmtKind::Expect { cond, msg },
                    span: start.join(self.prev_span()),
                })
            }
            TokenKind::Keyword(Kw::Assume) => {
                self.bump();
                let text = self.parse_expr(0, false)?;
                self.expect_semi();
                Some(Stmt {
                    kind: StmtKind::Assume { text },
                    span: start.join(self.prev_span()),
                })
            }
            TokenKind::Keyword(Kw::Inspect) => {
                self.bump();
                let label = self.parse_expr(0, false)?;
                if !self.eat(&TokenKind::Comma) {
                    self.err(
                        "E2001",
                        "expected `, expr` in `inspect` statement",
                        self.cur_span(),
                    );
                    return None;
                }
                let value = self.parse_expr(0, false)?;
                self.expect_semi();
                Some(Stmt {
                    kind: StmtKind::Inspect { label, value },
                    span: start.join(self.prev_span()),
                })
            }
            TokenKind::Keyword(Kw::Print) => {
                self.bump();
                let fields = self.parse_record_fields()?;
                self.expect_semi();
                Some(Stmt {
                    kind: StmtKind::Print { fields },
                    span: start.join(self.prev_span()),
                })
            }
            TokenKind::Keyword(Kw::Instance) => {
                self.bump();
                if ctx != BlockContext::AssemblyBody {
                    self.err(
                        "E2042",
                        "`instance` is only allowed inside `assembly`",
                        start,
                    );
                }
                let name = self.parse_ident(false)?;
                if !self.eat(&TokenKind::Assign) {
                    self.err("E2001", "expected `=` in `instance`", self.cur_span());
                    return None;
                }
                let expr = self.parse_expr(0, false)?;
                self.expect_semi();
                Some(Stmt {
                    kind: StmtKind::Instance { name, expr },
                    span: start.join(self.prev_span()),
                })
            }
            TokenKind::Keyword(Kw::Place) => {
                self.bump();
                if ctx != BlockContext::PlateBody {
                    self.err("E2042", "`place` is only allowed inside `plate`", start);
                }
                let expr = self.parse_expr(0, false)?;
                let copies = if self.eat(&TokenKind::Comma) {
                    let kw_sp = self.cur_span();
                    match &self.cur().kind {
                        TokenKind::Ident(s) if s == "copies" => {
                            self.bump();
                        }
                        _ => {
                            self.err("E2001", "expected `copies:` after `,` in `place`", kw_sp);
                            return None;
                        }
                    }
                    if !self.eat(&TokenKind::Colon) {
                        self.err("E2001", "expected `:` after `copies`", self.cur_span());
                        return None;
                    }
                    Some(self.parse_expr(0, false)?)
                } else {
                    None
                };
                self.expect_semi();
                Some(Stmt {
                    kind: StmtKind::Place { expr, copies },
                    span: start.join(self.prev_span()),
                })
            }
            _ => None,
        }
    }

    /// Letterale record oppure aggiornamento `{ ..base, k: v }` (M-61d).
    fn parse_record_expr(&mut self) -> Option<ExprKind> {
        if !self.eat(&TokenKind::LBrace) {
            self.err("E2001", "expected `{` for record", self.cur_span());
            return None;
        }
        let open = self.prev_span();
        let base = if self.eat(&TokenKind::DotDot) {
            let b = self.parse_expr(0, false)?;
            if !self.eat(&TokenKind::Comma) && !self.at(&TokenKind::RBrace) {
                self.err(
                    "E2001",
                    "expected `,` or `}` after the record spread",
                    self.cur_span(),
                );
                return None;
            }
            Some(Box::new(b))
        } else {
            None
        };
        let mut fields = Vec::new();
        while !self.at(&TokenKind::RBrace) && !self.at(&TokenKind::Eof) {
            let k = self.parse_ident(false)?;
            if !self.eat(&TokenKind::Colon) {
                self.err("E2001", "expected `:` after field name", self.cur_span());
                return None;
            }
            let v = self.parse_expr(0, false)?;
            fields.push((k, v));
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect_closing(TokenKind::RBrace, open, "}");
        Some(match base {
            Some(base) => ExprKind::RecordUpdate { base, fields },
            None => ExprKind::Record(fields),
        })
    }

    /// Braccio di `match`: `p1 | p2 [if guardia] => corpo` (M-61e).
    fn parse_match_arm(&mut self) -> Option<crate::ast::MatchArm> {
        let start = self.cur_span();
        let mut pats = vec![self.parse_pattern()?];
        while self.eat(&TokenKind::Pipe) {
            pats.push(self.parse_pattern()?);
        }
        if pats.len() > 1 {
            for p in &pats {
                if matches!(p.kind, crate::ast::PatternKind::Bind(_)) {
                    self.err(
                        "E2001",
                        "a name binding cannot be one of several `|` alternatives: use `_` or a literal",
                        p.span,
                    );
                }
            }
        }
        let guard = if self.eat_kw(Kw::If) {
            Some(self.parse_expr(0, true)?)
        } else {
            None
        };
        if !self.eat(&TokenKind::FatArrow) {
            self.err(
                "E2001",
                "expected `=>` after the match pattern",
                self.cur_span(),
            );
            return None;
        }
        let body = if self.at(&TokenKind::LBrace) {
            let b = self.parse_block(BlockContext::ValueBlock)?;
            let bsp = b.span;
            Expr {
                kind: ExprKind::Block(b),
                span: bsp,
            }
        } else {
            self.parse_expr(0, false)?
        };
        Some(crate::ast::MatchArm {
            pats,
            guard,
            body,
            span: start.join(self.prev_span()),
        })
    }

    fn parse_pattern(&mut self) -> Option<crate::ast::Pattern> {
        use crate::ast::{Pattern, PatternKind};
        let sp = self.cur_span();
        match self.cur().kind.clone() {
            TokenKind::Ident(n) if n == "_" => {
                self.bump();
                Some(Pattern {
                    kind: PatternKind::Wild,
                    span: sp,
                })
            }
            TokenKind::Ident(_) => {
                let id = self.parse_ident(false)?;
                let span = id.span;
                Some(Pattern {
                    kind: PatternKind::Bind(id),
                    span,
                })
            }
            TokenKind::Minus
            | TokenKind::Int(_)
            | TokenKind::Num(_)
            | TokenKind::Quantity { .. }
            | TokenKind::Str(_)
            | TokenKind::Keyword(Kw::True)
            | TokenKind::Keyword(Kw::False) => {
                let neg = self.eat(&TokenKind::Minus);
                let e = self.parse_primary(false)?;
                let numeric = matches!(
                    e.kind,
                    ExprKind::Int(_) | ExprKind::Num(_) | ExprKind::Quantity { .. }
                );
                let plain = matches!(e.kind, ExprKind::Str(_) | ExprKind::Bool(_));
                if !(numeric || (plain && !neg)) {
                    self.err(
                        "E2001",
                        "a `match` pattern must be a literal, `_` or a name",
                        e.span,
                    );
                    return None;
                }
                let lit = if neg {
                    Expr {
                        span: sp.join(e.span),
                        kind: ExprKind::Unary {
                            op: crate::ast::UnaryOp::Neg,
                            expr: Box::new(e),
                        },
                    }
                } else {
                    e
                };
                let span = lit.span;
                Some(Pattern {
                    kind: PatternKind::Lit(Box::new(lit)),
                    span,
                })
            }
            _ => {
                self.err(
                    "E2001",
                    "expected a `match` pattern: a literal, `_` or a name",
                    sp,
                );
                None
            }
        }
    }

    fn parse_record_fields(&mut self) -> Option<Vec<(Ident, Expr)>> {
        if !self.eat(&TokenKind::LBrace) {
            self.err("E2001", "expected `{` for record", self.cur_span());
            return None;
        }
        let open = self.prev_span();
        let mut fields = Vec::new();
        while !self.at(&TokenKind::RBrace) && !self.at(&TokenKind::Eof) {
            let k = self.parse_ident(false)?;
            if !self.eat(&TokenKind::Colon) {
                self.err("E2001", "expected `:` after field name", self.cur_span());
                return None;
            }
            let v = self.parse_expr(0, false)?;
            fields.push((k, v));
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        self.expect_closing(TokenKind::RBrace, open, "}");
        Some(fields)
    }

    fn parse_expr(&mut self, min_bp: u8, in_header: bool) -> Option<Expr> {
        let mut lhs = self.parse_unary(in_header)?;
        let mut last_non_assoc = false;

        loop {
            // Postfissi
            if self.at(&TokenKind::LParen) {
                self.bump();
                let open = self.prev_span();
                let mut args = Vec::new();
                while !self.at(&TokenKind::RParen) && !self.at(&TokenKind::Eof) {
                    let arg_start = self.cur_span();
                    let name = if matches!(self.cur().kind, TokenKind::Ident(_))
                        && matches!(self.peek_kind(1), TokenKind::Colon)
                    {
                        let n = self.parse_ident(false)?;
                        self.bump(); // `:`
                        Some(n)
                    } else {
                        None
                    };
                    let value = self.parse_expr(0, false)?;
                    let span = arg_start.join(self.prev_span());
                    args.push(CallArg { name, value, span });
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                self.expect_closing(TokenKind::RParen, open, ")");
                let sp = lhs.span.join(self.prev_span());
                lhs = Expr {
                    kind: ExprKind::Call {
                        callee: Box::new(lhs),
                        args,
                    },
                    span: sp,
                };
                last_non_assoc = false;
                continue;
            }
            if self.at(&TokenKind::LBracket) {
                self.bump();
                let open = self.prev_span();
                let index = self.parse_expr(0, false)?;
                self.expect_closing(TokenKind::RBracket, open, "]");
                let sp = lhs.span.join(self.prev_span());
                lhs = Expr {
                    kind: ExprKind::Index {
                        target: Box::new(lhs),
                        index: Box::new(index),
                    },
                    span: sp,
                };
                last_non_assoc = false;
                continue;
            }
            if self.at(&TokenKind::Dot) {
                self.bump();
                let field = self.parse_ident(false)?;
                let sp = lhs.span.join(field.span);
                lhs = Expr {
                    kind: ExprKind::Field {
                        target: Box::new(lhs),
                        field,
                    },
                    span: sp,
                };
                last_non_assoc = false;
                continue;
            }

            // Binari & Range
            let (l_bp, r_bp, non_assoc) = match &self.cur().kind {
                TokenKind::OrOr => (1, 2, false),
                TokenKind::AndAnd => (3, 4, false),
                TokenKind::EqEq | TokenKind::NotEq => (5, 6, true),
                TokenKind::Lt | TokenKind::Le | TokenKind::Gt | TokenKind::Ge => (7, 8, true),
                TokenKind::DotDot | TokenKind::DotDotEq => (9, 10, true),
                TokenKind::Pipe => (11, 12, false),
                TokenKind::Amp => (13, 14, false),
                TokenKind::Plus | TokenKind::Minus => (15, 16, false),
                TokenKind::Star | TokenKind::Slash | TokenKind::Percent => (17, 18, false),
                _ => break,
            };

            if l_bp < min_bp {
                break;
            }
            if non_assoc && last_non_assoc {
                self.err(
                    "E2010",
                    "non-associative operators cannot be chained without parentheses",
                    self.cur_span(),
                );
            }

            let op_tok = self.bump();
            let rhs = self.parse_expr(r_bp, in_header)?;
            let sp = lhs.span.join(rhs.span);

            lhs = match op_tok.kind {
                TokenKind::DotDot => Expr {
                    kind: ExprKind::Range {
                        start: Box::new(lhs),
                        end: Box::new(rhs),
                        inclusive: false,
                    },
                    span: sp,
                },
                TokenKind::DotDotEq => Expr {
                    kind: ExprKind::Range {
                        start: Box::new(lhs),
                        end: Box::new(rhs),
                        inclusive: true,
                    },
                    span: sp,
                },
                TokenKind::Pipe => operator_call("|", vec![lhs, rhs], sp),
                TokenKind::Amp => operator_call("&", vec![lhs, rhs], sp),
                other => {
                    let bin = match other {
                        TokenKind::Plus => BinaryOp::Add,
                        TokenKind::Minus => BinaryOp::Sub,
                        TokenKind::Star => BinaryOp::Mul,
                        TokenKind::Slash => BinaryOp::Div,
                        TokenKind::Percent => BinaryOp::Rem,
                        TokenKind::AndAnd => BinaryOp::And,
                        TokenKind::OrOr => BinaryOp::Or,
                        TokenKind::EqEq => BinaryOp::Eq,
                        TokenKind::NotEq => BinaryOp::NotEq,
                        TokenKind::Lt => BinaryOp::Lt,
                        TokenKind::Le => BinaryOp::Le,
                        TokenKind::Gt => BinaryOp::Gt,
                        TokenKind::Ge => BinaryOp::Ge,
                        _ => unreachable!(),
                    };
                    Expr {
                        kind: ExprKind::Binary {
                            op: bin,
                            lhs: Box::new(lhs),
                            rhs: Box::new(rhs),
                        },
                        span: sp,
                    }
                }
            };
            last_non_assoc = non_assoc;
        }

        Some(lhs)
    }

    fn parse_unary(&mut self, in_header: bool) -> Option<Expr> {
        let start = self.cur_span();
        if self.eat(&TokenKind::Minus) {
            let inner = self.parse_unary(in_header)?;
            let sp = start.join(inner.span);
            return Some(Expr {
                kind: ExprKind::Unary {
                    op: UnaryOp::Neg,
                    expr: Box::new(inner),
                },
                span: sp,
            });
        }
        if self.eat(&TokenKind::Bang) {
            let inner = self.parse_unary(in_header)?;
            let sp = start.join(inner.span);
            return Some(Expr {
                kind: ExprKind::Unary {
                    op: UnaryOp::Not,
                    expr: Box::new(inner),
                },
                span: sp,
            });
        }
        self.parse_primary(in_header)
    }

    /// `rows { 1 2 3; 4 5 6 }` (RFC A8). `rows` non è una parola chiave: è una tabella solo se
    /// seguita da `{` fuori dalle intestazioni di `if`/`for`/`where`.
    fn parse_table(&mut self, start: Span) -> Option<Expr> {
        self.bump(); // `{`
        let open = self.prev_span();
        let mut rows: Vec<Vec<Expr>> = Vec::new();
        let mut cur: Vec<Expr> = Vec::new();
        loop {
            match self.cur().kind.clone() {
                TokenKind::RBrace | TokenKind::Eof => break,
                TokenKind::Semi => {
                    self.bump();
                    self.close_table_row(&mut rows, &mut cur);
                }
                TokenKind::Minus
                | TokenKind::Int(_)
                | TokenKind::Num(_)
                | TokenKind::Quantity { .. } => {
                    cur.push(self.parse_table_cell()?);
                }
                _ => {
                    self.err(
                        "E2012",
                        "a table cell is a number, optionally negative: for expressions write a list",
                        self.cur_span(),
                    );
                    return None;
                }
            }
        }
        self.close_table_row(&mut rows, &mut cur);
        self.expect_closing(TokenKind::RBrace, open, "}");
        let sp = start.join(self.prev_span());
        if rows.is_empty() {
            self.err(
                "E2012",
                "empty table: write at least one row of numbers",
                sp,
            );
        }
        Some(Expr {
            kind: ExprKind::Table(rows),
            span: sp,
        })
    }

    fn close_table_row(&mut self, rows: &mut Vec<Vec<Expr>>, cur: &mut Vec<Expr>) {
        if cur.is_empty() {
            return;
        }
        let row = std::mem::take(cur);
        if let Some(first) = rows.first()
            && first.len() != row.len()
        {
            let sp = row[0].span.join(row[row.len() - 1].span);
            self.err(
                "E2012",
                format!(
                    "row {} has {} values, expected {}",
                    rows.len() + 1,
                    row.len(),
                    first.len()
                ),
                sp,
            );
        }
        rows.push(row);
    }

    fn parse_table_cell(&mut self) -> Option<Expr> {
        let start = self.cur_span();
        let neg = self.eat(&TokenKind::Minus);
        let sp = self.cur_span();
        let kind = match self.cur().kind.clone() {
            TokenKind::Int(i) => ExprKind::Int(i),
            TokenKind::Num(n) => ExprKind::Num(n),
            TokenKind::Quantity { value, unit } => ExprKind::Quantity {
                value,
                unit: unit.to_string(),
            },
            _ => {
                self.err("E2012", "expected a number after `-` in a table", sp);
                return None;
            }
        };
        self.bump();
        let inner = Expr { kind, span: sp };
        if !neg {
            return Some(inner);
        }
        Some(Expr {
            kind: ExprKind::Unary {
                op: UnaryOp::Neg,
                expr: Box::new(inner),
            },
            span: start.join(sp),
        })
    }

    fn parse_primary(&mut self, in_header: bool) -> Option<Expr> {
        let sp = self.cur_span();
        match self.cur().kind.clone() {
            TokenKind::Int(i) => {
                self.bump();
                Some(Expr {
                    kind: ExprKind::Int(i),
                    span: sp,
                })
            }
            TokenKind::Num(n) => {
                self.bump();
                Some(Expr {
                    kind: ExprKind::Num(n),
                    span: sp,
                })
            }
            TokenKind::Quantity { value, unit } => {
                self.bump();
                Some(Expr {
                    kind: ExprKind::Quantity {
                        value,
                        unit: unit.to_string(),
                    },
                    span: sp,
                })
            }
            TokenKind::Keyword(Kw::True) => {
                self.bump();
                Some(Expr {
                    kind: ExprKind::Bool(true),
                    span: sp,
                })
            }
            TokenKind::Keyword(Kw::False) => {
                self.bump();
                Some(Expr {
                    kind: ExprKind::Bool(false),
                    span: sp,
                })
            }
            TokenKind::Str(s) => {
                self.bump();
                Some(Expr {
                    kind: ExprKind::Str(s),
                    span: sp,
                })
            }
            TokenKind::ColorLit(c) => {
                self.bump();
                Some(Expr {
                    kind: ExprKind::ColorLit(c),
                    span: sp,
                })
            }
            TokenKind::Ident(_) => {
                let first = self.parse_ident(false)?;
                if first.name == "rows" && !in_header && self.at(&TokenKind::LBrace) {
                    return self.parse_table(first.span);
                }
                if first.name == "soft" && !in_header && self.at(&TokenKind::LParen) {
                    let open_sp = self.cur_span();
                    self.bump();
                    let k = self.parse_expr(0, false)?;
                    self.expect_closing(TokenKind::RParen, open_sp, ")");
                    let body = self.parse_block(BlockContext::ValueBlock)?;
                    let end = body.span;
                    return Some(Expr {
                        kind: ExprKind::Soft {
                            k: Box::new(k),
                            body,
                        },
                        span: first.span.join(end),
                    });
                }
                if first.name == "hard" && !in_header && self.at(&TokenKind::LBrace) {
                    let body = self.parse_block(BlockContext::ValueBlock)?;
                    let end = body.span;
                    return Some(Expr {
                        kind: ExprKind::Hard(body),
                        span: first.span.join(end),
                    });
                }
                if first.name == "sym"
                    && !in_header
                    && matches!(self.peek_kind(0), TokenKind::Ident(_))
                    && matches!(self.peek_kind(1), TokenKind::LBrace)
                {
                    let axis = self.parse_ident(false)?;
                    let body = self.parse_block(BlockContext::ValueBlock)?;
                    let end = body.span;
                    return Some(Expr {
                        kind: ExprKind::Sym { axis, body },
                        span: first.span.join(end),
                    });
                }
                if self.at(&TokenKind::ColonColon) {
                    let mut segs = vec![first];
                    while self.eat(&TokenKind::ColonColon) {
                        segs.push(self.parse_ident(false)?);
                    }
                    let end = segs.last().unwrap().span;
                    Some(Expr {
                        kind: ExprKind::Path(segs),
                        span: sp.join(end),
                    })
                } else {
                    Some(Expr {
                        kind: ExprKind::Ident(first.name),
                        span: first.span,
                    })
                }
            }
            TokenKind::LBracket => {
                self.bump();
                let open = self.prev_span();
                let mut elems = Vec::new();
                while !self.at(&TokenKind::RBracket) && !self.at(&TokenKind::Eof) {
                    let mut item = self.parse_expr(0, false)?;
                    // Nodo di rampa `valore@posizione` (O1).
                    if self.eat(&TokenKind::At) {
                        let node = self.parse_expr(0, false)?;
                        let sp = item.span.join(node.span);
                        item = operator_call("@", vec![item, node], sp);
                    }
                    elems.push(item);
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                self.expect_closing(TokenKind::RBracket, open, "]");
                Some(Expr {
                    kind: ExprKind::List(elems),
                    span: sp.join(self.prev_span()),
                })
            }
            TokenKind::LBrace => {
                if in_header {
                    self.err("E2011", "record literal inside `if`/`for`/`where` condition must be wrapped in parentheses `({ ... })`", sp);
                }
                let kind = self.parse_record_expr()?;
                Some(Expr {
                    kind,
                    span: sp.join(self.prev_span()),
                })
            }
            TokenKind::LParen => {
                self.bump();
                let open = self.prev_span();
                let inner = self.parse_expr(0, false)?;
                self.expect_closing(TokenKind::RParen, open, ")");
                Some(Expr {
                    kind: inner.kind,
                    span: sp.join(self.prev_span()),
                })
            }
            TokenKind::Keyword(Kw::Match) => {
                self.bump();
                let scrutinee = self.parse_expr(0, true)?;
                if !self.eat(&TokenKind::LBrace) {
                    self.err(
                        "E2001",
                        "expected `{` after the `match` scrutinee",
                        self.cur_span(),
                    );
                    return None;
                }
                let open = self.prev_span();
                let mut arms = Vec::new();
                while !self.at(&TokenKind::RBrace) && !self.at(&TokenKind::Eof) {
                    let arm = self.parse_match_arm()?;
                    let is_block = matches!(arm.body.kind, ExprKind::Block(_));
                    arms.push(arm);
                    if self.eat(&TokenKind::Comma) {
                        continue;
                    }
                    if self.at(&TokenKind::RBrace) {
                        break;
                    }
                    if is_block {
                        continue;
                    }
                    self.err(
                        "E2001",
                        "expected `,` or `}` after the match arm",
                        self.cur_span(),
                    );
                    return None;
                }
                self.expect_closing(TokenKind::RBrace, open, "}");
                if arms.is_empty() {
                    self.err(
                        "E2001",
                        "`match` needs at least one arm",
                        sp.join(self.prev_span()),
                    );
                }
                Some(Expr {
                    kind: ExprKind::Match {
                        scrutinee: Box::new(scrutinee),
                        arms,
                    },
                    span: sp.join(self.prev_span()),
                })
            }
            TokenKind::Keyword(Kw::If) => {
                self.bump();
                let cond = self.parse_expr(0, true)?;
                let then_block = self.parse_block(BlockContext::ValueBlock)?;
                let else_branch = if self.eat_kw(Kw::Else) {
                    if self.at_kw(Kw::If) {
                        Some(Box::new(self.parse_primary(false)?))
                    } else {
                        let eb = self.parse_block(BlockContext::ValueBlock)?;
                        let bsp = eb.span;
                        Some(Box::new(Expr {
                            kind: ExprKind::Block(eb),
                            span: bsp,
                        }))
                    }
                } else {
                    None
                };
                Some(Expr {
                    kind: ExprKind::If {
                        cond: Box::new(cond),
                        then_block,
                        else_branch,
                    },
                    span: sp.join(self.prev_span()),
                })
            }
            TokenKind::Keyword(Kw::For) => {
                self.bump();
                let mut binds = Vec::new();
                loop {
                    let first = self.parse_ident(false)?;
                    let (index, var) = if self.eat(&TokenKind::Comma) {
                        (Some(first), self.parse_ident(false)?)
                    } else {
                        (None, first)
                    };
                    if !self.eat_kw(Kw::In) {
                        self.err(
                            "E2001",
                            "expected `in` after `for` variable",
                            self.cur_span(),
                        );
                        return None;
                    }
                    let iter = self.parse_expr(0, true)?;
                    binds.push(crate::ast::ForBind { index, var, iter });
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                let filter = if self.eat_kw(Kw::Where) {
                    Some(Box::new(self.parse_expr(0, true)?))
                } else {
                    None
                };
                let body = self.parse_block(BlockContext::ValueBlock)?;
                Some(Expr {
                    kind: ExprKind::For {
                        binds,
                        filter,
                        body,
                    },
                    span: sp.join(self.prev_span()),
                })
            }
            TokenKind::Pipe | TokenKind::OrOr => {
                let mut params = Vec::new();
                if !self.eat(&TokenKind::OrOr) {
                    self.bump();
                    while !self.at(&TokenKind::Pipe) && !self.at(&TokenKind::Eof) {
                        let name = self.parse_ident(false)?;
                        let ty = if self.eat(&TokenKind::Colon) {
                            self.parse_type()?
                        } else {
                            crate::ast::TypeExpr {
                                kind: crate::ast::TypeKind::Named("_".to_string()),
                                span: name.span,
                            }
                        };
                        let span = name.span.join(self.prev_span());
                        params.push(crate::ast::ParamDecl {
                            name,
                            ty,
                            default: None,
                            span,
                        });
                        if !self.eat(&TokenKind::Comma) {
                            break;
                        }
                    }
                    if !self.eat(&TokenKind::Pipe) {
                        self.err(
                            "E2001",
                            "expected `|` to close the lambda parameters",
                            self.cur_span(),
                        );
                        return None;
                    }
                }
                let body = if self.at(&TokenKind::LBrace) {
                    let b = self.parse_block(BlockContext::ValueBlock)?;
                    let bsp = b.span;
                    Expr {
                        kind: ExprKind::Block(b),
                        span: bsp,
                    }
                } else {
                    self.parse_expr(0, in_header)?
                };
                Some(Expr {
                    kind: ExprKind::Lambda {
                        params,
                        body: Box::new(body),
                    },
                    span: sp.join(self.prev_span()),
                })
            }
            _ => {
                self.err("E2001", "expected expression", sp);
                None
            }
        }
    }
}

/// `a & b`, `a | b` e `b@t` diventano chiamate a un nome che nessun sorgente puo' scrivere:
/// niente varianti nuove nell'AST. `sloth-lower` le consuma prima del risolutore.
fn operator_call(op: &str, operands: Vec<Expr>, span: crate::ast::Span) -> Expr {
    let args = operands
        .into_iter()
        .map(|value| CallArg {
            name: None,
            span: value.span,
            value,
        })
        .collect();
    Expr {
        kind: ExprKind::Call {
            callee: Box::new(Expr {
                kind: ExprKind::Ident(op.into()),
                span,
            }),
            args,
        },
        span,
    }
}
