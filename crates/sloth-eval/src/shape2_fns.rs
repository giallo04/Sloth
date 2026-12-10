// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Costruttori 2D (`Shape2`) e operazioni 2D/estrusione/rivoluzione (M-25, fasi 2d e 2f).

use crate::stdlib::{EvalArg, EvalContext, auto_segments, get_arg, req_f64};
use crate::value::{SolidVal, Value};
use sloth_geom2::Region;
use sloth_ir::{IrOp, NodeId};
use std::f64::consts::{PI, TAU};

pub fn req_shape2(args: &[EvalArg], pos: usize, name: &str) -> Result<NodeId, String> {
    get_arg(args, pos, name)
        .and_then(Value::as_shape2)
        .ok_or_else(|| format!("E4010: missing or invalid `Shape2` argument `{name}`"))
}

fn get_diam_or_radius_2d(
    args: &[EvalArg],
    d_pos: Option<usize>,
    r_pos: Option<usize>,
) -> Result<f64, String> {
    let d = get_arg(args, d_pos.unwrap_or(usize::MAX), "d").and_then(Value::as_f64);
    let r = get_arg(args, r_pos.unwrap_or(usize::MAX), "r").and_then(Value::as_f64);
    match (d, r) {
        (Some(_), Some(_)) => Err("E5314: specify either `d` or `r`, not both".to_string()),
        (Some(dv), None) => Ok(dv * 0.5),
        (None, Some(rv)) => Ok(rv),
        (None, None) => Err("E4030: missing required diameter `d` or radius `r`".to_string()),
    }
}

/// Calcola l'offset 2D rispetto a un profilo centrato nell'origine.
fn align_offset_2d(size: [f64; 2], align: &str) -> Result<[f64; 2], String> {
    let mut off = [0.0, 0.0];
    let mut seen_x = false;
    let mut seen_y = false;

    for tok in align.split('-') {
        match tok {
            "center" => {}
            "left" => {
                if seen_x {
                    return Err("E5310: duplicate X anchor token".into());
                }
                seen_x = true;
                off[0] = size[0] * 0.5;
            }
            "right" => {
                if seen_x {
                    return Err("E5310: duplicate X anchor token".into());
                }
                seen_x = true;
                off[0] = -size[0] * 0.5;
            }
            "front" | "bottom" => {
                if seen_y {
                    return Err("E5310: duplicate Y anchor token".into());
                }
                seen_y = true;
                off[1] = size[1] * 0.5;
            }
            "back" | "top" => {
                if seen_y {
                    return Err("E5310: duplicate Y anchor token".into());
                }
                seen_y = true;
                off[1] = -size[1] * 0.5;
            }
            other => return Err(format!("E5310: unknown 2D anchor token `{other}`")),
        }
    }
    Ok(off)
}

fn intern_polygon(
    ctx: &mut EvalContext<'_>,
    outer: &[[f64; 2]],
    holes: &[Vec<[f64; 2]>],
) -> Result<Value, String> {
    let region = Region::polygon(outer, holes).map_err(|e| format!("{}: {e}", e.code()))?;
    region
        .validate()
        .map_err(|e| format!("{}: {e}", e.code()))?;
    Ok(Value::Shape2(ctx.arena.shape2(region)))
}

fn parse_point_list(val: &Value, ctx_name: &str) -> Result<Vec<[f64; 2]>, String> {
    let Value::List(items) = val else {
        return Err(format!("E4010: `{ctx_name}` expects a list of 2D points"));
    };
    let mut pts = Vec::with_capacity(items.len());
    for it in items {
        let p = it
            .as_vec2()
            .ok_or_else(|| format!("E4010: `{ctx_name}` elements must be `Vec2<Length>`"))?;
        pts.push(p);
    }
    Ok(pts)
}

pub fn call_shape2(
    name: &str,
    args: &[EvalArg],
    ctx: &mut EvalContext<'_>,
) -> Option<Result<Value, String>> {
    let res = match name {
        "rect" => eval_rect(args, ctx),
        "circle" => eval_circle(args, ctx),
        "ellipse" => eval_ellipse(args, ctx),
        "ngon" => eval_ngon(args, ctx),
        "polygon" => eval_polygon(args, ctx),
        "slot2d" => eval_slot2d(args, ctx),
        "offset" => eval_offset2(args, ctx),
        "round2" => eval_round2(args, ctx),
        "fillet2d" => eval_fillet2d(args, ctx),
        "chamfer2d" => eval_chamfer2d(args, ctx),
        "minkowski2d" => eval_minkowski2d(args, ctx),
        "voronoi2d" => eval_voronoi2d(args, ctx),
        "hatch" => eval_hatch(args, ctx),
        "svg_path" => eval_svg_path(args, ctx),
        "text2d" => eval_text2d(args, ctx),
        "extrude" => eval_extrude(args, ctx),
        "revolve" => eval_revolve(args, ctx),
        "path" => crate::path_fns::eval_path(args, ctx),
        "spline" => crate::path_fns::eval_spline(args, ctx),
        "arc" => crate::path_fns::eval_arc(args, ctx),
        "helix" => crate::path_fns::eval_helix(args, ctx),
        "offset_path" => crate::path_fns::eval_offset_path(args, ctx),
        "sweep" => crate::path_fns::eval_sweep(args, ctx),
        "loft" => crate::path_fns::eval_loft(args, ctx),
        "pipe" => crate::path_fns::eval_pipe(args, ctx),
        _ => return None,
    };
    Some(res)
}

