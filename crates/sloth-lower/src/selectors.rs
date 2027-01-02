// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Selettori semantici (O2): parole combinabili con `&`, `|` e `-`, riscritte nei campi
//! `edges(...)` e `faces(...)` di sempre.
//!
//! Per gli spigoli ogni selettore diventa un'unione di «atomi» (un solo nodo `edges`
//! ciascuno) meno un'altra unione: `&` fonde i filtri di due atomi, così `smusso` e
//! `variable_fillet`, che vogliono un `edges(...)` semplice, restano utilizzabili.

use crate::ast_build::*;
use sloth_syntax::ast::*;

const WORDS: [&str; 12] = [
    "top",
    "bottom",
    "left",
    "right",
    "front",
    "back",
    "vertical",
    "horizontal",
    "outer",
    "inner",
    "convex",
    "concave",
];

const VALID: &str = "top, bottom, left, right, front, back, vertical, horizontal, outer, inner, \
                     convex, concave, combined with `&`, `|` and `-`";

/// Tolleranza dei filtri di posizione, in mm.
const EPS: f64 = 0.01;
/// Lato «aperto» del box di selezione, in mm.
const FAR: f64 = 1_000_000.0;

fn operator(e: &Expr) -> Option<(&str, &Expr, &Expr)> {
    match &e.kind {
        ExprKind::Call { callee, args } => match (&callee.kind, args.as_slice()) {
            (ExprKind::Ident(op), [a, b]) if op == "&" || op == "|" => {
                Some((op.as_str(), &a.value, &b.value))
            }
            _ => None,
        },
        ExprKind::Binary {
            op: BinaryOp::Sub,
            lhs,
            rhs,
        } => Some(("-", lhs, rhs)),
        _ => None,
    }
}

