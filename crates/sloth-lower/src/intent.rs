// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Operazioni a intento di `sloth 2.0;`: default A9, primitiva unica A6, rampe O1,
//! selettori O2, relazioni O3, fori e tasche O4/O8.
//!
//! Non è un passo a sé (D-57): lo invoca [`crate::sugar::apply`] dopo le riscritture
//! sintattiche, prima dell'inferenza delle unità.

use crate::ast_build::*;
use crate::selectors;
use sloth_diag::{Diagnostic, SourceFile};
use sloth_syntax::ast::*;
use std::collections::HashSet;

/// Primitive 3D centrate di default nei file 2.0, con l'indice posizionale di `align`.
const CENTERED: [(&str, Option<usize>); 7] = [
    ("box", Some(1)),
    ("sphere", None),
    ("cylinder", None),
    ("capsule", None),
    ("torus", Some(2)),
    ("rounded_box", Some(2)),
    ("chamfer_box", Some(2)),
];

/// Primitive con una gemella `field_*` a parametri compatibili (A6).
const FIELD_TWINS: [&str; 4] = ["sphere", "box", "cylinder", "torus"];

const RAMPS: &str = "ramps with nodes are accepted by `r:` of `tube`/`pipe`; two-value ramps by \
                     `fillet`, `taper`, `twist`, `color` and `lattice(wall:)`";

struct Cx<'a> {
    sf: &'a SourceFile,
    user_fns: &'a HashSet<String>,
    /// Nomi legati da `let` a una primitiva nuda.
    prim_lets: HashSet<String>,
    diags: Vec<Diagnostic>,
}

impl Cx<'_> {
    fn error(&mut self, code: &str, msg: impl Into<String>, at: Span) {
        self.diags.push(Diagnostic::new(
            code,
            msg.into(),
            self.sf.span(at.start as u32, at.end as u32),
        ));
    }

    fn fail(&mut self, e: &mut Expr, code: &str, msg: impl Into<String>) {
        let at = e.span;
        self.error(code, msg, at);
        e.kind = ExprKind::Error;
    }
}

fn bare_primitive(e: &Expr) -> bool {
    matches!(&e.kind, ExprKind::Call { callee, .. }
        if matches!(&callee.kind, ExprKind::Ident(n) if FIELD_TWINS.contains(&n.as_str())))
}

fn lets_of(stmts: &[Stmt], out: &mut HashSet<String>) {
    for s in stmts {
        if let StmtKind::Let {
            name,
            ty: None,
            value,
        } = &s.kind
            && bare_primitive(value)
        {
            out.insert(name.name.clone());
        }
    }
}

fn collect_prim_lets(m: &mut Module) -> HashSet<String> {
    let mut out = HashSet::new();
    for item in &m.items {
        match &item.kind {
            ItemKind::Fn { body, .. } | ItemKind::Part { body, .. } => {
                lets_of(&body.stmts, &mut out)
            }
            ItemKind::TopStmt(s) => lets_of(std::slice::from_ref(s), &mut out),
            _ => {}
        }
    }
    crate::units::walk_module(m, &mut |e| match &e.kind {
        ExprKind::Block(b) | ExprKind::Hard(b) => lets_of(&b.stmts, &mut out),
        ExprKind::Soft { body, .. } | ExprKind::For { body, .. } => lets_of(&body.stmts, &mut out),
        ExprKind::If { then_block, .. } => lets_of(&then_block.stmts, &mut out),
        _ => {}
    });
    out
}