fn eval_rect(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let size_arg = get_arg(args, 0, "size").ok_or("E4030: missing `size` in `rect`")?;
    let size = if let Some(v) = size_arg.as_vec2() {
        v
    } else if let Some(s) = size_arg.as_f64() {
        [s, s]
    } else {
        return Err("E4010: `rect` expects `Vec2<Length>` or `Length`".into());
    };
    if size[0] <= 0.0 || size[1] <= 0.0 {
        return Err("E5310: `rect` dimensions must be > 0".into());
    }
    let align = get_arg(args, 1, "align")
        .and_then(Value::as_str)
        .unwrap_or("center");
    let [dx, dy] = align_offset_2d(size, align)?;
    let hx = size[0] * 0.5;
    let hy = size[1] * 0.5;
    let r = match get_arg(args, usize::MAX, "r") {
        None => 0.0,
        Some(v) => v.as_f64().ok_or("E4010: `rect` `r` must be a Length")?,
    };
    if r < 0.0 || (r > 0.0 && r >= hx.min(hy)) {
        return Err("E5310: `rect` `r` must be >= 0 and smaller than half the smaller side".into());
    }
    if r == 0.0 {
        let pts = [
            [-hx + dx, -hy + dy],
            [hx + dx, -hy + dy],
            [hx + dx, hy + dy],
            [-hx + dx, hy + dy],
        ];
        return intern_polygon(ctx, &pts, &[]);
    }
    let n = (auto_segments(r, ctx.process.sag) / 4).max(2);
    let corners = [
        (hx - r, hy - r, 0.0_f64),
        (-hx + r, hy - r, 90.0),
        (-hx + r, -hy + r, 180.0),
        (hx - r, -hy + r, 270.0),
    ];
    let mut pts: Vec<[f64; 2]> = Vec::new();
    for (cx, cy, a0) in corners {
        for i in 0..=n {
            let a = (a0 + 90.0 * (i as f64) / (n as f64)).to_radians();
            pts.push([cx + r * a.cos() + dx, cy + r * a.sin() + dy]);
        }
    }
    intern_polygon(ctx, &pts, &[])
}

fn eval_circle(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let r = get_diam_or_radius_2d(args, Some(0), None)?;
    if r <= 0.0 {
        return Err("E5310: `circle` radius must be > 0".into());
    }
    let segs = get_arg(args, usize::MAX, "segments")
        .and_then(Value::as_i64)
        .map(|s| s.max(3) as u32)
        .unwrap_or_else(|| auto_segments(r, ctx.process.sag));
    let pts: Vec<[f64; 2]> = (0..segs)
        .map(|i| {
            let t = TAU * (i as f64) / (segs as f64);
            [r * t.cos(), r * t.sin()]
        })
        .collect();
    intern_polygon(ctx, &pts, &[])
}

fn eval_ellipse(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let (rx, ry) = if let Some(size_arg) = get_arg(args, 0, "size") {
        if let Some(v) = size_arg.as_vec2() {
            (v[0] * 0.5, v[1] * 0.5)
        } else if let Some(rx_v) = size_arg.as_f64() {
            let ry_v = req_f64(args, 1, "ry")?;
            (rx_v, ry_v)
        } else {
            return Err("E4010: `ellipse` expects `size: Vec2<Length>` or `rx, ry`".into());
        }
    } else {
        let rx_v = req_f64(args, 0, "rx")?;
        let ry_v = req_f64(args, 1, "ry")?;
        (rx_v, ry_v)
    };
    if rx <= 0.0 || ry <= 0.0 {
        return Err("E5310: `ellipse` radii must be > 0".into());
    }
    let segs = get_arg(args, usize::MAX, "segments")
        .and_then(Value::as_i64)
        .map(|s| s.max(4) as u32)
        .unwrap_or_else(|| auto_segments(rx.max(ry), ctx.process.sag));
    let pts: Vec<[f64; 2]> = (0..segs)
        .map(|i| {
            let t = TAU * (i as f64) / (segs as f64);
            [rx * t.cos(), ry * t.sin()]
        })
        .collect();
    intern_polygon(ctx, &pts, &[])
}

fn eval_ngon(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let n = get_arg(args, 0, "n")
        .and_then(Value::as_i64)
        .ok_or("E4030: missing `n` in `ngon`")?;
    if n < 3 {
        return Err("E5310: `ngon` requires `n >= 3`".into());
    }
    let r = get_diam_or_radius_2d(args, Some(1), None)?;
    if r <= 0.0 {
        return Err("E5310: `ngon` radius must be > 0".into());
    }
    let circumscribed = get_arg(args, usize::MAX, "circumscribed")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let r_vert = if circumscribed {
        r / (PI / (n as f64)).cos()
    } else {
        r
    };
    let n_u = n as u32;
    let pts: Vec<[f64; 2]> = (0..n_u)
        .map(|i| {
            let t = TAU * (i as f64) / (n_u as f64);
            [r_vert * t.cos(), r_vert * t.sin()]
        })
        .collect();
    intern_polygon(ctx, &pts, &[])
}