/// `true` se l'espressione va letta come selettore (e non come campo scritto a mano).
pub(crate) fn is_selector(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Ident(w) => WORDS.contains(&w.as_str()),
        _ => match operator(e) {
            Some(("-", lhs, _)) => is_selector(lhs),
            Some(_) => true,
            None => false,
        },
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Atom {
    dir: Option<&'static str>,
    kind: Option<&'static str>,
    lo: [bool; 3],
    hi: [bool; 3],
}

impl Atom {
    /// Intersezione dei filtri; `None` se è certamente vuota.
    fn merge(&self, o: &Atom) -> Option<Atom> {
        let one = |a: Option<&'static str>, b: Option<&'static str>| match (a, b) {
            (Some(x), Some(y)) if x != y => Err(()),
            (x, y) => Ok(x.or(y)),
        };
        let mut out = Atom {
            dir: one(self.dir, o.dir).ok()?,
            kind: one(self.kind, o.kind).ok()?,
            ..Atom::default()
        };
        for i in 0..3 {
            out.lo[i] = self.lo[i] || o.lo[i];
            out.hi[i] = self.hi[i] || o.hi[i];
            if out.lo[i] && out.hi[i] {
                return None;
            }
        }
        // uno spigolo parallelo a un asse non sta per intero su una faccia perpendicolare
        // ad esso; il caso resta al kernel, che segnala la selezione vuota.
        Some(out)
    }
}

#[derive(Debug, Default)]
struct Sel {
    any: Vec<Atom>,
    not: Vec<Atom>,
}

fn side(axis: usize, max: bool) -> Atom {
    let mut a = Atom::default();
    if max {
        a.hi[axis] = true;
    } else {
        a.lo[axis] = true;
    }
    a
}

fn word(w: &str) -> Option<Sel> {
    let one = |a: Atom| Sel {
        any: vec![a],
        not: Vec::new(),
    };
    let dir = |d| Atom {
        dir: Some(d),
        ..Atom::default()
    };
    let kind = |k| Atom {
        kind: Some(k),
        ..Atom::default()
    };
    let outer = || vec![side(0, false), side(0, true), side(1, false), side(1, true)];
    Some(match w {
        "left" => one(side(0, false)),
        "right" => one(side(0, true)),
        "front" => one(side(1, false)),
        "back" => one(side(1, true)),
        "bottom" => one(side(2, false)),
        "top" => one(side(2, true)),
        "vertical" => one(dir("z")),
        "horizontal" => Sel {
            any: vec![dir("x"), dir("y")],
            not: Vec::new(),
        },
        "convex" => one(kind("convex")),
        "concave" => one(kind("concave")),
        "outer" => Sel {
            any: outer(),
            not: Vec::new(),
        },
        "inner" => Sel {
            any: vec![Atom::default()],
            not: outer(),
        },
        _ => return None,
    })
}

fn eval(e: &Expr) -> Result<Sel, String> {
    if let ExprKind::Ident(w) = &e.kind {
        return word(w).ok_or_else(|| format!("unknown selector `{w}`: valid are {VALID}"));
    }
    let Some((op, a, b)) = operator(e) else {
        return Err(format!(
            "only selector words can be combined: valid are {VALID}"
        ));
    };
    let (l, r) = (eval(a)?, eval(b)?);
    match op {
        "&" => {
            let mut any = Vec::new();
            for x in &l.any {
                for y in &r.any {
                    if let Some(m) = x.merge(y)
                        && !any.contains(&m)
                    {
                        any.push(m);
                    }
                }
            }
            let mut not = l.not;
            not.extend(r.not);
            Ok(Sel { any, not })
        }
        "|" => {
            if !l.not.is_empty() || !r.not.is_empty() {
                return Err(
                    "a selector with `-` or `inner` cannot be an operand of `|`: apply `-` last"
                        .into(),
                );
            }
            let mut any = l.any;
            any.extend(r.any);
            Ok(Sel {
                any,
                not: Vec::new(),
            })
        }
        _ => {
            if !r.not.is_empty() {
                return Err("the right side of `-` cannot contain `-` or `inner`".into());
            }
            let mut not = l.not;
            not.extend(r.any);
            Ok(Sel { any: l.any, not })
        }
    }
}

fn corner(target: &Expr, flags: &[bool; 3], max_side: bool) -> Expr {
    let sp = target.span;
    let items = (0..3)
        .map(|i| {
            let axis = ["x", "y", "z"][i];
            match (flags[i], max_side) {
                // lato massimo: `within_min` = bordo superiore meno la tolleranza
                (true, true) => bin(BinaryOp::Sub, bbox_at(target, "max", axis), mm(EPS, sp)),
                (true, false) => bin(BinaryOp::Add, bbox_at(target, "min", axis), mm(EPS, sp)),
                (false, true) => mm(-FAR, sp),
                (false, false) => mm(FAR, sp),
            }
        })
        .collect();
    list(items, sp)
}

fn render(target: &Expr, a: &Atom, region: Option<&Expr>) -> Expr {
    let sp = target.span;
    let mut args = vec![pos(target.clone())];
    if let Some(d) = a.dir {
        args.push(named("dir", string(d, sp)));
    }
    if let Some(k) = a.kind {
        args.push(named("kind", string(k, sp)));
    }
    if a.hi.contains(&true) {
        args.push(named("within_min", corner(target, &a.hi, true)));
    }
    if a.lo.contains(&true) {
        args.push(named("within_max", corner(target, &a.lo, false)));
    }
    if let Some(r) = region {
        args.push(named("r", r.clone()));
    }
    call("edges", args, sp)
}

fn union_of(mut v: Vec<Expr>, sp: Span) -> Expr {
    if v.len() == 1 {
        v.remove(0)
    } else {
        call("union", vec![pos(list(v, sp))], sp)
    }
}

/// Selettore di spigoli. `radius` è il raggio del raccordo: serve alle selezioni composte,
/// che non si possono rigenerare nel valutatore. `simple_only` vale per `chamfer`.
pub(crate) fn edges(
    target: &Expr,
    sel: &Expr,
    radius: Option<&Expr>,
    simple_only: bool,
) -> Result<Expr, String> {
    let s = eval(sel)?;
    if s.any.is_empty() {
        return Err(format!("this selector selects nothing: valid are {VALID}"));
    }
    let composite = s.any.len() > 1 || !s.not.is_empty();
    if composite && simple_only {
        return Err("`chamfer` takes only selectors joined by `&` (no `|`, `-`, `outer`)".into());
    }
    let region = match radius {
        Some(r) if composite => Some(bin(BinaryOp::Mul, r.clone(), int(2, r.span))),
        _ => None,
    };
    let sp = sel.span;
    let make = |atoms: &[Atom]| {
        union_of(
            atoms
                .iter()
                .map(|a| render(target, a, region.as_ref()))
                .collect(),
            sp,
        )
    };
    let positive = make(&s.any);
    if s.not.is_empty() {
        Ok(positive)
    } else {
        Ok(bin(BinaryOp::Sub, positive, make(&s.not)))
    }
}

/// Selettore di facce: i campi `faces(...)` si combinano direttamente.
pub(crate) fn faces(target: &Expr, sel: &Expr) -> Result<Expr, String> {
    let sp = sel.span;
    let face = |dir: &str| {
        call(
            "faces",
            vec![pos(target.clone()), named("dir", string(dir, sp))],
            sp,
        )
    };
    if let ExprKind::Ident(w) = &sel.kind {
        return Ok(match w.as_str() {
            "top" => face("z"),
            "bottom" => face("-z"),
            "left" => face("-x"),
            "right" => face("x"),
            "front" => face("-y"),
            "back" => face("y"),
            "vertical" => union_of(
                vec![face("x"), face("-x"), face("y"), face("-y")],
                sp,
            ),
            "horizontal" => union_of(vec![face("z"), face("-z")], sp),
            other => {
                return Err(format!(
                    "`{other}` does not select faces: use top, bottom, left, right, front, back, vertical or horizontal"
                ));
            }
        });
    }
    let Some((op, a, b)) = operator(sel) else {
        return Err("only selector words can be combined in `faces:`".into());
    };
    let (l, r) = (faces(target, a)?, faces(target, b)?);
    Ok(match op {
        "&" => call("intersection", vec![pos(list(vec![l, r], sp))], sp),
        "|" => call("union", vec![pos(list(vec![l, r], sp))], sp),
        _ => bin(BinaryOp::Sub, l, r),
    })
}
