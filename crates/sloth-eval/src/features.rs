// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Feature meccaniche, fastener e custodie (M-10, §9.4–§9.6).
//!
//! Convenzione dei void: ogni feature è costruita nell'origine, con l'imbocco a `z = 0`
//! e la penetrazione verso `-Z`, con un sormonto di `EPS` sopra `z = 0` per evitare
//! facce complanari nel CSG. Si applicano con `cut_at(target, cutter, at: frame)`.

use crate::stdlib::{
    EvalArg, EvalContext, ToleranceRecord, auto_segments, eval_bbox, get_arg, req_f64, req_solid,
    resolve_fit_gap,
};
use crate::value::*;
use sloth_ir::{IrOp, Mat4, NodeId};
use sloth_units::Dim;
use std::collections::BTreeMap;
use std::f64::consts::PI;

const EPS: f64 = 0.05;

pub fn call(name: &str, args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    match name {
        "slot" => slot(args, ctx),
        "pocket" => pocket(args, ctx),
        "counterbore" => counterbore(args, ctx),
        "countersink" => countersink(args, ctx),
        "rib" => rib(args, ctx),
        "hollow" => hollow(args, ctx),
        "fastener" => {
            let size = get_arg(args, 0, "size").ok_or("missing `size` in `fastener`")?;
            let spec = spec_from(size)?;
            let mut rec = BTreeMap::new();
            for (k, v) in KEYS.iter().zip(spec.iter()) {
                rec.insert((*k).to_string(), len_val(*v));
            }
            Ok(Value::Record(rec))
        }
        "screw_hole" => screw_hole(args, ctx),
        "nut_trap" => nut_trap(args, ctx),
        "heat_insert_hole" => heat_insert_hole(args, ctx),
        "hole_at" => hole_at(args, ctx),
        "box_with_lid" => box_with_lid(args, ctx),
        other => Err(format!("builtin `{other}` not implemented in features")),
    }
}

// ---------------------------------------------------------------------------
// Helper
// ---------------------------------------------------------------------------

fn len_val(v: f64) -> Value {
    Value::Qty {
        value: v,
        dim: Dim::LENGTH,
    }
}

fn opt_f64(args: &[EvalArg], pos: usize, name: &str, default: f64) -> f64 {
    get_arg(args, pos, name)
        .and_then(Value::as_f64)
        .unwrap_or(default)
}

fn comp_flag(args: &[EvalArg]) -> bool {
    get_arg(args, usize::MAX, "comp")
        .and_then(Value::as_bool)
        .unwrap_or(true)
}

fn nominal_target(v: &Value) -> Result<(f64, f64), String> {
    match v {
        Value::Dim(dv) => Ok((dv.nominal, dv.target())),
        other => other
            .as_f64()
            .map(|x| (x, x))
            .ok_or_else(|| "invalid dimension argument".to_string()),
    }
}

/// Diametro modellato con compensazione foro e gioco; registra il `ToleranceRecord`.
fn modeled_diameter(
    ctx: &mut EvalContext<'_>,
    nominal: f64,
    target: f64,
    gap: f64,
    comp: bool,
) -> f64 {
    let hole_comp = if comp { ctx.process.hole_comp } else { 0.0 };
    let modeled = target + 2.0 * (gap + hole_comp);
    ctx.tolerances.push(ToleranceRecord {
        nominal,
        target,
        gap,
        hole_comp,
        modeled,
    });
    modeled
}

/// Cilindro per void con poligono circoscritto (§10.6), base a `z0`, altezza `h`.
fn void_cyl(ctx: &mut EvalContext<'_>, d_modeled: f64, z0: f64, h: f64) -> NodeId {
    let r = d_modeled * 0.5;
    let segs = auto_segments(r, ctx.process.sag);
    let ro = r / (PI / f64::from(segs)).cos();
    let c = ctx.arena.cylinder(ro, ro, h, segs, false);
    ctx.arena.transform(c, Mat4::translation(0.0, 0.0, z0))
}