fn eval_polygon(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let pts_val = get_arg(args, 0, "points").ok_or("E4030: missing `points` in `polygon`")?;
    let outer: Vec<[f64; 2]> = match pts_val {
        Value::Path(id) => match &ctx.arena.get(*id).op {
            IrOp::Path { points, .. } => points.iter().map(|p| [p[0], p[1]]).collect(),
            _ => return Err("E4010: `polygon` expects a list of points or a `Path2`".into()),
        },
        other => parse_point_list(other, "polygon")?,
    };
    let mut holes = Vec::new();
    if let Some(holes_val) = get_arg(args, 1, "holes") {
        let Value::List(hole_list) = holes_val else {
            return Err("E4010: `holes` in `polygon` must be `List<List<Vec2<Length>>>`".into());
        };
        for h in hole_list {
            holes.push(parse_point_list(h, "polygon hole")?);
        }
    }
    intern_polygon(ctx, &outer, &holes)
}

fn eval_slot2d(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let length = req_f64(args, 0, "length")?;
    let width = req_f64(args, 1, "width")?;
    if length <= 0.0 || width <= 0.0 {
        return Err("E5310: `slot2d` dimensions must be > 0".into());
    }
    let align = get_arg(args, 2, "align")
        .and_then(Value::as_str)
        .unwrap_or("center");
    let [dx, dy] = align_offset_2d([length, width], align)?;

    if (length - width).abs() <= 1e-6 {
        // Caso limite: cerchio di diametro `width`
        let r = width * 0.5;
        let segs = auto_segments(r, ctx.process.sag);
        let pts: Vec<[f64; 2]> = (0..segs)
            .map(|i| {
                let t = TAU * (i as f64) / (segs as f64);
                [r * t.cos() + dx, r * t.sin() + dy]
            })
            .collect();
        return intern_polygon(ctx, &pts, &[]);
    }

    let (horizontal, major, minor) = if length >= width {
        (true, length, width)
    } else {
        (false, width, length)
    };
    let r = minor * 0.5;
    let c = (major - minor) * 0.5;
    let half_segs = (auto_segments(r, ctx.process.sag) / 2).max(4);
    let mut pts = Vec::with_capacity((half_segs as usize + 1) * 2);

    if horizontal {
        // Semicerchio destro (-PI/2 .. +PI/2) centrato in (+c, 0)
        for i in 0..=half_segs {
            let t = -PI * 0.5 + PI * (i as f64) / (half_segs as f64);
            pts.push([c + r * t.cos() + dx, r * t.sin() + dy]);
        }
        // Semicerchio sinistro (+PI/2 .. +3*PI/2) centrato in (-c, 0)
        for i in 0..=half_segs {
            let t = PI * 0.5 + PI * (i as f64) / (half_segs as f64);
            pts.push([-c + r * t.cos() + dx, r * t.sin() + dy]);
        }
    } else {
        // Semicerchio superiore (0 .. PI) centrato in (0, +c)
        for i in 0..=half_segs {
            let t = PI * (i as f64) / (half_segs as f64);
            pts.push([r * t.cos() + dx, c + r * t.sin() + dy]);
        }
        // Semicerchio inferiore (PI .. 2*PI) centrato in (0, -c)
        for i in 0..=half_segs {
            let t = PI + PI * (i as f64) / (half_segs as f64);
            pts.push([r * t.cos() + dx, -c + r * t.sin() + dy]);
        }
    }

    intern_polygon(ctx, &pts, &[])
}

fn eval_offset2(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    // Smistamento per tipo: Solid -> grow/shrink via campo; Path2 -> offset_path.
    match get_arg(args, 0, "shape") {
        Some(Value::Solid(_)) => return crate::stdlib::offset_solid_signed(args, ctx),
        Some(v) if !matches!(v, Value::Shape2(_)) => {
            return crate::path_fns::eval_offset_path(args, ctx);
        }
        _ => {}
    }
    let child = req_shape2(args, 0, "shape")?;
    let delta = req_f64(args, 1, "delta")?;
    if !delta.is_finite() {
        return Err("E5310: `offset` delta must be finite".into());
    }
    if delta.abs() <= 1e-12 {
        return Ok(Value::Shape2(child));
    }
    let join_kind = get_arg(args, 2, "join")
        .and_then(Value::as_str)
        .unwrap_or("miter");
    let (join, join_param) = match join_kind {
        "bevel" => (0u8, 0.0),
        "miter" => {
            let limit = get_arg(args, usize::MAX, "miter_limit")
                .and_then(Value::as_f64)
                .unwrap_or(0.1);
            (1u8, limit)
        }
        "round" => {
            let tol = (ctx.process.sag / delta.abs()).clamp(0.02, 0.25);
            (2u8, tol)
        }
        other => return Err(format!("E4013: unknown `offset` join `{other}`")),
    };
    let node = ctx.arena.intern(IrOp::Offset2 {
        child,
        delta,
        join,
        join_param,
    });
    let reg =
        sloth_kernel::region::realize_region(ctx.arena, node).map_err(|e| format!("E5310: {e}"))?;
    reg.validate().map_err(|e| format!("{}: {e}", e.code()))?;
    Ok(Value::Shape2(node))
}

