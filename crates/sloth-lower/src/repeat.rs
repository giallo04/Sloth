// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! `s.repeat(...)` (O5): un solo nome per i pattern 1.x.
//!
//! La riscrittura produce la chiamata 1.x corrispondente, quindi l'IR e' identico.
//! Non e' un passo a se': la invoca [`crate::sugar`] (D-57).

use sloth_syntax::ast::*;
use std::collections::HashSet;

/// Argomenti che scelgono il layout: ne e' ammesso uno solo.
const LAYOUTS: [&str; 6] = ["around", "step", "along", "on", "at", "within"];

fn named(name: &str, value: Expr) -> CallArg {
    CallArg {
        name: Some(Ident {
            name: name.into(),
            span: value.span,
        }),
        span: value.span,
        value,
    }
}

fn positional(value: Expr) -> CallArg {
    CallArg {
        name: None,
        span: value.span,
        value,
    }
}

fn ident(name: &str, span: Span) -> Expr {
    Expr {
        kind: ExprKind::Ident(name.into()),
        span,
    }
}

/// Raggio di `sphere(...)` usato come supporto di `on:`.
fn sphere_radius(e: &Expr, user_fns: &HashSet<String>) -> Option<Expr> {
    let ExprKind::Call { callee, args } = &e.kind else {
        return None;
    };
    let is_sphere = matches!(&callee.kind, ExprKind::Ident(n) if n == "sphere");
    if !is_sphere || user_fns.contains("sphere") || args.len() != 1 {
        return None;
    }
    let arg = &args[0];
    if arg.name.as_ref().is_some_and(|n| n.name == "r") {
        return Some(arg.value.clone());
    }
    if arg.name.as_ref().is_some_and(|n| n.name != "d") {
        return None;
    }
    // il posizionale di `sphere` e' il diametro (gruppo `d`/`r`)
    Some(Expr {
        kind: ExprKind::Binary {
            op: BinaryOp::Div,
            lhs: Box::new(arg.value.clone()),
            rhs: Box::new(Expr {
                kind: ExprKind::Int(2),
                span: arg.span,
            }),
        },
        span: arg.value.span,
    })
}