/// Foro con svasatura cilindrica (counterbore): fusto + testa.
fn cbore_node(
    ctx: &mut EvalContext<'_>,
    shaft_d: f64,
    head_d: f64,
    head_depth: f64,
    depth: f64,
) -> Result<NodeId, String> {
    if head_d <= shaft_d {
        return Err("`head_d` must be greater than the shaft diameter".into());
    }
    if head_depth <= 0.0 || head_depth >= depth {
        return Err("`head_depth` must be > 0 and < `depth`".into());
    }
    let shaft = void_cyl(ctx, shaft_d, -depth, depth + EPS);
    let head = void_cyl(ctx, head_d, -head_depth, head_depth + EPS);
    Ok(ctx.arena.union(vec![shaft, head]))
}

/// Foro con svasatura conica (countersink): fusto + cono con angolo totale `angle` (rad).
fn csink_node(
    ctx: &mut EvalContext<'_>,
    shaft_d: f64,
    head_d: f64,
    angle: f64,
    depth: f64,
) -> Result<NodeId, String> {
    if head_d <= shaft_d {
        return Err("`head_d` must be greater than the shaft diameter".into());
    }
    if !(angle > 0.0 && angle < PI) {
        return Err("countersink `angle` must be between 0 and 180 degrees".into());
    }
    let half_tan = (angle * 0.5).tan();
    let cs_h = (head_d - shaft_d) * 0.5 / half_tan;
    if cs_h >= depth {
        return Err("countersink cone is deeper than `depth`".into());
    }
    let shaft = void_cyl(ctx, shaft_d, -depth, depth + EPS);
    let r_head = head_d * 0.5;
    let r_top = r_head + EPS * half_tan;
    let segs = auto_segments(r_head, ctx.process.sag);
    let k = 1.0 / (PI / f64::from(segs)).cos();
    let cone = ctx
        .arena
        .cylinder(shaft_d * 0.5 * k, r_top * k, cs_h + EPS, segs, false);
    let cone = ctx
        .arena
        .transform(cone, Mat4::translation(0.0, 0.0, -cs_h));
    Ok(ctx.arena.union(vec![shaft, cone]))
}

// ---------------------------------------------------------------------------
// Feature meccaniche
// ---------------------------------------------------------------------------

/// `slot(w, l, depth)`: asola (stadio) lunga `l` lungo X, larghezza `w`.
fn slot(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let w_arg = get_arg(args, 0, "w").ok_or("missing `w` in `slot`")?;
    let (nominal, target) = nominal_target(w_arg)?;
    let l = req_f64(args, 1, "l")?;
    let depth = req_f64(args, 2, "depth")?;
    if target <= 0.0 || l < target || depth <= 0.0 {
        return Err("`slot` requires w > 0, l >= w and depth > 0".into());
    }
    let gap = resolve_fit_gap(args, ctx.process)?;
    let wm = modeled_diameter(ctx, nominal, target, gap, comp_flag(args));
    let lm = l + (wm - target);
    let dx = (lm - wm) * 0.5;
    let a = void_cyl(ctx, wm, -depth, depth + EPS);
    let node = if dx > 1e-9 {
        let n1 = ctx.arena.transform(a, Mat4::translation(-dx, 0.0, 0.0));
        let n2 = ctx.arena.transform(a, Mat4::translation(dx, 0.0, 0.0));
        ctx.arena.intern(IrOp::Hull(vec![n1, n2]))
    } else {
        a
    };
    Ok(Value::Solid(SolidVal::void(node)))
}

