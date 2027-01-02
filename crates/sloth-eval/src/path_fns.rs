// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

#![allow(unused_imports)]
//! M-28: curve e percorsi (`Value::Path`, nodo IR `Path`).
//!
//! Un percorso e' una polilinea campionata (mm; z = 0 per i 2D), foglia dell'IR: l'hash vede
//! solo i punti. `spline`, `arc` e `helix` si campionano qui; a parte sin/cos di `arc` e
//! `helix` (come le primitive) si usano solo + - * / e sqrt.

use crate::stdlib::{EvalArg, EvalContext, auto_segments, get_arg, req_f64};
use crate::value::{SolidVal, Value, cross3, normalize3};
use sloth_geom2::Region;
use sloth_ir::{IrOp, NodeId};
use std::f64::consts::{PI, TAU};

type Pt = [f64; 3];

const MAX_POINTS: usize = 1_000_000;

fn arg<'a>(args: &'a [EvalArg], pos: usize, name: &str) -> Option<&'a Value> {
    crate::stdlib::get_arg(args, pos, name)
}

fn read_points(v: &Value, who: &str) -> Result<(u8, Vec<Pt>), String> {
    let Value::List(items) = v else {
        return Err(format!("E4010: `{who}` expects a list of points"));
    };
    if items.len() > MAX_POINTS {
        return Err(format!(
            "E5310: `{who}` has too many points (max {MAX_POINTS})"
        ));
    }
    let mut dim: Option<u8> = None;
    let mut pts: Vec<Pt> = Vec::with_capacity(items.len());
    for it in items {
        let (d, p) = if let Some(p) = it.as_vec3() {
            (3u8, p)
        } else if let Some(p) = it.as_vec2() {
            (2u8, [p[0], p[1], 0.0])
        } else {
            return Err(format!(
                "E4010: `{who}` elements must be `Vec2<Length>` or `Vec3<Length>`"
            ));
        };
        let unit_ok = match it.vec_dim() {
            Some(x) if x == sloth_units::Dim::LENGTH => true,
            Some(x) if x == sloth_units::Dim::NUM => p.iter().all(|c| *c == 0.0),
            _ => false,
        };
        if !unit_ok {
            return Err(format!(
                "E4012: `{who}` points need length units (e.g. `[1mm, 2mm]`)"
            ));
        }
        if !p.iter().all(|c| c.is_finite()) {
            return Err(format!("E5310: `{who}` points must be finite"));
        }
        match dim {
            None => dim = Some(d),
            Some(prev) if prev != d => {
                return Err(format!(
                    "E4001: `{who}` mixes 2D and 3D points in the same list"
                ));
            }
            _ => {}
        }
        pts.push(p);
    }
    Ok((dim.unwrap_or(2), pts))
}

fn check_polyline(who: &str, pts: &[Pt], closed: bool) -> Result<(), String> {
    let min = if closed { 3 } else { 2 };
    if pts.len() < min {
        return Err(format!(
            "E5310: `{who}` needs at least {min} points{}",
            if closed { " when closed" } else { "" }
        ));
    }
    let n = pts.len();
    let last = if closed { n } else { n - 1 };
    for i in 0..last {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        let d2 = (b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2);
        if d2 < 1e-18 {
            return Err(format!(
                "E5310: `{who}` has coincident consecutive points (index {i})"
            ));
        }
    }
    Ok(())
}

fn make_path(
    ctx: &mut EvalContext<'_>,
    who: &str,
    dim: u8,
    closed: bool,
    pts: Vec<Pt>,
) -> Result<Value, String> {
    check_polyline(who, &pts, closed)?;
    let node = ctx.arena.intern(sloth_ir::IrOp::Path {
        dim,
        closed,
        points: pts,
    });
    Ok(Value::Path(node))
}

pub(crate) fn eval_path(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let pv = arg(args, 0, "points").ok_or("E5313: missing `points` in `path`")?;
    let closed = arg(args, usize::MAX, "closed")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let (dim, pts) = read_points(pv, "path")?;
    make_path(ctx, "path", dim, closed, pts)
}

fn catmull(p0: Pt, p1: Pt, p2: Pt, p3: Pt, t: f64) -> Pt {
    let (t2, t3) = (t * t, t * t * t);
    std::array::from_fn(|c| {
        0.5 * (2.0 * p1[c]
            + (p2[c] - p0[c]) * t
            + (2.0 * p0[c] - 5.0 * p1[c] + 4.0 * p2[c] - p3[c]) * t2
            + (3.0 * p1[c] - p0[c] - 3.0 * p2[c] + p3[c]) * t3)
    })
}

pub(crate) fn eval_spline(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let pv = arg(args, 0, "points").ok_or("E5313: missing `points` in `spline`")?;
    let closed = arg(args, usize::MAX, "closed")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let per_span = arg(args, usize::MAX, "segments")
        .and_then(Value::as_i64)
        .unwrap_or(8);
    if !(1..=256).contains(&per_span) {
        return Err("E5310: `spline` segments must be in 1..=256".into());
    }
    let per_span = per_span as usize;
    let (dim, ctrl) = read_points(pv, "spline")?;
    check_polyline("spline", &ctrl, closed)?;
    let n = ctrl.len();
    let spans = if closed { n } else { n - 1 };
    if spans.saturating_mul(per_span) > MAX_POINTS {
        return Err(format!(
            "E5310: `spline` would produce more than {MAX_POINTS} points"
        ));
    }
    let at = |i: isize| -> Pt {
        if closed {
            ctrl[i.rem_euclid(n as isize) as usize]
        } else if i < 0 {
            std::array::from_fn(|c| 2.0 * ctrl[0][c] - ctrl[1][c])
        } else if i >= n as isize {
            std::array::from_fn(|c| 2.0 * ctrl[n - 1][c] - ctrl[n - 2][c])
        } else {
            ctrl[i as usize]
        }
    };
    let mut out: Vec<Pt> = Vec::with_capacity(spans * per_span + 1);
    for s in 0..spans as isize {
        let (p0, p1, p2, p3) = (at(s - 1), at(s), at(s + 1), at(s + 2));
        for k in 0..per_span {
            out.push(catmull(p0, p1, p2, p3, k as f64 / per_span as f64));
        }
    }
    if !closed {
        out.push(ctrl[n - 1]);
    }
    make_path(ctx, "spline", dim, closed, out)
}

pub(crate) fn eval_arc(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let tau = std::f64::consts::TAU;
    let r = crate::stdlib::req_f64(args, 0, "r")?;
    let angle = crate::stdlib::req_f64(args, 1, "angle")?;
    let start = arg(args, usize::MAX, "start")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    if !r.is_finite() || r <= 0.0 {
        return Err("E5310: `arc` radius `r` must be > 0".into());
    }
    if !angle.is_finite() || angle.abs() < 1e-12 || angle.abs() > tau + 1e-9 {
        return Err("E5310: `arc` angle must be non-zero and within one turn".into());
    }
    if !start.is_finite() {
        return Err("E5310: `arc` start must be finite".into());
    }
    let n = match arg(args, usize::MAX, "segments").and_then(Value::as_i64) {
        Some(s) if (1..=100_000).contains(&s) => s as usize,
        Some(_) => return Err("E5310: `arc` segments must be in 1..=100000".into()),
        None => {
            let full = crate::stdlib::auto_segments(r, ctx.process.sag) as f64;
            ((full * angle.abs() / tau).ceil() as usize).max(2)
        }
    };
    let pts: Vec<Pt> = (0..=n)
        .map(|i| {
            let th = start + angle * (i as f64) / (n as f64);
            [r * th.cos(), r * th.sin(), 0.0]
        })
        .collect();
    make_path(ctx, "arc", 2, false, pts)
}