pub(crate) fn apply(
    sf: &SourceFile,
    m: &mut Module,
    is_v2: &dyn Fn(usize) -> bool,
    user_fns: &HashSet<String>,
) -> Vec<Diagnostic> {
    let prim_lets = collect_prim_lets(m);
    let mut cx = Cx {
        sf,
        user_fns,
        prim_lets,
        diags: Vec::new(),
    };
    crate::units::walk_module(m, &mut |e| {
        if is_v2(e.span.start) {
            lower(&mut cx, e);
        }
    });
    // Ciò che resta di `@`, `&` e `|` non è stato consumato da nessuna operazione.
    crate::units::walk_module(m, &mut |e| {
        let ExprKind::Call { callee, .. } = &e.kind else {
            return;
        };
        let ExprKind::Ident(op) = &callee.kind else {
            return;
        };
        let op = op.clone();
        match op.as_str() {
            "@" => cx.fail(e, "E2019", format!("`@` is not accepted here: {RAMPS}")),
            "&" | "|" => {
                let msg = format!(
                    "`{op}` combines selectors in `edges:`/`faces:` only; for solids use \
                     `intersection([a, b])` or `+`, for booleans `{op}{op}`"
                );
                cx.fail(e, "E2018", msg);
            }
            _ => {}
        }
    });
    cx.diags
}

fn lower(cx: &mut Cx<'_>, e: &mut Expr) {
    let ExprKind::Call { callee, args } = &e.kind else {
        return;
    };
    let (name, recv) = match &callee.kind {
        ExprKind::Field { target, field } => (field.name.clone(), Some((**target).clone())),
        ExprKind::Ident(n) => (n.clone(), None),
        _ => return,
    };
    if cx.user_fns.contains(&name) {
        return;
    }
    let mut args = args.clone();
    match name.as_str() {
        "box" | "sphere" | "cylinder" | "capsule" | "torus" | "rounded_box" | "chamfer_box"
            if recv.is_none() =>
        {
            primitive_defaults(cx, e, &name, args);
        }
        "ellipse" if recv.is_none() => {
            let size_list = args.len() == 1
                && (args[0].name.as_ref().is_some_and(|n| n.name == "size")
                    || matches!(args[0].value.kind, ExprKind::List(_)));
            if size_list {
                cx.fail(
                    e,
                    "E2017",
                    "`ellipse` takes radii in 2.0: write `ellipse(rx, ry)` (half of the old sizes)",
                );
            }
        }
        "smooth_union"
        | "smooth_intersection"
        | "smooth_difference"
        | "field_to_solid"
        | "paint_where" => unify_field_args(cx, e, &name),
        "tube" | "pipe" => tube(cx, e, args),
        "lattice" => lattice(cx, e, recv, args),
        "taper" | "twist" => {
            let (param, idx) = if name == "taper" {
                ("scale_end", "[1, b]")
            } else {
                ("angle", "[0, b]")
            };
            let at = usize::from(recv.is_none());
            let value =
                find(&args, param).or_else(|| positional(&args, at).map(|i| &args[i].value));
            if value.is_some_and(|v| matches!(v.kind, ExprKind::List(_))) {
                cx.fail(
                    e,
                    "E2019",
                    format!("`{name}` accepts only the ramp `{idx}`: {RAMPS}"),
                );
            }
        }
        "paint" => {
            if args
                .first()
                .is_some_and(|a| matches!(a.value.kind, ExprKind::List(_)))
            {
                cx.fail(
                    e,
                    "E2019",
                    format!("a color ramp takes exactly two colors: {RAMPS}"),
                );
            }
        }
        "fillet" | "chamfer" => select(cx, e, &name, recv, args),
        "hole_at" if recv.is_some() => {
            let Some(target) = recv else {
                return;
            };
            if let Err(msg) = hole_args(&target, &mut args, cx.user_fns) {
                cx.fail(e, "E2022", msg);
                return;
            }
            if let ExprKind::Call { args: a, .. } = &mut e.kind {
                *a = args;
            }
        }
        "pocket" | "slot" => {
            if let Some(target) = recv {
                cut(cx, e, &name, target, args);
            }
        }
        "beside" | "flush" | "centered" => {
            if let Some(target) = recv {
                relation(cx, e, &name, target, &args);
            }
        }
        _ => {}
    }
}