/// Arrotonda gli spigoli di una `Shape2` con raggio `r` tramite doppio offset (`-r` poi `+r`).
fn eval_round2(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let child = req_shape2(args, 0, "shape")?;
    let r = req_f64(args, 1, "r")?;
    if !r.is_finite() || r <= 0.0 {
        return Err("E5310: `round2` radius `r` must be > 0".into());
    }
    let tol = (ctx.process.sag / r).clamp(0.02, 0.25);
    let shrunk = ctx.arena.intern(IrOp::Offset2 {
        child,
        delta: -r,
        join: 1,
        join_param: 0.1,
    });
    let rounded = ctx.arena.intern(IrOp::Offset2 {
        child: shrunk,
        delta: r,
        join: 2,
        join_param: tol,
    });
    let reg = sloth_kernel::region::realize_region(ctx.arena, rounded)
        .map_err(|e| format!("E5310: {e}"))?;
    if reg.is_empty() {
        return Err("E5310: `round2` radius is too large for the 2D shape".into());
    }
    reg.validate().map_err(|e| format!("{}: {e}", e.code()))?;
    Ok(Value::Shape2(rounded))
}

fn eval_extrude(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let profile = req_shape2(args, 0, "profile")?;
    let height = req_f64(args, 1, "h")?;
    if height <= 0.0 {
        return Err("E5310: `extrude` height `h` must be > 0".into());
    }
    let twist_rad = get_arg(args, usize::MAX, "twist")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    let scale_top = match get_arg(args, usize::MAX, "scale") {
        None => [1.0, 1.0],
        Some(v) => {
            if let Some(vec) = v.as_vec2() {
                vec
            } else if let Some(s) = v.as_f64() {
                [s, s]
            } else {
                return Err("E4010: `scale` in `extrude` expects `Num` or `Vec2<Num>`".into());
            }
        }
    };
    if scale_top[0] <= 0.0 || scale_top[1] <= 0.0 {
        return Err("E5310: `extrude` scale must be > 0".into());
    }
    // Profilo le cui componenti si toccano in un punto: `validate` lo rifiuta nel complesso,
    // ma ogni componente e' valida. Si estrude ogni pezzo e si uniscono i solidi in 3D
    // (come `extrude(a - b) + extrude(b - a)`), invece di condividere vertici nella mesh.
    if let Ok(reg) = sloth_kernel::region::realize_region(ctx.arena, profile) {
        if reg.validate().is_err() {
            let parts = sloth_geom2::ops2d::split_components(&reg);
            if parts.len() > 1 && parts.iter().all(|p| p.validate().is_ok()) {
                let mut nodes = Vec::with_capacity(parts.len());
                for part in parts {
                    let pn = ctx.arena.shape2(part);
                    nodes.push(ctx.arena.intern(IrOp::Extrude {
                        profile: pn,
                        height,
                        twist_rad,
                        scale_top,
                    }));
                }
                let u = ctx.arena.union(nodes);
                return Ok(Value::Solid(SolidVal::body(u)));
            }
        }
    }
    let node = ctx.arena.intern(IrOp::Extrude {
        profile,
        height,
        twist_rad,
        scale_top,
    });
    Ok(Value::Solid(SolidVal::body(node)))
}

fn eval_revolve(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let profile = req_shape2(args, 0, "profile")?;
    let angle_rad = get_arg(args, 1, "angle")
        .and_then(Value::as_f64)
        .unwrap_or(TAU);
    if angle_rad <= 0.0 || angle_rad > TAU + 1e-9 {
        return Err("E5310: `revolve` angle must be in (0deg, 360deg]".into());
    }
    let angle_clamped = angle_rad.min(TAU);
    let segments = get_arg(args, usize::MAX, "segments")
        .and_then(Value::as_i64)
        .map(|s| s.max(3) as u32)
        .unwrap_or_else(|| {
            let full = auto_segments(20.0, ctx.process.sag);
            ((full as f64) * (angle_clamped / TAU)).ceil().max(3.0) as u32
        });
    if let Some(pieces) = grown_touching_pieces(ctx, profile) {
        let mut nodes = Vec::with_capacity(pieces.len());
        for pn in pieces {
            nodes.push(ctx.arena.intern(IrOp::Revolve {
                profile: pn,
                angle_rad: angle_clamped,
                segments,
            }));
        }
        let u = ctx.arena.union(nodes);
        return Ok(Value::Solid(SolidVal::body(u)));
    }
    let node = ctx.arena.intern(IrOp::Revolve {
        profile,
        angle_rad: angle_clamped,
        segments,
    });
    Ok(Value::Solid(SolidVal::body(node)))
}

/// Profilo valido solo come insieme di pezzi che si toccano in un punto, per `loft` (che non puo'
/// dividerlo: dovrebbe abbinare i pezzi tra le sezioni): lo si ingrandisce tutto di
/// `TOUCH_GROW_MM`, cosi' i pezzi si fondono in un unico contorno valido.
pub(crate) fn grown_touching_profile(
    ctx: &mut EvalContext<'_>,
    profile: sloth_ir::NodeId,
) -> Option<sloth_ir::NodeId> {
    let reg = sloth_kernel::region::realize_region(ctx.arena, profile).ok()?;
    if reg.validate().is_ok() {
        return None;
    }
    let parts = sloth_geom2::ops2d::split_components(&reg);
    if parts.len() < 2 || !parts.iter().all(|p| p.validate().is_ok()) {
        return None;
    }
    Some(ctx.arena.intern(IrOp::Offset2 {
        child: profile,
        delta: TOUCH_GROW_MM,
        join: 1,
        join_param: 0.1,
    }))
}

