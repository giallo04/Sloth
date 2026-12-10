// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Builtin solidi di M-25 (sotto-commit C2, gruppi D ed E): `trim`, `project`, `slice(Solid)`,
//! `rounded_box`, `chamfer_box`, `center_of_mass`, `component_count`, `contains`,
//! `overlap_volume`, `no_overlap`, `min_distance`.
//!
//! `call_builtin` instrada qui prima di `shape2_fns` e `core_fns`.

use crate::stdlib::{
    EvalArg, EvalContext, align_offset, auto_segments, eval_bbox, get_arg, req_f64, req_solid,
};
use crate::value::{FrameVal, SolidVal, Value, dot3, normalize3};
use sloth_geom2::Region;
use sloth_ir::{IrOp, Mat4, NodeId};
use sloth_kernel::{Mesh, bounds, measure, region::realize_region};
use sloth_units::Dim;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Volume (mm³) sotto il quale due solidi sono considerati non compenetranti.
const OVERLAP_EPS: f64 = 1e-4;

type Pt2 = [f64; 2];

pub(crate) fn call_solid_ext(
    name: &str,
    args: &[EvalArg],
    ctx: &mut EvalContext<'_>,
) -> Option<Result<Value, String>> {
    let r = match name {
        "trim" => eval_trim(args, ctx),
        "project" => eval_project(args, ctx),
        // `slice(Solid, ..)`: se il primo argomento non è un Solid cade su `core_fns::slice(List)`.
        "slice" => return eval_slice_solid(args, ctx),
        "section" => eval_section(args, ctx),
        "rounded_box" => eval_rounded_box(args, ctx),
        "chamfer_box" => eval_chamfer_box(args, ctx),
        "center_of_mass" => eval_center_of_mass(args, ctx),
        "component_count" => eval_component_count(args, ctx),
        "contains" => eval_contains(args, ctx),
        "overlap_volume" => eval_overlap_volume(args, ctx),
        "no_overlap" => eval_no_overlap(args, ctx),
        "min_distance" => eval_min_distance(args, ctx),
        "closest_point" => eval_closest_point(args, ctx),
        "distance_between" => eval_distance_between(args, ctx),
        "intersects" => eval_intersects(args, ctx),
        "ray_cast" => eval_ray_cast(args, ctx),
        "section_area" => eval_section_area(args, ctx),
        "min_wall" => eval_min_wall(args, ctx),
        "project_path" => eval_project_path(args, ctx),
        "inertia_tensor" => eval_inertia_tensor(args, ctx),
        "balance_check" => eval_balance_check(args, ctx),
        "scatter_surface" => eval_scatter_surface(args, ctx),
        "surface_pattern" => eval_surface_pattern(args, ctx),
        "hex_pattern" => eval_hex_pattern(args, ctx),
        "spherical_pattern" => eval_spherical_pattern(args, ctx),
        "separate_components" => eval_separate_components(args, ctx),
        "fill_hole" | "cap" => eval_fill_hole(args, ctx),
        "repair_mesh" => eval_repair_mesh(args, ctx),
        "bridge" => eval_bridge(args, ctx),
        "wrap" => eval_wrap(args, ctx),
        "minkowski" => eval_minkowski(args, ctx),
        "mate_coaxial" => eval_mate_coaxial(args, ctx),
        "mate_coplanar" => eval_mate_coplanar(args, ctx),
        "check_interferences" => eval_check_interferences(args, ctx),
        _ => return None,
    };
    Some(r)
}

// ---------------------------------------------------------------- helper

fn mesh_of(ctx: &mut EvalContext<'_>, node: NodeId) -> Result<Arc<Mesh>, String> {
    ctx.kernel
        .evaluate(ctx.arena, node)
        .map_err(|e| e.to_string())
}

fn size3(v: &Value, name: &str) -> Result<[f64; 3], String> {
    if let Some(v3) = v.as_vec3() {
        Ok(v3)
    } else if let Some(s) = v.as_f64() {
        Ok([s, s, s])
    } else {
        Err(format!("`{name}` expects `Vec3` or `Length`"))
    }
}

fn to_local(f: &FrameVal, x: f64, y: f64, z: f64) -> [f64; 3] {
    let d = [x - f.origin[0], y - f.origin[1], z - f.origin[2]];
    [dot3(d, f.x), dot3(d, f.y), dot3(d, f.z)]
}

fn local_vertices(mesh: &Mesh, f: &FrameVal) -> Vec<[f64; 3]> {
    mesh.vertices
        .iter()
        .map(|v| to_local(f, v.x, v.y, v.z))
        .collect()
}

/// Unisce le regioni con un albero bilanciato di `Union2`, poi interna la regione risultante.
fn intern_union2(ctx: &mut EvalContext<'_>, regions: Vec<Region>) -> Result<Value, String> {
    let mut level: Vec<NodeId> = regions.into_iter().map(|r| ctx.arena.shape2(r)).collect();
    if level.is_empty() {
        return Ok(Value::Shape2(ctx.arena.shape2(Region::empty())));
    }
    if level.len() == 1 {
        return Ok(Value::Shape2(level[0]));
    }
    while level.len() > 1 {
        let mut next = Vec::with_capacity(level.len().div_ceil(2));
        for ch in level.chunks(2) {
            if ch.len() == 2 {
                next.push(ctx.arena.union2(vec![ch[0], ch[1]]));
            } else {
                next.push(ch[0]);
            }
        }
        level = next;
    }
    let region = realize_region(ctx.arena, level[0]).map_err(|e| e.to_string())?;
    Ok(Value::Shape2(ctx.arena.shape2(region)))
}

// ---------------------------------------------------------------- trim

/// `trim(s, plane: Frame, keep: "above"|"below" = "above")` oppure
/// `trim(s, normal: Vec3, offset: Length = 0)`.
///
/// Con `normal` il piano passa per `normal * offset` e viene **rimosso** il semispazio verso cui
/// punta la normale (coerente con `examples/aereo.sloth`: `normal: [0,-1,0]` tiene il dorso +Y).
fn eval_trim(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let s = req_solid(args, 0, "s")?;
    let keep = get_arg(args, 2, "keep")
        .and_then(Value::as_str)
        .unwrap_or("above");
    let keep_above = match keep {
        "above" => true,
        "below" => false,
        other => {
            return Err(format!(
                "E5310: `trim` `keep` must be \"above\" or \"below\", got `{other}`"
            ));
        }
    };
    let plane_arg = get_arg(args, 1, "plane");
    let (frame, keep_above) = if let Some(Value::Frame(f)) = plane_arg {
        (*f, keep_above)
    } else {
        let n = get_arg(args, usize::MAX, "normal")
            .or(plane_arg)
            .and_then(Value::as_vec3)
            .ok_or("E5310: `trim` requires `plane: Frame` or `normal: Vec3`")?;
        let z = normalize3(n).ok_or("E5310: `trim` `normal` cannot be zero")?;
        let off = get_arg(args, usize::MAX, "offset")
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        let origin = [z[0] * off, z[1] * off, z[2] * off];
        let helper = if z[0].abs() <= z[1].abs() && z[0].abs() <= z[2].abs() {
            [1.0, 0.0, 0.0]
        } else if z[1].abs() <= z[2].abs() {
            [0.0, 1.0, 0.0]
        } else {
            [0.0, 0.0, 1.0]
        };
        let f = FrameVal::from_origin_xz(origin, helper, z).map_err(|e| format!("E5310: {e}"))?;
        // z del frame = normale = lato da rimuovere → si tiene "below".
        (
            f,
            get_arg(args, 2, "keep").and_then(Value::as_str) == Some("above"),
        )
    };

    let (mn, mx) = match bounds::analytic_bounds(ctx.arena, s.node).map_err(|e| e.to_string())? {
        Some(b) => ([b.min.x, b.min.y, b.min.z], [b.max.x, b.max.y, b.max.z]),
        None => {
            let b = eval_bbox(ctx, s.node)?;
            (b.min, b.max)
        }
    };
    let ext = |lo: f64, hi: f64| lo.abs().max(hi.abs());
    let (ex, ey, ez) = (ext(mn[0], mx[0]), ext(mn[1], mx[1]), ext(mn[2], mx[2]));
    let r = (ex * ex + ey * ey + ez * ez).sqrt();
    let o = frame.origin;
    let on = (o[0] * o[0] + o[1] * o[1] + o[2] * o[2]).sqrt();
    let side = 2.0 * (r + on) + 1.0;

    let dz = if keep_above { -side * 0.5 } else { side * 0.5 };
    let cutter_frame = frame.shift([0.0, 0.0, dz]);
    let cube = ctx.arena.box3(side, side, side, true);
    let cutter = ctx.arena.transform(cube, cutter_frame.to_world_mat4());
    let node = ctx.arena.difference(s.node, vec![cutter]);
    Ok(Value::Solid(SolidVal {
        node,
        role: s.role,
        anchors: s.anchors.clone(),
        print: s.print.clone(),
    }))
}

// ---------------------------------------------------------------- project

/// Ombra ortografica lungo l'asse Z del piano: unione delle proiezioni dei triangoli rivolti
/// verso +Z (in un solido chiuso coprono l'intera silhouette).
fn eval_project(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let s = req_solid(args, 0, "s")?;
    let frame = match get_arg(args, 1, "plane") {
        None => FrameVal::WORLD,
        Some(Value::Frame(f)) => *f,
        Some(_) => return Err("E4010: `project` `plane` must be a `Frame`".into()),
    };
    let mesh = mesh_of(ctx, s.node)?;
    let loc = local_vertices(&mesh, &frame);
    let mut regions = Vec::new();
    for &[i, j, k] in &mesh.triangles {
        let (a, b, c) = (loc[i as usize], loc[j as usize], loc[k as usize]);
        let area2 = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if area2 <= 1e-9 {
            continue;
        }
        if let Ok(r) = Region::polygon(&[[a[0], a[1]], [b[0], b[1]], [c[0], c[1]]], &[]) {
            regions.push(r);
        }
    }
    intern_union2(ctx, regions)
}

// ---------------------------------------------------------------- slice(Solid)

fn eval_slice_solid(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Option<Result<Value, String>> {
    match get_arg(args, 0, "s") {
        Some(Value::Solid(s)) => Some(slice_solid(s, args, ctx)),
        _ => None,
    }
}

fn crossing(p: [f64; 3], q: [f64; 3]) -> Pt2 {
    // Ordine canonico degli estremi: lo stesso spigolo dà sempre lo stesso punto.
    let (p, q) = if (p[0], p[1], p[2]) <= (q[0], q[1], q[2]) {
        (p, q)
    } else {
        (q, p)
    };
    let t = p[2] / (p[2] - q[2]);
    [p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])]
}

fn grid_key(p: Pt2) -> (i64, i64) {
    ((p[0] * 1e6).round() as i64, (p[1] * 1e6).round() as i64)
}