/// A9: primitive tonde e scatole centrate; il secondo posizionale di `cylinder` è una trappola.
fn primitive_defaults(cx: &mut Cx<'_>, e: &mut Expr, name: &str, mut args: Vec<CallArg>) {
    let positionals = args.iter().filter(|a| a.name.is_none()).count();
    if name == "cylinder" && positionals > 1 {
        cx.fail(
            e,
            "E2017",
            "the second value of `cylinder` is ambiguous: write `d:` or `r:`, as in `cylinder(h, d: x)`",
        );
        return;
    }
    let align_pos = CENTERED.iter().find(|c| c.0 == name).and_then(|c| c.1);
    if find(&args, "align").is_some() || align_pos.is_some_and(|i| positionals > i) {
        return;
    }
    args.push(named("align", string("center", e.span)));
    if let ExprKind::Call { args: a, .. } = &mut e.kind {
        *a = args;
    }
}

/// Riscrive `sphere(...)` in `field_sphere(...)` (e simili) dove serve un campo.
fn to_field(cx: &mut Cx<'_>, e: &mut Expr) {
    match &mut e.kind {
        ExprKind::List(items) => {
            for it in items {
                to_field(cx, it);
            }
        }
        ExprKind::Ident(n) if cx.prim_lets.contains(n.as_str()) => {
            let msg = format!(
                "`{n}` is ambiguous here: say whether you need a solid or a field \
                 (write `field_*`, or `field_from_solid({n})`)"
            );
            cx.fail(e, "E2021", msg);
        }
        ExprKind::Call { callee, args } => {
            let ExprKind::Ident(n) = &mut callee.kind else {
                return;
            };
            if !FIELD_TWINS.contains(&n.as_str()) || cx.user_fns.contains(n.as_str()) {
                return;
            }
            let align_at = match n.as_str() {
                "box" => Some(1),
                "torus" => Some(2),
                _ => None,
            };
            let center = |v: &Expr| matches!(&v.kind, ExprKind::Str(s) if s == "center");
            let mut keep = Vec::new();
            let mut index = 0;
            for a in args.iter() {
                match &a.name {
                    Some(k) if k.name == "align" => {
                        if !center(&a.value) {
                            return;
                        }
                    }
                    Some(k) if k.name == "segments" => return,
                    None => {
                        if Some(index) == align_at {
                            if !center(&a.value) {
                                return;
                            }
                        } else {
                            keep.push(a.clone());
                        }
                        index += 1;
                    }
                    Some(_) => keep.push(a.clone()),
                }
            }
            if *n == "torus" {
                for a in &mut keep {
                    if let Some(k) = &mut a.name {
                        if k.name == "major_r" {
                            k.name = "major".into();
                        } else if k.name == "minor_r" {
                            k.name = "minor".into();
                        }
                    }
                }
            }
            *n = format!("field_{n}");
            *args = keep;
        }
        _ => {}
    }
}

/// A6: argomenti che in tutte le firme vogliono un campo.
fn unify_field_args(cx: &mut Cx<'_>, e: &mut Expr, name: &str) {
    let ExprKind::Call { callee, args } = &mut e.kind else {
        return;
    };
    let method = matches!(callee.kind, ExprKind::Field { .. });
    if name == "paint_where" {
        let at = usize::from(!method);
        let i = args
            .iter()
            .position(|a| a.name.as_ref().is_some_and(|n| n.name == "region"))
            .or_else(|| positional(args, at));
        if let Some(i) = i {
            to_field(cx, &mut args[i].value);
        }
        return;
    }
    if let ExprKind::Field { target, .. } = &mut callee.kind {
        to_field(cx, target);
    }
    for a in args.iter_mut() {
        if a.name.as_ref().is_none_or(|n| n.name != "k") {
            to_field(cx, &mut a.value);
        }
    }
}