/// Riscrive `target.repeat(...)` in `callee`/`args`. In caso di errore l'albero non cambia.
pub(crate) fn lower(
    callee: &mut Expr,
    args: &mut Vec<CallArg>,
    user_fns: &HashSet<String>,
) -> Result<(), String> {
    let ExprKind::Field { target, field } = &callee.kind else {
        return Ok(());
    };
    let (target, span) = ((**target).clone(), field.span);

    let mut pos: Vec<Expr> = Vec::new();
    let mut kw: Vec<(String, Expr)> = Vec::new();
    for a in args.iter() {
        match &a.name {
            None => pos.push(a.value.clone()),
            Some(n) => {
                if kw.iter().any(|(k, _)| *k == n.name) {
                    return Err(format!("`repeat` repeats the argument `{}`", n.name));
                }
                kw.push((n.name.clone(), a.value.clone()));
            }
        }
    }
    let has = |k: &str| kw.iter().any(|(n, _)| n == k);
    let chosen: Vec<&str> = LAYOUTS
        .iter()
        .copied()
        // con `along:` il `step:` e' la spaziatura lungo il percorso
        .filter(|l| has(l) && !(*l == "step" && has("along")))
        .collect();
    let [layout] = chosen[..] else {
        return Err(if chosen.is_empty() {
            "`repeat` needs a layout: `around:`, `step:`, `along:`, `on:`, `at:` or `within:`"
                .into()
        } else {
            format!(
                "`repeat` got two layouts (`{}`): choose one",
                chosen.join("`, `")
            )
        });
    };

    let allowed: &[&str] = match layout {
        "around" => &["around", "angle"],
        "step" => &["step", "hex", "align", "k"],
        "along" => &[
            "along",
            "step",
            "align",
            "up",
            "scale_range",
            "jitter",
            "seed",
            "k",
        ],
        "on" => &["on", "seed", "align_normal", "min_dist", "k"],
        "at" => &["at", "k"],
        _ => &["within", "seed", "yaw", "k"],
    };
    if let Some((bad, _)) = kw.iter().find(|(n, _)| !allowed.contains(&n.as_str())) {
        return Err(format!("`repeat` with `{layout}:` has no argument `{bad}`"));
    }

    let value = kw
        .iter()
        .find(|(n, _)| n == layout)
        .map(|(_, v)| v.clone())
        .ok_or_else(|| format!("`repeat` is missing `{layout}:`"))?;
    let rest: Vec<CallArg> = kw
        .iter()
        .filter(|(n, _)| n != layout && n != "hex")
        .map(|(n, v)| named(n, v.clone()))
        .collect();
    let one_count = |pos: &[Expr]| -> Result<Expr, String> {
        match pos {
            [n] => Ok(n.clone()),
            _ => Err(format!("`repeat` with `{layout}:` needs exactly one count")),
        }
    };

    // Nome 1.x, ricevente (`None` = il bersaglio di `repeat`) e argomenti.
    let (name, receiver, out): (&str, Option<Expr>, Vec<CallArg>) = match layout {
        "around" => {
            let mut axis = value;
            if let ExprKind::Ident(a) = &axis.kind
                && matches!(a.as_str(), "x" | "y" | "z")
            {
                axis.kind = ExprKind::Str(a.clone());
            }
            let mut out = vec![positional(one_count(&pos)?), named("axis", axis)];
            out.extend(rest);
            ("polar_pattern", None, out)
        }
        "step" => {
            let hex = kw
                .iter()
                .any(|(n, v)| n == "hex" && matches!(v.kind, ExprKind::Bool(true)));
            match (pos.as_slice(), hex) {
                ([nx, ny], true) => {
                    let mut out = vec![
                        positional(nx.clone()),
                        positional(ny.clone()),
                        positional(value),
                    ];
                    out.extend(rest);
                    ("hex_pattern", None, out)
                }
                ([nx, ny], false) => {
                    let ExprKind::List(items) = &value.kind else {
                        return Err("a grid needs `step: [dx, dy]`".into());
                    };
                    let [dx, dy] = items.as_slice() else {
                        return Err("a grid needs `step: [dx, dy]`".into());
                    };
                    let mut out = vec![
                        positional(nx.clone()),
                        positional(ny.clone()),
                        positional(dx.clone()),
                        positional(dy.clone()),
                    ];
                    if kw.iter().any(|(n, _)| n == "k") {
                        return Err("a rectangular grid has no argument `k`".into());
                    }
                    out.extend(rest);
                    ("grid_pattern", None, out)
                }
                ([n], false) => {
                    if !rest.is_empty() {
                        return Err("a linear repeat takes only a count and `step:`".into());
                    }
                    (
                        "linear_pattern",
                        None,
                        vec![positional(n.clone()), positional(value)],
                    )
                }
                _ => {
                    return Err(
                        "`repeat` with `step:` needs `(n)`, `(nx, ny)` or `(nx, ny, hex: true)`"
                            .into(),
                    );
                }
            }
        }
        "along" => {
            if pos.len() > 1 {
                return Err("`repeat` with `along:` takes at most one count".into());
            }
            let mut out = vec![positional(value)];
            out.extend(pos.iter().cloned().map(positional));
            out.extend(rest);
            ("path_pattern", None, out)
        }
        "on" => {
            let count = one_count(&pos)?;
            if let Some(r) = sphere_radius(&value, user_fns) {
                if has("seed") || has("min_dist") {
                    return Err("`on: sphere(...)` is deterministic: remove `seed:`".into());
                }
                let mut out = vec![positional(count), named("r", r)];
                out.extend(rest);
                ("spherical_pattern", None, out)
            } else {
                if !has("seed") {
                    return Err("`repeat` on a surface needs `seed:`".into());
                }
                let mut out = vec![positional(target.clone()), positional(count)];
                out.extend(rest);
                ("surface_pattern", Some(value), out)
            }
        }
        "at" => {
            if !pos.is_empty() {
                return Err("`repeat(at: frames)` takes no count".into());
            }
            let mut out = vec![positional(value)];
            out.extend(rest);
            ("instances", None, out)
        }
        _ => {
            let ExprKind::List(items) = &value.kind else {
                return Err("`within:` needs `[min, max]`".into());
            };
            let [lo, hi] = items.as_slice() else {
                return Err("`within:` needs `[min, max]`".into());
            };
            let Some((_, seed)) = kw.iter().find(|(n, _)| n == "seed") else {
                return Err("`repeat(within:)` needs `seed:`".into());
            };
            let mut out = vec![
                positional(one_count(&pos)?),
                positional(lo.clone()),
                positional(hi.clone()),
                positional(seed.clone()),
            ];
            out.extend(
                kw.iter()
                    .filter(|(n, _)| n == "yaw" || n == "k")
                    .map(|(n, v)| named(n, v.clone())),
            );
            ("scatter", None, out)
        }
    };

    match receiver {
        // `item.repeat(on: s)` -> `surface_pattern(s, item, n)`
        Some(surface) => {
            let mut all = vec![positional(surface)];
            all.extend(out);
            *callee = ident(name, span);
            *args = all;
        }
        None => {
            if let ExprKind::Field { field, .. } = &mut callee.kind {
                field.name = name.into();
            }
            *args = out;
        }
    }
    Ok(())
}
