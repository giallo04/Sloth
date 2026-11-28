//! Builtin solidi di M-25 (sotto-commit C2, gruppi D ed E): `trim`, `project`, `slice(Solid)`,
//! `rounded_box`, `chamfer_box`, `center_of_mass`, `component_count`, `contains`,
//! `overlap_volume`, `no_overlap`, `min_distance`.
//!
//! `call_builtin` instrada qui prima di `shape2_fns` e `core_fns`.

use crate::stdlib::{
    EvalArg, EvalContext, align_offset, auto_segments, eval_bbox, get_arg, req_f64, req_solid,
};
use crate::value::{FrameVal, SolidVal, Value, dot3, normalize3};
use forma_geom2::Region;
use forma_ir::{IrOp, Mat4, NodeId};
use forma_kernel::{Mesh, bounds, measure, region::realize_region};
use forma_units::Dim;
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
/// punta la normale (coerente con `examples/aereo.forma`: `normal: [0,-1,0]` tiene il dorso +Y).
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
    Ok(Value::Vec3([c.x, c.y, c.z], forma_units::Dim::LENGTH))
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stdlib::{ProcessParams, ToleranceRecord, call_builtin};
    use forma_ir::IrArena;
    use forma_kernel::FallbackMeshKernel;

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
                    arg(Value::Vec3(size, forma_units::Dim::LENGTH)),
                    named("align", Value::Str("center".into())),
                ],
            )
        }
        fn mv(&mut self, s: &Value, by: [f64; 3]) -> Value {
            self.call(
                "move",
                vec![
                    arg(s.clone()),
                    arg(Value::Vec3(by, forma_units::Dim::LENGTH)),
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
                arg(Value::Vec3([x, y, z], forma_units::Dim::LENGTH)),
                named(
                    "r",
                    Value::Qty {
                        value: r,
                        dim: forma_units::Dim::LENGTH,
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
                arg(Value::Vec3([x, y, z], forma_units::Dim::LENGTH)),
                named(
                    "c",
                    Value::Qty {
                        value: c,
                        dim: forma_units::Dim::LENGTH,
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
                    Value::Vec3([0.0, 0.0, 1.0], forma_units::Dim::LENGTH),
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
                        dim: forma_units::Dim::LENGTH,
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
                    arg(Value::Vec3([0.0, 0.0, 0.0], forma_units::Dim::LENGTH))
                ]
            ),
            Value::Bool(true)
        ));
        assert!(matches!(
            h.call(
                "contains",
                vec![
                    arg(a.clone()),
                    arg(Value::Vec3([9.0, 0.0, 0.0], forma_units::Dim::LENGTH))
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