/// O1: `tube(path, r: [a, b])` e `[a, b@.4, c]`.
fn tube(cx: &mut Cx<'_>, e: &mut Expr, mut args: Vec<CallArg>) {
    let ri = args
        .iter()
        .position(|a| a.name.as_ref().is_some_and(|n| n.name == "r"));
    if let Some(ri) = ri
        && let ExprKind::List(items) = args[ri].value.kind.clone()
    {
        let sp = args[ri].value.span;
        if find(&args, "r_end").is_some() {
            cx.fail(
                e,
                "E2019",
                "write either a ramp in `r:` or `r_end:`, not both",
            );
            return;
        }
        let n = items.len();
        if n < 2 || ramp_node(&items[0]).is_some() || ramp_node(&items[n - 1]).is_some() {
            cx.fail(
                e,
                "E2019",
                "a ramp starts and ends with a plain value: `[a, b@.4, c]`",
            );
            return;
        }
        let (mut at, mut mid, mut last) = (Vec::new(), Vec::new(), 0.0_f64);
        for (k, item) in items.iter().enumerate().take(n - 1).skip(1) {
            let Some((value, node)) = ramp_node(item) else {
                cx.fail(
                    e,
                    "E2019",
                    format!("node {k} of the ramp needs a position: `value@0.4`"),
                );
                return;
            };
            let t = match node.kind {
                ExprKind::Num(x) => x,
                ExprKind::Int(x) => x as f64,
                _ => f64::NAN,
            };
            if !(t > last && t < 1.0) {
                cx.fail(
                    e,
                    "E2019",
                    format!("node {k} of the ramp must be a number in (0, 1), increasing"),
                );
                return;
            }
            last = t;
            at.push(num(t, node.span));
            mid.push(value.clone());
        }
        args[ri].value = items[0].clone();
        args.push(named("r_end", items[n - 1].clone()));
        if !at.is_empty() {
            args.push(named("r_at", list(at, sp)));
            args.push(named("r_mid", list(mid, sp)));
        }
    }
    let ExprKind::Call { callee, args: a } = &mut e.kind else {
        return;
    };
    match &mut callee.kind {
        ExprKind::Field { field, .. } => field.name = "pipe".into(),
        ExprKind::Ident(n) => *n = "pipe".into(),
        _ => return,
    }
    *a = args;
}

/// O1: `s.lattice(8, wall: [1.5, .5], along: z)`.
fn lattice(cx: &mut Cx<'_>, e: &mut Expr, recv: Option<Expr>, mut args: Vec<CallArg>) {
    let Some(wall) = take(&mut args, "wall") else {
        return;
    };
    let Some(target) = recv.or_else(|| positional(&args, 0).map(|i| args[i].value.clone())) else {
        return;
    };
    let along = take(&mut args, "along");
    let sp = wall.span;
    match &wall.kind {
        ExprKind::List(items) => {
            let [a, b] = items.as_slice() else {
                cx.fail(
                    e,
                    "E2019",
                    format!("`wall:` takes `x` or `[a, b]`: {RAMPS}"),
                );
                return;
            };
            let axis = match along.as_ref().map(|x| &x.kind) {
                None => "z".to_string(),
                Some(ExprKind::Ident(s) | ExprKind::Str(s))
                    if matches!(s.as_str(), "x" | "y" | "z") =>
                {
                    s.clone()
                }
                Some(_) => {
                    cx.fail(e, "E2019", "`along:` must be x, y or z");
                    return;
                }
            };
            args.push(named("thickness", a.clone()));
            args.push(named("thickness_end", b.clone()));
            args.push(named("grade_axis", string(&axis, sp)));
            args.push(named("grade_from", bbox_at(&target, "min", &axis)));
            args.push(named("grade_to", bbox_at(&target, "max", &axis)));
        }
        _ => {
            if along.is_some() {
                cx.fail(e, "E2019", "`along:` needs a ramp: `wall: [a, b]`");
                return;
            }
            args.push(named("thickness", wall.clone()));
        }
    }
    if let ExprKind::Call { args: a, .. } = &mut e.kind {
        *a = args;
    }
}