/// `pocket(size, depth)`: tasca centrata in XY (nessuna compensazione foro).
/// `size` può essere `Vec2`/`Vec3`/`Length` (tasca rettangolare) oppure una `Shape2`
/// (tasca con profilo arbitrario, estrusa verso il basso di `depth`).
fn pocket(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let size_arg = get_arg(args, 0, "size").ok_or("missing `size` in `pocket`")?;

    // Profilo arbitrario: `pocket(circle(d: 14mm), depth: 1.5mm)`.
    if let Value::Shape2(profile) = size_arg {
        let depth = req_f64(args, 1, "depth")?;
        if depth <= 0.0 {
            return Err("`pocket` dimensions must be > 0".into());
        }
        let ext = ctx.arena.intern(IrOp::Extrude {
            profile: *profile,
            height: depth + EPS,
            twist_rad: 0.0,
            scale_top: [1.0, 1.0],
        });
        // Stesso intervallo Z del ramo rettangolare: da -depth a +EPS.
        let node = ctx
            .arena
            .transform(ext, Mat4::translation(0.0, 0.0, -depth));
        return Ok(Value::Solid(SolidVal::void(node)));
    }

    let (sx, sy) = if let Some(v) = size_arg.as_vec2() {
        (v[0], v[1])
    } else if let Some(v) = size_arg.as_vec3() {
        (v[0], v[1])
    } else if let Some(s) = size_arg.as_f64() {
        (s, s)
    } else {
        return Err("`pocket` `size` must be `Vec2`, `Length` or `Shape2`".into());
    };
    let depth = req_f64(args, 1, "depth")?;
    if sx <= 0.0 || sy <= 0.0 || depth <= 0.0 {
        return Err("`pocket` dimensions must be > 0".into());
    }
    let b = ctx.arena.box3(sx, sy, depth + EPS, true);
    let node = ctx
        .arena
        .transform(b, Mat4::translation(0.0, 0.0, (EPS - depth) * 0.5));
    Ok(Value::Solid(SolidVal::void(node)))
}

/// `counterbore(d, depth, head_d, head_depth)`.
fn counterbore(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let d_arg = get_arg(args, 0, "d").ok_or("missing `d` in `counterbore`")?;
    let (nominal, target) = nominal_target(d_arg)?;
    let depth = req_f64(args, 1, "depth")?;
    let head_d = req_f64(args, 2, "head_d")?;
    let head_depth = req_f64(args, 3, "head_depth")?;
    let gap = resolve_fit_gap(args, ctx.process)?;
    let comp = comp_flag(args);
    let hc = if comp { ctx.process.hole_comp } else { 0.0 };
    let dm = modeled_diameter(ctx, nominal, target, gap, comp);
    let head_m = head_d + 2.0 * (gap + hc);
    let node = cbore_node(ctx, dm, head_m, head_depth, depth)?;
    Ok(Value::Solid(SolidVal::void(node)))
}

/// `countersink(d, depth, head_d, angle = 90deg)`.
fn countersink(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let d_arg = get_arg(args, 0, "d").ok_or("missing `d` in `countersink`")?;
    let (nominal, target) = nominal_target(d_arg)?;
    let depth = req_f64(args, 1, "depth")?;
    let head_d = req_f64(args, 2, "head_d")?;
    let angle = opt_f64(args, 3, "angle", PI * 0.5);
    let gap = resolve_fit_gap(args, ctx.process)?;
    let comp = comp_flag(args);
    let hc = if comp { ctx.process.hole_comp } else { 0.0 };
    let dm = modeled_diameter(ctx, nominal, target, gap, comp);
    let head_m = head_d + 2.0 * (gap + hc);
    let node = csink_node(ctx, dm, head_m, angle, depth)?;
    Ok(Value::Solid(SolidVal::void(node)))
}

/// `rib(length, height, thickness, taper = 0)`: nervatura lungo X, base a `z = 0`,
/// centrata in XY. `taper` accorcia ciascuna estremità in cima (profilo trapezoidale).
fn rib(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let length = req_f64(args, 0, "length")?;
    let height = req_f64(args, 1, "height")?;
    let thickness = req_f64(args, 2, "thickness")?;
    let taper = opt_f64(args, 3, "taper", 0.0);
    if length <= 0.0 || height <= 0.0 || thickness <= 0.0 {
        return Err("`rib` dimensions must be > 0".into());
    }
    if taper < 0.0 || 2.0 * taper >= length {
        return Err("`rib` `taper` must be >= 0 and < length / 2".into());
    }
    let node = if taper > 0.0 {
        let slab = 0.01;
        let bottom = ctx.arena.box3(length, thickness, slab, true);
        let bottom = ctx
            .arena
            .transform(bottom, Mat4::translation(0.0, 0.0, slab * 0.5));
        let top = ctx.arena.box3(length - 2.0 * taper, thickness, slab, true);
        let top = ctx
            .arena
            .transform(top, Mat4::translation(0.0, 0.0, height - slab * 0.5));
        ctx.arena.intern(IrOp::Hull(vec![bottom, top]))
    } else {
        let b = ctx.arena.box3(length, thickness, height, true);
        ctx.arena
            .transform(b, Mat4::translation(0.0, 0.0, height * 0.5))
    };
    Ok(Value::Solid(SolidVal::body(node)))
}