/// Margine (mm) con cui si ingrandiscono i pezzi di un profilo che si toccano in un punto, cosi'
/// da sovrapporsi davvero: il contatto esatto darebbe uno spigolo non-manifold nel solido.
pub(crate) const TOUCH_GROW_MM: f64 = 0.005;

/// Se il profilo e' valido solo come insieme di pezzi che si toccano in un punto, restituisce i
/// profili dei pezzi ingranditi di `TOUCH_GROW_MM` (da lavorare uno per uno e unire in 3D).
pub(crate) fn grown_touching_pieces(
    ctx: &mut EvalContext<'_>,
    profile: sloth_ir::NodeId,
) -> Option<Vec<sloth_ir::NodeId>> {
    let reg = sloth_kernel::region::realize_region(ctx.arena, profile).ok()?;
    if reg.validate().is_ok() {
        return None;
    }
    let parts = sloth_geom2::ops2d::split_components(&reg);
    if parts.len() < 2 || !parts.iter().all(|p| p.validate().is_ok()) {
        return None;
    }
    let mut out = Vec::with_capacity(parts.len());
    for p in parts {
        let pn = ctx.arena.shape2(p);
        out.push(ctx.arena.intern(IrOp::Offset2 {
            child: pn,
            delta: TOUCH_GROW_MM,
            join: 1,
            join_param: 0.1,
        }));
    }
    Some(out)
}

fn eval_fillet2d(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let shape = req_shape2(args, 0, "shape")?;
    let r = req_f64(args, 1, "r")?;
    if !r.is_finite() || r <= 0.0 {
        return Err("E5310: `fillet2d` radius `r` must be > 0".into());
    }
    let segments = match get_arg(args, usize::MAX, "segments").and_then(Value::as_i64) {
        None => 8usize,
        Some(n) if (2..=64).contains(&n) => n as usize,
        Some(_) => return Err("E5310: `segments` in `fillet2d` must be in 2..=64".into()),
    };
    let reg = sloth_kernel::region::realize_region(ctx.arena, shape)
        .map_err(|e| format!("E5310: {e}"))?;
    let out = sloth_geom2::ops2d::fillet_region(&reg, r, segments)
        .map_err(|e| format!("{}: {e}", e.code()))?;
    Ok(Value::Shape2(ctx.arena.shape2(out)))
}

fn eval_chamfer2d(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let shape = req_shape2(args, 0, "shape")?;
    let c = req_f64(args, 1, "c")?;
    if !c.is_finite() || c <= 0.0 {
        return Err("E5310: `chamfer2d` distance `c` must be > 0".into());
    }
    let reg = sloth_kernel::region::realize_region(ctx.arena, shape)
        .map_err(|e| format!("E5310: {e}"))?;
    let out =
        sloth_geom2::ops2d::chamfer_region(&reg, c).map_err(|e| format!("{}: {e}", e.code()))?;
    Ok(Value::Shape2(ctx.arena.shape2(out)))
}

fn eval_minkowski2d(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let a = req_shape2(args, 0, "a")?;
    let b = req_shape2(args, 1, "b")?;
    let ra =
        sloth_kernel::region::realize_region(ctx.arena, a).map_err(|e| format!("E5310: {e}"))?;
    let rb =
        sloth_kernel::region::realize_region(ctx.arena, b).map_err(|e| format!("E5310: {e}"))?;
    let out = sloth_geom2::ops2d::minkowski_regions(&ra, &rb)
        .map_err(|e| format!("{}: {e}", e.code()))?;
    Ok(Value::Shape2(ctx.arena.shape2(out)))
}

fn eval_voronoi2d(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let bounds_node = req_shape2(args, 0, "bounds")?;
    let bounds = sloth_kernel::region::realize_region(ctx.arena, bounds_node)
        .map_err(|e| format!("E5310: {e}"))?;
    let wall = get_arg(args, usize::MAX, "wall")
        .and_then(Value::as_f64)
        .unwrap_or(1.5);
    let cells_only = get_arg(args, usize::MAX, "cells")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let sites: Vec<[f64; 2]> = if let Some(pv) = get_arg(args, usize::MAX, "points") {
        parse_point_list(pv, "voronoi2d")?
    } else {
        let count = match get_arg(args, usize::MAX, "count").and_then(Value::as_i64) {
            None => 12usize,
            Some(n) if (2..=200).contains(&n) => n as usize,
            Some(_) => return Err("E5310: `count` in `voronoi2d` must be in 2..=200".into()),
        };
        let seed = get_arg(args, usize::MAX, "seed")
            .and_then(Value::as_i64)
            .unwrap_or(1) as u64;
        let Some((bmin, bmax)) = bounds.bbox_mm() else {
            return Ok(Value::Shape2(ctx.arena.shape2(Region::empty())));
        };
        let mut st = seed ^ 0x9E37_79B9_7F4A_7C15;
        let mut next_u = || -> f64 {
            st = st.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = st;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^= z >> 31;
            ((z >> 11) as f64) / ((1u64 << 53) as f64)
        };
        let mut pts = Vec::with_capacity(count);
        for _ in 0..count {
            let x = bmin[0] + (bmax[0] - bmin[0]) * next_u();
            let y = bmin[1] + (bmax[1] - bmin[1]) * next_u();
            pts.push([x, y]);
        }
        pts
    };

    let out = sloth_geom2::ops2d::voronoi_region(&sites, &bounds, wall, cells_only)
        .map_err(|e| format!("{}: {e}", e.code()))?;
    Ok(Value::Shape2(ctx.arena.shape2(out)))
}