/// O2: `edges:` e `faces:` di `fillet`/`chamfer`.
fn select(cx: &mut Cx<'_>, e: &mut Expr, name: &str, recv: Option<Expr>, mut args: Vec<CallArg>) {
    let method = recv.is_some();
    let Some(target) = recv.or_else(|| positional(&args, 0).map(|i| args[i].value.clone())) else {
        return;
    };
    let size_name = if name == "fillet" { "r" } else { "c" };
    let radius = find(&args, size_name)
        .or_else(|| positional(&args, usize::from(!method)).map(|i| &args[i].value))
        .cloned();
    let mut changed = false;
    for a in &mut args {
        let Some(key) = a.name.as_ref().map(|n| n.name.clone()) else {
            continue;
        };
        if !selectors::is_selector(&a.value) {
            continue;
        }
        let out = match key.as_str() {
            "edges" => selectors::edges(&target, &a.value, radius.as_ref(), name == "chamfer"),
            "faces" => selectors::faces(&target, &a.value),
            _ => continue,
        };
        match out {
            Ok(v) => {
                a.value = v;
                changed = true;
            }
            Err(msg) => {
                cx.fail(e, "E2018", msg);
                return;
            }
        }
    }
    if changed && let ExprKind::Call { args: a, .. } = &mut e.kind {
        *a = args;
    }
}

fn screw_size(s: &str) -> bool {
    s.strip_prefix('M')
        .is_some_and(|d| !d.is_empty() && d.chars().all(|c| c.is_ascii_digit() || c == '_'))
}

/// O4: `M3` senza virgolette, `head: counter` e le posizioni con nome.
fn hole_args(
    target: &Expr,
    args: &mut [CallArg],
    user_fns: &HashSet<String>,
) -> Result<(), String> {
    if let Some(i) = positional(args, 0)
        && let ExprKind::Ident(s) = &args[i].value.kind
        && screw_size(s)
    {
        args[i].value.kind = ExprKind::Str(s.clone());
    }
    for a in args {
        let Some(key) = a.name.as_ref().map(|n| n.name.clone()) else {
            continue;
        };
        if key == "head"
            && let ExprKind::Ident(s) = &a.value.kind
        {
            let head = match s.as_str() {
                "counter" | "counterbore" => Some("counterbore"),
                "sink" | "countersink" => Some("countersink"),
                "none" => Some("none"),
                _ => None,
            };
            if let Some(h) = head {
                a.value.kind = ExprKind::Str(h.into());
            }
        }
        if key != "at" {
            continue;
        }
        let ExprKind::Call {
            callee,
            args: inner,
        } = &a.value.kind
        else {
            continue;
        };
        let ExprKind::Ident(layout) = &callee.kind else {
            continue;
        };
        if user_fns.contains(layout) {
            continue;
        }
        let points = match layout.as_str() {
            "corners" => corners(target, inner)?,
            "grid" => grid(target, inner)?,
            "ring" => ring(target, inner)?,
            "along" => along(inner)?,
            _ => continue,
        };
        a.value = points;
    }
    Ok(())
}

fn corners(t: &Expr, args: &[CallArg]) -> Result<Expr, String> {
    let [a] = args else {
        return Err("`corners` takes the inset from the edges: `corners(6)`".into());
    };
    let (inset, sp) = (a.value.clone(), a.value.span);
    let lo = |axis| bin(BinaryOp::Add, bbox_at(t, "min", axis), inset.clone());
    let hi = |axis| bin(BinaryOp::Sub, bbox_at(t, "max", axis), inset.clone());
    Ok(list(
        vec![
            list(vec![lo("x"), lo("y")], sp),
            list(vec![hi("x"), lo("y")], sp),
            list(vec![lo("x"), hi("y")], sp),
            list(vec![hi("x"), hi("y")], sp),
        ],
        sp,
    ))
}