/// `hollow(s, wall, open = "none" | "top" | "bottom")`: svuotamento parametrico.
/// Il vuoto interno è la copia di `s` riscalata nel suo bbox (esatta per solidi prismatici).
fn hollow(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    if crate::stdlib::get_arg(args, usize::MAX, "method").and_then(crate::value::Value::as_str)
        == Some("offset")
    {
        return crate::stdlib::hollow_offset(args, ctx);
    }
    let s = req_solid(args, 0, "s")?;
    let wall = req_f64(args, 1, "wall")?;
    let open = get_arg(args, 2, "open")
        .and_then(Value::as_str)
        .unwrap_or("none")
        .to_string();
    let bb = eval_bbox(ctx, s.node)?;
    let min_dim = bb.size[0].min(bb.size[1]).min(bb.size[2]);
    if wall <= 0.0 || 2.0 * wall >= min_dim {
        return Err("`hollow` `wall` must be > 0 and < half of the smallest dimension".into());
    }
    let sx = (bb.size[0] - 2.0 * wall) / bb.size[0];
    let sy = (bb.size[1] - 2.0 * wall) / bb.size[1];
    let [cx, cy, cz] = bb.center;
    let h = bb.size[2];
    let to_center = Mat4::translation(-cx, -cy, 0.0);
    let (a, b) = match open.as_str() {
        "none" => {
            let sz = (h - 2.0 * wall) / h;
            (sz, cz - sz * cz)
        }
        "top" => {
            // z' = a z + b: zmin -> zmin + wall, zmax -> zmax + 1
            let a = (h - wall + 1.0) / h;
            (a, bb.min[2] + wall - a * bb.min[2])
        }
        "bottom" => {
            // zmax -> zmax - wall, zmin -> zmin - 1
            let a = (h - wall + 1.0) / h;
            (a, bb.max[2] - wall - a * bb.max[2])
        }
        other => {
            return Err(format!(
                "`hollow` `open` must be none/top/bottom, got `{other}`"
            ));
        }
    };
    let mat = Mat4::translation(cx, cy, b)
        .mul(&Mat4::scale(sx, sy, a))
        .mul(&to_center);
    let inner = ctx.arena.transform(s.node, mat);
    let out = ctx.arena.difference(s.node, vec![inner]);
    Ok(Value::Solid(SolidVal {
        node: out,
        role: s.role,
        anchors: s.anchors.clone(),
        print: None,
    }))
}

// ---------------------------------------------------------------------------
// std::fasteners
// ---------------------------------------------------------------------------

const KEYS: [&str; 11] = [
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
];

/// Ordine: d, clear_close, clear_normal, clear_loose, head_d, head_h, nut_af, nut_h,
/// tap_d, insert_d, insert_depth (mm, viti a testa cilindrica ISO 4762).
fn table(size: &str) -> Option<[f64; 11]> {
    Some(match size {
        "M2" => [2.0, 2.2, 2.4, 2.6, 3.8, 2.0, 4.0, 1.6, 1.6, 3.2, 3.0],
        "M2.5" => [2.5, 2.7, 2.9, 3.1, 4.5, 2.5, 5.0, 2.0, 2.05, 3.6, 4.0],
        "M3" => [3.0, 3.2, 3.4, 3.6, 5.5, 3.0, 5.5, 2.4, 2.5, 4.0, 5.0],
        "M4" => [4.0, 4.3, 4.5, 4.8, 7.0, 4.0, 7.0, 3.2, 3.3, 5.6, 6.0],
        "M5" => [5.0, 5.3, 5.5, 5.8, 8.5, 5.0, 8.0, 4.0, 4.2, 6.4, 7.0],
        "M6" => [6.0, 6.4, 6.6, 7.0, 10.0, 6.0, 10.0, 5.0, 5.0, 8.0, 9.0],
        "M8" => [8.0, 8.4, 9.0, 10.0, 13.0, 8.0, 13.0, 6.5, 6.8, 10.0, 12.0],
        _ => return None,
    })
}