fn eval_hatch(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let shape = req_shape2(args, 0, "shape")?;
    let spacing = get_arg(args, usize::MAX, "spacing")
        .and_then(Value::as_f64)
        .unwrap_or(2.0);
    let angle = get_arg(args, usize::MAX, "angle")
        .and_then(Value::as_f64)
        .unwrap_or(std::f64::consts::FRAC_PI_4);
    let width = get_arg(args, usize::MAX, "width")
        .and_then(Value::as_f64)
        .unwrap_or(0.8);
    let cross = get_arg(args, usize::MAX, "cross")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let reg = sloth_kernel::region::realize_region(ctx.arena, shape)
        .map_err(|e| format!("E5310: {e}"))?;
    let out = sloth_geom2::ops2d::hatch_region(&reg, spacing, angle, width, cross)
        .map_err(|e| format!("{}: {e}", e.code()))?;
    Ok(Value::Shape2(ctx.arena.shape2(out)))
}

fn eval_svg_path(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let d = get_arg(args, 0, "d")
        .and_then(Value::as_str)
        .ok_or("E4010: `svg_path` expects a string `d`")?;
    let scale = get_arg(args, usize::MAX, "scale")
        .and_then(Value::as_f64)
        .unwrap_or(1.0);
    let flip_y = get_arg(args, usize::MAX, "flip_y")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let segments = match get_arg(args, usize::MAX, "segments").and_then(Value::as_i64) {
        None => 12usize,
        Some(n) if (2..=128).contains(&n) => n as usize,
        Some(_) => return Err("E5310: `segments` in `svg_path` must be in 2..=128".into()),
    };
    let (pts, closed) = parse_svg_path_d(d, scale, flip_y, segments)?;
    if pts.len() < 2 {
        return Err("E5310: `svg_path` produced fewer than 2 points".into());
    }
    let node = ctx.arena.intern(IrOp::Path {
        dim: 2,
        closed,
        points: pts,
    });
    Ok(Value::Path(node))
}

enum SvgTok {
    Cmd(char),
    Num(f64),
}

fn tokenize_svg(d: &str) -> Result<Vec<SvgTok>, String> {
    let bytes = d.as_bytes();
    let mut i = 0usize;
    let mut out = Vec::new();
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() || b == b',' {
            i += 1;
            continue;
        }
        if b.is_ascii_alphabetic() {
            out.push(SvgTok::Cmd(b as char));
            i += 1;
            continue;
        }
        let start = i;
        if b == b'+' || b == b'-' {
            i += 1;
        }
        let mut seen_dot = false;
        while i < bytes.len() {
            let c = bytes[i];
            if c.is_ascii_digit() {
                i += 1;
            } else if c == b'.' && !seen_dot {
                seen_dot = true;
                i += 1;
            } else if (c == b'e' || c == b'E') && i > start {
                i += 1;
                if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
                    i += 1;
                }
            } else {
                break;
            }
        }
        let s = &d[start..i];
        let v: f64 = s
            .parse()
            .map_err(|_| format!("E5310: invalid number `{s}` in `svg_path`"))?;
        out.push(SvgTok::Num(v));
    }
    Ok(out)
}