/// `for var in 0..n, ... { tail }`.
fn comprehension(vars: Vec<(&str, Expr)>, tail: Expr) -> Expr {
    let sp = tail.span;
    let binds = vars
        .into_iter()
        .map(|(v, n)| ForBind {
            index: None,
            var: ident(v, sp),
            iter: ex(
                ExprKind::Range {
                    start: Box::new(int(0, sp)),
                    end: Box::new(n),
                    inclusive: false,
                },
                sp,
            ),
        })
        .collect();
    ex(
        ExprKind::For {
            binds,
            filter: None,
            body: Block {
                stmts: Vec::new(),
                tail: Some(Box::new(tail)),
                span: sp,
            },
        },
        sp,
    )
}

/// `grid(nx, ny)`: celle uguali sulla faccia superiore, un foro al centro di ognuna.
fn grid(t: &Expr, args: &[CallArg]) -> Result<Expr, String> {
    let [nx, ny] = args else {
        return Err("`grid` takes the two counts: `grid(4, 3)`".into());
    };
    let sp = nx.value.span;
    let coord = |axis: &str, var: &str, n: &Expr| {
        let cell = bin(BinaryOp::Div, bbox_at(t, "size", axis), n.clone());
        let k = bin(BinaryOp::Add, id(var, sp), num(0.5, sp));
        bin(
            BinaryOp::Add,
            bbox_at(t, "min", axis),
            bin(BinaryOp::Mul, cell, k),
        )
    };
    let tail = list(
        vec![coord("x", "_gi", &nx.value), coord("y", "_gj", &ny.value)],
        sp,
    );
    Ok(comprehension(
        vec![("_gi", nx.value.clone()), ("_gj", ny.value.clone())],
        tail,
    ))
}

/// `ring(n, r: radius)`: cerchio attorno al centro della faccia superiore.
fn ring(t: &Expr, args: &[CallArg]) -> Result<Expr, String> {
    let n = positional(args, 0).map(|i| args[i].value.clone());
    let (Some(n), Some(r), 2) = (n, find(args, "r").cloned(), args.len()) else {
        return Err("`ring` takes a count and a radius: `ring(6, r: 10)`".into());
    };
    let sp = n.span;
    let angle = bin(
        BinaryOp::Div,
        bin(BinaryOp::Mul, id("_ri", sp), deg(360.0, sp)),
        n.clone(),
    );
    let coord = |axis: &str, f: &str| {
        bin(
            BinaryOp::Add,
            bbox_at(t, "center", axis),
            bin(
                BinaryOp::Mul,
                r.clone(),
                call(f, vec![pos(angle.clone())], sp),
            ),
        )
    };
    let tail = list(vec![coord("x", "cos"), coord("y", "sin")], sp);
    Ok(comprehension(vec![("_ri", n)], tail))
}

/// `along(path, n)`: `n` punti a passo costante, mezzo passo dagli estremi.
fn along(args: &[CallArg]) -> Result<Expr, String> {
    let [path, n] = args else {
        return Err("`along` takes a path and a count: `along(path, 5)`".into());
    };
    let sp = path.value.span;
    let t = bin(
        BinaryOp::Div,
        bin(BinaryOp::Add, id("_ai", sp), num(0.5, sp)),
        n.value.clone(),
    );
    let point = call("point_at", vec![pos(path.value.clone()), pos(t)], sp);
    let tail = list(vec![member(point.clone(), "x"), member(point, "y")], sp);
    Ok(comprehension(vec![("_ai", n.value.clone())], tail))
}