fn spec_from(v: &Value) -> Result<[f64; 11], String> {
    match v {
        Value::Str(s) => table(s).ok_or_else(|| format!("unknown fastener size `{s}`")),
        Value::Record(m) => {
            let mut out = [0.0; 11];
            for (slot, k) in out.iter_mut().zip(KEYS.iter()) {
                *slot = m
                    .get(*k)
                    .and_then(Value::as_f64)
                    .ok_or_else(|| format!("fastener record is missing `{k}`"))?;
            }
            Ok(out)
        }
        _ => Err("expected a fastener size `Str` or a `fastener` record".into()),
    }
}

/// `screw_hole(size, depth, clearance = "normal", head = "none" | "counterbore" | "countersink")`.
fn screw_hole(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let sz = get_arg(args, 0, "size").ok_or("missing `size` in `screw_hole`")?;
    let sp = spec_from(sz)?;
    let depth = req_f64(args, 1, "depth")?;
    if depth <= 0.0 {
        return Err("`screw_hole` `depth` must be > 0".into());
    }
    let clearance = get_arg(args, usize::MAX, "clearance")
        .and_then(Value::as_str)
        .unwrap_or("normal");
    let nominal = match clearance {
        "close" => sp[1],
        "normal" => sp[2],
        "loose" => sp[3],
        other => {
            return Err(format!(
                "`clearance` must be close/normal/loose, got `{other}`"
            ));
        }
    };
    let head = get_arg(args, usize::MAX, "head")
        .and_then(Value::as_str)
        .unwrap_or("none")
        .to_string();
    let gap = resolve_fit_gap(args, ctx.process)?;
    let comp = comp_flag(args);
    let hc = if comp { ctx.process.hole_comp } else { 0.0 };
    let dm = modeled_diameter(ctx, nominal, nominal, gap, comp);
    let head_m = sp[4] + 0.4 + 2.0 * (gap + hc);
    let node = match head.as_str() {
        "none" => void_cyl(ctx, dm, -depth, depth + EPS),
        "counterbore" => cbore_node(ctx, dm, head_m, sp[5] + 0.3, depth)?,
        "countersink" => csink_node(ctx, dm, head_m, PI * 0.5, depth)?,
        other => {
            return Err(format!(
                "`head` must be none/counterbore/countersink, got `{other}`"
            ));
        }
    };
    Ok(Value::Solid(SolidVal::void(node)))
}

/// `nut_trap(size, depth = nut_h + 0.4)`: sede esagonale per dado, vertici su ±X.
fn nut_trap(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let sz = get_arg(args, 0, "size").ok_or("missing `size` in `nut_trap`")?;
    let sp = spec_from(sz)?;
    let depth = opt_f64(args, 1, "depth", sp[7] + 0.4);
    if depth <= 0.0 {
        return Err("`nut_trap` `depth` must be > 0".into());
    }
    let gap = resolve_fit_gap(args, ctx.process)?;
    let af = modeled_diameter(ctx, sp[6], sp[6], gap, comp_flag(args));
    let r = af / 3.0_f64.sqrt();
    let c = ctx.arena.cylinder(r, r, depth + EPS, 6, false);
    let node = ctx.arena.transform(c, Mat4::translation(0.0, 0.0, -depth));
    Ok(Value::Solid(SolidVal::void(node)))
}

/// `heat_insert_hole(size, depth = insert_depth + 1)`.
fn heat_insert_hole(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let sz = get_arg(args, 0, "size").ok_or("missing `size` in `heat_insert_hole`")?;
    let sp = spec_from(sz)?;
    let depth = opt_f64(args, 1, "depth", sp[10] + 1.0);
    if depth <= 0.0 {
        return Err("`heat_insert_hole` `depth` must be > 0".into());
    }
    let gap = resolve_fit_gap(args, ctx.process)?;
    let dm = modeled_diameter(ctx, sp[9], sp[9], gap, comp_flag(args));
    let node = void_cyl(ctx, dm, -depth, depth + EPS);
    Ok(Value::Solid(SolidVal::void(node)))
}