fn ring_area(ring: &[Pt2]) -> f64 {
    let mut acc = 0.0;
    let mut prev = ring[ring.len() - 1];
    for &cur in ring {
        acc += prev[0] * cur[1] - cur[0] * prev[1];
        prev = cur;
    }
    acc * 0.5
}

fn point_in_ring(p: Pt2, ring: &[Pt2]) -> bool {
    let mut inside = false;
    let mut prev = ring[ring.len() - 1];
    for &cur in ring {
        if (cur[1] > p[1]) != (prev[1] > p[1])
            && p[0] < (prev[0] - cur[0]) * (p[1] - cur[1]) / (prev[1] - cur[1]) + cur[0]
        {
            inside = !inside;
        }
        prev = cur;
    }
    inside
}

/// `section(s, offset, axis:)`: sezione `Shape2` del solido col piano `axis = offset` (M-45a).
/// Coordinate 2D: z -> (x, y); x -> (y, z); y -> (z, x).
fn eval_section(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let s = get_arg(args, 0, "s")
        .and_then(Value::as_solid)
        .ok_or("E4010: `section` expects a `Solid`")?;
    let offset = get_arg(args, 1, "offset")
        .and_then(Value::as_f64)
        .filter(|v| v.is_finite())
        .ok_or("E5313: `section` needs a finite `offset`")?;
    let axis = get_arg(args, usize::MAX, "axis")
        .and_then(Value::as_str)
        .unwrap_or("z");
    let (idx, x, z) = match axis {
        "x" => (0usize, [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]),
        "y" => (1, [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
        "z" => (2, [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
        other => {
            return Err(format!(
                "E4013: `axis` must be \"x\", \"y\" or \"z\", got `{other}`"
            ));
        }
    };
    let mut origin = [0.0_f64; 3];
    origin[idx] = offset;
    let frame = FrameVal::from_origin_xz(origin, x, z).map_err(str::to_string)?;
    slice_with_frame(s, frame, ctx)
}
fn slice_solid(s: &SolidVal, args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let frame = match get_arg(args, 1, "plane") {
        Some(Value::Frame(f)) => *f,
        _ => {
            let z = get_arg(args, 1, "z")
                .and_then(Value::as_f64)
                .ok_or("E4010: `slice` of a `Solid` requires `z: Length` or `plane: Frame`")?;
            FrameVal::WORLD.shift([0.0, 0.0, z])
        }
    };
    slice_with_frame(s, frame, ctx)
}

fn slice_with_frame(
    s: &SolidVal,
    frame: FrameVal,
    ctx: &mut EvalContext<'_>,
) -> Result<Value, String> {
    let mesh = mesh_of(ctx, s.node)?;
    let loc = local_vertices(&mesh, &frame);

    // Segmenti di intersezione col piano z = 0 locale (vertici con z <= 0 considerati "sotto").
    let mut adj: BTreeMap<(i64, i64), Vec<(i64, i64)>> = BTreeMap::new();
    let mut coords: BTreeMap<(i64, i64), Pt2> = BTreeMap::new();
    for &[i, j, k] in &mesh.triangles {
        let v = [loc[i as usize], loc[j as usize], loc[k as usize]];
        let up = [v[0][2] > 0.0, v[1][2] > 0.0, v[2][2] > 0.0];
        let mut cuts: Vec<Pt2> = Vec::with_capacity(2);
        for (a, b) in [(0usize, 1usize), (1, 2), (2, 0)] {
            if up[a] != up[b] {
                cuts.push(crossing(v[a], v[b]));
            }
        }
        if cuts.len() != 2 {
            continue;
        }
        let (ka, kb) = (grid_key(cuts[0]), grid_key(cuts[1]));
        if ka == kb {
            continue;
        }
        coords.entry(ka).or_insert(cuts[0]);
        coords.entry(kb).or_insert(cuts[1]);
        adj.entry(ka).or_default().push(kb);
        adj.entry(kb).or_default().push(ka);
    }

    // Ricucitura in anelli chiusi.
    let mut rings: Vec<Vec<Pt2>> = Vec::new();
    while let Some(start) = adj.iter().find(|(_, v)| !v.is_empty()).map(|(k, _)| *k) {
        let mut keys = vec![start];
        let mut cur = start;
        let mut closed = false;
        loop {
            let next = match adj.get_mut(&cur) {
                Some(v) if !v.is_empty() => v.remove(0),
                _ => break,
            };
            if let Some(v) = adj.get_mut(&next)
                && let Some(p) = v.iter().position(|k| *k == cur)
            {
                v.remove(p);
            }
            if next == start {
                closed = true;
                break;
            }
            keys.push(next);
            cur = next;
        }
        if closed && keys.len() >= 3 {
            rings.push(keys.iter().map(|k| coords[k]).collect());
        }
    }

    // Annidamento pari/dispari: profondità pari = contorno esterno, dispari = foro.
    let areas: Vec<f64> = rings.iter().map(|r| ring_area(r).abs()).collect();
    let mut depth = vec![0usize; rings.len()];
    let mut parent: Vec<Option<usize>> = vec![None; rings.len()];
    for (i, ring) in rings.iter().enumerate() {
        for (j, other) in rings.iter().enumerate() {
            if i != j && areas[j] > areas[i] && point_in_ring(ring[0], other) {
                depth[i] += 1;
                if parent[i].is_none_or(|p| areas[j] < areas[p]) {
                    parent[i] = Some(j);
                }
            }
        }
    }
    let mut regions = Vec::new();
    for (i, ring) in rings.iter().enumerate() {
        if (depth[i] & 1) == 1 || areas[i] < 1e-9 {
            continue;
        }
        let holes: Vec<Vec<Pt2>> = rings
            .iter()
            .enumerate()
            .filter(|(j, _)| (depth[*j] & 1) == 1 && parent[*j] == Some(i))
            .map(|(_, r)| r.clone())
            .collect();
        let region = Region::polygon(ring, &holes).map_err(|e| format!("{}: {e}", e.code()))?;
        region
            .validate()
            .map_err(|e| format!("{}: {e}", e.code()))?;
        regions.push(region);
    }
    intern_union2(ctx, regions)
}

// ---------------------------------------------------------------- rounded_box / chamfer_box

fn eval_rounded_box(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let size = size3(
        get_arg(args, 0, "size").ok_or("missing `size` in `rounded_box`")?,
        "rounded_box",
    )?;
    let r = req_f64(args, 1, "r")?;
    if size.iter().any(|&d| d <= 0.0) {
        return Err("E5310: `rounded_box` dimensions must be > 0".into());
    }
    if r < 0.0 {
        return Err("E5310: `rounded_box` requires r >= 0".into());
    }
    let min_dim = size.iter().copied().fold(f64::INFINITY, f64::min);
    if 2.0 * r > min_dim + 1e-9 {
        return Err("E5310: `rounded_box` requires `2 * r <= min(size)`".into());
    }
    let align = get_arg(args, 2, "align")
        .and_then(Value::as_str)
        .unwrap_or("bottom");
    let mut node = if r <= 1e-12 {
        ctx.arena.box3(size[0], size[1], size[2], true)
    } else {
        let segs = get_arg(args, usize::MAX, "segments")
            .and_then(Value::as_i64)
            .map(|s| s.max(6) as u32)
            .unwrap_or_else(|| auto_segments(r, ctx.process.sag));
        let sph = ctx.arena.sphere(r, segs);
        let axis = |d: f64| -> Vec<f64> {
            let h = d * 0.5 - r;
            if h > 1e-9 { vec![-h, h] } else { vec![0.0] }
        };
        let (xs, ys, zs) = (axis(size[0]), axis(size[1]), axis(size[2]));
        let mut parts = Vec::with_capacity(8);
        for &x in &xs {
            for &y in &ys {
                for &z in &zs {
                    parts.push(ctx.arena.transform(sph, Mat4::translation(x, y, z)));
                }
            }
        }
        if parts.len() == 1 {
            parts[0]
        } else {
            ctx.arena.intern(IrOp::Hull(parts))
        }
    };
    let off = align_offset(size, align)?;
    if off != [0.0, 0.0, 0.0] {
        node = ctx
            .arena
            .transform(node, Mat4::translation(off[0], off[1], off[2]));
    }
    Ok(Value::Solid(SolidVal::body(node)))
}

/// Box con smusso a 45° (cateto `c`) su tutti i 12 spigoli: hull di 3 box che coprono i 24
/// vertici `(±x/2, ±(y/2-c), ±(z/2-c))` e permutazioni.
fn eval_chamfer_box(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let size = size3(
        get_arg(args, 0, "size").ok_or("missing `size` in `chamfer_box`")?,
        "chamfer_box",
    )?;
    let c = req_f64(args, 1, "c")?;
    if size.iter().any(|&d| d <= 0.0) {
        return Err("E5310: `chamfer_box` dimensions must be > 0".into());
    }
    if c < 0.0 {
        return Err("E5310: `chamfer_box` requires c >= 0".into());
    }
    let min_dim = size.iter().copied().fold(f64::INFINITY, f64::min);
    if 2.0 * c >= min_dim - 1e-9 && c > 0.0 {
        return Err("E5310: `chamfer_box` requires `2 * c < min(size)`".into());
    }
    let align = get_arg(args, 2, "align")
        .and_then(Value::as_str)
        .unwrap_or("bottom");
    let [x, y, z] = size;
    let mut node = if c <= 1e-12 {
        ctx.arena.box3(x, y, z, true)
    } else {
        let a = ctx.arena.box3(x, y - 2.0 * c, z - 2.0 * c, true);
        let b = ctx.arena.box3(x - 2.0 * c, y, z - 2.0 * c, true);
        let d = ctx.arena.box3(x - 2.0 * c, y - 2.0 * c, z, true);
        ctx.arena.intern(IrOp::Hull(vec![a, b, d]))
    };
    let off = align_offset(size, align)?;
    if off != [0.0, 0.0, 0.0] {
        node = ctx
            .arena
            .transform(node, Mat4::translation(off[0], off[1], off[2]));
    }
    Ok(Value::Solid(SolidVal::body(node)))
}

// ---------------------------------------------------------------- misure

fn eval_center_of_mass(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let s = req_solid(args, 0, "s")?;
    let m = mesh_of(ctx, s.node)?;
    let c = measure::center_of_mass(&m);
    Ok(Value::Vec3([c.x, c.y, c.z], sloth_units::Dim::LENGTH))
}

fn eval_component_count(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let s = req_solid(args, 0, "s")?;
    let m = mesh_of(ctx, s.node)?;
    Ok(Value::Int(measure::component_count(&m) as i64))
}

fn eval_contains(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let outer = req_solid(args, 0, "outer")?;
    let inner = get_arg(args, 1, "inner").ok_or("missing `inner` in `contains`")?;
    if let Some(p) = inner.as_vec3() {
        let m = mesh_of(ctx, outer.node)?;
        return Ok(Value::Bool(measure::contains_point(&m, p)));
    }
    let inner = inner
        .as_solid()
        .ok_or("E4010: `contains` `inner` must be `Solid` or `Vec3`")?;
    let diff = ctx.arena.difference(inner.node, vec![outer.node]);
    let m = mesh_of(ctx, diff)?;
    Ok(Value::Bool(m.volume_mm3() <= OVERLAP_EPS))
}

fn overlap_volume_of(ctx: &mut EvalContext<'_>, a: &SolidVal, b: &SolidVal) -> Result<f64, String> {
    let ba = bounds::analytic_bounds(ctx.arena, a.node).map_err(|e| e.to_string())?;
    let bb = bounds::analytic_bounds(ctx.arena, b.node).map_err(|e| e.to_string())?;
    // I bbox analitici sono limiti superiori: se disgiunti, i solidi lo sono di certo.
    let disjoint = matches!((&ba, &bb), (Some(x), Some(y)) if !x.intersects(y));
    if disjoint {
        return Ok(0.0);
    }
    let node = ctx.arena.intersection(vec![a.node, b.node]);
    let m = mesh_of(ctx, node)?;
    Ok(m.volume_mm3().max(0.0))
}

fn eval_overlap_volume(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let (a, b) = (req_solid(args, 0, "a")?, req_solid(args, 1, "b")?);
    let v = overlap_volume_of(ctx, a, b)?;
    Ok(Value::Qty {
        value: v,
        dim: Dim::VOLUME,
    })
}

fn eval_no_overlap(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let (a, b) = (req_solid(args, 0, "a")?, req_solid(args, 1, "b")?);
    let v = overlap_volume_of(ctx, a, b)?;
    Ok(Value::Bool(v <= OVERLAP_EPS))
}

fn eval_min_distance(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let (a, b) = (req_solid(args, 0, "a")?, req_solid(args, 1, "b")?);
    let d = if overlap_volume_of(ctx, a, b)? > OVERLAP_EPS {
        0.0
    } else {
        let ma = mesh_of(ctx, a.node)?;
        let mb = mesh_of(ctx, b.node)?;
        measure::min_distance(&ma, &mb)
    };
    Ok(Value::Qty {
        value: d,
        dim: Dim::LENGTH,
    })
}

// ---------------------------------------------------------------- M-50: Query spaziali, proiezione geodetica, fisica

enum TargetGeom {
    Solid(Arc<Mesh>, sloth_spatial::Bvh),
    Field(sloth_kernel::field::Sdf, [f64; 3], [f64; 3]),
}

fn eval_target_geom(
    ctx: &mut EvalContext<'_>,
    val: Option<&Value>,
    who: &str,
) -> Result<TargetGeom, String> {
    match val {
        Some(Value::Solid(s)) => {
            let m = mesh_of(ctx, s.node)?;
            let verts: Vec<[f64; 3]> = m.vertices.iter().map(|v| [v.x, v.y, v.z]).collect();
            let bvh = sloth_spatial::Bvh::new(&verts, &m.triangles)
                .map_err(|e| format!("E5332: `{who}`: {e}"))?;
            Ok(TargetGeom::Solid(m, bvh))
        }
        Some(Value::Field(fid)) => {
            let (lo, hi) = sloth_kernel::field::field_extent(ctx.arena, *fid)
                .map_err(|e| format!("E5332: {e}"))?;
            let k = &mut *ctx.kernel;
            let sdf = sloth_kernel::field::Sdf::from_ir(ctx.arena, *fid, &mut |n| {
                k.evaluate(ctx.arena, n)
            })
            .map_err(|e| format!("E5332: {e}"))?;
            Ok(TargetGeom::Field(sdf, lo, hi))
        }
        Some(_) => Err(format!("E4010: `{who}` expects a `Solid` or `Field`")),
        None => Err(format!("E5313: missing `{who}`")),
    }
}

fn sdf_grad_norm(sdf: &sloth_kernel::field::Sdf, p: [f64; 3], h: f64) -> [f64; 3] {
    let gx = sdf.eval([p[0] + h, p[1], p[2]]) - sdf.eval([p[0] - h, p[1], p[2]]);
    let gy = sdf.eval([p[0], p[1] + h, p[2]]) - sdf.eval([p[0], p[1] - h, p[2]]);
    let gz = sdf.eval([p[0], p[1], p[2] + h]) - sdf.eval([p[0], p[1], p[2] - h]);
    let l = (gx * gx + gy * gy + gz * gz).sqrt();
    if l > 1e-12 {
        [gx / l, gy / l, gz / l]
    } else {
        [0.0, 0.0, 1.0]
    }
}

fn project_point_sdf(sdf: &sloth_kernel::field::Sdf, p: [f64; 3], step_scale: f64) -> [f64; 3] {
    let h = (step_scale * 0.01).clamp(1e-4, 0.05);
    let mut cur = p;
    for _ in 0..8 {
        let d = sdf.eval(cur);
        if d.abs() <= 1e-6 {
            break;
        }
        let n = sdf_grad_norm(sdf, cur, h);
        cur = [cur[0] - d * n[0], cur[1] - d * n[1], cur[2] - d * n[2]];
    }
    cur
}

fn eval_closest_point(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let target = eval_target_geom(ctx, get_arg(args, 0, "target"), "target")?;
    let p = get_arg(args, 1, "p")
        .and_then(Value::as_vec3)
        .ok_or("E4010: `p` in `closest_point` expects `Vec3<Length>`")?;
    let (cp, dist, sdist, norm) = match target {
        TargetGeom::Solid(m, bvh) => {
            let near = bvh.nearest(p);
            let sd = bvh.signed_distance(p);
            let t = m.triangles[near.tri as usize];
            let (a, b, c) = (
                m.vertices[t[0] as usize],
                m.vertices[t[1] as usize],
                m.vertices[t[2] as usize],
            );
            let cv = b.sub(a).cross(c.sub(a));
            let n = normalize3([cv.x, cv.y, cv.z]).unwrap_or([0.0, 0.0, 1.0]);
            (near.point, near.dist2.sqrt(), sd, n)
        }
        TargetGeom::Field(sdf, lo, hi) => {
            let span = (0..3).map(|i| hi[i] - lo[i]).fold(1.0_f64, f64::max);
            let sd = sdf.eval(p);
            let cp = project_point_sdf(&sdf, p, span);
            let dx = cp[0] - p[0];
            let dy = cp[1] - p[1];
            let dz = cp[2] - p[2];
            let dist = (dx * dx + dy * dy + dz * dz).sqrt();
            let n = sdf_grad_norm(&sdf, cp, (span * 0.005).clamp(1e-4, 0.05));
            (cp, dist, sd, n)
        }
    };
    let mut rec = BTreeMap::new();
    rec.insert("point".into(), Value::Vec3(cp, Dim::LENGTH));
    rec.insert(
        "distance".into(),
        Value::Qty {
            value: dist,
            dim: Dim::LENGTH,
        },
    );
    rec.insert(
        "signed_distance".into(),
        Value::Qty {
            value: sdist,
            dim: Dim::LENGTH,
        },
    );
    rec.insert("normal".into(), Value::Vec3(norm, Dim::NUM));
    Ok(Value::Record(rec))
}

fn realize_target_mesh(
    ctx: &mut EvalContext<'_>,
    val: Option<&Value>,
    who: &str,
) -> Result<Arc<Mesh>, String> {
    match val {
        Some(Value::Solid(s)) => mesh_of(ctx, s.node),
        Some(Value::Field(fid)) => {
            let (lo, hi) = sloth_kernel::field::field_extent(ctx.arena, *fid)
                .map_err(|e| format!("E5332: {e}"))?;
            let span = (0..3).map(|i| hi[i] - lo[i]).fold(1.0_f64, f64::max);
            let cell = (span / 32.0).max(1e-3);
            let node = ctx
                .arena
                .field_to_solid(*fid, cell)
                .map_err(|e| format!("E5332: {e}"))?;
            mesh_of(ctx, node)
        }
        Some(_) => Err(format!("E4010: `{who}` expects a `Solid` or `Field`")),
        None => Err(format!("E5313: missing `{who}`")),
    }
}

fn eval_distance_between(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let ma = realize_target_mesh(ctx, get_arg(args, 0, "a"), "a")?;
    let mb = realize_target_mesh(ctx, get_arg(args, 1, "b"), "b")?;
    let aabb_a = ma.aabb();
    let aabb_b = mb.aabb();
    let boxes_overlap = aabb_a.min.x <= aabb_b.max.x
        && aabb_a.max.x >= aabb_b.min.x
        && aabb_a.min.y <= aabb_b.max.y
        && aabb_a.max.y >= aabb_b.min.y
        && aabb_a.min.z <= aabb_b.max.z
        && aabb_a.max.z >= aabb_b.min.z;
    let d = if boxes_overlap
        && (ma
            .vertices
            .iter()
            .any(|v| measure::contains_point(&mb, [v.x, v.y, v.z]))
            || mb
                .vertices
                .iter()
                .any(|v| measure::contains_point(&ma, [v.x, v.y, v.z])))
    {
        0.0
    } else {
        measure::min_distance(&ma, &mb)
    };
    Ok(Value::Qty {
        value: d,
        dim: Dim::LENGTH,
    })
}

fn eval_intersects(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let ma = realize_target_mesh(ctx, get_arg(args, 0, "a"), "a")?;
    let mb = realize_target_mesh(ctx, get_arg(args, 1, "b"), "b")?;
    let aabb_a = ma.aabb();
    let aabb_b = mb.aabb();
    let boxes_overlap = aabb_a.min.x <= aabb_b.max.x
        && aabb_a.max.x >= aabb_b.min.x
        && aabb_a.min.y <= aabb_b.max.y
        && aabb_a.max.y >= aabb_b.min.y
        && aabb_a.min.z <= aabb_b.max.z
        && aabb_a.max.z >= aabb_b.min.z;
    if !boxes_overlap {
        return Ok(Value::Bool(false));
    }
    let hit = ma
        .vertices
        .iter()
        .any(|v| measure::contains_point(&mb, [v.x, v.y, v.z]))
        || mb
            .vertices
            .iter()
            .any(|v| measure::contains_point(&ma, [v.x, v.y, v.z]))
        || measure::min_distance(&ma, &mb) <= 1e-5;
    Ok(Value::Bool(hit))
}

fn eval_ray_cast(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let target = eval_target_geom(ctx, get_arg(args, 0, "target"), "target")?;
    let origin = get_arg(args, 1, "origin")
        .and_then(Value::as_vec3)
        .ok_or("E4010: `origin` in `ray_cast` expects `Vec3<Length>`")?;
    let raw_dir = get_arg(args, 2, "dir")
        .and_then(Value::as_vec3)
        .ok_or("E4010: `dir` in `ray_cast` expects `Vec3`")?;
    let dlen = (raw_dir[0] * raw_dir[0] + raw_dir[1] * raw_dir[1] + raw_dir[2] * raw_dir[2]).sqrt();
    if !(dlen.is_finite() && dlen > 1e-12) {
        return Err("E5314: `dir` in `ray_cast` must be non-zero".into());
    }
    let dir = [raw_dir[0] / dlen, raw_dir[1] / dlen, raw_dir[2] / dlen];

    let hit_res: Option<(f64, [f64; 3], [f64; 3])> = match target {
        TargetGeom::Solid(m, bvh) => bvh.first_hit(origin, dir).map(|(t, tri)| {
            let idx = m.triangles[tri as usize];
            let (a, b, c) = (
                m.vertices[idx[0] as usize],
                m.vertices[idx[1] as usize],
                m.vertices[idx[2] as usize],
            );
            let cv = b.sub(a).cross(c.sub(a));
            let n = normalize3([cv.x, cv.y, cv.z]).unwrap_or([0.0, 0.0, 1.0]);
            let pt = [
                origin[0] + dir[0] * t,
                origin[1] + dir[1] * t,
                origin[2] + dir[2] * t,
            ];
            (t, pt, n)
        }),
        TargetGeom::Field(sdf, lo, hi) => {
            let span = (0..3).map(|i| hi[i] - lo[i]).fold(1.0_f64, f64::max);
            let max_t = span * 4.0 + 100.0;
            let mut t = 0.0;
            let mut found = None;
            let initial_sign = if sdf.eval(origin) < 0.0 { -1.0 } else { 1.0 };
            for _ in 0..256 {
                let p = [
                    origin[0] + dir[0] * t,
                    origin[1] + dir[1] * t,
                    origin[2] + dir[2] * t,
                ];
                let d = sdf.eval(p) * initial_sign;
                if d <= 1e-5 {
                    let n = sdf_grad_norm(&sdf, p, (span * 0.005).clamp(1e-4, 0.05));
                    found = Some((t, p, n));
                    break;
                }
                t += d.max(span * 0.002);
                if t > max_t {
                    break;
                }
            }
            found
        }
    };

    let mut rec = BTreeMap::new();
    match hit_res {
        Some((dist, pt, norm)) => {
            rec.insert("hit".into(), Value::Bool(true));
            rec.insert(
                "distance".into(),
                Value::Qty {
                    value: dist,
                    dim: Dim::LENGTH,
                },
            );
            rec.insert("point".into(), Value::Vec3(pt, Dim::LENGTH));
            rec.insert("normal".into(), Value::Vec3(norm, Dim::NUM));
        }
        None => {
            rec.insert("hit".into(), Value::Bool(false));
            rec.insert(
                "distance".into(),
                Value::Qty {
                    value: f64::INFINITY,
                    dim: Dim::LENGTH,
                },
            );
            rec.insert("point".into(), Value::Vec3([0.0, 0.0, 0.0], Dim::LENGTH));
            rec.insert("normal".into(), Value::Vec3([0.0, 0.0, 0.0], Dim::NUM));
        }
    }
    Ok(Value::Record(rec))
}

fn eval_section_area(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let s = req_solid(args, 0, "s")?;
    let z = req_f64(args, 1, "z")?;
    let _ = (s, z);
    let Value::Shape2(sid) = eval_section(args, ctx)? else {
        return Err("E5332: `section_area` failed to compute section".into());
    };
    let reg = realize_region(ctx.arena, sid).map_err(|e| format!("E5332: {e}"))?;
    let area = (reg.area2() as f64) * 0.5e-12;
    Ok(Value::Qty {
        value: area,
        dim: Dim::AREA,
    })
}

fn eval_min_wall(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let s = req_solid(args, 0, "s")?;
    let m = mesh_of(ctx, s.node)?;
    if m.triangles.is_empty() {
        return Err("E5332: `min_wall` on empty mesh".into());
    }
    let verts: Vec<[f64; 3]> = m.vertices.iter().map(|v| [v.x, v.y, v.z]).collect();
    let bvh = sloth_spatial::Bvh::new(&verts, &m.triangles)
        .map_err(|e| format!("E5332: `min_wall`: {e}"))?;
    let mut min_t = f64::INFINITY;
    let step = (m.triangles.len() / 256).max(1);
    for ti in (0..m.triangles.len()).step_by(step) {
        let [ia, ib, ic] = m.triangles[ti];
        let (a, b, c) = (
            m.vertices[ia as usize],
            m.vertices[ib as usize],
            m.vertices[ic as usize],
        );
        let cv = b.sub(a).cross(c.sub(a));
        let n = normalize3([cv.x, cv.y, cv.z]).unwrap_or([0.0, 0.0, 1.0]);
        let len_n = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if len_n < 0.5 {
            continue;
        }
        let cent = [
            (a.x + b.x + c.x) / 3.0 - n[0] * 1e-4,
            (a.y + b.y + c.y) / 3.0 - n[1] * 1e-4,
            (a.z + b.z + c.z) / 3.0 - n[2] * 1e-4,
        ];
        let in_dir = [-n[0], -n[1], -n[2]];
        if let Some((t, hit_tri)) = bvh.first_hit(cent, in_dir) {
            if hit_tri as usize != ti && t > 1e-4 {
                min_t = min_t.min(t);
            }
        }
    }
    if !min_t.is_finite() {
        let bb = m.aabb().size();
        min_t = bb.x.min(bb.y).min(bb.z);
    }
    Ok(Value::Qty {
        value: min_t,
        dim: Dim::LENGTH,
    })
}

fn eval_project_path(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let target = eval_target_geom(ctx, get_arg(args, 0, "target"), "target")?;
    let path_arg = get_arg(args, 1, "path2").ok_or("E5313: missing `path2` in `project_path`")?;
    let Some(Value::Frame(fr)) = get_arg(args, 2, "frame") else {
        return Err("E4010: `frame` in `project_path` expects a `Frame`".into());
    };

    let (pts2d, closed): (Vec<[f64; 2]>, bool) = match path_arg {
        Value::Path(pid) => match &ctx.arena.get(*pid).op {
            IrOp::Path { points, closed, .. } => {
                (points.iter().map(|p| [p[0], p[1]]).collect(), *closed)
            }
            _ => return Err("E4010: invalid `Path` node in `project_path`".into()),
        },
        Value::Shape2(sid) => {
            let reg = realize_region(ctx.arena, *sid).map_err(|e| format!("E5332: {e}"))?;
            let outer = reg
                .rings()
                .first()
                .ok_or("E5332: empty `Shape2` in `project_path`")?;
            (
                outer
                    .points()
                    .iter()
                    .map(|p| [(p[0] as f64) * 1e-6, (p[1] as f64) * 1e-6])
                    .collect(),
                true,
            )
        }
        _ => return Err("E4010: `path2` in `project_path` expects `Path2` or `Shape2`".into()),
    };

    if pts2d.len() < 2 {
        return Err("E5314: `project_path` requires at least 2 points".into());
    }

    // Proietta lungo -frame.z partire da un offset sopra il frame, con fallback su closest_point.
    let proj_dir = [-fr.z[0], -fr.z[1], -fr.z[2]];
    let stand_off = match &target {
        TargetGeom::Solid(m, _) => m.aabb().size().length() + 10.0,
        TargetGeom::Field(_, lo, hi) => {
            let dx = hi[0] - lo[0];
            let dy = hi[1] - lo[1];
            let dz = hi[2] - lo[2];
            (dx * dx + dy * dy + dz * dz).sqrt() + 10.0
        }
    };

    let mut out_pts: Vec<[f64; 3]> = Vec::with_capacity(pts2d.len());
    for [u, v] in pts2d {
        let on_plane = [
            fr.origin[0] + fr.x[0] * u + fr.y[0] * v,
            fr.origin[1] + fr.x[1] * u + fr.y[1] * v,
            fr.origin[2] + fr.x[2] * u + fr.y[2] * v,
        ];
        let ray_origin = [
            on_plane[0] + fr.z[0] * stand_off,
            on_plane[1] + fr.z[1] * stand_off,
            on_plane[2] + fr.z[2] * stand_off,
        ];
        let projected = match &target {
            TargetGeom::Solid(_, bvh) => {
                if let Some((t, _)) = bvh.first_hit(ray_origin, proj_dir) {
                    [
                        ray_origin[0] + proj_dir[0] * t,
                        ray_origin[1] + proj_dir[1] * t,
                        ray_origin[2] + proj_dir[2] * t,
                    ]
                } else {
                    bvh.nearest(on_plane).point
                }
            }
            TargetGeom::Field(sdf, lo, hi) => {
                let span = (0..3).map(|i| hi[i] - lo[i]).fold(1.0_f64, f64::max);
                let mut t = 0.0;
                let max_t = stand_off * 2.0 + span;
                let mut hit = None;
                for _ in 0..256 {
                    let p = [
                        ray_origin[0] + proj_dir[0] * t,
                        ray_origin[1] + proj_dir[1] * t,
                        ray_origin[2] + proj_dir[2] * t,
                    ];
                    let d = sdf.eval(p);
                    if d <= 1e-5 {
                        hit = Some(project_point_sdf(sdf, p, span));
                        break;
                    }
                    t += d.max(span * 0.002);
                    if t > max_t {
                        break;
                    }
                }
                hit.unwrap_or_else(|| project_point_sdf(sdf, on_plane, span))
            }
        };
        out_pts.push(projected);
    }

    let node = ctx.arena.intern(IrOp::Path {
        dim: 3,
        closed,
        points: out_pts,
    });
    Ok(Value::Path(node))
}

fn eval_inertia_tensor(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let s = req_solid(args, 0, "s")?;
    let density = match get_arg(args, 1, "density") {
        Some(v) => v
            .as_f64()
            .ok_or("E4010: `density` in `inertia_tensor` expects a number")?,
        None => 1.0,
    };
    if !(density.is_finite() && density > 0.0) {
        return Err("E5314: `density` must be finite and > 0".into());
    }
    let m = mesh_of(ctx, s.node)?;
    let vol = m.volume_mm3().max(0.0);
    let com = measure::center_of_mass(&m);
    let mass = vol * density;

    // Integrazione esatta della matrice di covarianza su tetraedri firmati centrati nel CoM.
    let mut cov = [[0.0_f64; 3]; 3];
    for &[ia, ib, ic] in &m.triangles {
        let va = m.vertices[ia as usize].sub(com);
        let vb = m.vertices[ib as usize].sub(com);
        let vc = m.vertices[ic as usize].sub(com);
        let a = [va.x, va.y, va.z];
        let b = [vb.x, vb.y, vb.z];
        let c = [vc.x, vc.y, vc.z];
        let det = a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
            + a[2] * (b[0] * c[1] - b[1] * c[0]);
        for i in 0..3 {
            for j in 0..3 {
                let s_ij = 2.0 * (a[i] * a[j] + b[i] * b[j] + c[i] * c[j])
                    + (a[i] * b[j] + b[i] * a[j])
                    + (b[i] * c[j] + c[i] * b[j])
                    + (c[i] * a[j] + a[i] * c[j]);
                cov[i][j] += det * s_ij / 120.0;
            }
        }
    }
    let tr = cov[0][0] + cov[1][1] + cov[2][2];
    let ixx = density * (tr - cov[0][0]);
    let iyy = density * (tr - cov[1][1]);
    let izz = density * (tr - cov[2][2]);
    let ixy = -density * cov[0][1];
    let ixz = -density * cov[0][2];
    let iyz = -density * cov[1][2];

    let mut rec = BTreeMap::new();
    rec.insert("mass".into(), Value::Num(mass));
    rec.insert(
        "volume".into(),
        Value::Qty {
            value: vol,
            dim: Dim::VOLUME,
        },
    );
    rec.insert(
        "center_of_mass".into(),
        Value::Vec3([com.x, com.y, com.z], Dim::LENGTH),
    );
    rec.insert("Ixx".into(), Value::Num(ixx));
    rec.insert("Iyy".into(), Value::Num(iyy));
    rec.insert("Izz".into(), Value::Num(izz));
    rec.insert("Ixy".into(), Value::Num(ixy));
    rec.insert("Ixz".into(), Value::Num(ixz));
    rec.insert("Iyz".into(), Value::Num(iyz));
    Ok(Value::Record(rec))
}

fn convex_hull_2d(mut pts: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    pts.sort_by(|a, b| a[0].total_cmp(&b[0]).then_with(|| a[1].total_cmp(&b[1])));
    pts.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6);
    if pts.len() <= 2 {
        return pts;
    }
    let cross2 = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    let mut lower = Vec::new();
    for &p in &pts {
        while lower.len() >= 2 && cross2(lower[lower.len() - 2], lower[lower.len() - 1], p) <= 0.0 {
            lower.pop();
        }
        lower.push(p);
    }
    let mut upper = Vec::new();
    for &p in pts.iter().rev() {
        while upper.len() >= 2 && cross2(upper[upper.len() - 2], upper[upper.len() - 1], p) <= 0.0 {
            upper.pop();
        }
        upper.push(p);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

fn eval_balance_check(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let s = req_solid(args, 0, "s")?;
    let m = mesh_of(ctx, s.node)?;
    let aabb = m.aabb();
    let z_plane = match get_arg(args, 1, "support_plane") {
        Some(v) => v
            .as_f64()
            .ok_or("E4010: `support_plane` expects a length")?,
        None => aabb.min.z,
    };
    let tol = 0.05;
    let support_pts: Vec<[f64; 2]> = m
        .vertices
        .iter()
        .filter(|v| (v.z - z_plane).abs() <= tol)
        .map(|v| [v.x, v.y])
        .collect();
    let hull = convex_hull_2d(support_pts);
    let com = measure::center_of_mass(&m);
    let proj = [com.x, com.y];

    let (balanced, margin, support_area) = if hull.len() < 3 {
        let mut min_d = f64::INFINITY;
        for &hp in &hull {
            let d = ((proj[0] - hp[0]).powi(2) + (proj[1] - hp[1]).powi(2)).sqrt();
            min_d = min_d.min(d);
        }
        (false, if min_d.is_finite() { -min_d } else { -1.0 }, 0.0)
    } else {
        let mut area2 = 0.0;
        let mut inside = true;
        let mut min_edge_dist = f64::INFINITY;
        for i in 0..hull.len() {
            let a = hull[i];
            let b = hull[(i + 1) % hull.len()];
            area2 += a[0] * b[1] - b[0] * a[1];
            let ex = b[0] - a[0];
            let ey = b[1] - a[1];
            let elen = (ex * ex + ey * ey).sqrt().max(1e-12);
            let signed = (ex * (proj[1] - a[1]) - ey * (proj[0] - a[0])) / elen;
            if signed < -1e-6 {
                inside = false;
            }
            min_edge_dist = min_edge_dist.min(signed);
        }
        (inside, min_edge_dist, area2.abs() * 0.5)
    };

    let mut rec = BTreeMap::new();
    rec.insert("balanced".into(), Value::Bool(balanced));
    rec.insert(
        "center_of_mass".into(),
        Value::Vec3([com.x, com.y, com.z], Dim::LENGTH),
    );
    rec.insert("projected_com".into(), Value::Vec2(proj, Dim::LENGTH));
    rec.insert(
        "margin".into(),
        Value::Qty {
            value: margin,
            dim: Dim::LENGTH,
        },
    );
    rec.insert(
        "support_area".into(),
        Value::Qty {
            value: support_area,
            dim: Dim::AREA,
        },
    );
    Ok(Value::Record(rec))
}

// ---------------------------------------------------------------- M-47: pattern superficiali e scatter

fn splitmix64_next(st: &mut u64) -> f64 {
    *st = st.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *st;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    ((z >> 11) as f64) / ((1u64 << 53) as f64)
}

fn frame_from_origin_z(origin: [f64; 3], z_raw: [f64; 3]) -> FrameVal {
    let z = normalize3(z_raw).unwrap_or([0.0, 0.0, 1.0]);
    let ref_x = if z[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    FrameVal::from_origin_xz(origin, ref_x, z).unwrap_or_else(|_| {
        FrameVal::from_origin_xz(origin, [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]).unwrap()
    })
}

fn place_on_frames(
    ctx: &mut EvalContext<'_>,
    target: &Value,
    frames: &[FrameVal],
    k: f64,
    who: &str,
) -> Result<Value, String> {
    if frames.is_empty() {
        return Err(format!("E5310: `{who}` generated 0 frames"));
    }
    match target {
        Value::Field(fid) => {
            let mut nodes = Vec::with_capacity(frames.len());
            for fr in frames {
                let mat = Mat4([
                    fr.x[0],
                    fr.y[0],
                    fr.z[0],
                    fr.origin[0],
                    fr.x[1],
                    fr.y[1],
                    fr.z[1],
                    fr.origin[1],
                    fr.x[2],
                    fr.y[2],
                    fr.z[2],
                    fr.origin[2],
                    0.0,
                    0.0,
                    0.0,
                    1.0,
                ]);
                nodes.push(crate::stdlib::apply_mat4_to_field(ctx, *fid, &mat)?);
            }
            while nodes.len() > 1 {
                let mut next = Vec::with_capacity(nodes.len().div_ceil(2));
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
            Ok(Value::Field(nodes[0]))
        }
        Value::Solid(s) => {
            let mut copies = Vec::with_capacity(frames.len());
            for fr in frames {
                let mat = Mat4([
                    fr.x[0],
                    fr.y[0],
                    fr.z[0],
                    fr.origin[0],
                    fr.x[1],
                    fr.y[1],
                    fr.z[1],
                    fr.origin[1],
                    fr.x[2],
                    fr.y[2],
                    fr.z[2],
                    fr.origin[2],
                    0.0,
                    0.0,
                    0.0,
                    1.0,
                ]);
                copies.push(ctx.arena.transform(s.node, mat));
            }
            Ok(Value::Solid(SolidVal {
                node: ctx.arena.union(copies),
                role: s.role,
                anchors: BTreeMap::new(),
                print: None,
            }))
        }
        _ => Err(format!("E4010: `{who}` expects a `Solid` or `Field`")),
    }
}

fn sample_surface_frames(
    ctx: &mut EvalContext<'_>,
    target: &Value,
    count: usize,
    seed: i64,
    align_normal: bool,
    min_dist: f64,
    who: &str,
) -> Result<Vec<FrameVal>, String> {
    let mesh = match target {
        Value::Solid(s) => mesh_of(ctx, s.node)?,
        Value::Field(fid) => {
            let (lo, hi) = sloth_kernel::field::field_extent(ctx.arena, *fid)
                .map_err(|e| format!("E5332: {e}"))?;
            let span = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(hi[2] - lo[2]);
            let cell = (span / 32.0).max(0.4);
            let node = ctx
                .arena
                .field_to_solid(*fid, cell)
                .map_err(|e| format!("E5332: {e}"))?;
            mesh_of(ctx, node)?
        }
        _ => return Err(format!("E4010: `{who}` expects a `Solid` or `Field`")),
    };
    if mesh.triangles.is_empty() {
        return Err(format!("E5310: `{who}` target mesh is empty"));
    }

    let mut cdf = Vec::with_capacity(mesh.triangles.len());
    let mut normals = Vec::with_capacity(mesh.triangles.len());
    let mut total_area = 0.0f64;
    for t in &mesh.triangles {
        let a = mesh.vertices[t[0] as usize];
        let b = mesh.vertices[t[1] as usize];
        let c = mesh.vertices[t[2] as usize];
        let ab = [b.x - a.x, b.y - a.y, b.z - a.z];
        let ac = [c.x - a.x, c.y - a.y, c.z - a.z];
        let cr = [
            ab[1] * ac[2] - ab[2] * ac[1],
            ab[2] * ac[0] - ab[0] * ac[2],
            ab[0] * ac[1] - ab[1] * ac[0],
        ];
        let area2 = (cr[0] * cr[0] + cr[1] * cr[1] + cr[2] * cr[2]).sqrt();
        total_area += 0.5 * area2;
        cdf.push(total_area);
        normals.push(if area2 > 1e-12 {
            [cr[0] / area2, cr[1] / area2, cr[2] / area2]
        } else {
            [0.0, 0.0, 1.0]
        });
    }
    if total_area <= 1e-12 {
        return Err(format!("E5310: `{who}` target surface has zero area"));
    }

    let mut st = (seed as u64) ^ 0xA076_1D64_78BD_642F;
    let max_tries = if min_dist > 0.0 {
        (count * 24).max(256)
    } else {
        count
    };
    let min_d2 = min_dist * min_dist;
    let mut accepted_pts: Vec<[f64; 3]> = Vec::with_capacity(count);
    let mut frames = Vec::with_capacity(count);

    for _ in 0..max_tries {
        if frames.len() >= count {
            break;
        }
        let u = splitmix64_next(&mut st) * total_area;
        let idx = match cdf.binary_search_by(|a| a.partial_cmp(&u).unwrap()) {
            Ok(i) => i.min(mesh.triangles.len() - 1),
            Err(i) => i.min(mesh.triangles.len() - 1),
        };
        let t = mesh.triangles[idx];
        let a = mesh.vertices[t[0] as usize];
        let b = mesh.vertices[t[1] as usize];
        let c = mesh.vertices[t[2] as usize];
        let r1 = splitmix64_next(&mut st);
        let r2 = splitmix64_next(&mut st);
        let s1 = r1.sqrt();
        let w0 = 1.0 - s1;
        let w1 = s1 * (1.0 - r2);
        let w2 = s1 * r2;
        let p = [
            w0 * a.x + w1 * b.x + w2 * c.x,
            w0 * a.y + w1 * b.y + w2 * c.y,
            w0 * a.z + w1 * b.z + w2 * c.z,
        ];
        if min_dist > 0.0
            && accepted_pts.iter().any(|q| {
                let dx = p[0] - q[0];
                let dy = p[1] - q[1];
                let dz = p[2] - q[2];
                dx * dx + dy * dy + dz * dz < min_d2
            })
        {
            continue;
        }
        accepted_pts.push(p);
        let fr = if align_normal {
            frame_from_origin_z(p, normals[idx])
        } else {
            FrameVal::from_origin_xz(p, [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]).unwrap()
        };
        frames.push(fr);
    }
    Ok(frames)
}

/// `scatter_surface(target, count, seed:, align_normal:, min_dist:) -> List<Frame>`.
fn eval_scatter_surface(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let target =
        get_arg(args, 0, "target").ok_or("E5313: missing `target` in `scatter_surface`")?;
    let count = get_arg(args, 1, "count")
        .and_then(Value::as_i64)
        .ok_or("E5313: missing `count` in `scatter_surface`")?;
    if !(1..=2000).contains(&count) {
        return Err("E5310: `scatter_surface` count must be in 1..=2000".into());
    }
    let seed = get_arg(args, usize::MAX, "seed")
        .and_then(Value::as_i64)
        .unwrap_or(1);
    let align_normal = get_arg(args, usize::MAX, "align_normal")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let min_dist = get_arg(args, usize::MAX, "min_dist")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    if !min_dist.is_finite() || min_dist < 0.0 {
        return Err("E5310: `min_dist` in `scatter_surface` must be >= 0".into());
    }
    let frames = sample_surface_frames(
        ctx,
        target,
        count as usize,
        seed,
        align_normal,
        min_dist,
        "scatter_surface",
    )?;
    Ok(Value::List(frames.into_iter().map(Value::Frame).collect()))
}

/// `surface_pattern(target, item, count, seed:, align_normal:, min_dist:, k:) -> Solid | Field`.
fn eval_surface_pattern(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let target =
        get_arg(args, 0, "target").ok_or("E5313: missing `target` in `surface_pattern`")?;
    let item = get_arg(args, 1, "item").ok_or("E5313: missing `item` in `surface_pattern`")?;
    let count = get_arg(args, 2, "count")
        .and_then(Value::as_i64)
        .ok_or("E5313: missing `count` in `surface_pattern`")?;
    if !(1..=2000).contains(&count) {
        return Err("E5310: `surface_pattern` count must be in 1..=2000".into());
    }
    let seed = get_arg(args, usize::MAX, "seed")
        .and_then(Value::as_i64)
        .unwrap_or(1);
    let align_normal = get_arg(args, usize::MAX, "align_normal")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let min_dist = get_arg(args, usize::MAX, "min_dist")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    let k = get_arg(args, usize::MAX, "k")
        .and_then(Value::as_f64)
        .unwrap_or(0.01);
    let frames = sample_surface_frames(
        ctx,
        target,
        count as usize,
        seed,
        align_normal,
        min_dist,
        "surface_pattern",
    )?;
    place_on_frames(ctx, item, &frames, k, "surface_pattern")
}

/// `hex_pattern(target, nx, ny, spacing, align:, k:) -> Solid | Field`.
fn eval_hex_pattern(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let target = get_arg(args, 0, "target").ok_or("E5313: missing `target` in `hex_pattern`")?;
    let nx = get_arg(args, 1, "nx")
        .and_then(Value::as_i64)
        .ok_or("E5313: missing `nx` in `hex_pattern`")?;
    let ny = get_arg(args, 2, "ny")
        .and_then(Value::as_i64)
        .ok_or("E5313: missing `ny` in `hex_pattern`")?;
    if !(1..=200).contains(&nx) || !(1..=200).contains(&ny) {
        return Err("E5310: `hex_pattern` nx/ny must be in 1..=200".into());
    }
    let spacing = req_f64(args, 3, "spacing")?;
    if !spacing.is_finite() || spacing <= 0.0 {
        return Err("E5310: `spacing` in `hex_pattern` must be > 0".into());
    }
    let align = get_arg(args, usize::MAX, "align")
        .and_then(Value::as_str)
        .unwrap_or("corner");
    if align != "corner" && align != "center" {
        return Err(format!(
            "E4013: `hex_pattern` `align` must be \"corner\" or \"center\", got `{align}`"
        ));
    }
    let k = get_arg(args, usize::MAX, "k")
        .and_then(Value::as_f64)
        .unwrap_or(0.01);
    let dx = spacing;
    let dy = spacing * (3.0_f64).sqrt() * 0.5;
    let (ox, oy) = if align == "center" {
        (
            -((nx - 1) as f64) * dx * 0.5 - if ny > 1 { 0.25 * dx } else { 0.0 },
            -((ny - 1) as f64) * dy * 0.5,
        )
    } else {
        (0.0, 0.0)
    };
    let mut frames = Vec::with_capacity((nx * ny) as usize);
    for iy in 0..ny {
        let row_shift = if iy % 2 == 1 { 0.5 * dx } else { 0.0 };
        for ix in 0..nx {
            let p = [
                ox + (ix as f64) * dx + row_shift,
                oy + (iy as f64) * dy,
                0.0,
            ];
            frames.push(FrameVal::from_origin_xz(p, [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]).unwrap());
        }
    }
    place_on_frames(ctx, target, &frames, k, "hex_pattern")
}

/// `spherical_pattern(target, count, r:, align_normal:, k:) -> Solid | Field`.
fn eval_spherical_pattern(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let target =
        get_arg(args, 0, "target").ok_or("E5313: missing `target` in `spherical_pattern`")?;
    let count = get_arg(args, 1, "count")
        .and_then(Value::as_i64)
        .ok_or("E5313: missing `count` in `spherical_pattern`")?;
    if !(1..=1000).contains(&count) {
        return Err("E5310: `spherical_pattern` count must be in 1..=1000".into());
    }
    let r = get_arg(args, usize::MAX, "r")
        .and_then(Value::as_f64)
        .unwrap_or(10.0);
    if !r.is_finite() || r < 0.0 {
        return Err("E5310: `r` in `spherical_pattern` must be >= 0".into());
    }
    let align_normal = get_arg(args, usize::MAX, "align_normal")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let k = get_arg(args, usize::MAX, "k")
        .and_then(Value::as_f64)
        .unwrap_or(0.01);

    let golden_angle = std::f64::consts::PI * (3.0 - (5.0_f64).sqrt());
    let n = count as usize;
    let mut frames = Vec::with_capacity(n);
    for i in 0..n {
        let y = 1.0 - 2.0 * ((i as f64) + 0.5) / (n as f64);
        let rad = (1.0 - y * y).max(0.0).sqrt();
        let theta = golden_angle * (i as f64);
        let dir = [theta.cos() * rad, y, theta.sin() * rad];
        let origin = [dir[0] * r, dir[1] * r, dir[2] * r];
        let fr = if align_normal {
            frame_from_origin_z(origin, dir)
        } else {
            FrameVal::from_origin_xz(origin, [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]).unwrap()
        };
        frames.push(fr);
    }
    place_on_frames(ctx, target, &frames, k, "spherical_pattern")
}

// ---------------------------------------------------------------- M-45: topologia mesh, wrap, minkowski

fn mesh_to_polyhedron_node(ctx: &mut EvalContext<'_>, m: &Mesh) -> NodeId {
    let vertices: Vec<[f64; 3]> = m.vertices.iter().map(|v| [v.x, v.y, v.z]).collect();
    ctx.arena.intern(IrOp::Polyhedron {
        vertices,
        triangles: m.triangles.clone(),
    })
}

/// `separate_components(s) -> List<Solid>`: separa le componenti connesse in solidi distinti.
fn eval_separate_components(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let s = req_solid(args, 0, "s")?;
    let m = mesh_of(ctx, s.node)?;
    let parts = sloth_kernel::topo::separate_components_mesh(&m);
    let mut out = Vec::with_capacity(parts.len());
    for part in parts {
        let node = mesh_to_polyhedron_node(ctx, &part);
        out.push(Value::Solid(SolidVal {
            node,
            role: s.role,
            anchors: BTreeMap::new(),
            print: None,
        }));
    }
    Ok(Value::List(out))
}

/// `fill_hole(s)` / `cap(s) -> Solid`: tappa tutti i buchi di bordo della mesh.
fn eval_fill_hole(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let s = req_solid(args, 0, "s")?;
    let m = mesh_of(ctx, s.node)?;
    let filled = sloth_kernel::topo::fill_holes_mesh(&m).map_err(|e| format!("E5310: {e}"))?;
    let node = mesh_to_polyhedron_node(ctx, &filled);
    Ok(Value::Solid(SolidVal {
        node,
        role: s.role,
        anchors: s.anchors.clone(),
        print: s.print.clone(),
    }))
}

/// `repair_mesh(s) -> Solid`: salda vertici, pulisce degeneri/duplicati, tappa buchi e orienta.
fn eval_repair_mesh(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let s = req_solid(args, 0, "s")?;
    let m = mesh_of(ctx, s.node)?;
    let repaired = sloth_kernel::topo::repair_mesh(&m).map_err(|e| format!("E5310: {e}"))?;
    let node = mesh_to_polyhedron_node(ctx, &repaired);
    Ok(Value::Solid(SolidVal {
        node,
        role: s.role,
        anchors: s.anchors.clone(),
        print: s.print.clone(),
    }))
}

fn find_bridge_endpoint(
    ctx: &mut EvalContext<'_>,
    m: &Mesh,
    sel: &Value,
    default_r: f64,
    who: &str,
) -> Result<([f64; 3], [f64; 3], f64), String> {
    match sel {
        Value::Field(fid) => {
            let k = &mut *ctx.kernel;
            let sdf = sloth_kernel::field::Sdf::from_ir(ctx.arena, *fid, &mut |n| {
                k.evaluate(ctx.arena, n)
            })
            .map_err(|e| format!("E5332: {e}"))?;
            let mut sum_p = [0.0; 3];
            let mut sum_n = [0.0; 3];
            let mut sum_a = 0.0;
            for t in &m.triangles {
                let a = m.vertices[t[0] as usize];
                let b = m.vertices[t[1] as usize];
                let c = m.vertices[t[2] as usize];
                let mid = [
                    (a.x + b.x + c.x) / 3.0,
                    (a.y + b.y + c.y) / 3.0,
                    (a.z + b.z + c.z) / 3.0,
                ];
                if sdf.eval(mid) <= 0.0 {
                    let ab = [b.x - a.x, b.y - a.y, b.z - a.z];
                    let ac = [c.x - a.x, c.y - a.y, c.z - a.z];
                    let cr = [
                        ab[1] * ac[2] - ab[2] * ac[1],
                        ab[2] * ac[0] - ab[0] * ac[2],
                        ab[0] * ac[1] - ab[1] * ac[0],
                    ];
                    let area = 0.5 * (cr[0] * cr[0] + cr[1] * cr[1] + cr[2] * cr[2]).sqrt();
                    sum_p[0] += mid[0] * area;
                    sum_p[1] += mid[1] * area;
                    sum_p[2] += mid[2] * area;
                    sum_n[0] += cr[0];
                    sum_n[1] += cr[1];
                    sum_n[2] += cr[2];
                    sum_a += area;
                }
            }
            if sum_a <= 1e-9 {
                return Err(format!(
                    "E5310: `{who}` face selection matched no triangles"
                ));
            }
            let p = [sum_p[0] / sum_a, sum_p[1] / sum_a, sum_p[2] / sum_a];
            let n = normalize3(sum_n).unwrap_or([0.0, 0.0, 1.0]);
            let r = (sum_a / std::f64::consts::PI).sqrt().min(default_r);
            Ok((p, n, r.max(0.5)))
        }
        other => {
            let q = other
                .as_vec3()
                .ok_or_else(|| format!("E4010: `{who}` expects a `Vec3<Length>` or `Field`"))?;
            let mut best_d2 = f64::INFINITY;
            let mut best_p = q;
            let mut best_n = [0.0, 0.0, 1.0];
            for t in &m.triangles {
                let a = m.vertices[t[0] as usize];
                let b = m.vertices[t[1] as usize];
                let c = m.vertices[t[2] as usize];
                let mid = [
                    (a.x + b.x + c.x) / 3.0,
                    (a.y + b.y + c.y) / 3.0,
                    (a.z + b.z + c.z) / 3.0,
                ];
                let dx = mid[0] - q[0];
                let dy = mid[1] - q[1];
                let dz = mid[2] - q[2];
                let d2 = dx * dx + dy * dy + dz * dz;
                if d2 < best_d2 {
                    best_d2 = d2;
                    best_p = mid;
                    let ab = [b.x - a.x, b.y - a.y, b.z - a.z];
                    let ac = [c.x - a.x, c.y - a.y, c.z - a.z];
                    let cr = [
                        ab[1] * ac[2] - ab[2] * ac[1],
                        ab[2] * ac[0] - ab[0] * ac[2],
                        ab[0] * ac[1] - ab[1] * ac[0],
                    ];
                    best_n = normalize3(cr).unwrap_or([0.0, 0.0, 1.0]);
                }
            }
            Ok((best_p, best_n, default_r))
        }
    }
}

/// `bridge(s, face_a, face_b, r:, steps:, segments:) -> Solid`: collega due facce/punti con un ponte continuo.
fn eval_bridge(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let s = req_solid(args, 0, "s")?;
    let fa = get_arg(args, 1, "face_a").ok_or("E5313: missing `face_a` in `bridge`")?;
    let fb = get_arg(args, 2, "face_b").ok_or("E5313: missing `face_b` in `bridge`")?;
    let r = get_arg(args, usize::MAX, "r")
        .and_then(Value::as_f64)
        .unwrap_or(2.5);
    let steps = get_arg(args, usize::MAX, "steps")
        .and_then(Value::as_i64)
        .unwrap_or(8) as usize;
    let segments = get_arg(args, usize::MAX, "segments")
        .and_then(Value::as_i64)
        .unwrap_or(20) as usize;

    let m = mesh_of(ctx, s.node)?;
    let (pa, na, ra) = find_bridge_endpoint(ctx, &m, fa, r, "bridge")?;
    let (pb, nb, rb) = find_bridge_endpoint(ctx, &m, fb, r, "bridge")?;
    // Estende leggermente dentro le facce così l'unione booleana fonde senza gap
    let pa_in = [
        pa[0] - na[0] * 0.25,
        pa[1] - na[1] * 0.25,
        pa[2] - na[2] * 0.25,
    ];
    let pb_in = [
        pb[0] - nb[0] * 0.25,
        pb[1] - nb[1] * 0.25,
        pb[2] - nb[2] * 0.25,
    ];
    let tube = sloth_kernel::topo::bridge_tube_mesh(pa_in, na, ra, pb_in, nb, rb, steps, segments)
        .map_err(|e| format!("E5310: {e}"))?;
    let tube_node = mesh_to_polyhedron_node(ctx, &tube);
    Ok(Value::Solid(SolidVal {
        node: ctx.arena.union(vec![s.node, tube_node]),
        role: s.role,
        anchors: s.anchors.clone(),
        print: s.print.clone(),
    }))
}

/// `wrap(s, offset:, quality:, cell:) -> Solid`: shrinkwrap SDF stagno attorno a `s`.
fn eval_wrap(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let s = req_solid(args, 0, "s")?;
    let offset = get_arg(args, usize::MAX, "offset")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    if !offset.is_finite() {
        return Err("E5310: `offset` in `wrap` must be finite".into());
    }
    let mut f = ctx
        .arena
        .field_from_solid(s.node)
        .map_err(|e| format!("E5332: {e}"))?;
    if offset.abs() > 1e-9 {
        f = ctx
            .arena
            .field_offset(f, offset)
            .map_err(|e| format!("E5332: {e}"))?;
    }
    let quality = get_arg(args, usize::MAX, "quality");
    let explicit = get_arg(args, usize::MAX, "cell");
    crate::stdlib::resolve_field_solid(ctx, f, quality, explicit)
}

/// `minkowski(a, b, quality:, cell:) -> Solid`: somma di Minkowski 3D approssimata via SDF.
fn eval_minkowski(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let a = req_solid(args, 0, "a")?;
    let b = req_solid(args, 1, "b")?;
    let mb = mesh_of(ctx, b.node)?;
    if mb.vertices.is_empty() {
        return Err("E5310: `minkowski` second operand is empty".into());
    }
    // Campiona fino a 27 vertici distribuiti di `b` (estremi lungo 26 direzioni + centro)
    let mut dirs: Vec<[f64; 3]> = Vec::with_capacity(26);
    for dx in [-1.0, 0.0, 1.0] {
        for dy in [-1.0, 0.0, 1.0] {
            for dz in [-1.0, 0.0, 1.0] {
                if dx != 0.0 || dy != 0.0 || dz != 0.0 {
                    dirs.push([dx, dy, dz]);
                }
            }
        }
    }
    let mut pts: Vec<[f64; 3]> = Vec::new();
    for d in dirs {
        let mut best = [0.0; 3];
        let mut best_dot = f64::NEG_INFINITY;
        for v in &mb.vertices {
            let dot = v.x * d[0] + v.y * d[1] + v.z * d[2];
            if dot > best_dot {
                best_dot = dot;
                best = [v.x, v.y, v.z];
            }
        }
        if pts.iter().all(|p| {
            let dx = p[0] - best[0];
            let dy = p[1] - best[1];
            let dz = p[2] - best[2];
            dx * dx + dy * dy + dz * dz > 1e-6
        }) {
            pts.push(best);
        }
    }
    let fa = ctx
        .arena
        .field_from_solid(a.node)
        .map_err(|e| format!("E5332: {e}"))?;
    let mut shifted = Vec::with_capacity(pts.len());
    for p in pts {
        shifted.push(
            ctx.arena
                .field_translate(fa, p)
                .map_err(|e| format!("E5332: {e}"))?,
        );
    }
    while shifted.len() > 1 {
        let mut next = Vec::with_capacity(shifted.len().div_ceil(2));
        for ch in shifted.chunks(2) {
            if ch.len() == 2 {
                next.push(
                    ctx.arena
                        .field_bool(ch[0], ch[1], 2)
                        .map_err(|e| format!("E5332: {e}"))?,
                );
            } else {
                next.push(ch[0]);
            }
        }
        shifted = next;
    }
    let quality = get_arg(args, usize::MAX, "quality");
    let explicit = get_arg(args, usize::MAX, "cell");
    crate::stdlib::resolve_field_solid(ctx, shifted[0], quality, explicit)
}

fn align_frames_mat(from: &FrameVal, to: &FrameVal, offset: f64, flip_z: bool) -> Mat4 {
    let target_z = if flip_z {
        [-to.z[0], -to.z[1], -to.z[2]]
    } else {
        to.z
    };
    let target_x = if flip_z {
        [-to.x[0], -to.x[1], -to.x[2]]
    } else {
        to.x
    };
    let target_y = [
        target_z[1] * target_x[2] - target_z[2] * target_x[1],
        target_z[2] * target_x[0] - target_z[0] * target_x[2],
        target_z[0] * target_x[1] - target_z[1] * target_x[0],
    ];
    let dst_orig = [
        to.origin[0] + to.z[0] * offset,
        to.origin[1] + to.z[1] * offset,
        to.origin[2] + to.z[2] * offset,
    ];
    // R = [target_x target_y target_z] * [from.x from.y from.z]^T
    let rx = [
        target_x[0] * from.x[0] + target_y[0] * from.y[0] + target_z[0] * from.z[0],
        target_x[0] * from.x[1] + target_y[0] * from.y[1] + target_z[0] * from.z[1],
        target_x[0] * from.x[2] + target_y[0] * from.y[2] + target_z[0] * from.z[2],
    ];
    let ry = [
        target_x[1] * from.x[0] + target_y[1] * from.y[0] + target_z[1] * from.z[0],
        target_x[1] * from.x[1] + target_y[1] * from.y[1] + target_z[1] * from.z[1],
        target_x[1] * from.x[2] + target_y[1] * from.y[2] + target_z[1] * from.z[2],
    ];
    let rz = [
        target_x[2] * from.x[0] + target_y[2] * from.y[0] + target_z[2] * from.z[0],
        target_x[2] * from.x[1] + target_y[2] * from.y[1] + target_z[2] * from.z[1],
        target_x[2] * from.x[2] + target_y[2] * from.y[2] + target_z[2] * from.z[2],
    ];
    let tx =
        dst_orig[0] - (rx[0] * from.origin[0] + rx[1] * from.origin[1] + rx[2] * from.origin[2]);
    let ty =
        dst_orig[1] - (ry[0] * from.origin[0] + ry[1] * from.origin[1] + ry[2] * from.origin[2]);
    let tz =
        dst_orig[2] - (rz[0] * from.origin[0] + rz[1] * from.origin[1] + rz[2] * from.origin[2]);
    Mat4([
        rx[0], rx[1], rx[2], tx, ry[0], ry[1], ry[2], ty, rz[0], rz[1], rz[2], tz, 0.0, 0.0, 0.0,
        1.0,
    ])
}

/// `mate_coaxial(s, from, to, offset:) -> Solid`: allinea coassialmente `from` a `to`.
fn eval_mate_coaxial(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let s = req_solid(args, 0, "s")?;
    let from = match get_arg(args, 1, "from") {
        Some(Value::Frame(fr)) => *fr,
        Some(_) => return Err("E4010: `from` in `mate_coaxial` expects a `Frame`".into()),
        None => return Err("E5313: missing `from` in `mate_coaxial`".into()),
    };
    let to = match get_arg(args, 2, "to") {
        Some(Value::Frame(fr)) => *fr,
        Some(_) => return Err("E4010: `to` in `mate_coaxial` expects a `Frame`".into()),
        None => return Err("E5313: missing `to` in `mate_coaxial`".into()),
    };
    let offset = get_arg(args, usize::MAX, "offset")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    let mat = align_frames_mat(&from, &to, offset, false);
    let mut anchors = BTreeMap::new();
    for (k, v) in &s.anchors {
        anchors.insert(k.clone(), v.transform(&mat));
    }
    Ok(Value::Solid(SolidVal {
        node: ctx.arena.transform(s.node, mat),
        role: s.role,
        anchors,
        print: s.print.clone(),
    }))
}

/// `mate_coplanar(s, from, to, gap:, flip:) -> Solid`: accoppia planarmente `from` su `to`.
fn eval_mate_coplanar(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let s = req_solid(args, 0, "s")?;
    let from = match get_arg(args, 1, "from") {
        Some(Value::Frame(fr)) => *fr,
        Some(_) => return Err("E4010: `from` in `mate_coplanar` expects a `Frame`".into()),
        None => return Err("E5313: missing `from` in `mate_coplanar`".into()),
    };
    let to = match get_arg(args, 2, "to") {
        Some(Value::Frame(fr)) => *fr,
        Some(_) => return Err("E4010: `to` in `mate_coplanar` expects a `Frame`".into()),
        None => return Err("E5313: missing `to` in `mate_coplanar`".into()),
    };
    let gap = get_arg(args, usize::MAX, "gap")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    let flip = get_arg(args, usize::MAX, "flip")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let mat = align_frames_mat(&from, &to, gap, flip);
    let mut anchors = BTreeMap::new();
    for (k, v) in &s.anchors {
        anchors.insert(k.clone(), v.transform(&mat));
    }
    Ok(Value::Solid(SolidVal {
        node: ctx.arena.transform(s.node, mat),
        role: s.role,
        anchors,
        print: s.print.clone(),
    }))
}

/// `check_interferences(solids, tolerance:) -> List<Record { a, b, volume }>`.
fn eval_check_interferences(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let sv =
        get_arg(args, 0, "solids").ok_or("E5313: missing `solids` in `check_interferences`")?;
    let Value::List(items) = sv else {
        return Err("E4010: `check_interferences` expects a `List<Solid>`".into());
    };
    let tol = get_arg(args, usize::MAX, "tolerance")
        .and_then(Value::as_f64)
        .unwrap_or(0.01);
    if !tol.is_finite() || tol < 0.0 {
        return Err("E5310: `tolerance` in `check_interferences` must be >= 0".into());
    }
    let min_vol = (tol * tol * tol).max(1e-4);

    let mut nodes = Vec::with_capacity(items.len());
    let mut aabbs = Vec::with_capacity(items.len());
    for it in items {
        let Value::Solid(s) = it else {
            return Err("E4010: `check_interferences` elements must be `Solid`".into());
        };
        let m = mesh_of(ctx, s.node)?;
        aabbs.push(m.aabb());
        nodes.push(s.node);
    }

    let mut conflicts = Vec::new();
    for i in 0..nodes.len() {
        for j in (i + 1)..nodes.len() {
            let a = &aabbs[i];
            let b = &aabbs[j];
            if a.max.x <= b.min.x + tol
                || b.max.x <= a.min.x + tol
                || a.max.y <= b.min.y + tol
                || b.max.y <= a.min.y + tol
                || a.max.z <= b.min.z + tol
                || b.max.z <= a.min.z + tol
            {
                continue;
            }
            let inter = ctx.arena.intersection(vec![nodes[i], nodes[j]]);
            let m = mesh_of(ctx, inter)?;
            let vol = m.volume_mm3();
            if vol > min_vol {
                let mut rec = BTreeMap::new();
                rec.insert("a".into(), Value::Int(i as i64));
                rec.insert("b".into(), Value::Int(j as i64));
                rec.insert(
                    "volume".into(),
                    Value::Qty {
                        value: vol,
                        dim: Dim::VOLUME,
                    },
                );
                conflicts.push(Value::Record(rec));
            }
        }
    }
    Ok(Value::List(conflicts))
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::stdlib::{ProcessParams, ToleranceRecord, call_builtin};
    use sloth_ir::IrArena;
    use sloth_kernel::FallbackMeshKernel;

    struct H {
        arena: IrArena,
        kernel: FallbackMeshKernel,
        proc: ProcessParams,
        tol: Vec<ToleranceRecord>,
    }

    fn arg(v: Value) -> EvalArg {
        EvalArg {
            name: None,
            value: v,
        }
    }
    fn named(n: &str, v: Value) -> EvalArg {
        EvalArg {
            name: Some(n.to_string()),
            value: v,
        }
    }

    impl H {
        fn new() -> Self {
            Self {
                arena: IrArena::new(),
                kernel: FallbackMeshKernel::new(),
                proc: ProcessParams::default(),
                tol: Vec::new(),
            }
        }
        fn call(&mut self, name: &str, args: Vec<EvalArg>) -> Value {
            let mut ctx = EvalContext {
                arena: &mut self.arena,
                kernel: &mut self.kernel,
                process: &self.proc,
                tolerances: &mut self.tol,
                base_dir: None,
                max_triangles: 1_000_000,
                max_cells: 8_000_000,
                field_anchors: &mut std::collections::BTreeMap::new(),
            };
            call_builtin(name, &args, &mut ctx).unwrap_or_else(|e| panic!("{name}: {e}"))
        }
        fn num(&mut self, name: &str, args: Vec<EvalArg>) -> f64 {
            self.call(name, args).as_f64().expect("numeric result")
        }
        fn cbox(&mut self, size: [f64; 3]) -> Value {
            self.call(
                "box",
                vec![
                    arg(Value::Vec3(size, sloth_units::Dim::LENGTH)),
                    named("align", Value::Str("center".into())),
                ],
            )
        }
        fn mv(&mut self, s: &Value, by: [f64; 3]) -> Value {
            self.call(
                "move",
                vec![
                    arg(s.clone()),
                    arg(Value::Vec3(by, sloth_units::Dim::LENGTH)),
                ],
            )
        }
        fn volume(&mut self, s: &Value) -> f64 {
            self.num("volume", vec![arg(s.clone())])
        }
    }

    #[test]
    fn rounded_box_matches_closed_form() {
        let mut h = H::new();
        let (x, y, z, r) = (20.0, 12.0, 10.0, 2.0);
        let s = h.call(
            "rounded_box",
            vec![
                arg(Value::Vec3([x, y, z], sloth_units::Dim::LENGTH)),
                named(
                    "r",
                    Value::Qty {
                        value: r,
                        dim: sloth_units::Dim::LENGTH,
                    },
                ),
                named("segments", Value::Int(32)),
            ],
        );
        let (a, b, c) = (x - 2.0 * r, y - 2.0 * r, z - 2.0 * r);
        let pi = std::f64::consts::PI;
        let expected = a * b * c
            + 2.0 * r * (a * b + a * c + b * c)
            + pi * r * r * (a + b + c)
            + 4.0 / 3.0 * pi * r.powi(3);
        let got = h.volume(&s);
        assert!(
            (got - expected).abs() / expected < 0.03,
            "{got} vs {expected}"
        );
    }

    #[test]
    fn chamfer_box_matches_closed_form() {
        let mut h = H::new();
        let (x, y, z, c) = (20.0, 12.0, 10.0, 2.0);
        let s = h.call(
            "chamfer_box",
            vec![
                arg(Value::Vec3([x, y, z], sloth_units::Dim::LENGTH)),
                named(
                    "c",
                    Value::Qty {
                        value: c,
                        dim: sloth_units::Dim::LENGTH,
                    },
                ),
            ],
        );
        let expected = x * y * z - 2.0 * c * c * (x + y + z) + 16.0 / 3.0 * c.powi(3);
        let got = h.volume(&s);
        assert!((got - expected).abs() < 1e-3, "{got} vs {expected}");
    }

    #[test]
    fn trim_slice_project_on_box() {
        let mut h = H::new();
        let b = h.cbox([10.0, 6.0, 4.0]);
        let half = h.call(
            "trim",
            vec![
                arg(b.clone()),
                named(
                    "normal",
                    Value::Vec3([0.0, 0.0, 1.0], sloth_units::Dim::LENGTH),
                ),
            ],
        );
        assert!((h.volume(&half) - 120.0).abs() < 1e-6);
        let above = h.call(
            "trim",
            vec![arg(b.clone()), arg(Value::Frame(FrameVal::WORLD))],
        );
        assert!((h.volume(&above) - 120.0).abs() < 1e-6);
        let sec = h.call(
            "slice",
            vec![
                arg(b.clone()),
                named(
                    "z",
                    Value::Qty {
                        value: 0.5,
                        dim: sloth_units::Dim::LENGTH,
                    },
                ),
            ],
        );
        assert!((h.num("area", vec![arg(sec)]) - 60.0).abs() < 1e-6);
        let shadow = h.call("project", vec![arg(b)]);
        assert!((h.num("area", vec![arg(shadow)]) - 60.0).abs() < 1e-6);
    }

    #[test]
    fn measures_on_two_boxes() {
        let mut h = H::new();
        let a = h.cbox([10.0, 10.0, 10.0]);
        let b = h.mv(&a, [5.0, 0.0, 0.0]);
        let far = h.mv(&a, [15.0, 0.0, 0.0]);
        assert!(
            (h.num("overlap_volume", vec![arg(a.clone()), arg(b.clone())]) - 500.0).abs() < 1e-6
        );
        assert!(matches!(
            h.call("no_overlap", vec![arg(a.clone()), arg(b.clone())]),
            Value::Bool(false)
        ));
        assert!(matches!(
            h.call("no_overlap", vec![arg(a.clone()), arg(far.clone())]),
            Value::Bool(true)
        ));
        assert!((h.num("min_distance", vec![arg(a.clone()), arg(far.clone())]) - 5.0).abs() < 1e-6);
        assert!(h.num("min_distance", vec![arg(a.clone()), arg(b)]).abs() < 1e-9);
        assert!(matches!(
            h.call(
                "contains",
                vec![
                    arg(a.clone()),
                    arg(Value::Vec3([0.0, 0.0, 0.0], sloth_units::Dim::LENGTH))
                ]
            ),
            Value::Bool(true)
        ));
        assert!(matches!(
            h.call(
                "contains",
                vec![
                    arg(a.clone()),
                    arg(Value::Vec3([9.0, 0.0, 0.0], sloth_units::Dim::LENGTH))
                ]
            ),
            Value::Bool(false)
        ));
        let both = h.call("union", vec![arg(Value::List(vec![a.clone(), far]))]);
        assert!(matches!(
            h.call("component_count", vec![arg(both)]),
            Value::Int(2)
        ));
        let Value::Vec3(c, _) = h.call("center_of_mass", vec![arg(a)]) else {
            panic!("expected Vec3");
        };
        assert!(c.iter().all(|v| v.abs() < 1e-6));
    }
}