fn parse_svg_path_d(
    d: &str,
    scale: f64,
    flip_y: bool,
    segments: usize,
) -> Result<(Vec<[f64; 3]>, bool), String> {
    let toks = tokenize_svg(d)?;
    let mut idx = 0usize;
    let mut cur = [0.0f64; 2];
    let mut start = [0.0f64; 2];
    let mut last_ctrl: Option<[f64; 2]> = None;
    let mut last_cmd = ' ';
    let mut cmd = ' ';
    let mut pts: Vec<[f64; 2]> = Vec::new();
    let mut closed = false;

    let next_num = |idx: &mut usize| -> Result<f64, String> {
        match toks.get(*idx) {
            Some(SvgTok::Num(v)) => {
                *idx += 1;
                Ok(*v)
            }
            _ => Err("E5310: unexpected end or token in `svg_path`".into()),
        }
    };

    while idx < toks.len() {
        if let Some(SvgTok::Cmd(c)) = toks.get(idx) {
            cmd = *c;
            idx += 1;
        } else if cmd == ' ' {
            return Err("E5310: `svg_path` must start with a command (e.g. 'M')".into());
        } else if cmd == 'M' {
            cmd = 'L';
        } else if cmd == 'm' {
            cmd = 'l';
        }

        match cmd {
            'M' | 'm' => {
                let x = next_num(&mut idx)?;
                let y = next_num(&mut idx)?;
                cur = if cmd == 'm' {
                    [cur[0] + x, cur[1] + y]
                } else {
                    [x, y]
                };
                start = cur;
                pts.push(cur);
                last_ctrl = None;
            }
            'L' | 'l' => {
                let x = next_num(&mut idx)?;
                let y = next_num(&mut idx)?;
                cur = if cmd == 'l' {
                    [cur[0] + x, cur[1] + y]
                } else {
                    [x, y]
                };
                pts.push(cur);
                last_ctrl = None;
            }
            'H' | 'h' => {
                let x = next_num(&mut idx)?;
                cur[0] = if cmd == 'h' { cur[0] + x } else { x };
                pts.push(cur);
                last_ctrl = None;
            }
            'V' | 'v' => {
                let y = next_num(&mut idx)?;
                cur[1] = if cmd == 'v' { cur[1] + y } else { y };
                pts.push(cur);
                last_ctrl = None;
            }
            'C' | 'c' => {
                let x1 = next_num(&mut idx)?;
                let y1 = next_num(&mut idx)?;
                let x2 = next_num(&mut idx)?;
                let y2 = next_num(&mut idx)?;
                let x = next_num(&mut idx)?;
                let y = next_num(&mut idx)?;
                let (c1, c2, p) = if cmd == 'c' {
                    (
                        [cur[0] + x1, cur[1] + y1],
                        [cur[0] + x2, cur[1] + y2],
                        [cur[0] + x, cur[1] + y],
                    )
                } else {
                    ([x1, y1], [x2, y2], [x, y])
                };
                for s in 1..=segments {
                    let t = s as f64 / segments as f64;
                    let mt = 1.0 - t;
                    pts.push([
                        mt * mt * mt * cur[0]
                            + 3.0 * mt * mt * t * c1[0]
                            + 3.0 * mt * t * t * c2[0]
                            + t * t * t * p[0],
                        mt * mt * mt * cur[1]
                            + 3.0 * mt * mt * t * c1[1]
                            + 3.0 * mt * t * t * c2[1]
                            + t * t * t * p[1],
                    ]);
                }
                last_ctrl = Some(c2);
                cur = p;
            }
            'S' | 's' => {
                let c1 = if matches!(last_cmd, 'C' | 'c' | 'S' | 's') {
                    let lc = last_ctrl.unwrap_or(cur);
                    [2.0 * cur[0] - lc[0], 2.0 * cur[1] - lc[1]]
                } else {
                    cur
                };
                let x2 = next_num(&mut idx)?;
                let y2 = next_num(&mut idx)?;
                let x = next_num(&mut idx)?;
                let y = next_num(&mut idx)?;
                let (c2, p) = if cmd == 's' {
                    ([cur[0] + x2, cur[1] + y2], [cur[0] + x, cur[1] + y])
                } else {
                    ([x2, y2], [x, y])
                };
                for s in 1..=segments {
                    let t = s as f64 / segments as f64;
                    let mt = 1.0 - t;
                    pts.push([
                        mt * mt * mt * cur[0]
                            + 3.0 * mt * mt * t * c1[0]
                            + 3.0 * mt * t * t * c2[0]
                            + t * t * t * p[0],
                        mt * mt * mt * cur[1]
                            + 3.0 * mt * mt * t * c1[1]
                            + 3.0 * mt * t * t * c2[1]
                            + t * t * t * p[1],
                    ]);
                }
                last_ctrl = Some(c2);
                cur = p;
            }
            'Q' | 'q' => {
                let x1 = next_num(&mut idx)?;
                let y1 = next_num(&mut idx)?;
                let x = next_num(&mut idx)?;
                let y = next_num(&mut idx)?;
                let (c1, p) = if cmd == 'q' {
                    ([cur[0] + x1, cur[1] + y1], [cur[0] + x, cur[1] + y])
                } else {
                    ([x1, y1], [x, y])
                };
                for s in 1..=segments {
                    let t = s as f64 / segments as f64;
                    let mt = 1.0 - t;
                    pts.push([
                        mt * mt * cur[0] + 2.0 * mt * t * c1[0] + t * t * p[0],
                        mt * mt * cur[1] + 2.0 * mt * t * c1[1] + t * t * p[1],
                    ]);
                }
                last_ctrl = Some(c1);
                cur = p;
            }
            'Z' | 'z' => {
                cur = start;
                closed = true;
                last_ctrl = None;
            }
            other => {
                return Err(format!("E5310: unsupported SVG path command `{other}`"));
            }
        }
        last_cmd = cmd;
    }

    let y_sign = if flip_y { -1.0 } else { 1.0 };
    let out: Vec<[f64; 3]> = pts
        .into_iter()
        .map(|p| [p[0] * scale, p[1] * scale * y_sign, 0.0])
        .collect();
    Ok((out, closed))
}