/// `hole_at(target, size?, at:, d?:, depth?:, head?:, insert?:, clearance?:, fit?:, comp?:)`.
/// Implementa `.hole(...)` di `sloth 2.0;` (RFC O4, D-46).
fn hole_at(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let target = req_solid(args, 0, "target")?;
    let raw_pts: &[Value] = match get_arg(args, usize::MAX, "at") {
        // O8: senza `at:` un solo foro al centro della faccia superiore.
        None => &[],
        Some(Value::List(l)) => l,
        Some(_) => return Err("`hole` `at:` must be a list of `[x, y]` points".into()),
    };
    let default_center = get_arg(args, usize::MAX, "at").is_none();
    let mut points = Vec::with_capacity(raw_pts.len());
    for pt in raw_pts {
        match pt {
            Value::Vec2(v, _) => points.push(*v),
            Value::List(pair) if pair.len() == 2 => {
                let x = pair[0]
                    .as_f64()
                    .ok_or("`hole` `at:` point x must be a Length")?;
                let y = pair[1]
                    .as_f64()
                    .ok_or("`hole` `at:` point y must be a Length")?;
                points.push([x, y]);
            }
            _ => {
                return Err(
                    "`hole` `at:` must be a list of `[x, y]` points (e.g. `[[0, 0]]` or `rows { -12 0; 8 0 }`)"
                        .into(),
                );
            }
        }
    }

    let size_arg = get_arg(args, 1, "size")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty());
    let d_arg = get_arg(args, usize::MAX, "d");
    if size_arg.is_some() && d_arg.is_some() {
        return Err("`hole` takes either `d:` or a screw size (e.g. `\"M3\"`), not both".into());
    }
    if size_arg.is_none() && d_arg.is_none() {
        return Err("missing `d:` or screw size in `hole`".into());
    }

    let depth_opt = get_arg(args, usize::MAX, "depth").and_then(Value::as_f64);
    if let Some(dp) = depth_opt
        && dp <= 0.0
    {
        return Err("`hole` `depth` must be > 0".into());
    }
    let insert = get_arg(args, usize::MAX, "insert")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let head = get_arg(args, usize::MAX, "head")
        .and_then(Value::as_str)
        .unwrap_or("none");

    let bb = eval_bbox(ctx, target.node)?;
    let z_top = bb.max[2];
    let z_bot = bb.min[2];
    let height = (z_top - z_bot).max(0.0);
    let through_depth = height + 1.0;
    if default_center {
        points.push([(bb.min[0] + bb.max[0]) * 0.5, (bb.min[1] + bb.max[1]) * 0.5]);
    }
    // O4: un foro profondo quanto il pezzo (o di più) sconfina da solo, niente facce coincidenti.
    let depth_opt = depth_opt.map(|d| if d >= height { d.max(through_depth) } else { d });

    let gap = resolve_fit_gap(args, ctx.process)?;
    let comp = comp_flag(args);
    let local_hole = if let Some(sz) = size_arg {
        let sp = table(sz).ok_or_else(|| format!("unknown fastener size `{sz}`"))?;
        if insert {
            let depth = depth_opt.unwrap_or(sp[10] + 1.0);
            let dm = modeled_diameter(ctx, sp[9], sp[9], gap, comp);
            void_cyl(ctx, dm, -depth, depth + 1.0)
        } else {
            let clearance = get_arg(args, usize::MAX, "clearance")
                .and_then(Value::as_str)
                .unwrap_or("normal");
            let nominal = match clearance {
                "close" => sp[1],
                "normal" => sp[2],
                "loose" => sp[3],
                other => {
                    return Err(format!(
                        "`clearance` must be close/normal/loose, got `{other}`"
                    ));
                }
            };
            let dm = modeled_diameter(ctx, nominal, nominal, gap, comp);
            let hc = if comp { ctx.process.hole_comp } else { 0.0 };
            let head_m = sp[4] + 0.4 + 2.0 * (gap + hc);
            let depth = depth_opt.unwrap_or(through_depth);
            match head {
                "none" => void_cyl(ctx, dm, -depth, depth + 1.0),
                "counterbore" => cbore_node(ctx, dm, head_m, sp[5] + 0.3, depth)?,
                "countersink" => csink_node(ctx, dm, head_m, PI * 0.5, depth)?,
                other => {
                    return Err(format!(
                        "`head` must be none/counterbore/countersink, got `{other}`"
                    ));
                }
            }
        }
    } else {
        let dv = d_arg.expect("checked above");
        if insert && depth_opt.is_none() {
            return Err("missing `depth` for `hole(..., insert: true)` without screw size".into());
        }
        let (nominal, target_d) = nominal_target(dv)?;
        if target_d <= 0.0 {
            return Err("`hole` `d` must be > 0".into());
        }
        let dm = modeled_diameter(ctx, nominal, target_d, gap, comp);
        let depth = depth_opt.unwrap_or(through_depth);
        void_cyl(ctx, dm, -depth, depth + 1.0)
    };

    if points.is_empty() {
        return Ok(Value::Solid(target.clone()));
    }
    let cutters: Vec<NodeId> = points
        .into_iter()
        .map(|[x, y]| {
            ctx.arena
                .transform(local_hole, Mat4::translation(x, y, z_top))
        })
        .collect();
    let out_node = ctx.arena.difference(target.node, cutters);
    Ok(Value::Solid(SolidVal {
        node: out_node,
        role: sloth_typeck::SolidRole::Body,
        anchors: target.anchors.clone(),
        print: None,
    }))
}