pub(crate) fn eval_helix(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let tau = std::f64::consts::TAU;
    let r = crate::stdlib::req_f64(args, 0, "r")?;
    let pitch = crate::stdlib::req_f64(args, 1, "pitch")?;
    let turns = crate::stdlib::req_f64(args, 2, "turns")?;
    if !r.is_finite() || r <= 0.0 {
        return Err("E5310: `helix` radius `r` must be > 0".into());
    }
    if !pitch.is_finite() || pitch == 0.0 {
        return Err("E5310: `helix` pitch must be finite and non-zero".into());
    }
    if !turns.is_finite() || turns <= 0.0 {
        return Err("E5310: `helix` turns must be > 0".into());
    }
    let per_turn = match arg(args, usize::MAX, "segments").and_then(Value::as_i64) {
        Some(s) if (3..=100_000).contains(&s) => s as usize,
        Some(_) => return Err("E5310: `helix` segments must be in 3..=100000".into()),
        None => (crate::stdlib::auto_segments(r, ctx.process.sag) as usize).max(8),
    };
    let steps = (turns * per_turn as f64).ceil();
    if steps < 1.0 || steps > MAX_POINTS as f64 {
        return Err(format!(
            "E5310: `helix` would produce more than {MAX_POINTS} points"
        ));
    }
    let steps = steps as usize;
    let pts: Vec<Pt> = (0..=steps)
        .map(|i| {
            let t = i as f64 / steps as f64;
            let th = tau * turns * t;
            [r * th.cos(), r * th.sin(), pitch * turns * t]
        })
        .collect();
    make_path(ctx, "helix", 3, false, pts)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum OffsetJoin {
    Miter,
    Bevel,
    Round,
}

fn sub3(a: Pt, b: Pt) -> Pt {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot3(a: Pt, b: Pt) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Rileva la normale del piano per una `Path3` (o ritorna `+Z` se collineare).
fn detect_path_up(pts: &[Pt], closed: bool) -> Pt {
    let n = pts.len();
    for i in 0..n {
        let prev = if i > 0 {
            Some(i - 1)
        } else if closed {
            Some(n - 1)
        } else {
            None
        };
        let next = if i + 1 < n {
            Some(i + 1)
        } else if closed {
            Some(0)
        } else {
            None
        };
        if let (Some(p), Some(nx)) = (prev, next)
            && let (Some(d1), Some(d2)) = (
                normalize3(sub3(pts[i], pts[p])),
                normalize3(sub3(pts[nx], pts[i])),
            )
            && let Some(u) = normalize3(cross3(d1, d2))
        {
            return u;
        }
    }
    [0.0, 0.0, 1.0]
}

/// Offset di una polilinea 2D o 3D nel piano perpendicolare a `up`. `delta > 0` = a sinistra
/// rispetto alla direzione di percorrenza vista da `+up`.
fn offset_polyline(
    pts: &[Pt],
    closed: bool,
    delta: f64,
    up: Pt,
    join: OffsetJoin,
    round_segs: usize,
) -> Result<Vec<Pt>, String> {
    let n = pts.len();
    if n < 2 {
        return Err("E5310: `offset_path` needs at least 2 points".into());
    }
    let seg_dir = |a: Pt, b: Pt| -> Result<Pt, String> {
        normalize3(sub3(b, a))
            .ok_or_else(|| "E5310: `offset_path` cannot offset zero-length segments".to_string())
    };
    let seg_normal = |dir: Pt| -> Result<Pt, String> {
        normalize3(cross3(up, dir))
            .ok_or_else(|| "E5310: `offset_path` segment is parallel to `up`".to_string())
    };

    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let prev = if i > 0 {
            Some(i - 1)
        } else if closed {
            Some(n - 1)
        } else {
            None
        };
        let next = if i + 1 < n {
            Some(i + 1)
        } else if closed {
            Some(0)
        } else {
            None
        };
        let d1 = prev.map(|j| seg_dir(pts[j], pts[i])).transpose()?;
        let d2 = next.map(|j| seg_dir(pts[i], pts[j])).transpose()?;
        let n1 = d1.map(seg_normal).transpose()?;
        let n2 = d2.map(seg_normal).transpose()?;

        match (d1, d2, n1, n2) {
            (Some(dir1), Some(dir2), Some(a), Some(b)) => {
                // Angolo esterno quando delta e la curvatura nel piano hanno segno opposto.
                let turn = dot3(cross3(dir1, dir2), up);
                let is_outer = delta * turn < -1e-9;
                if is_outer && join != OffsetJoin::Miter {
                    let p1 = [
                        pts[i][0] + delta * a[0],
                        pts[i][1] + delta * a[1],
                        pts[i][2] + delta * a[2],
                    ];
                    let p2 = [
                        pts[i][0] + delta * b[0],
                        pts[i][1] + delta * b[1],
                        pts[i][2] + delta * b[2],
                    ];
                    out.push(p1);
                    if join == OffsetJoin::Round && round_segs > 1 {
                        let dot = dot3(a, b).clamp(-1.0, 1.0);
                        let theta = dot.acos();
                        let sin_th = theta.sin();
                        if sin_th > 1e-6 {
                            for s in 1..round_segs {
                                let t = s as f64 / round_segs as f64;
                                let w1 = ((1.0 - t) * theta).sin() / sin_th;
                                let w2 = (t * theta).sin() / sin_th;
                                let nv = [
                                    w1 * a[0] + w2 * b[0],
                                    w1 * a[1] + w2 * b[1],
                                    w1 * a[2] + w2 * b[2],
                                ];
                                out.push([
                                    pts[i][0] + delta * nv[0],
                                    pts[i][1] + delta * nv[1],
                                    pts[i][2] + delta * nv[2],
                                ]);
                            }
                        }
                    }
                    out.push(p2);
                } else {
                    let d = 1.0 + dot3(a, b);
                    if d < 0.05 {
                        return Err(format!(
                            "E5310: `offset_path` cannot offset a turn that doubles back (vertex {i})"
                        ));
                    }
                    let off = [(a[0] + b[0]) / d, (a[1] + b[1]) / d, (a[2] + b[2]) / d];
                    out.push([
                        pts[i][0] + delta * off[0],
                        pts[i][1] + delta * off[1],
                        pts[i][2] + delta * off[2],
                    ]);
                }
            }
            (_, _, Some(a), None) | (_, _, None, Some(a)) => {
                out.push([
                    pts[i][0] + delta * a[0],
                    pts[i][1] + delta * a[1],
                    pts[i][2] + delta * a[2],
                ]);
            }
            _ => return Err("E5310: `offset_path` needs at least 2 points".into()),
        }
    }
    Ok(out)
}

pub(crate) fn eval_offset_path(
    args: &[EvalArg],
    ctx: &mut EvalContext<'_>,
) -> Result<Value, String> {
    let v = arg(args, 0, "path")
        .or_else(|| arg(args, usize::MAX, "shape"))
        .ok_or("E5313: missing `path` in `offset_path`")?;
    let Value::Path(id) = v else {
        return Err("E4010: `offset_path` expects a `Path2` or `Path3`".into());
    };
    let id = *id;
    let (dim, closed, pts) = match &ctx.arena.get(id).op {
        sloth_ir::IrOp::Path {
            dim,
            closed,
            points,
        } => (*dim, *closed, points.clone()),
        _ => return Err("E4010: `offset_path` expects a `Path2` or `Path3`".into()),
    };
    if dim != 2 && dim != 3 {
        return Err("E4010: `offset_path` expects a `Path2` or `Path3`".into());
    }
    let delta = crate::stdlib::req_f64(args, 1, "delta")?;
    if !delta.is_finite() {
        return Err("E5310: `offset_path` delta must be finite".into());
    }
    let join = match arg(args, usize::MAX, "join").and_then(Value::as_str) {
        None | Some("miter") => OffsetJoin::Miter,
        Some("bevel") => OffsetJoin::Bevel,
        Some("round") => OffsetJoin::Round,
        Some(other) => {
            return Err(format!(
                "E4013: `join` in `offset_path` must be \"miter\", \"bevel\", or \"round\", got `{other}`"
            ));
        }
    };
    let round_segs = match arg(args, usize::MAX, "segments").and_then(Value::as_i64) {
        None => 8usize,
        Some(s) if (1..=256).contains(&s) => s as usize,
        Some(_) => return Err("E5310: `offset_path` segments must be in 1..=256".into()),
    };
    let up = if dim == 2 {
        [0.0, 0.0, 1.0]
    } else if let Some(uv) = arg(args, usize::MAX, "up").and_then(Value::as_vec3) {
        normalize3(uv).ok_or("E5310: `up` in `offset_path` must be non-zero")?
    } else {
        detect_path_up(&pts, closed)
    };
    if delta.abs() <= 1e-12 {
        return Ok(Value::Path(id));
    }
    let out = offset_polyline(&pts, closed, delta, up, join, round_segs)?;
    make_path(ctx, "offset_path", dim, closed, out)
}

fn read_path(v: &Value, who: &str) -> Result<NodeId, String> {
    match v {
        Value::Path(id) => Ok(*id),
        _ => Err(format!("E4010: `{who}` expects a `Path2` or `Path3`")),
    }
}

fn build_sweep(
    ctx: &mut EvalContext<'_>,
    profile: NodeId,
    path: NodeId,
    twist: f64,
    scale: [f64; 2],
) -> Result<Value, String> {
    if !twist.is_finite() {
        return Err("E5310: `twist` must be finite".into());
    }
    if !scale[0].is_finite() || !scale[1].is_finite() || scale[0] <= 0.0 || scale[1] <= 0.0 {
        return Err("E5310: `scale` must be > 0".into());
    }
    if let Some(pieces) = crate::shape2_fns::grown_touching_pieces(ctx, profile) {
        let mut nodes = Vec::with_capacity(pieces.len());
        for pn in pieces {
            sloth_kernel::sweep::sweep_from_ir(ctx.arena, pn, path, twist, scale)
                .map_err(|e| format!("E5310: {e}"))?;
            nodes.push(ctx.arena.intern(sloth_ir::IrOp::Sweep {
                profile: pn,
                path,
                twist_rad: twist,
                scale_end: scale,
            }));
        }
        let u = ctx.arena.union(nodes);
        return Ok(Value::Solid(SolidVal::body(u)));
    }
    let node = ctx.arena.intern(sloth_ir::IrOp::Sweep {
        profile,
        path,
        twist_rad: twist,
        scale_end: scale,
    });
    // Valida subito: gli errori del kernel (curva troppo stretta, percorso chiuso, ...)
    // escono come diagnostici dell'evaluator invece che alla tassellazione.
    sloth_kernel::sweep::sweep_from_ir(ctx.arena, profile, path, twist, scale)
        .map_err(|e| format!("E5310: {e}"))?;
    Ok(Value::Solid(SolidVal::body(node)))
}

pub(crate) fn eval_sweep(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let profile = crate::shape2_fns::req_shape2(args, 0, "profile")?;
    let pv = arg(args, 1, "path").ok_or("E5313: missing `path` in `sweep`")?;
    let path = read_path(pv, "sweep")?;
    let twist = arg(args, usize::MAX, "twist")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    let scale = match arg(args, usize::MAX, "scale") {
        None => [1.0, 1.0],
        Some(v) => {
            if let Some(vec) = v.as_vec2() {
                vec
            } else if let Some(s) = v.as_f64() {
                [s, s]
            } else {
                return Err("E4010: `scale` in `sweep` expects `Num` or `Vec2<Num>`".into());
            }
        }
    };
    if let Some(gv) = arg(args, usize::MAX, "guide") {
        let guide = read_path(gv, "sweep")?;
        if !twist.is_finite() {
            return Err("E5310: `twist` must be finite".into());
        }
        if !scale[0].is_finite() || !scale[1].is_finite() || scale[0] <= 0.0 || scale[1] <= 0.0 {
            return Err("E5310: `scale` must be > 0".into());
        }
        let node = ctx.arena.intern(sloth_ir::IrOp::SweepGuide {
            profile,
            path,
            guide,
            twist_rad: twist,
            scale_end: scale,
        });
        sloth_kernel::sweep::sweep_from_ir_guided(ctx.arena, profile, path, guide, twist, scale)
            .map_err(|e| format!("E5310: {e}"))?;
        return Ok(Value::Solid(SolidVal::body(node)));
    }
    build_sweep(ctx, profile, path, twist, scale)
}

pub(crate) fn eval_pipe(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let pv = arg(args, 0, "path").ok_or("E5313: missing `path` in `pipe`")?;
    let path = read_path(pv, "pipe")?;
    let d = arg(args, 1, "d").and_then(Value::as_f64);
    let r = arg(args, usize::MAX, "r").and_then(Value::as_f64);
    let rx = arg(args, usize::MAX, "rx").and_then(Value::as_f64);
    let ry = arg(args, usize::MAX, "ry").and_then(Value::as_f64);

    if let (Some(rxv), Some(ryv)) = (rx, ry) {
        if d.is_some() || r.is_some() {
            return Err("E5314: use either `d`/`r` or `rx`/`ry`, not both".into());
        }
        if !(rxv.is_finite() && rxv > 0.0 && ryv.is_finite() && ryv > 0.0) {
            return Err("E5310: `pipe` rx and ry must be > 0".into());
        }
        let rx_end = arg(args, usize::MAX, "rx_end").and_then(Value::as_f64);
        let ry_end = arg(args, usize::MAX, "ry_end").and_then(Value::as_f64);
        if rx_end.is_some() || ry_end.is_some() {
            let r1 = rx_end.unwrap_or(rxv);
            let ry1 = ry_end.unwrap_or(ryv);
            if !(r1.is_finite() && r1 > 0.0 && ry1.is_finite() && ry1 > 0.0) {
                return Err("E5310: `pipe` rx_end and ry_end must be > 0".into());
            }
            let aspect = ((ryv + ry1) * 0.5) / ((rxv + r1) * 0.5);
            return pipe_tapered_val(args, ctx, path, rxv, r1, aspect);
        }
        let n = match arg(args, usize::MAX, "segments").and_then(Value::as_i64) {
            Some(s) if (3..=10_000).contains(&s) => s as usize,
            Some(_) => return Err("E5310: `pipe` segments must be in 3..=10000".into()),
            None => (auto_segments(rxv.max(ryv), ctx.process.sag) as usize).max(8),
        };
        let pts: Vec<[f64; 2]> = (0..n)
            .map(|i| {
                let th = TAU * (i as f64) / (n as f64);
                [rxv * th.cos(), ryv * th.sin()]
            })
            .collect();
        let reg = Region::polygon(&pts, &[]).map_err(|e| format!("{}: {e}", e.code()))?;
        let profile = ctx.arena.shape2(reg);
        return build_sweep(ctx, profile, path, 0.0, [1.0, 1.0]);
    }
    if rx.is_some() || ry.is_some() {
        return Err(
            "E5313: `pipe` needs both `rx` and `ry` for an elliptical cross-section".into(),
        );
    }

    let radius = match (d, r) {
        (Some(_), Some(_)) => return Err("E5314: specify either `d` or `r`, not both".into()),
        (Some(dv), None) => dv * 0.5,
        (None, Some(rv)) => rv,
        (None, None) => {
            return Err("E5313: missing diameter `d`, radius `r`, or `rx`/`ry` in `pipe`".into());
        }
    };
    if !radius.is_finite() || radius <= 0.0 {
        return Err("E5310: `pipe` radius must be > 0".into());
    }
    if let Some(re) = arg(args, usize::MAX, "r_end") {
        return pipe_tapered(args, ctx, path, radius, re);
    }
    let n = match arg(args, usize::MAX, "segments").and_then(Value::as_i64) {
        Some(s) if (3..=10_000).contains(&s) => s as usize,
        Some(_) => return Err("E5310: `pipe` segments must be in 3..=10000".into()),
        None => (auto_segments(radius, ctx.process.sag) as usize).max(8),
    };
    let pts: Vec<[f64; 2]> = (0..n)
        .map(|i| {
            let th = TAU * (i as f64) / (n as f64);
            [radius * th.cos(), radius * th.sin()]
        })
        .collect();
    let reg = Region::polygon(&pts, &[]).map_err(|e| format!("{}: {e}", e.code()))?;
    let profile = ctx.arena.shape2(reg);
    build_sweep(ctx, profile, path, 0.0, [1.0, 1.0])
}

/// Cono arrotondato fra due punti (stessa costruzione di `field_cone`), con eventuale
/// rapporto ellittico `aspect = ry / rx` nel piano trasversale.
fn tube_cone_elliptical(
    ctx: &mut EvalContext<'_>,
    a: Pt,
    b: Pt,
    r1: f64,
    r2: f64,
    aspect: f64,
) -> Result<NodeId, String> {
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let hxy = (d[0] * d[0] + d[1] * d[1]).sqrt();
    let len = (hxy * hxy + d[2] * d[2]).sqrt();
    if !(len > 0.0 && len.is_finite()) {
        return Err("E5332: tapered `pipe` needs distinct points".into());
    }
    let mut node = ctx
        .arena
        .field_prim(5, 0, [len, r1, r2, 0.0, 0.0, 0.0, 0.0])
        .map_err(|e| format!("E5332: {e}"))?;
    if (aspect - 1.0).abs() > 1e-9 {
        node = ctx
            .arena
            .field_scale(node, [1.0, aspect, 1.0])
            .map_err(|e| format!("E5332: {e}"))?;
    }
    let theta = libm::atan2(hxy, d[2]);
    let phi = libm::atan2(d[1], d[0]);
    if theta != 0.0 || phi != 0.0 {
        node = ctx
            .arena
            .field_rotate(node, [0.0, theta, phi])
            .map_err(|e| format!("E5332: {e}"))?;
    }
    ctx.arena
        .field_translate(node, a)
        .map_err(|e| format!("E5332: {e}"))
}

fn tube_cone(ctx: &mut EvalContext<'_>, a: Pt, b: Pt, r1: f64, r2: f64) -> Result<NodeId, String> {
    tube_cone_elliptical(ctx, a, b, r1, r2, 1.0)
}

/// `pipe(path, r:, r_end:)`: tubo a raggio lineare sulla lunghezza d'arco
/// (un cono arrotondato per segmento, uniti con `smooth_union`). Supporta percorsi chiusi.
fn pipe_tapered(
    args: &[EvalArg],
    ctx: &mut EvalContext<'_>,
    path: NodeId,
    r0: f64,
    re: &Value,
) -> Result<Value, String> {
    let r1 = re
        .as_f64()
        .ok_or("E4010: `r_end` in `pipe` expects a `Length`")?;
    if !r1.is_finite() || r1 <= 0.0 {
        return Err("E5310: `pipe` r_end must be > 0".into());
    }
    pipe_tapered_val(args, ctx, path, r0, r1, 1.0)
}

fn pipe_tapered_val(
    args: &[EvalArg],
    ctx: &mut EvalContext<'_>,
    path: NodeId,
    r0: f64,
    r1: f64,
    aspect: f64,
) -> Result<Value, String> {
    let (closed, raw) = match &ctx.arena.get(path).op {
        sloth_ir::IrOp::Path { closed, points, .. } => (*closed, points.clone()),
        _ => return Err("E4010: `pipe` expects a `Path2` or `Path3`".into()),
    };
    let pts = closed_work_pts(&raw, closed);
    if pts.len() < 2 {
        return Err("E5310: tapered `pipe` needs at least 2 distinct points".into());
    }
    if pts.len() > 4096 {
        return Err(
            "E5310: tapered `pipe` supports at most 4096 points (use fewer `segments` in `spline`)"
                .into(),
        );
    }
    let mut cum = vec![0.0f64; pts.len()];
    for i in 1..pts.len() {
        let (a, b) = (pts[i - 1], pts[i]);
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        cum[i] = cum[i - 1] + (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    }
    let total = cum[pts.len() - 1];
    let stops = ramp_stops(args, r0, r1)?;
    for w in stops.windows(2) {
        let (change, length) = ((w[1].1 - w[0].1).abs(), (w[1].0 - w[0].0) * total);
        if change >= 0.999 * length {
            return Err(format!(
                "E5332: `pipe` radius changes by {change:.3} over a length of {length:.3}: the taper is too steep (the change must be smaller than the length)"
            ));
        }
    }
    let rad = |i: usize| ramp_value(&stops, cum[i] / total);
    let mut nodes: Vec<NodeId> = Vec::with_capacity(pts.len() - 1);
    for i in 1..pts.len() {
        nodes.push(tube_cone_elliptical(
            ctx,
            pts[i - 1],
            pts[i],
            rad(i - 1),
            rad(i),
            aspect,
        )?);
    }
    let k = 0.05 * stops.iter().map(|s| s.1).fold(f64::INFINITY, f64::min);
    while nodes.len() > 1 {
        let mut next: Vec<NodeId> = Vec::with_capacity(nodes.len().div_ceil(2));
        for ch in nodes.chunks(2) {
            if ch.len() == 2 {
                next.push(
                    ctx.arena
                        .field_smooth_union(ch[0], ch[1], k)
                        .map_err(|e| format!("E5332: {e}"))?,
                );
            } else {
                next.push(ch[0]);
            }
        }
        nodes = next;
    }
    let quality = arg(args, usize::MAX, "quality");
    let explicit = arg(args, usize::MAX, "cell");
    crate::stdlib::resolve_field_solid(ctx, nodes[0], quality, explicit)
}

/// Nodi `(t, r)` di una rampa: estremi `r0`/`r1` più `r_at:`/`r_mid:` (O1, `[a, b@.4, c]`).
fn ramp_stops(args: &[EvalArg], r0: f64, r1: f64) -> Result<Vec<(f64, f64)>, String> {
    let list = |name: &str| -> Result<Vec<f64>, String> {
        match arg(args, usize::MAX, name) {
            None => Ok(Vec::new()),
            Some(Value::List(items)) => items
                .iter()
                .map(|v| {
                    v.as_f64()
                        .filter(|x| x.is_finite())
                        .ok_or_else(|| format!("E4010: `{name}` expects a list of numbers"))
                })
                .collect(),
            Some(_) => Err(format!("E4010: `{name}` expects a list")),
        }
    };
    let (at, mid) = (list("r_at")?, list("r_mid")?);
    if at.len() != mid.len() {
        return Err("E5310: `r_at` and `r_mid` must have the same length".into());
    }
    let mut out = vec![(0.0, r0)];
    for (t, r) in at.into_iter().zip(mid) {
        let last = out.last().map_or(0.0, |s| s.0);
        if !(t > last && t < 1.0 && r > 0.0) {
            return Err("E5310: ramp nodes must be increasing in (0, 1) with radius > 0".into());
        }
        out.push((t, r));
    }
    out.push((1.0, r1));
    Ok(out)
}

/// Interpolazione lineare a tratti.
fn ramp_value(stops: &[(f64, f64)], t: f64) -> f64 {
    for w in stops.windows(2) {
        let ((t0, r0), (t1, r1)) = (w[0], w[1]);
        if t <= t1 {
            return r0 + (r1 - r0) * ((t - t0) / (t1 - t0));
        }
    }
    stops.last().map_or(0.0, |s| s.1)
}

fn field_arg(args: &[EvalArg], pos: usize, name: &str, who: &str) -> Result<NodeId, String> {
    match arg(args, pos, name) {
        Some(Value::Field(id)) => Ok(*id),
        Some(_) => Err(format!("E4010: `{name}` in `{who}` expects a `Field`")),
        None => Err(format!("E5313: missing `{name}` in `{who}`")),
    }
}

fn path_polyline(
    ctx: &mut EvalContext<'_>,
    v: &Value,
    who: &str,
) -> Result<(Vec<Pt>, bool), String> {
    let id = read_path(v, who)?;
    match &ctx.arena.get(id).op {
        sloth_ir::IrOp::Path { closed, points, .. } => Ok((points.clone(), *closed)),
        _ => Err(format!("E4010: `{who}` expects a `Path2` or `Path3`")),
    }
}

fn dist3(a: Pt, b: Pt) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

fn dedupe_points(raw: &[Pt]) -> Vec<Pt> {
    let mut out: Vec<Pt> = Vec::with_capacity(raw.len());
    for p in raw {
        if out.last().is_none_or(|q| dist3(*q, *p) > 1e-9) {
            out.push(*p);
        }
    }
    out
}

fn cumulative(pts: &[Pt]) -> Vec<f64> {
    let mut cum = vec![0.0f64; pts.len()];
    for i in 1..pts.len() {
        cum[i] = cum[i - 1] + dist3(pts[i - 1], pts[i]);
    }
    cum
}

/// Punto e tangente unitaria alla lunghezza d'arco `s`.
fn sample_polyline(pts: &[Pt], cum: &[f64], s: f64) -> (Pt, Pt) {
    let n = pts.len();
    let mut j = 0;
    while j + 2 < n && cum[j + 1] < s {
        j += 1;
    }
    let (a, b) = (pts[j], pts[j + 1]);
    let seg = cum[j + 1] - cum[j];
    let u = if seg > 0.0 {
        ((s - cum[j]) / seg).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let p: Pt = std::array::from_fn(|c| a[c] + (b[c] - a[c]) * u);
    let t: Pt = if seg > 0.0 {
        std::array::from_fn(|c| (b[c] - a[c]) / seg)
    } else {
        [0.0, 0.0, 1.0]
    };
    (p, t)
}

/// Orienta +z lungo `dir` (se dato) e porta l'origine in `at`.
fn place_field(
    ctx: &mut EvalContext<'_>,
    node: NodeId,
    dir: Option<Pt>,
    at: Pt,
) -> Result<NodeId, String> {
    let mut n = node;
    if let Some(d) = dir {
        let hxy = (d[0] * d[0] + d[1] * d[1]).sqrt();
        let theta = libm::atan2(hxy, d[2]);
        let phi = libm::atan2(d[1], d[0]);
        if theta != 0.0 || phi != 0.0 {
            n = ctx
                .arena
                .field_rotate(n, [0.0, theta, phi])
                .map_err(|e| format!("E5332: {e}"))?;
        }
    }
    ctx.arena
        .field_translate(n, at)
        .map_err(|e| format!("E5332: {e}"))
}

/// Unione liscia ad albero bilanciato (profondita' logaritmica).
fn union_balanced(
    ctx: &mut EvalContext<'_>,
    mut nodes: Vec<NodeId>,
    k: f64,
) -> Result<NodeId, String> {
    if !(k.is_finite() && k > 0.0) {
        return Err("E5310: `k` must be > 0".into());
    }
    while nodes.len() > 1 {
        let mut next: Vec<NodeId> = Vec::with_capacity(nodes.len().div_ceil(2));
        for ch in nodes.chunks(2) {
            if ch.len() == 2 {
                next.push(
                    ctx.arena
                        .field_smooth_union(ch[0], ch[1], k)
                        .map_err(|e| format!("E5332: {e}"))?,
                );
            } else {
                next.push(ch[0]);
            }
        }
        nodes = next;
    }
    Ok(nodes[0])
}

fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn unit_f64(state: &mut u64) -> f64 {
    (splitmix64(state) >> 11) as f64 / (1u64 << 53) as f64
}

/// `field_tube(path, radii:)` o `field_tube(path, r:, r_end:)`: catena di coni arrotondati.
pub(crate) fn eval_field_tube(
    args: &[EvalArg],
    ctx: &mut EvalContext<'_>,
) -> Result<Value, String> {
    let pv = arg(args, 0, "path").ok_or("E5313: missing `path` in `field_tube`")?;
    let (raw, closed) = path_polyline(ctx, pv, "field_tube")?;
    let mut idx: Vec<usize> = Vec::with_capacity(raw.len() + 1);
    let mut pts: Vec<Pt> = Vec::with_capacity(raw.len() + 1);
    for (i, p) in raw.iter().enumerate() {
        if pts.last().is_none_or(|q| dist3(*q, *p) > 1e-9) {
            idx.push(i);
            pts.push(*p);
        }
    }
    if closed && pts.len() >= 2 && dist3(pts[0], *pts.last().unwrap()) > 1e-9 {
        idx.push(0);
        pts.push(pts[0]);
    }
    if pts.len() < 2 {
        return Err("E5310: `field_tube` needs at least 2 distinct points".into());
    }
    if pts.len() > 4096 {
        return Err("E5310: `field_tube` supports at most 4096 points".into());
    }

    let rx_opt = arg(args, usize::MAX, "rx").and_then(Value::as_f64);
    let ry_opt = arg(args, usize::MAX, "ry").and_then(Value::as_f64);
    let (rad, aspect): (Vec<f64>, f64) = if let (Some(rx0), Some(ry0)) = (rx_opt, ry_opt) {
        if arg(args, usize::MAX, "radii").is_some()
            || arg(args, usize::MAX, "r").is_some()
            || arg(args, usize::MAX, "r_end").is_some()
        {
            return Err("E5314: use either `rx`/`ry` or `r`/`radii`, not both".into());
        }
        let rx1 = arg(args, usize::MAX, "rx_end")
            .and_then(Value::as_f64)
            .unwrap_or(rx0);
        let ry1 = arg(args, usize::MAX, "ry_end")
            .and_then(Value::as_f64)
            .unwrap_or(ry0);
        if !(rx0.is_finite()
            && rx0 > 0.0
            && ry0.is_finite()
            && ry0 > 0.0
            && rx1.is_finite()
            && rx1 > 0.0
            && ry1.is_finite()
            && ry1 > 0.0)
        {
            return Err("E5310: `rx`, `ry`, `rx_end`, `ry_end` must be > 0".into());
        }
        let cum = cumulative(&pts);
        let total = cum[pts.len() - 1];
        let rvec = (0..pts.len())
            .map(|i| rx0 + (rx1 - rx0) * cum[i] / total)
            .collect();
        let asp = ((ry0 + ry1) * 0.5) / ((rx0 + rx1) * 0.5);
        (rvec, asp)
    } else if rx_opt.is_some() || ry_opt.is_some() {
        return Err("E5313: `field_tube` needs both `rx` and `ry`".into());
    } else if let Some(rv) = arg(args, usize::MAX, "radii") {
        if arg(args, usize::MAX, "r").is_some() || arg(args, usize::MAX, "r_end").is_some() {
            return Err("E5314: use either `radii` or `r`/`r_end`, not both".into());
        }
        let vals: Vec<f64> = match rv {
            Value::List(items) => {
                let mut v = Vec::with_capacity(items.len());
                for it in items {
                    v.push(
                        it.as_f64()
                            .ok_or("E4010: `radii` expects a list of lengths")?,
                    );
                }
                v
            }
            other => {
                if let Some(v) = other.as_vec3() {
                    v.to_vec()
                } else if let Some(v) = other.as_vec2() {
                    v.to_vec()
                } else {
                    return Err("E4010: `radii` expects a list of lengths".into());
                }
            }
        };
        if vals.is_empty() {
            return Err("E5310: `radii` must contain at least one radius".into());
        }
        let mut all: Vec<f64> = Vec::with_capacity(vals.len());
        for v in vals {
            if !(v.is_finite() && v > 0.0) {
                return Err("E5310: every radius must be > 0".into());
            }
            all.push(v);
        }
        let rvec: Vec<f64> = if all.len() == raw.len() {
            idx.iter().map(|&i| all[i]).collect()
        } else if all.len() == 1 {
            vec![all[0]; pts.len()]
        } else {
            // Interpolate control radii linearly along cumulative arc length.
            let cum = cumulative(&pts);
            let total = cum[pts.len() - 1].max(1e-12);
            let segs = (all.len() - 1) as f64;
            cum.iter()
                .map(|&s| {
                    let t = (s / total).clamp(0.0, 1.0) * segs;
                    let i = (t.floor() as usize).min(all.len() - 2);
                    let f = t - i as f64;
                    all[i] + (all[i + 1] - all[i]) * f
                })
                .collect()
        };
        (rvec, 1.0)
    } else {
        let r0 = arg(args, usize::MAX, "r")
            .and_then(Value::as_f64)
            .ok_or("E5313: `field_tube` needs `radii`, `r`, or `rx`/`ry`")?;
        let r1 = arg(args, usize::MAX, "r_end")
            .and_then(Value::as_f64)
            .unwrap_or(r0);
        if !(r0.is_finite() && r0 > 0.0 && r1.is_finite() && r1 > 0.0) {
            return Err("E5310: `r` and `r_end` must be > 0".into());
        }
        let cum = cumulative(&pts);
        let total = cum[pts.len() - 1];
        let rvec = (0..pts.len())
            .map(|i| r0 + (r1 - r0) * cum[i] / total)
            .collect();
        (rvec, 1.0)
    };
    let rmin = rad.iter().copied().fold(f64::INFINITY, f64::min);
    let k = arg(args, usize::MAX, "k")
        .and_then(Value::as_f64)
        .unwrap_or(0.05 * rmin);
    let mut nodes: Vec<NodeId> = Vec::with_capacity(pts.len() - 1);
    for i in 1..pts.len() {
        nodes.push(tube_cone_elliptical(
            ctx,
            pts[i - 1],
            pts[i],
            rad[i - 1],
            rad[i],
            aspect,
        )?);
    }
    Ok(Value::Field(union_balanced(ctx, nodes, k)?))
}

/// `path_pattern(f, path, count, align:, k:)`: copie equidistanti lungo un percorso.
pub(crate) fn eval_path_pattern(
    args: &[EvalArg],
    ctx: &mut EvalContext<'_>,
) -> Result<Value, String> {
    let f = field_arg(args, 0, "f", "path_pattern")?;
    let pv = arg(args, 1, "path").ok_or("E5313: missing `path` in `path_pattern`")?;
    let (raw, closed) = path_polyline(ctx, pv, "path_pattern")?;
    let mut pts = dedupe_points(&raw);
    if closed && pts.len() >= 2 {
        let first = pts[0];
        pts.push(first);
    }
    if pts.len() < 2 {
        return Err("E5310: `path_pattern` needs at least 2 distinct points".into());
    }
    let cum = cumulative(&pts);
    let total = cum[pts.len() - 1];
    let step_opt = arg(args, usize::MAX, "step").and_then(Value::as_f64);
    let count = if step_opt.is_none()
        && let Some(c) = arg(args, 2, "count").and_then(Value::as_i64)
    {
        if !(1..=2000).contains(&c) {
            return Err("E5310: `path_pattern` count must be in 1..=2000".into());
        }
        c as usize
    } else if let Some(step) = step_opt {
        if !(step.is_finite() && step > 0.0) {
            return Err("E5310: `path_pattern` step must be > 0".into());
        }
        let n = if closed {
            (total / step).round().max(1.0) as usize
        } else {
            ((total / step).floor() as usize) + 1
        };
        n.clamp(1, 2000)
    } else {
        return Err("E5313: missing `count` or `step` in `path_pattern`".into());
    };
    let align = arg(args, usize::MAX, "align")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let up_vec = arg(args, usize::MAX, "up").and_then(Value::as_vec3);
    let scale_range = match arg(args, usize::MAX, "scale_range") {
        Some(v) => {
            if let Some(v2) = v.as_vec2() {
                Some(v2)
            } else if let Value::List(items) = v {
                if items.len() == 2 {
                    match (items[0].as_f64(), items[1].as_f64()) {
                        (Some(s0), Some(s1)) => Some([s0, s1]),
                        _ => return Err("E4010: `scale_range` expects `[s0, s1]` numbers".into()),
                    }
                } else {
                    return Err("E5310: `scale_range` expects 2 elements".into());
                }
            } else {
                return Err("E4010: `scale_range` expects `[s0, s1]`".into());
            }
        }
        None => None,
    };
    let jitter = match arg(args, usize::MAX, "jitter") {
        Some(v) => {
            if let Some(v3) = v.as_vec3() {
                v3
            } else if let Some(d) = v.as_f64() {
                [d, d, d]
            } else {
                return Err("E4010: `jitter` expects `Length` or `Vec3<Length>`".into());
            }
        }
        None => [0.0, 0.0, 0.0],
    };
    let seed = arg(args, usize::MAX, "seed")
        .and_then(Value::as_i64)
        .unwrap_or(0) as u64;
    let k = arg(args, usize::MAX, "k")
        .and_then(Value::as_f64)
        .unwrap_or(0.01);

    let mut st = seed ^ 0x9E37_79B9_7F4A_7C15;
    let mut nodes: Vec<NodeId> = Vec::with_capacity(count);
    for i in 0..count {
        let u = if count == 1 {
            0.0
        } else if closed {
            (i as f64) / (count as f64)
        } else {
            (i as f64) / ((count - 1) as f64)
        };
        let s = total * u;
        let (mut p, t) = sample_polyline(&pts, &cum, s);
        if jitter[0] != 0.0 || jitter[1] != 0.0 || jitter[2] != 0.0 {
            for c in 0..3 {
                let r = 2.0 * unit_f64(&mut st) - 1.0;
                p[c] += jitter[c] * r;
            }
        }
        let mut inst = f;
        if let Some([s0, s1]) = scale_range {
            let sc = s0 + (s1 - s0) * u;
            if !(sc.is_finite() && sc > 0.0) {
                return Err("E5310: `scale_range` values must be > 0".into());
            }
            inst = ctx
                .arena
                .field_scale(inst, [sc, sc, sc])
                .map_err(|e| format!("E5332: {e}"))?;
        }
        if align {
            if let Some(up_raw) = up_vec {
                let z = normalize3(t).unwrap_or([0.0, 0.0, 1.0]);
                let x_raw = cross3(up_raw, z);
                let x = normalize3(x_raw).unwrap_or_else(|| {
                    let alt = if z[2].abs() < 0.9 {
                        [0.0, 0.0, 1.0]
                    } else {
                        [1.0, 0.0, 0.0]
                    };
                    normalize3(cross3(alt, z)).unwrap_or([1.0, 0.0, 0.0])
                });
                let y = cross3(z, x);
                let sy = (-x[2]).clamp(-1.0, 1.0);
                let ry = sy.asin();
                let cy = ry.cos();
                let (rx, rz) = if cy.abs() > 1e-6 {
                    (y[2].atan2(z[2]), x[1].atan2(x[0]))
                } else {
                    ((-z[1]).atan2(y[1]), 0.0)
                };
                if rx.abs() > 1e-12 || ry.abs() > 1e-12 || rz.abs() > 1e-12 {
                    inst = ctx
                        .arena
                        .field_rotate(inst, [rx, ry, rz])
                        .map_err(|e| format!("E5332: {e}"))?;
                }
                inst = ctx
                    .arena
                    .field_translate(inst, p)
                    .map_err(|e| format!("E5332: {e}"))?;
                nodes.push(inst);
            } else {
                nodes.push(place_field(ctx, inst, Some(t), p)?);
            }
        } else {
            nodes.push(place_field(ctx, inst, None, p)?);
        }
    }
    Ok(Value::Field(union_balanced(ctx, nodes, k)?))
}

/// `scatter(f, count, min:, max:, seed:, yaw:, k:)`: copie sparse in un box, deterministiche.
pub(crate) fn eval_scatter(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let f = field_arg(args, 0, "f", "scatter")?;
    let count = arg(args, 1, "count")
        .and_then(Value::as_i64)
        .ok_or("E5313: missing `count` in `scatter`")?;
    if !(1..=2000).contains(&count) {
        return Err("E5310: `scatter` count must be in 1..=2000".into());
    }
    let lo = arg(args, 2, "min")
        .and_then(Value::as_vec3)
        .ok_or("E4010: `min` expects `Vec3<Length>`")?;
    let hi = arg(args, 3, "max")
        .and_then(Value::as_vec3)
        .ok_or("E4010: `max` expects `Vec3<Length>`")?;
    if (0..3).any(|c| {
        lo[c]
            .partial_cmp(&hi[c])
            .is_none_or(|o| o == std::cmp::Ordering::Greater)
    }) {
        return Err("E5332: `scatter` needs min <= max on every axis".into());
    }
    let seed = arg(args, 4, "seed")
        .and_then(Value::as_i64)
        .ok_or("E5313: `scatter` needs an explicit `seed`")?;
    let yaw = arg(args, usize::MAX, "yaw")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let k = arg(args, usize::MAX, "k")
        .and_then(Value::as_f64)
        .unwrap_or(0.01);
    let mut st = seed as u64;
    let mut nodes: Vec<NodeId> = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let p: Pt = std::array::from_fn(|c| lo[c] + (hi[c] - lo[c]) * unit_f64(&mut st));
        let mut n = f;
        if yaw {
            let a = TAU * unit_f64(&mut st);
            n = ctx
                .arena
                .field_rotate(n, [0.0, 0.0, a])
                .map_err(|e| format!("E5332: {e}"))?;
        }
        nodes.push(
            ctx.arena
                .field_translate(n, p)
                .map_err(|e| format!("E5332: {e}"))?,
        );
    }
    Ok(Value::Field(union_balanced(ctx, nodes, k)?))
}

pub(crate) fn eval_loft(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let sv = arg(args, 0, "sections").ok_or("E5313: missing `sections` in `loft`")?;
    let Value::List(items) = sv else {
        return Err("E4010: `loft` expects `sections` as a list of `Shape2`".into());
    };
    if items.len() < 2 {
        return Err(
            "E5310: `loft` needs at least 2 sections, e.g. `loft([circle(d: 20mm), circle(d: 10mm)], h: 15mm)`"
                .into(),
        );
    }
    let mut sections: Vec<NodeId> = Vec::with_capacity(items.len());
    for (i, it) in items.iter().enumerate() {
        let id = it
            .as_shape2()
            .ok_or_else(|| format!("E4010: `loft` section {i} is not a `Shape2`"))?;
        sections.push(id);
    }
    for s in sections.iter_mut() {
        if let Some(g) = crate::shape2_fns::grown_touching_profile(ctx, *s) {
            *s = g;
        }
    }
    let n = sections.len();
    let h = arg(args, 1, "h").and_then(Value::as_f64);
    let at_owned: Option<Value> = arg(args, usize::MAX, "at").map(|v| match v {
        Value::Vec2(a, _) => Value::List(a.iter().map(|x| Value::Num(*x)).collect()),
        Value::Vec3(a, _) => Value::List(a.iter().map(|x| Value::Num(*x)).collect()),
        other => other.clone(),
    });
    let at = at_owned.as_ref();
    if let Some(Value::List(items)) = arg(args, usize::MAX, "at") {
        for it in items {
            match it.as_dim() {
                Some(d) if d == sloth_units::Dim::LENGTH => {}
                Some(d) if d == sloth_units::Dim::NUM => {
                    if it.as_f64() != Some(0.0) {
                        return Err(
                            "E4012: `loft` `at` needs lengths with a unit, e.g. `[0mm, 10mm, 30mm]`"
                                .into(),
                        );
                    }
                }
                _ => {
                    return Err(
                        "E4010: `loft` `at` expects lengths, e.g. `[0mm, 10mm, 30mm]`".into(),
                    );
                }
            }
        }
    }
    if let Some(orig) = arg(args, usize::MAX, "at")
        && let Some(d) = orig.vec_dim()
    {
        if d == sloth_units::Dim::NUM {
            return Err(
                "E4012: `loft` `at` needs lengths with a unit, e.g. `[0mm, 10mm, 30mm]`".into(),
            );
        }
        if d != sloth_units::Dim::LENGTH {
            return Err("E4010: `loft` `at` expects lengths, e.g. `[0mm, 10mm, 30mm]`".into());
        }
    }
    let zs: Vec<f64> = match (h, at) {
        (Some(_), Some(_)) => return Err("E5314: specify either `h` or `at`, not both".into()),
        (None, None) => {
            return Err(
                "E5313: `loft` needs `h` (total height) or `at` (one height per section)".into(),
            );
        }
        (Some(h), None) => {
            if !h.is_finite() || h <= 0.0 {
                return Err("E5310: `loft` height `h` must be > 0".into());
            }
            (0..n).map(|i| h * (i as f64) / ((n - 1) as f64)).collect()
        }
        (None, Some(Value::List(zv))) => {
            if zv.len() != n {
                return Err(format!(
                    "E5310: `loft` `at` has {} heights but there are {n} sections: give one height per section",
                    zv.len()
                ));
            }
            let mut out = Vec::with_capacity(n);
            for v in zv {
                out.push(v.as_f64().ok_or(
                    "E4010: `loft` `at` expects a list of lengths, e.g. `[0mm, 10mm, 30mm]`",
                )?);
            }
            out
        }
        (None, Some(_)) => return Err("E4010: `loft` `at` expects a list of lengths".into()),
    };
    if zs.iter().any(|z| !z.is_finite()) || zs.windows(2).any(|w| w[1] <= w[0]) {
        return Err("E5310: `loft` heights must be finite and strictly increasing".into());
    }
    let smooth = match arg(args, usize::MAX, "interp") {
        None => false,
        Some(Value::Str(s)) => s == "smooth",
        Some(_) => return Err("E4010: `interp` in `loft` expects a string".into()),
    };
    let samples = match arg(args, usize::MAX, "samples").and_then(Value::as_i64) {
        None => 0u32,
        Some(s) if (3..=4096).contains(&s) => s as u32,
        Some(_) => return Err("E5310: `loft` samples must be in 3..=4096".into()),
    };
    let steps = if smooth {
        match arg(args, usize::MAX, "steps").and_then(Value::as_i64) {
            None => 8u32,
            Some(s) if (1..=64).contains(&s) => s as u32,
            Some(_) => return Err("E5310: `loft` steps must be in 1..=64".into()),
        }
    } else {
        1u32
    };
    if let Some(gv) = arg(args, usize::MAX, "guide") {
        let guide = read_path(gv, "loft")?;
        let node = ctx.arena.intern(sloth_ir::IrOp::LoftGuide {
            sections: sections.clone(),
            zs: zs.clone(),
            guide,
            samples,
            smooth,
            steps,
        });
        sloth_kernel::loft::loft_from_ir_guided(
            ctx.arena, &sections, &zs, guide, samples, smooth, steps,
        )
        .map_err(|e| format!("E5310: {e}"))?;
        return Ok(Value::Solid(SolidVal::body(node)));
    }
    let node = ctx.arena.intern(sloth_ir::IrOp::Loft {
        sections: sections.clone(),
        zs: zs.clone(),
        samples,
        smooth,
        steps,
    });
    // Valida subito, come `sweep`: gli errori del kernel escono come diagnostici dell'evaluator.
    sloth_kernel::loft::loft_from_ir(ctx.arena, &sections, &zs, samples, smooth, steps)
        .map_err(|e| format!("E5310: {e}"))?;
    Ok(Value::Solid(SolidVal::body(node)))
}

fn path_info(ctx: &EvalContext<'_>, v: &Value, who: &str) -> Result<(u8, bool, Vec<Pt>), String> {
    let id = read_path(v, who)?;
    match &ctx.arena.get(id).op {
        sloth_ir::IrOp::Path {
            dim,
            closed,
            points,
        } => Ok((*dim, *closed, points.clone())),
        _ => Err(format!("E4010: `{who}` expects a `Path2` or `Path3`")),
    }
}

fn closed_work_pts(raw: &[Pt], closed: bool) -> Vec<Pt> {
    let mut pts = dedupe_points(raw);
    if closed && pts.len() >= 2 && dist3(pts[0], *pts.last().unwrap()) > 1e-9 {
        pts.push(pts[0]);
    }
    pts
}

fn pt_value(dim: u8, p: Pt, unit: sloth_units::Dim) -> Value {
    if dim == 2 {
        Value::Vec2([p[0], p[1]], unit)
    } else {
        Value::Vec3(p, unit)
    }
}

/// `path_length(path)`: lunghezza totale del percorso.
pub(crate) fn eval_path_length(
    args: &[EvalArg],
    ctx: &mut EvalContext<'_>,
) -> Result<Value, String> {
    let pv = arg(args, 0, "path").ok_or("E5313: missing `path` in `path_length`")?;
    let (_dim, closed, raw) = path_info(ctx, pv, "path_length")?;
    let pts = closed_work_pts(&raw, closed);
    if pts.len() < 2 {
        return Ok(Value::Qty {
            value: 0.0,
            dim: sloth_units::Dim::LENGTH,
        });
    }
    let cum = cumulative(&pts);
    Ok(Value::Qty {
        value: *cum.last().unwrap(),
        dim: sloth_units::Dim::LENGTH,
    })
}

/// `point_at(path, t)`: punto lungo il percorso per `t` in `[0, 1]`.
pub(crate) fn eval_point_at(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let pv = arg(args, 0, "path").ok_or("E5313: missing `path` in `point_at`")?;
    let t = arg(args, 1, "t")
        .and_then(Value::as_f64)
        .ok_or("E5313: missing `t` in `point_at`")?;
    if !t.is_finite() {
        return Err("E5310: `t` in `point_at` must be finite".into());
    }
    let (dim, closed, raw) = path_info(ctx, pv, "point_at")?;
    let pts = closed_work_pts(&raw, closed);
    if pts.len() < 2 {
        return Err("E5310: `point_at` needs at least 2 distinct points".into());
    }
    let cum = cumulative(&pts);
    let total = *cum.last().unwrap();
    let s = t.clamp(0.0, 1.0) * total;
    let (p, _) = sample_polyline(&pts, &cum, s);
    Ok(pt_value(dim, p, sloth_units::Dim::LENGTH))
}

/// `tangent_at(path, t)`: tangente unitaria lungo il percorso per `t` in `[0, 1]`.
pub(crate) fn eval_tangent_at(
    args: &[EvalArg],
    ctx: &mut EvalContext<'_>,
) -> Result<Value, String> {
    let pv = arg(args, 0, "path").ok_or("E5313: missing `path` in `tangent_at`")?;
    let t = arg(args, 1, "t")
        .and_then(Value::as_f64)
        .ok_or("E5313: missing `t` in `tangent_at`")?;
    if !t.is_finite() {
        return Err("E5310: `t` in `tangent_at` must be finite".into());
    }
    let (dim, closed, raw) = path_info(ctx, pv, "tangent_at")?;
    let pts = closed_work_pts(&raw, closed);
    if pts.len() < 2 {
        return Err("E5310: `tangent_at` needs at least 2 distinct points".into());
    }
    let cum = cumulative(&pts);
    let total = *cum.last().unwrap();
    let s = t.clamp(0.0, 1.0) * total;
    let (_, tan) = sample_polyline(&pts, &cum, s);
    Ok(pt_value(dim, tan, sloth_units::Dim::NUM))
}

/// `reverse(path)`: inverte l'ordine dei punti di un percorso.
pub(crate) fn eval_reverse(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let pv = arg(args, 0, "path").ok_or("E5313: missing `path` in `reverse`")?;
    let (dim, closed, mut pts) = path_info(ctx, pv, "reverse")?;
    pts.reverse();
    make_path(ctx, "reverse", dim, closed, pts)
}

/// `resample(path, count)`: ricampiona il percorso a `count` punti equidistanti.
pub(crate) fn eval_resample(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let pv = arg(args, 0, "path").ok_or("E5313: missing `path` in `resample`")?;
    let count = arg(args, 1, "count")
        .and_then(Value::as_i64)
        .ok_or("E5313: missing `count` in `resample`")?;
    if !(2..=MAX_POINTS as i64).contains(&count) {
        return Err(format!(
            "E5310: `resample` count must be in 2..={MAX_POINTS}"
        ));
    }
    let (dim, closed, raw) = path_info(ctx, pv, "resample")?;
    let pts = closed_work_pts(&raw, closed);
    if pts.len() < 2 {
        return Err("E5310: `resample` needs at least 2 distinct points".into());
    }
    let cum = cumulative(&pts);
    let total = *cum.last().unwrap();
    let n = count as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let s = if closed {
            total * (i as f64) / (n as f64)
        } else {
            total * (i as f64) / ((n - 1) as f64)
        };
        let (p, _) = sample_polyline(&pts, &cum, s);
        out.push(p);
    }
    make_path(ctx, "resample", dim, closed, out)
}

fn slice_polyline(pts: &[Pt], cum: &[f64], s0: f64, s1: f64) -> Vec<Pt> {
    let (p_start, _) = sample_polyline(pts, cum, s0);
    let (p_end, _) = sample_polyline(pts, cum, s1);
    let mut out = vec![p_start];
    for (i, &c) in cum.iter().enumerate() {
        if c > s0 + 1e-9 && c < s1 - 1e-9 {
            out.push(pts[i]);
        }
    }
    if dist3(*out.last().unwrap(), p_end) > 1e-9 {
        out.push(p_end);
    }
    if out.len() < 2 {
        out.push(p_end);
    }
    out
}

/// `trim_path(path, start, end)`: estrae il sotto-percorso tra `start` e `end` in `[0, 1]`.
pub(crate) fn eval_trim_path(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let pv = arg(args, 0, "path").ok_or("E5313: missing `path` in `trim_path`")?;
    let t0 = arg(args, 1, "start")
        .and_then(Value::as_f64)
        .ok_or("E5313: missing `start` in `trim_path`")?;
    let t1 = arg(args, 2, "end")
        .and_then(Value::as_f64)
        .ok_or("E5313: missing `end` in `trim_path`")?;
    if !t0.is_finite() || !t1.is_finite() {
        return Err("E5310: `trim_path` bounds must be finite".into());
    }
    let u0 = t0.clamp(0.0, 1.0);
    let u1 = t1.clamp(0.0, 1.0);
    if u1 <= u0 + 1e-9 {
        return Err("E5310: `trim_path` needs `start < end`".into());
    }
    let (dim, closed, raw) = path_info(ctx, pv, "trim_path")?;
    let pts = closed_work_pts(&raw, closed);
    if pts.len() < 2 {
        return Err("E5310: `trim_path` needs at least 2 distinct points".into());
    }
    let cum = cumulative(&pts);
    let total = *cum.last().unwrap();
    let sub = slice_polyline(&pts, &cum, u0 * total, u1 * total);
    make_path(ctx, "trim_path", dim, false, sub)
}

/// `split_path(path, t)`: divide un percorso in due al parametro `t` in `(0, 1)`.
pub(crate) fn eval_split_path(
    args: &[EvalArg],
    ctx: &mut EvalContext<'_>,
) -> Result<Value, String> {
    let pv = arg(args, 0, "path").ok_or("E5313: missing `path` in `split_path`")?;
    let t = arg(args, 1, "t")
        .and_then(Value::as_f64)
        .ok_or("E5313: missing `t` in `split_path`")?;
    if !(t.is_finite() && t > 1e-9 && t < 1.0 - 1e-9) {
        return Err("E5310: `split_path` needs `0 < t < 1`".into());
    }
    let (dim, closed, raw) = path_info(ctx, pv, "split_path")?;
    let pts = closed_work_pts(&raw, closed);
    if pts.len() < 2 {
        return Err("E5310: `split_path` needs at least 2 distinct points".into());
    }
    let cum = cumulative(&pts);
    let total = *cum.last().unwrap();
    let smid = t * total;
    let p1 = make_path(
        ctx,
        "split_path",
        dim,
        false,
        slice_polyline(&pts, &cum, 0.0, smid),
    )?;
    let p2 = make_path(
        ctx,
        "split_path",
        dim,
        false,
        slice_polyline(&pts, &cum, smid, total),
    )?;
    Ok(Value::List(vec![p1, p2]))
}

/// `metaball(points, radii:, r:, k:)`: unione morbida di sfere ai punti dati.
pub(crate) fn eval_metaball(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let pv = arg(args, 0, "points").ok_or("E5313: missing `points` in `metaball`")?;
    let (dim, pts) = read_points(pv, "metaball")?;
    if dim != 3 {
        return Err("E4010: `metaball` expects 3D points".into());
    }
    if pts.is_empty() {
        return Err("E5310: `metaball` needs at least 1 point".into());
    }
    let radii: Vec<f64> = if let Some(rv) = arg(args, usize::MAX, "radii") {
        let Value::List(items) = rv else {
            return Err("E4010: `radii` in `metaball` expects a list of lengths".into());
        };
        if items.len() != pts.len() {
            return Err(format!(
                "E5310: `radii` has {} values for {} points",
                items.len(),
                pts.len()
            ));
        }
        let mut out = Vec::with_capacity(items.len());
        for it in items {
            let r = it
                .as_f64()
                .ok_or("E4010: `radii` elements must be lengths")?;
            if !(r.is_finite() && r > 0.0) {
                return Err("E5310: every radius in `metaball` must be > 0".into());
            }
            out.push(r);
        }
        out
    } else {
        let r = arg(args, usize::MAX, "r")
            .and_then(Value::as_f64)
            .ok_or("E5313: `metaball` needs `radii` or `r`")?;
        if !(r.is_finite() && r > 0.0) {
            return Err("E5310: `r` in `metaball` must be > 0".into());
        }
        vec![r; pts.len()]
    };
    let rmin = radii.iter().copied().fold(f64::INFINITY, f64::min);
    let k = arg(args, usize::MAX, "k")
        .and_then(Value::as_f64)
        .unwrap_or(0.5 * rmin);
    let mut spheres = Vec::with_capacity(pts.len());
    for (p, r) in pts.iter().zip(radii.iter()) {
        let s = ctx
            .arena
            .field_sphere(*r)
            .map_err(|e| format!("E5310: {e}"))?;
        spheres.push(place_field(ctx, s, None, *p)?);
    }
    Ok(Value::Field(union_balanced(ctx, spheres, k)?))
}

/// `skin_path(paths, r:, k:)`: scheletro organico fuso da lista di percorsi (o singolo percorso).
pub(crate) fn eval_skin_path(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let pv = arg(args, 0, "paths").ok_or("E5313: missing `paths` in `skin_path`")?;
    let r = arg(args, usize::MAX, "r")
        .and_then(Value::as_f64)
        .unwrap_or(2.0);
    if !(r.is_finite() && r > 0.0) {
        return Err("E5310: `r` in `skin_path` must be > 0".into());
    }
    let k = arg(args, usize::MAX, "k")
        .and_then(Value::as_f64)
        .unwrap_or(0.35 * r);

    let path_vals: Vec<&Value> = match pv {
        Value::List(items) => items.iter().collect(),
        other => vec![other],
    };
    if path_vals.is_empty() {
        return Err("E5310: `skin_path` needs at least one path".into());
    }
    let mut segs = Vec::new();
    for item in path_vals {
        let (raw, closed) = path_polyline(ctx, item, "skin_path")?;
        let pts = closed_work_pts(&raw, closed);
        if pts.len() < 2 {
            return Err("E5310: each path in `skin_path` needs at least 2 distinct points".into());
        }
        for i in 1..pts.len() {
            segs.push(tube_cone(ctx, pts[i - 1], pts[i], r, r)?);
        }
    }
    Ok(Value::Field(union_balanced(ctx, segs, k)?))
}

/// `field_skeleton(nodes, radii, edges, k:)`: grafo/scheletro 3D con raggi ai nodi.
pub(crate) fn eval_field_skeleton(
    args: &[EvalArg],
    ctx: &mut EvalContext<'_>,
) -> Result<Value, String> {
    let nv = arg(args, 0, "nodes").ok_or("E5313: missing `nodes` in `field_skeleton`")?;
    let (dim, nodes) = read_points(nv, "field_skeleton")?;
    if dim != 3 || nodes.len() < 2 {
        return Err("E5310: `field_skeleton` needs at least 2 3D nodes".into());
    }
    let rv = arg(args, 1, "radii").ok_or("E5313: missing `radii` in `field_skeleton`")?;
    let radii: Vec<f64> = match rv {
        Value::List(items) => {
            if items.len() != nodes.len() {
                return Err(format!(
                    "E5310: `radii` has {} values for {} nodes",
                    items.len(),
                    nodes.len()
                ));
            }
            let mut out = Vec::with_capacity(items.len());
            for it in items {
                let r = it
                    .as_f64()
                    .ok_or("E4010: `radii` elements must be lengths")?;
                if !(r.is_finite() && r > 0.0) {
                    return Err("E5310: every radius in `field_skeleton` must be > 0".into());
                }
                out.push(r);
            }
            out
        }
        other => {
            let r = other
                .as_f64()
                .ok_or("E4010: `radii` expects a length or list of lengths")?;
            if !(r.is_finite() && r > 0.0) {
                return Err("E5310: radius in `field_skeleton` must be > 0".into());
            }
            vec![r; nodes.len()]
        }
    };
    let ev = arg(args, 2, "edges").ok_or("E5313: missing `edges` in `field_skeleton`")?;
    let Value::List(edge_items) = ev else {
        return Err("E4010: `edges` in `field_skeleton` expects a list of `[i, j]` pairs".into());
    };
    if edge_items.is_empty() {
        return Err("E5310: `field_skeleton` needs at least one edge".into());
    }
    let rmin = radii.iter().copied().fold(f64::INFINITY, f64::min);
    let k = arg(args, usize::MAX, "k")
        .and_then(Value::as_f64)
        .unwrap_or(0.35 * rmin);

    let mut segs = Vec::with_capacity(edge_items.len());
    for e in edge_items {
        let (i0, i1) = match e {
            Value::List(pair) => {
                if pair.len() != 2 {
                    return Err(
                        "E5310: each edge in `field_skeleton` must have 2 node indices".into(),
                    );
                }
                (
                    pair[0]
                        .as_i64()
                        .ok_or("E4010: edge index must be an integer")?,
                    pair[1]
                        .as_i64()
                        .ok_or("E4010: edge index must be an integer")?,
                )
            }
            Value::Vec2(v, _) => (v[0].round() as i64, v[1].round() as i64),
            _ => return Err("E4010: each edge in `field_skeleton` must be `[i, j]`".into()),
        };
        if i0 < 0 || i1 < 0 || (i0 as usize) >= nodes.len() || (i1 as usize) >= nodes.len() {
            return Err("E5310: edge index out of bounds in `field_skeleton`".into());
        }
        if i0 == i1 {
            return Err("E5310: self-loop edge in `field_skeleton`".into());
        }
        let (a, b) = (i0 as usize, i1 as usize);
        if dist3(nodes[a], nodes[b]) <= 1e-9 {
            return Err("E5310: zero-length edge in `field_skeleton`".into());
        }
        segs.push(tube_cone(ctx, nodes[a], nodes[b], radii[a], radii[b])?);
    }
    Ok(Value::Field(union_balanced(ctx, segs, k)?))
}

/// `curve_deform(f, path, axis:, up:)`: deforma un `Field` lungo una `Path3`.
pub(crate) fn eval_curve_deform(
    args: &[EvalArg],
    ctx: &mut EvalContext<'_>,
) -> Result<Value, String> {
    let f = field_arg(args, 0, "f", "curve_deform")?;
    let pv = arg(args, 1, "path").ok_or("E5313: missing `path` in `curve_deform`")?;
    let path_id = read_path(pv, "curve_deform")?;
    let axis = match arg(args, usize::MAX, "axis") {
        None => 2u8,
        Some(v) => match v.as_str() {
            Some("x") => 0,
            Some("y") => 1,
            Some("z") => 2,
            _ => {
                return Err(
                    "E4013: `axis` in `curve_deform` must be \"x\", \"y\", or \"z\"".into(),
                );
            }
        },
    };
    let up = match arg(args, usize::MAX, "up") {
        None => [0.0, 0.0, 1.0],
        Some(v) => v
            .as_vec3()
            .ok_or("E4010: `up` in `curve_deform` expects a 3D vector")?,
    };
    let node = ctx
        .arena
        .field_curve_deform(f, path_id, axis, up)
        .map_err(|e| format!("E5310: {e}"))?;
    Ok(Value::Field(node))
}

/// `patch(source, thickness:, u_steps:, v_steps:)`: Coons patch da 4 `Path3` oppure
/// superficie Bezier su griglia `List<List<Pt3>>` spessorata in un `Solid` manifold.
pub(crate) fn eval_patch(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let sv = arg(args, 0, "source").ok_or("E5313: missing `source` in `patch`")?;
    let thickness = arg(args, usize::MAX, "thickness")
        .and_then(Value::as_f64)
        .unwrap_or(1.0);
    if !thickness.is_finite() || thickness <= 0.0 {
        return Err("E5310: `thickness` in `patch` must be > 0".into());
    }
    let u_steps = match arg(args, usize::MAX, "u_steps").and_then(Value::as_i64) {
        None => 16u32,
        Some(n) if (2..=128).contains(&n) => n as u32,
        Some(_) => return Err("E5310: `u_steps` in `patch` must be in 2..=128".into()),
    };
    let v_steps = match arg(args, usize::MAX, "v_steps").and_then(Value::as_i64) {
        None => 16u32,
        Some(n) if (2..=128).contains(&n) => n as u32,
        Some(_) => return Err("E5310: `v_steps` in `patch` must be in 2..=128".into()),
    };

    let Value::List(items) = sv else {
        return Err(
            "E4010: `patch` expects a list of 4 boundary paths `[u0, u1, v0, v1]` or a 2D grid of 3D points".into(),
        );
    };
    if items.is_empty() {
        return Err("E5310: `patch` input list cannot be empty".into());
    }

    let (kind, curves, grid, rows, cols) = if matches!(items[0], Value::Path(_)) {
        if items.len() != 4 {
            return Err("E5310: Coons `patch` requires exactly 4 boundary paths".into());
        }
        let mut cids = Vec::with_capacity(4);
        for it in items {
            cids.push(read_path(it, "patch")?);
        }
        (0u8, cids, Vec::new(), 0u32, 0u32)
    } else {
        let rows = items.len();
        if rows < 2 {
            return Err("E5310: Bezier `patch` grid needs at least 2 rows".into());
        }
        let mut cols_opt: Option<usize> = None;
        let mut pts = Vec::new();
        for row in items {
            let (dim, rpts) = read_points(row, "patch")?;
            if dim != 3 || rpts.len() < 2 {
                return Err(
                    "E5310: each row of Bezier `patch` must have at least 2 3D points".into(),
                );
            }
            match cols_opt {
                None => cols_opt = Some(rpts.len()),
                Some(c) if c != rpts.len() => {
                    return Err("E5310: Bezier `patch` grid rows must have equal length".into());
                }
                _ => {}
            }
            pts.extend(rpts);
        }
        (1u8, Vec::new(), pts, rows as u32, cols_opt.unwrap() as u32)
    };

    sloth_kernel::patch::patch_from_ir(
        ctx.arena, kind, &curves, &grid, rows, cols, thickness, u_steps, v_steps,
    )
    .map_err(|e| format!("E5310: {e}"))?;
    let node = ctx.arena.intern(sloth_ir::IrOp::Patch {
        kind,
        curves,
        grid,
        rows,
        cols,
        thickness,
        u_steps,
        v_steps,
    });
    Ok(Value::Solid(SolidVal::body(node)))
}

/// `thread(d, pitch:, length:, depth:, internal:, lead_in:, segments:)`: filettatura ISO/custom.
pub(crate) fn eval_thread(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let d = arg(args, 0, "d")
        .and_then(Value::as_f64)
        .ok_or("E5313: missing `d` in `thread`")?;
    let pitch = arg(args, usize::MAX, "pitch")
        .and_then(Value::as_f64)
        .unwrap_or(1.5);
    let length = arg(args, usize::MAX, "length")
        .and_then(Value::as_f64)
        .unwrap_or(10.0);
    let depth = arg(args, usize::MAX, "depth")
        .and_then(Value::as_f64)
        .unwrap_or(0.541266 * pitch);
    let internal = arg(args, usize::MAX, "internal")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let lead_in = arg(args, usize::MAX, "lead_in")
        .and_then(Value::as_f64)
        .unwrap_or(0.5 * pitch);
    let segments = match arg(args, usize::MAX, "segments").and_then(Value::as_i64) {
        None => 32u32,
        Some(n) if (12..=256).contains(&n) => n as u32,
        Some(_) => return Err("E5310: `segments` in `thread` must be in 12..=256".into()),
    };

    sloth_kernel::thread::thread_mesh(d, pitch, length, depth, internal, lead_in, segments)
        .map_err(|e| format!("E5310: {e}"))?;
    let node = ctx.arena.intern(sloth_ir::IrOp::Thread {
        d,
        pitch,
        length,
        depth,
        internal,
        lead_in,
        segments,
    });
    Ok(Value::Solid(SolidVal::body(node)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stdlib::{EvalContext, ProcessParams, call_builtin};
    use sloth_ir::IrArena;
    use sloth_kernel::FallbackMeshKernel;
    use sloth_units::Dim;

    fn a(v: Value) -> EvalArg {
        EvalArg {
            name: None,
            value: v,
        }
    }
    fn nm(name: &str, v: Value) -> EvalArg {
        EvalArg {
            name: Some(name.to_string()),
            value: v,
        }
    }
    fn mm(v: f64) -> Value {
        Value::Qty {
            value: v,
            dim: Dim::LENGTH,
        }
    }
    fn p2(x: f64, y: f64) -> Value {
        Value::Vec2([x, y], Dim::LENGTH)
    }
    fn p3(x: f64, y: f64, z: f64) -> Value {
        Value::Vec3([x, y, z], Dim::LENGTH)
    }

    fn call(arena: &mut IrArena, name: &str, args: Vec<EvalArg>) -> Result<Value, String> {
        let mut kernel = FallbackMeshKernel::new();
        let proc = ProcessParams::default();
        let mut tol = Vec::new();
        let mut ctx = EvalContext {
            arena,
            kernel: &mut kernel,
            process: &proc,
            tolerances: &mut tol,
            base_dir: None,
            max_triangles: 1_000_000,
            max_cells: 8_000_000,
            field_anchors: &mut std::collections::BTreeMap::new(),
        };
        call_builtin(name, &args, &mut ctx)
    }

    fn points(arena: &IrArena, v: &Value) -> (u8, bool, Vec<Pt>) {
        let Value::Path(id) = v else {
            panic!("not a path: {v}")
        };
        match &arena.get(*id).op {
            sloth_ir::IrOp::Path {
                dim,
                closed,
                points,
            } => (*dim, *closed, points.clone()),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn pipe_on_straight_path_builds_a_solid() {
        let mut ar = IrArena::new();
        let p = call(
            &mut ar,
            "path",
            vec![a(Value::List(vec![p3(0.0, 0.0, 0.0), p3(0.0, 0.0, 10.0)]))],
        )
        .unwrap();
        let s = call(&mut ar, "pipe", vec![a(p), nm("d", mm(2.0))]).unwrap();
        assert!(matches!(s, Value::Solid(_)));
    }

    #[test]
    fn pipe_accepts_closed_path_and_rejects_missing_diameter() {
        let mut ar = IrArena::new();
        let sq = vec![p2(0.0, 0.0), p2(10.0, 0.0), p2(10.0, 10.0), p2(0.0, 10.0)];
        let closed = call(
            &mut ar,
            "path",
            vec![a(Value::List(sq)), nm("closed", Value::Bool(true))],
        )
        .unwrap();
        let r = call(&mut ar, "pipe", vec![a(closed), nm("d", mm(1.0))]);
        assert!(matches!(r.unwrap(), Value::Solid(_)));
        let open = call(
            &mut ar,
            "path",
            vec![a(Value::List(vec![p2(0.0, 0.0), p2(5.0, 0.0)]))],
        )
        .unwrap();
        let r = call(&mut ar, "pipe", vec![a(open)]);
        assert!(r.unwrap_err().starts_with("E5313"));
    }

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn arc_quarter_turn_endpoints_and_radius() {
        let mut ar = IrArena::new();
        let ang = Value::Qty {
            value: std::f64::consts::FRAC_PI_2,
            dim: Dim::ANGLE,
        };
        let v = call(&mut ar, "arc", vec![a(mm(10.0)), a(ang)]).unwrap();
        let (dim, closed, pts) = points(&ar, &v);
        assert_eq!((dim, closed), (2, false));
        assert!(near(pts[0][0], 10.0) && near(pts[0][1], 0.0));
        let l = pts.last().unwrap();
        assert!(near(l[0], 0.0) && near(l[1], 10.0));
        assert!(
            pts.iter()
                .all(|p| near((p[0] * p[0] + p[1] * p[1]).sqrt(), 10.0))
        );
    }

    #[test]
    fn helix_height_and_start() {
        let mut ar = IrArena::new();
        let v = call(
            &mut ar,
            "helix",
            vec![a(mm(5.0)), a(mm(3.0)), a(Value::Num(2.0))],
        )
        .unwrap();
        let (dim, _, pts) = points(&ar, &v);
        assert_eq!(dim, 3);
        assert!(near(pts[0][0], 5.0) && near(pts[0][2], 0.0));
        assert!(near(pts.last().unwrap()[2], 6.0));
    }

    #[test]
    fn spline_passes_through_control_points() {
        let mut ar = IrArena::new();
        let ctrl = vec![p2(0.0, 0.0), p2(10.0, 5.0), p2(20.0, 0.0), p2(30.0, 5.0)];
        let v = call(&mut ar, "spline", vec![a(Value::List(ctrl))]).unwrap();
        let (_, _, pts) = points(&ar, &v);
        assert_eq!(pts.len(), 3 * 8 + 1);
        assert!(near(pts[8][0], 10.0) && near(pts[8][1], 5.0));
        assert!(near(pts[16][0], 20.0) && near(pts[16][1], 0.0));
        assert!(near(pts[24][0], 30.0) && near(pts[24][1], 5.0));
    }

    #[test]
    fn closed_spline_has_no_duplicate_end() {
        let mut ar = IrArena::new();
        let ctrl = vec![p2(0.0, 0.0), p2(10.0, 0.0), p2(10.0, 10.0), p2(0.0, 10.0)];
        let v = call(
            &mut ar,
            "spline",
            vec![a(Value::List(ctrl)), nm("closed", Value::Bool(true))],
        )
        .unwrap();
        let (_, closed, pts) = points(&ar, &v);
        assert!(closed);
        assert_eq!(pts.len(), 4 * 8);
    }

    #[test]
    fn offset_open_line_goes_left() {
        let mut ar = IrArena::new();
        let p = call(
            &mut ar,
            "path",
            vec![a(Value::List(vec![p2(0.0, 0.0), p2(10.0, 0.0)]))],
        )
        .unwrap();
        let o = call(&mut ar, "offset_path", vec![a(p), a(mm(2.0))]).unwrap();
        let (_, _, pts) = points(&ar, &o);
        assert!(near(pts[0][0], 0.0) && near(pts[0][1], 2.0));
        assert!(near(pts[1][0], 10.0) && near(pts[1][1], 2.0));
    }

    #[test]
    fn offset_closed_ccw_square_shrinks() {
        let mut ar = IrArena::new();
        let sq = vec![p2(0.0, 0.0), p2(10.0, 0.0), p2(10.0, 10.0), p2(0.0, 10.0)];
        let p = call(
            &mut ar,
            "path",
            vec![a(Value::List(sq)), nm("closed", Value::Bool(true))],
        )
        .unwrap();
        let o = call(&mut ar, "offset_path", vec![a(p), a(mm(1.0))]).unwrap();
        let (_, _, pts) = points(&ar, &o);
        assert!(near(pts[0][0], 1.0) && near(pts[0][1], 1.0));
        assert!(near(pts[2][0], 9.0) && near(pts[2][1], 9.0));
    }

    #[test]
    fn identical_paths_share_a_node() {
        let mut ar = IrArena::new();
        let mk = |ar: &mut IrArena| {
            call(
                ar,
                "path",
                vec![a(Value::List(vec![p3(0.0, 0.0, 0.0), p3(1.0, 2.0, 3.0)]))],
            )
            .unwrap()
        };
        let (x, y) = (mk(&mut ar), mk(&mut ar));
        match (x, y) {
            (Value::Path(i), Value::Path(j)) => assert_eq!(i.0, j.0),
            _ => panic!("not paths"),
        }
    }

    #[test]
    fn invalid_paths_are_rejected() {
        let mut ar = IrArena::new();
        let one = call(&mut ar, "path", vec![a(Value::List(vec![p2(0.0, 0.0)]))]);
        assert!(one.unwrap_err().starts_with("E5310"));
        let bare = Value::Vec2([1.0, 2.0], Dim::NUM);
        let nounit = call(
            &mut ar,
            "path",
            vec![a(Value::List(vec![bare.clone(), bare]))],
        );
        assert!(nounit.unwrap_err().starts_with("E4012"));
        let dup = call(
            &mut ar,
            "path",
            vec![a(Value::List(vec![p2(1.0, 1.0), p2(1.0, 1.0)]))],
        );
        assert!(dup.unwrap_err().starts_with("E5310"));
        let mixed = call(
            &mut ar,
            "path",
            vec![a(Value::List(vec![p2(0.0, 0.0), p3(1.0, 1.0, 1.0)]))],
        );
        assert!(mixed.unwrap_err().starts_with("E4001"));
    }
}
