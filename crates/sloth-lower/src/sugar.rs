// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Riscritture sintattiche di `sloth 2.0;` (RFC A2 e A3).
//!
//! Dopo il parsing e prima del risolutore:
//! - `.at(x, y, z)` diventa `.move(by: [x, y, z])` (assi omessi a 0);
//! - `.color(c)` diventa `.paint(c)`;
//! - `#8a6242` diventa `hex("#8a6242")`;
//! - `rows { 1 2; 3 4 }` diventa `[[1, 2], [3, 4]]` (RFC A8).
//!
//! Nessun builtin nuovo: l'albero riscritto è quello della forma 1.x, quindi l'IR è identico.
//! Il formattatore lavora sull'albero non riscritto e conserva le forme brevi.

use sloth_diag::{Diagnostic, SourceFile};
use sloth_syntax::ast::*;
use std::collections::HashSet;

fn diag(sf: &SourceFile, code: &str, msg: String, at: Span) -> Diagnostic {
    Diagnostic::new(code, msg, sf.span(at.start as u32, at.end as u32))
}

fn zero(at: Span) -> Expr {
    Expr {
        kind: ExprKind::Int(0),
        span: at,
    }
}

/// `#RRGGBB` o `#RRGGBBAA`, come `hex`.
fn valid_color(c: &str) -> bool {
    let d = c.strip_prefix('#').unwrap_or("");
    (d.len() == 6 || d.len() == 8) && d.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Vettore `by:` di `.at(...)` o `.rot(...)`; `Err` con il motivo se gli argomenti non sono validi.
fn vec3_args(
    method: &str,
    allow_positional: bool,
    args: &[CallArg],
    at: Span,
) -> Result<CallArg, String> {
    let by = |value: Expr| CallArg {
        name: Some(Ident {
            name: "by".into(),
            span: at,
        }),
        span: value.span,
        value,
    };
    if args.is_empty() {
        return Err(if allow_positional {
            format!("`.{method}` needs at least one argument: `.{method}(x, y, z)`")
        } else {
            format!("`.{method}` needs at least one axis: `.{method}(x: 30)`")
        });
    }
    let named = args.iter().filter(|a| a.name.is_some()).count();
    if named == 1 && args.len() == 1 && args[0].name.as_ref().is_some_and(|n| n.name == "by") {
        return Ok(args[0].clone());
    }
    if named > 0 && named < args.len() {
        return Err(format!(
            "`.{method}` takes either positional values or `x:`/`y:`/`z:`, not both"
        ));
    }
    let mut axes: [Option<Expr>; 3] = [None, None, None];
    if named == 0 {
        if args.len() == 1 && matches!(args[0].value.kind, ExprKind::List(_)) {
            return Ok(by(args[0].value.clone()));
        }
        if !allow_positional {
            return Err(format!(
                "`.{method}` needs axis names `x:`, `y:`, `z:` or a list (or `by:`)"
            ));
        }
        if args.len() > 3 {
            return Err(format!("`.{method}` takes at most 3 values (x, y, z)"));
        }
        for (i, a) in args.iter().enumerate() {
            axes[i] = Some(a.value.clone());
        }
    } else {
        for a in args {
            let n = a.name.as_ref().map_or("", |n| n.name.as_str());
            let i = match n {
                "x" => 0,
                "y" => 1,
                "z" => 2,
                _ => {
                    return Err(format!(
                        "`.{method}` has no argument `{n}`: use `x`, `y`, `z` or `by`"
                    ));
                }
            };
            if axes[i].is_some() {
                return Err(format!("`.{method}` repeats the axis `{n}`"));
            }
            axes[i] = Some(a.value.clone());
        }
    }
    let items = axes
        .into_iter()
        .map(|v| v.unwrap_or_else(|| zero(at)))
        .collect();
    Ok(by(Expr {
        kind: ExprKind::List(items),
        span: at,
    }))
}

/// Applica le riscritture. `is_v2(offset)` dice se l'offset del testo espanso sta in un file
/// `sloth 2.0;` (ogni file ha il proprio dialetto, come per le unità). Nei file 1.x si segnalano
/// solo i `#colore`.
pub fn apply(sf: &SourceFile, m: &mut Module, is_v2: &dyn Fn(usize) -> bool) -> Vec<Diagnostic> {
    let user_fns: HashSet<String> = m
        .items
        .iter()
        .filter_map(|it| match &it.kind {
            ItemKind::Fn { name, .. } => Some(name.name.clone()),
            _ => None,
        })
        .collect();
    let mut diags = Vec::new();
    crate::units::walk_module(m, &mut |e| {
        let span = e.span;
        let v2 = is_v2(span.start);
        match &mut e.kind {
            ExprKind::ColorLit(c) => {
                let c = c.clone();
                if !v2 {
                    diags.push(
                        diag(sf, "E2008", format!("`{c}` requires `sloth 2.0;`"), span)
                            .with_help("write `sloth 2.0;` first, or use `hex(\"#RRGGBB\")`"),
                    );
                    e.kind = ExprKind::Error;
                } else if !valid_color(&c) {
                    diags.push(
                        diag(sf, "E2008", format!("invalid color `{c}`"), span)
                            .with_help("expected `#RRGGBB` or `#RRGGBBAA` (hexadecimal digits)"),
                    );
                    e.kind = ExprKind::Error;
                } else {
                    let lit = Expr {
                        kind: ExprKind::Str(c),
                        span,
                    };
                    e.kind = ExprKind::Call {
                        callee: Box::new(Expr {
                            kind: ExprKind::Ident("hex".into()),
                            span,
                        }),
                        args: vec![CallArg {
                            name: None,
                            value: lit,
                            span,
                        }],
                    };
                }
            }
            ExprKind::Table(rows) => {
                if v2 {
                    let rows = std::mem::take(rows);
                    let items = rows
                        .into_iter()
                        .map(|r| Expr {
                            span: r[0].span.join(r[r.len() - 1].span),
                            kind: ExprKind::List(r),
                        })
                        .collect();
                    e.kind = ExprKind::List(items);
                } else {
                    diags.push(
                        diag(
                            sf,
                            "E2013",
                            "`rows { ... }` requires `sloth 2.0;`".into(),
                            span,
                        )
                        .with_help("write `sloth 2.0;` first, or use a list of lists"),
                    );
                    e.kind = ExprKind::Error;
                }
            }
            ExprKind::Sym { axis, body } => {
                if !v2 {
                    diags.push(
                        diag(sf, "E2015", "`sym` requires `sloth 2.0;`".into(), span).with_help(
                            "write `sloth 2.0;` first, or use `symmetric(..., axis: \"x\")`",
                        ),
                    );
                    e.kind = ExprKind::Error;
                } else if !matches!(axis.name.as_str(), "x" | "y" | "z") {
                    diags.push(diag(
                        sf,
                        "E2015",
                        format!(
                            "invalid `sym` axis `{}`: expected `x`, `y` or `z`",
                            axis.name
                        ),
                        axis.span,
                    ));
                    e.kind = ExprKind::Error;
                } else {
                    let ax = axis.name.clone();
                    let ax_span = axis.span;
                    let b = Block {
                        stmts: std::mem::take(&mut body.stmts),
                        tail: body.tail.take(),
                        span: body.span,
                    };
                    e.kind = ExprKind::Call {
                        callee: Box::new(Expr {
                            kind: ExprKind::Ident("symmetric".into()),
                            span,
                        }),
                        args: vec![
                            CallArg {
                                name: None,
                                value: Expr {
                                    kind: ExprKind::Block(b),
                                    span,
                                },
                                span,
                            },
                            CallArg {
                                name: Some(Ident {
                                    name: "axis".into(),
                                    span: ax_span,
                                }),
                                value: Expr {
                                    kind: ExprKind::Str(ax),
                                    span: ax_span,
                                },
                                span: ax_span,
                            },
                        ],
                    };
                }
            }
            ExprKind::Call { callee, args } if v2 => {
                let fn_name = match &callee.kind {
                    ExprKind::Field { field, .. } => field.name.as_str(),
                    ExprKind::Ident(n) => n.as_str(),
                    _ => return,
                };
                if user_fns.contains(fn_name) {
                    return;
                }
                // D-59: avviso sul nome scritto dall'utente, prima di ogni riscrittura.
                if let Some(new) = sloth_builtins::replacement(fn_name) {
                    diags.push(diag(
                        sf,
                        "D0001",
                        format!("`{fn_name}` is deprecated: write `{new}`"),
                        span,
                    ));
                }
                if fn_name == "repeat" && matches!(callee.kind, ExprKind::Field { .. }) {
                    if let Err(msg) = crate::repeat::lower(callee, args, &user_fns) {
                        diags.push(diag(sf, "E2016", msg, span));
                        e.kind = ExprKind::Error;
                    }
                    return;
                }
                if fn_name == "box" && args.len() == 3 && args.iter().all(|a| a.name.is_none()) {
                    let items: Vec<Expr> = args.drain(..).map(|a| a.value).collect();
                    args.push(CallArg {
                        name: None,
                        value: Expr {
                            kind: ExprKind::List(items),
                            span,
                        },
                        span,
                    });
                }
                if matches!(fn_name, "taper" | "twist") {
                    let is_method = matches!(callee.kind, ExprKind::Field { .. });
                    let param_idx = if is_method { 0 } else { 1 };
                    let param_name = if fn_name == "taper" {
                        "scale_end"
                    } else {
                        "angle"
                    };
                    let expected_start = if fn_name == "taper" { 1.0 } else { 0.0 };
                    let target_arg = args.iter_mut().enumerate().find(|(idx, a)| {
                        a.name.as_ref().is_some_and(|n| n.name == param_name)
                            || (a.name.is_none() && *idx == param_idx)
                    });
                    if let Some((_, arg)) = target_arg
                        && let ExprKind::List(items) = &mut arg.value.kind
                        && items.len() == 2
                    {
                        let start_ok = match &items[0].kind {
                            ExprKind::Int(i) => (*i as f64 - expected_start).abs() < 1e-9,
                            ExprKind::Num(n) => (*n - expected_start).abs() < 1e-9,
                            ExprKind::Quantity { value, .. } => {
                                (*value - expected_start).abs() < 1e-9
                            }
                            _ => false,
                        };
                        if start_ok {
                            arg.value = items.pop().unwrap();
                        }
                    }
                }
                if matches!(fn_name, "twist" | "taper" | "bend" | "shear" | "wave")
                    && !args
                        .iter()
                        .any(|a| a.name.as_ref().is_some_and(|n| n.name == "center"))
                {
                    args.push(CallArg {
                        name: Some(Ident {
                            name: "center".into(),
                            span,
                        }),
                        value: Expr {
                            kind: ExprKind::Str("auto".into()),
                            span,
                        },
                        span,
                    });
                }
                let ExprKind::Field { target, field } = &mut callee.kind else {
                    return;
                };
                match field.name.as_str() {
                    "color" if !args.is_empty() => {
                        if let ExprKind::List(items) = &mut args[0].value.kind
                            && items.len() == 2
                        {
                            let mut items = std::mem::take(items);
                            let to_expr = items.pop().unwrap();
                            let from_expr = items.pop().unwrap();
                            let sp = args[0].span;
                            field.name = "gradient".into();
                            let mut new_args = vec![
                                CallArg {
                                    name: Some(Ident {
                                        name: "from".into(),
                                        span: from_expr.span,
                                    }),
                                    value: from_expr,
                                    span: sp,
                                },
                                CallArg {
                                    name: Some(Ident {
                                        name: "to".into(),
                                        span: to_expr.span,
                                    }),
                                    value: to_expr,
                                    span: sp,
                                },
                            ];
                            for a in args.iter().skip(1) {
                                let mut a = a.clone();
                                if a.name.as_ref().is_some_and(|n| n.name == "along") {
                                    if let Some(ref mut n) = a.name {
                                        n.name = "axis".into();
                                    }
                                    if let ExprKind::Ident(ref ax) = a.value.kind
                                        && matches!(ax.as_str(), "x" | "y" | "z")
                                    {
                                        a.value.kind = ExprKind::Str(ax.clone());
                                    }
                                }
                                new_args.push(a);
                            }
                            *args = new_args;
                        } else {
                            field.name = "paint".into();
                        }
                    }
                    "engrave" | "emboss" => {
                        if let Some(first) = args.first_mut()
                            && matches!(first.value.kind, ExprKind::Str(_))
                        {
                            let sp = first.value.span;
                            let txt = first.value.clone();
                            first.value = Expr {
                                kind: ExprKind::Call {
                                    callee: Box::new(Expr {
                                        kind: ExprKind::Ident("text2d".into()),
                                        span: sp,
                                    }),
                                    args: vec![
                                        CallArg {
                                            name: None,
                                            value: txt,
                                            span: sp,
                                        },
                                        CallArg {
                                            name: Some(Ident {
                                                name: "align".into(),
                                                span: sp,
                                            }),
                                            value: Expr {
                                                kind: ExprKind::Str("center".into()),
                                                span: sp,
                                            },
                                            span: sp,
                                        },
                                    ],
                                },
                                span: sp,
                            };
                        }
                        for a in args.iter_mut() {
                            if a.name.as_ref().is_some_and(|n| n.name == "on")
                                && let ExprKind::Ident(ref face) = a.value.kind
                                && matches!(
                                    face.as_str(),
                                    "top"
                                        | "bottom"
                                        | "left"
                                        | "right"
                                        | "front"
                                        | "back"
                                        | "center"
                                )
                            {
                                let sp = a.value.span;
                                let face_str = face.clone();
                                if let Some(ref mut n) = a.name {
                                    n.name = "frame".into();
                                }
                                a.value = Expr {
                                    kind: ExprKind::Call {
                                        callee: Box::new(Expr {
                                            kind: ExprKind::Ident("anchor".into()),
                                            span: sp,
                                        }),
                                        args: vec![
                                            CallArg {
                                                name: None,
                                                value: (**target).clone(),
                                                span: sp,
                                            },
                                            CallArg {
                                                name: None,
                                                value: Expr {
                                                    kind: ExprKind::Str(face_str),
                                                    span: sp,
                                                },
                                                span: sp,
                                            },
                                        ],
                                    },
                                    span: sp,
                                };
                            }
                        }
                    }
                    "at" => match vec3_args("at", true, args, field.span) {
                        Ok(by) => {
                            field.name = "move".into();
                            *args = vec![by];
                        }
                        Err(msg) => diags.push(diag(sf, "E2009", msg, span)),
                    },
                    "rot" => match vec3_args("rot", false, args, field.span) {
                        Ok(by) => {
                            field.name = "rotate".into();
                            *args = vec![by];
                        }
                        Err(msg) => diags.push(diag(sf, "E2014", msg, span)),
                    },
                    "hole" => field.name = "hole_at".into(),
                    "on" => {
                        field.name = "place_on".into();
                        if let Some(first) = args.first_mut()
                            && let ExprKind::Field {
                                target: tgt,
                                field: face,
                            } = &first.value.kind
                            && matches!(
                                face.name.as_str(),
                                "top" | "bottom" | "left" | "right" | "front" | "back" | "center"
                            )
                        {
                            let face_name = face.name.clone();
                            let face_span = face.span;
                            first.value = (**tgt).clone();
                            if !args
                                .iter()
                                .any(|a| a.name.as_ref().is_some_and(|n| n.name == "to"))
                            {
                                args.push(CallArg {
                                    name: Some(Ident {
                                        name: "to".into(),
                                        span: face_span,
                                    }),
                                    value: Expr {
                                        kind: ExprKind::Str(face_name),
                                        span: face_span,
                                    },
                                    span: face_span,
                                });
                            }
                        }
                    }
                    "shell" => {
                        field.name = "hollow".into();
                        for a in args.iter_mut() {
                            if a.name.as_ref().is_some_and(|n| n.name == "open")
                                && let ExprKind::Ident(ref id) = a.value.kind
                                && matches!(
                                    id.as_str(),
                                    "top" | "bottom" | "left" | "right" | "front" | "back" | "none"
                                )
                            {
                                a.value.kind = ExprKind::Str(id.clone());
                            }
                        }
                    }
                    "fillet" | "chamfer" => {
                        if field.name == "fillet"
                            && !args.is_empty()
                            && let ExprKind::List(items) = &mut args[0].value.kind
                            && items.len() == 2
                        {
                            let mut items = std::mem::take(items);
                            let r1 = items.pop().unwrap();
                            let r0 = items.pop().unwrap();
                            let sp = args[0].span;
                            field.name = "variable_fillet".into();
                            let mut new_args = vec![
                                CallArg {
                                    name: Some(Ident {
                                        name: "r_start".into(),
                                        span: r0.span,
                                    }),
                                    value: r0,
                                    span: sp,
                                },
                                CallArg {
                                    name: Some(Ident {
                                        name: "r_end".into(),
                                        span: r1.span,
                                    }),
                                    value: r1,
                                    span: sp,
                                },
                            ];
                            for a in args.iter().skip(1) {
                                let mut a = a.clone();
                                if a.name.as_ref().is_some_and(|n| n.name == "along") {
                                    if let Some(ref mut n) = a.name {
                                        n.name = "axis".into();
                                    }
                                    if let ExprKind::Ident(ref ax) = a.value.kind
                                        && matches!(ax.as_str(), "x" | "y" | "z")
                                    {
                                        a.value.kind = ExprKind::Str(ax.clone());
                                    }
                                }
                                new_args.push(a);
                            }
                            *args = new_args;
                        }
                        for a in args.iter_mut() {
                            let Some(aname) = a.name.as_ref().map(|n| n.name.as_str()) else {
                                continue;
                            };
                            let ExprKind::Ident(ref sel) = a.value.kind else {
                                continue;
                            };
                            let sp = a.value.span;
                            if aname == "edges"
                                && let Some((param, val)) = match sel.as_str() {
                                    "vertical" => Some(("dir", "z")),
                                    "convex" => Some(("kind", "convex")),
                                    "concave" => Some(("kind", "concave")),
                                    _ => None,
                                }
                            {
                                a.value = Expr {
                                    kind: ExprKind::Call {
                                        callee: Box::new(Expr {
                                            kind: ExprKind::Ident("edges".into()),
                                            span: sp,
                                        }),
                                        args: vec![
                                            CallArg {
                                                name: None,
                                                value: (**target).clone(),
                                                span: sp,
                                            },
                                            CallArg {
                                                name: Some(Ident {
                                                    name: param.into(),
                                                    span: sp,
                                                }),
                                                value: Expr {
                                                    kind: ExprKind::Str(val.into()),
                                                    span: sp,
                                                },
                                                span: sp,
                                            },
                                        ],
                                    },
                                    span: sp,
                                };
                            } else if aname == "faces"
                                && let Some(dir) = match sel.as_str() {
                                    "top" => Some("z"),
                                    "bottom" => Some("-z"),
                                    "left" => Some("-x"),
                                    "right" => Some("x"),
                                    "front" => Some("-y"),
                                    "back" => Some("y"),
                                    _ => None,
                                }
                            {
                                a.value = Expr {
                                    kind: ExprKind::Call {
                                        callee: Box::new(Expr {
                                            kind: ExprKind::Ident("faces".into()),
                                            span: sp,
                                        }),
                                        args: vec![
                                            CallArg {
                                                name: None,
                                                value: (**target).clone(),
                                                span: sp,
                                            },
                                            CallArg {
                                                name: Some(Ident {
                                                    name: "dir".into(),
                                                    span: sp,
                                                }),
                                                value: Expr {
                                                    kind: ExprKind::Str(dir.into()),
                                                    span: sp,
                                                },
                                                span: sp,
                                            },
                                        ],
                                    },
                                    span: sp,
                                };
                            }
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    });
    diags
}