// ---------------------------------------------------------------------------
// std::enclosure
// ---------------------------------------------------------------------------

/// `box_with_lid(inner, wall = 2.4mm, lid_t = wall, lip_h = 3mm, screw = "M3", insert = false)`
///
/// Restituisce un record `{ base, lid, lid_closed }`:
/// - `base`: vasca con fondo a `z = 0`, quattro torrette agli angoli forate (filetto o inserto);
/// - `lid`: coperchio in posa di stampa (faccia esterna sul piano, labbro verso l'alto);
/// - `lid_closed`: coperchio capovolto in posizione di chiusura sopra `base`.
///
/// Il labbro d'incastro entra nella vasca con gioco `fit_gap("slide")`.
fn box_with_lid(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let inner = get_arg(args, 0, "inner")
        .and_then(Value::as_vec3)
        .ok_or("missing `inner: Vec3<Length>` in `box_with_lid`")?;
    let wall = opt_f64(args, 1, "wall", 2.4);
    let lid_t = opt_f64(args, usize::MAX, "lid_t", wall);
    let lip_h = opt_f64(args, usize::MAX, "lip_h", 3.0);
    let spec = match get_arg(args, usize::MAX, "screw") {
        Some(v) => spec_from(v)?,
        None => table("M3").ok_or("internal: M3 missing")?,
    };
    let use_insert = get_arg(args, usize::MAX, "insert")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let [ix, iy, iz] = inner;
    if ix <= 0.0 || iy <= 0.0 || iz <= 0.0 || wall <= 0.0 || lid_t <= 0.0 || lip_h <= 0.0 {
        return Err("`box_with_lid` dimensions must be > 0".into());
    }
    let clear = ctx.process.fit_gap("slide")?.max(0.1);
    let lip_w = (wall * 0.5).max(1.0);
    let hole_nom = if use_insert { spec[9] } else { spec[8] };
    let boss_d = hole_nom + 3.2;
    let boss_h = iz - lip_h - 0.5;
    if boss_h < 3.0 {
        return Err("`box_with_lid`: inner Z too small (need inner Z > lip_h + 3.5mm)".into());
    }
    if ix <= 2.0 * boss_d || iy <= 2.0 * boss_d {
        return Err("`box_with_lid`: inner X/Y too small for the four screw bosses".into());
    }
    if ix - 2.0 * clear - 2.0 * lip_w <= 0.0 || iy - 2.0 * clear - 2.0 * lip_w <= 0.0 {
        return Err("`box_with_lid`: inner X/Y too small for the lid lip".into());
    }

    let ox = ix + 2.0 * wall;
    let oy = iy + 2.0 * wall;
    let bx = ix * 0.5 - boss_d * 0.5 + 0.3;
    let by = iy * 0.5 - boss_d * 0.5 + 0.3;
    let corners = [(-bx, -by), (bx, -by), (-bx, by), (bx, by)];

    // --- Base ---
    let outer = ctx.arena.box3(ox, oy, iz + wall, true);
    let outer = ctx
        .arena
        .transform(outer, Mat4::translation(0.0, 0.0, (iz + wall) * 0.5));
    let cavity = ctx.arena.box3(ix, iy, iz + 1.0, true);
    let cavity = ctx
        .arena
        .transform(cavity, Mat4::translation(0.0, 0.0, wall + (iz + 1.0) * 0.5));
    let shell = ctx.arena.difference(outer, vec![cavity]);

    let boss_segs = auto_segments(boss_d * 0.5, ctx.process.sag);
    let boss_proto = ctx
        .arena
        .cylinder(boss_d * 0.5, boss_d * 0.5, boss_h + 0.5, boss_segs, false);
    let mut parts = vec![shell];
    for (cx, cy) in corners {
        parts.push(
            ctx.arena
                .transform(boss_proto, Mat4::translation(cx, cy, wall - 0.5)),
        );
    }
    let body = ctx.arena.union(parts);

    let boss_hole_d = modeled_diameter(ctx, hole_nom, hole_nom, 0.0, true);
    let natural = if use_insert {
        spec[10] + 1.0
    } else {
        boss_h - 1.0
    };
    let hole_depth = natural.min(boss_h - 1.0).max(1.0);
    let boss_hole = void_cyl(
        ctx,
        boss_hole_d,
        wall + boss_h - hole_depth,
        hole_depth + EPS,
    );
    let holes: Vec<NodeId> = corners
        .iter()
        .map(|&(cx, cy)| {
            ctx.arena
                .transform(boss_hole, Mat4::translation(cx, cy, 0.0))
        })
        .collect();
    let base = ctx.arena.difference(body, holes);

    // --- Coperchio (posa di stampa: faccia esterna a z = 0, labbro verso +Z) ---
    let plate = ctx.arena.box3(ox, oy, lid_t, true);
    let plate = ctx
        .arena
        .transform(plate, Mat4::translation(0.0, 0.0, lid_t * 0.5));
    let ring_outer = ctx
        .arena
        .box3(ix - 2.0 * clear, iy - 2.0 * clear, lip_h + 0.5, true);
    let ring_outer = ctx.arena.transform(
        ring_outer,
        Mat4::translation(0.0, 0.0, lid_t - 0.5 + (lip_h + 0.5) * 0.5),
    );
    let ring_inner = ctx.arena.box3(
        ix - 2.0 * clear - 2.0 * lip_w,
        iy - 2.0 * clear - 2.0 * lip_w,
        lip_h + 2.0,
        true,
    );
    let ring_inner = ctx.arena.transform(
        ring_inner,
        Mat4::translation(0.0, 0.0, lid_t - 1.0 + (lip_h + 2.0) * 0.5),
    );
    let ring = ctx.arena.difference(ring_outer, vec![ring_inner]);
    let lid_body = ctx.arena.union(vec![plate, ring]);

    let clear_d = modeled_diameter(ctx, spec[2], spec[2], 0.0, true);
    let lid_total = lid_t + lip_h;
    let shaft = void_cyl(ctx, clear_d, -0.5, lid_total + 1.0);
    let head_fits = lid_t >= spec[5] + 1.0;
    let screw_void = if head_fits {
        let head_d = spec[4] + 0.4 + 2.0 * ctx.process.hole_comp;
        let head = void_cyl(ctx, head_d, -0.5, 0.5 + spec[5] + 0.3);
        ctx.arena.union(vec![shaft, head])
    } else {
        shaft
    };
    let lid_holes: Vec<NodeId> = corners
        .iter()
        .map(|&(cx, cy)| {
            ctx.arena
                .transform(screw_void, Mat4::translation(cx, cy, 0.0))
        })
        .collect();
    let lid = ctx.arena.difference(lid_body, lid_holes);

    // --- Coperchio chiuso: rotazione di 180° attorno a X (esatta) + traslazione ---
    let tz = iz + wall + lid_t;
    let flip = Mat4([
        1.0, 0.0, 0.0, 0.0, //
        0.0, -1.0, 0.0, 0.0, //
        0.0, 0.0, -1.0, tz, //
        0.0, 0.0, 0.0, 1.0,
    ]);
    let lid_closed = ctx.arena.transform(lid, flip);

    let mut rec = BTreeMap::new();
    rec.insert("base".to_string(), Value::Solid(SolidVal::body(base)));
    rec.insert("lid".to_string(), Value::Solid(SolidVal::body(lid)));
    rec.insert(
        "lid_closed".to_string(),
        Value::Solid(SolidVal::body(lid_closed)),
    );
    Ok(Value::Record(rec))
}