/// O4: `s.pocket(size, depth:, at:)` e `s.slot(w, l, depth:, at:)`, tagli dalla faccia
/// superiore. I cutter sporgono già sopra lo zero, quindi non servono facce coincidenti.
fn cut(cx: &mut Cx<'_>, e: &mut Expr, name: &str, target: Expr, mut args: Vec<CallArg>) {
    let sp = e.span;
    let at = take(&mut args, "at");
    let (x, y) = match at.as_ref().map(|a| &a.kind) {
        None => (
            bbox_at(&target, "center", "x"),
            bbox_at(&target, "center", "y"),
        ),
        Some(ExprKind::List(p)) if p.len() == 2 => (p[0].clone(), p[1].clone()),
        Some(_) => {
            cx.fail(e, "E2022", format!("`.{name}` takes `at: [x, y]`"));
            return;
        }
    };
    let cutter = call(name, args, sp);
    let by = list(vec![x, y, bbox_at(&target, "max", "z")], sp);
    let moved = call("move", vec![pos(cutter), named("by", by)], sp);
    *e = bin(BinaryOp::Sub, target, moved);
    e.span = sp;
}

/// O3: `.beside(a, gap:)`, `.flush(a.left)`, `.centered(on: a)`.
fn relation(cx: &mut Cx<'_>, e: &mut Expr, name: &str, target: Expr, args: &[CallArg]) {
    let sp = e.span;
    let zero = || mm(0.0, sp);
    let delta = |other: &Expr, corner: &str, axis: &str, mine: &str| {
        bin(
            BinaryOp::Sub,
            bbox_at(other, corner, axis),
            bbox_at(&target, mine, axis),
        )
    };
    let by = match name {
        "beside" => {
            let Some(other) = positional(args, 0).map(|i| args[i].value.clone()) else {
                cx.fail(
                    e,
                    "E2022",
                    "`.beside` needs the other shape: `.beside(a, gap: 2)`",
                );
                return;
            };
            let mut x = delta(&other, "max", "x", "min");
            if let Some(gap) = find(args, "gap") {
                x = bin(BinaryOp::Add, x, gap.clone());
            }
            vec![
                x,
                delta(&other, "center", "y", "center"),
                delta(&other, "min", "z", "min"),
            ]
        }
        "flush" => {
            let face = positional(args, 0).and_then(|i| match &args[i].value.kind {
                ExprKind::Field { target, field } => Some(((**target).clone(), field.name.clone())),
                _ => None,
            });
            let picked = face.and_then(|(other, f)| {
                let (axis, side) = match f.as_str() {
                    "left" => (0, "min"),
                    "right" => (0, "max"),
                    "front" => (1, "min"),
                    "back" => (1, "max"),
                    "bottom" => (2, "min"),
                    "top" => (2, "max"),
                    _ => return None,
                };
                Some((other, axis, side))
            });
            let Some((other, axis, side)) = picked else {
                cx.fail(
                    e,
                    "E2022",
                    "`.flush` needs a face: `.flush(a.left)` (left, right, front, back, top, bottom)",
                );
                return;
            };
            let mut v = vec![zero(), zero(), zero()];
            v[axis] = delta(&other, side, ["x", "y", "z"][axis], side);
            v
        }
        _ => {
            let Some(on) = find(args, "on") else {
                cx.fail(e, "E2022", "`.centered` needs `on:`: `.centered(on: a)`");
                return;
            };
            // su una faccia si centrano solo i due assi nel suo piano
            let (other, skip) = match &on.kind {
                ExprKind::Field { target, field } => match field.name.as_str() {
                    "left" | "right" => ((**target).clone(), Some(0)),
                    "front" | "back" => ((**target).clone(), Some(1)),
                    "top" | "bottom" => ((**target).clone(), Some(2)),
                    _ => (on.clone(), None),
                },
                _ => (on.clone(), None),
            };
            (0..3)
                .map(|i| {
                    if skip == Some(i) {
                        zero()
                    } else {
                        delta(&other, "center", ["x", "y", "z"][i], "center")
                    }
                })
                .collect()
        }
    };
    *e = call(
        "move",
        vec![pos(target.clone()), named("by", list(by, sp))],
        sp,
    );
}