fn eval_text2d(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let text = get_arg(args, 0, "text")
        .and_then(Value::as_str)
        .ok_or("E4010: `text2d` expects a string `text`")?;
    let size = get_arg(args, usize::MAX, "size")
        .and_then(Value::as_f64)
        .unwrap_or(10.0);
    let stroke = get_arg(args, usize::MAX, "stroke")
        .and_then(Value::as_f64)
        .unwrap_or(0.14 * size);
    let spacing = get_arg(args, usize::MAX, "spacing")
        .and_then(Value::as_f64)
        .unwrap_or(1.0);
    let align = get_arg(args, usize::MAX, "align")
        .and_then(Value::as_str)
        .unwrap_or("left");
    if align != "left" && align != "center" {
        return Err(format!(
            "E4013: `text2d` `align` must be \"left\" or \"center\", got `{align}`"
        ));
    }
    let reg = sloth_geom2::font2d::text_region(text, size, stroke, spacing, align == "center")
        .map_err(|e| format!("{}: {e}", e.code()))?;
    Ok(Value::Shape2(ctx.arena.shape2(reg)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sloth_kernel::{FallbackMeshKernel, GeometryKernel};

    fn eval_str(src: &str) -> Result<crate::EvalOutput, Vec<String>> {
        let full = format!("sloth 1.2;\n{src}");
        let sf = sloth_diag::SourceFile::new("test.sloth", full);
        let parsed = sloth_syntax::parse(&sf);
        assert!(
            parsed.diagnostics.is_empty(),
            "parse: {:?}",
            parsed.diagnostics
        );
        let res = sloth_resolve::resolve(&sf, &parsed.module);
        assert!(res.diagnostics.is_empty(), "resolve: {:?}", res.diagnostics);
        let tc = sloth_typeck::typecheck(&sf, &parsed.module, &res.table);
        if !tc.diagnostics.is_empty() {
            return Err(tc.diagnostics.into_iter().map(|d| d.code).collect());
        }
        let out = crate::evaluate(&sf, &parsed.module, &crate::EvalOptions::default());
        if !out.diagnostics.is_empty() {
            return Err(out.diagnostics.into_iter().map(|d| d.code).collect());
        }
        Ok(out)
    }

    #[test]
    fn shape2_constructors_and_extrude_end_to_end() {
        let out = eval_str(
            r#"
part p() {
    let r = rect([20mm, 10mm], align: "left-front");
    let c = circle(d: 12mm);
    let e = ellipse([16mm, 8mm]);
    let n = ngon(6, d: 10mm);
    let poly = polygon(
        [[0mm, 0mm], [20mm, 0mm], [20mm, 10mm], [0mm, 10mm]],
        holes: [[[4mm, 3mm], [8mm, 3mm], [8mm, 7mm], [4mm, 7mm]]]
    );
    let sl = slot2d(18mm, 6mm);
    extrude(poly, 5mm)
}
"#,
        )
        .expect("build ok");
        assert_eq!(out.artifacts.len(), 1);
        let mut kernel = FallbackMeshKernel::new();
        let mesh = kernel
            .evaluate(&out.arena, out.artifacts[0].ir.root)
            .expect("mesh ok");
        assert!(mesh.check_manifold().is_closed_manifold);
        // Area netta = 20*10 - 4*4 = 184 mm^2; altezza = 5 mm => 920 mm^3
        assert!((mesh.volume_mm3() - 920.0).abs() < 1e-3);
    }

    #[test]
    fn revolve_profile_produces_closed_manifold() {
        let out = eval_str(
            r#"
part ring() {
    let prof = polygon([[10mm, 0mm], [15mm, 0mm], [15mm, 4mm], [10mm, 4mm]]);
    revolve(prof, 360deg)
}
"#,
        )
        .expect("revolve ok");
        let mut kernel = FallbackMeshKernel::new();
        let mesh = kernel
            .evaluate(&out.arena, out.artifacts[0].ir.root)
            .expect("mesh ok");
        assert!(mesh.check_manifold().is_closed_manifold);
        // Pappo-Guldino: A = 20 mm^2, R_bar = 12.5 mm => V = 2 * pi * 12.5 * 20 = 500 * pi
        let expected = 500.0 * PI;
        assert!(((mesh.volume_mm3() - expected) / expected).abs() < 5e-3);
    }

    #[test]
    fn shape2_booleans_transforms_offset_round2_and_area() {
        let out = eval_str(
            r#"
part plate2d() {
    let base = rect([20mm, 10mm], align: "left-front");
    let cutout = move(circle(d: 4mm), [10mm, 5mm]);
    let ring = base - cutout;
    let rounded = round2(ring, 1mm);
    let grown = offset(rounded, 1mm, join: "miter");
    let a = area(base);
    assert a == 200mm2, "rect area must be 200 mm2";
    extrude(grown, 2mm)
}
"#,
        )
        .expect("2f operations ok");
        assert_eq!(out.artifacts.len(), 1);
        let mut kernel = FallbackMeshKernel::new();
        let mesh = kernel
            .evaluate(&out.arena, out.artifacts[0].ir.root)
            .expect("mesh ok");
        assert!(mesh.check_manifold().is_closed_manifold);
        assert!(mesh.volume_mm3() > 0.0);
    }

    #[test]
    fn self_intersecting_polygon_reports_e6104() {
        let errs = eval_str(
            r#"
part bad() {
    let p = polygon([[0mm, 0mm], [10mm, 10mm], [10mm, 0mm], [0mm, 10mm]]);
    extrude(p, 2mm)
}
"#,
        )
        .err()
        .expect("expected E6104");
        assert!(errs.iter().any(|c| c == "FRM-E6104" || c == "E6104"));
    }

    #[test]
    fn extrude_rejects_solid_in_typeck() {
        let errs = eval_str(
            r#"
part bad() {
    extrude(box(10mm), 5mm)
}
"#,
        )
        .err()
        .expect("expected E4010");
        assert!(errs.iter().any(|c| c == "FRM-E4010" || c == "E4010"));
    }
}
