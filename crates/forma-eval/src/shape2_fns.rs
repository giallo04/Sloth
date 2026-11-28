//! Costruttori 2D (`Shape2`) e operazioni 2D/estrusione/rivoluzione (M-25, fasi 2d e 2f).

use crate::stdlib::{EvalArg, EvalContext, auto_segments, get_arg, req_f64};
use crate::value::{SolidVal, Value};
use forma_geom2::Region;
use forma_ir::{IrOp, NodeId};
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
        (Some(_), Some(_)) => Err("E5313: specify either `d` or `r`, not both".to_string()),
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
    let outer = parse_point_list(pts_val, "polygon")?;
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
        forma_kernel::region::realize_region(ctx.arena, node).map_err(|e| format!("E5310: {e}"))?;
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
    let reg = forma_kernel::region::realize_region(ctx.arena, rounded)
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
    let node = ctx.arena.intern(IrOp::Revolve {
        profile,
        angle_rad: angle_clamped,
        segments,
    });
    Ok(Value::Solid(SolidVal::body(node)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use forma_kernel::{FallbackMeshKernel, GeometryKernel};

    fn eval_str(src: &str) -> Result<crate::EvalOutput, Vec<String>> {
        let full = format!("forma 1.2;\n{src}");
        let sf = forma_diag::SourceFile::new("test.forma", full);
        let parsed = forma_syntax::parse(&sf);
        assert!(
            parsed.diagnostics.is_empty(),
            "parse: {:?}",
            parsed.diagnostics
        );
        let res = forma_resolve::resolve(&sf, &parsed.module);
        assert!(res.diagnostics.is_empty(), "resolve: {:?}", res.diagnostics);
        let tc = forma_typeck::typecheck(&sf, &parsed.module, &res.table);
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
