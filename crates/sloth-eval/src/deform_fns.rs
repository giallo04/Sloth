// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-32: FFD, `warp` da funzione utente, armature e posa a scheletro.
//!
//! Il kernel (`Sdf::Ffd`, `Sdf::Skin`) e l'IR (`FieldFfd`, `FieldSkin`) ricevono solo dati:
//! qui si leggono gli argomenti, si costruisce il reticolo di offset (anche campionando la
//! funzione utente di `warp`, che vive nell'interprete) e si creano i nodi.
//!
//! Convenzioni:
//! - il reticolo FFD ha `n[0] x n[1] x n[2]` punti, x piu' lento e z piu' veloce;
//! - lo spostamento di un punto di controllo e' quello del punto del reticolo (interpolazione
//!   trilineare, costante fuori dal box `bounds`);
//! - una posa e' una trasformazione affine per osso, applicata ai punti vicini con peso funzione
//!   della distanza dal segmento osso (solo distanza, nessun peso "heat").

use crate::stdlib::{EvalArg, EvalContext, get_arg, resolve_field_solid};
use crate::value::Value;
use sloth_ir::{BoneData, Mat4, NodeId};
use sloth_units::Dim;
use std::collections::BTreeMap;

/// Reticolo di campionamento/controllo: box `[min, max]` e numero di punti per asse.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Lattice {
    pub min: [f64; 3],
    pub max: [f64; 3],
    pub n: [u32; 3],
}

impl Lattice {
    /// Coordinata (mm) del punto `i` dell'asse `axis`.
    pub(crate) fn coord(&self, axis: usize, i: u32) -> f64 {
        let steps = self.n[axis].saturating_sub(1).max(1) as f64;
        self.min[axis] + (self.max[axis] - self.min[axis]) * (f64::from(i) / steps)
    }
}

/// Un osso normalizzato: segmento a riposo `a`-`b` e nome opzionale.
#[derive(Debug, Clone)]
struct Bone {
    a: [f64; 3],
    b: [f64; 3],
    name: Option<String>,
}

const MAX_BONES: usize = 256;

fn len3(v: &Value, what: &str) -> Result<[f64; 3], String> {
    let a = v
        .as_vec3()
        .ok_or_else(|| format!("E4010: {what} expects a Vec3"))?;
    if let Some(d) = v.vec_dim() {
        if d == Dim::NUM && a.iter().any(|x| *x != 0.0) {
            return Err(format!(
                "E4012: {what} expects lengths with a unit, got bare numbers"
            ));
        }
        if d != Dim::NUM && d != Dim::LENGTH {
            return Err(format!(
                "E4010: {what} expects lengths, got a quantity of a different dimension"
            ));
        }
    }
    if a.iter().any(|x| !x.is_finite()) {
        return Err(format!("E5332: {what} must be finite"));
    }
    Ok(a)
}

fn length_vec(a: [f64; 3]) -> Value {
    Value::Vec3(a, Dim::LENGTH)
}

/// Campo di distanza del primo argomento (`Solid` o `Field`) e se l'origine era un campo.
fn target(
    args: &[EvalArg],
    ctx: &mut EvalContext<'_>,
    who: &str,
) -> Result<(NodeId, bool), String> {
    match get_arg(args, 0, "s") {
        Some(Value::Field(id)) => Ok((*id, true)),
        Some(Value::Solid(s)) => {
            let f = ctx
                .arena
                .field_from_solid(s.node)
                .map_err(|e| format!("E5332: {e}"))?;
            Ok((f, false))
        }
        Some(_) => Err(format!(
            "E4010: `s` of `{who}` expects a `Solid` or a `Field`"
        )),
        None => Err(format!("E5313: missing `s` in `{who}`")),
    }
}

/// Un campo resta campo; un solido viene rimesciato con `quality`/`cell`.
fn finish(
    args: &[EvalArg],
    ctx: &mut EvalContext<'_>,
    id: NodeId,
    is_field: bool,
) -> Result<Value, String> {
    if is_field {
        return Ok(Value::Field(id));
    }
    let quality = get_arg(args, usize::MAX, "quality");
    let explicit = get_arg(args, usize::MAX, "cell");
    resolve_field_solid(ctx, id, quality, explicit)
}

/// `bounds` come `BBox` oppure lista `[min, max]` di `Vec3`.
fn parse_bounds(v: &Value) -> Result<([f64; 3], [f64; 3]), String> {
    match v {
        Value::BBox(b) => Ok((b.min, b.max)),
        Value::List(items) if items.len() == 2 => {
            let lo = len3(&items[0], "`bounds[0]`")?;
            let hi = len3(&items[1], "`bounds[1]`")?;
            Ok((lo, hi))
        }
        _ => Err("E4010: `bounds` expects a BBox or a list [min, max] of Vec3".into()),
    }
}

/// Box del reticolo: `bounds` se dato, altrimenti l'estensione del campo sorgente.
fn bounds_or_extent(
    args: &[EvalArg],
    ctx: &mut EvalContext<'_>,
    field: NodeId,
) -> Result<([f64; 3], [f64; 3]), String> {
    match get_arg(args, usize::MAX, "bounds") {
        Some(v) => parse_bounds(v),
        None => {
            sloth_kernel::field::field_extent(ctx.arena, field).map_err(|e| format!("E5332: {e}"))
        }
    }
}

fn check_grid_size(n: [u32; 3]) -> Result<(), String> {
    if n.iter().any(|c| !(2..=32).contains(c)) {
        return Err("E5332: the lattice needs between 2 and 32 points on every axis".into());
    }
    Ok(())
}

/// `grid` di `warp`: un intero `n` (cubo) oppure una lista `[nx, ny, nz]`; default 5x5x5.
fn parse_grid_dims(v: Option<&Value>) -> Result<[u32; 3], String> {
    let Some(v) = v else {
        return Ok([5, 5, 5]);
    };
    let as_n = |x: &Value| -> Result<u32, String> {
        x.as_i64()
            .and_then(|i| u32::try_from(i).ok())
            .ok_or_else(|| "E4010: `grid` expects integers".to_string())
    };
    let n = match v {
        Value::Int(_) => {
            let k = as_n(v)?;
            [k, k, k]
        }
        Value::List(items) if items.len() == 3 => {
            [as_n(&items[0])?, as_n(&items[1])?, as_n(&items[2])?]
        }
        Value::Vec3(c, _) => [c[0] as u32, c[1] as u32, c[2] as u32],
        _ => return Err("E4010: `grid` expects an integer or a list [nx, ny, nz]".into()),
    };
    check_grid_size(n)?;
    Ok(n)
}

/// Lista annidata `[x][y][z]` di `Vec3` -> (`n`, offset in ordine x piu' lento).
fn parse_offset_grid(v: &Value) -> Result<([u32; 3], Vec<[f64; 3]>), String> {
    fn list<'a>(v: &'a Value, level: &str) -> Result<&'a [Value], String> {
        match v {
            Value::List(items) => Ok(items),
            _ => Err(format!(
                "E4010: `grid` expects a list of lists of lists of Vec3 ({level} level is not a list)"
            )),
        }
    }
    let xs = list(v, "outer")?;
    let nx = xs.len();
    let (mut ny, mut nz) = (0usize, 0usize);
    let mut offsets: Vec<[f64; 3]> = Vec::new();
    for (i, xv) in xs.iter().enumerate() {
        let ys = list(xv, "middle")?;
        if i == 0 {
            ny = ys.len();
        } else if ys.len() != ny {
            return Err("E5332: `grid` rows must all have the same length".into());
        }
        for (j, yv) in ys.iter().enumerate() {
            let zs = list(yv, "inner")?;
            if i == 0 && j == 0 {
                nz = zs.len();
            } else if zs.len() != nz {
                return Err("E5332: `grid` columns must all have the same length".into());
            }
            for zv in zs {
                offsets.push(len3(zv, "a `grid` entry")?);
            }
        }
    }
    let to_u32 = |k: usize| u32::try_from(k).unwrap_or(u32::MAX);
    let n = [to_u32(nx), to_u32(ny), to_u32(nz)];
    check_grid_size(n)?;
    Ok((n, offsets))
}

/// Crea il nodo FFD da un reticolo gia' risolto e rimescia se la sorgente era un solido.
pub(crate) fn apply_ffd(
    args: &[EvalArg],
    ctx: &mut EvalContext<'_>,
    lat: &Lattice,
    offsets: Vec<[f64; 3]>,
) -> Result<Value, String> {
    let (field, is_field) = target(args, ctx, "ffd")?;
    let id = ctx
        .arena
        .field_ffd(field, lat.min, lat.max, lat.n, offsets)
        .map_err(|e| format!("E5332: {e}"))?;
    finish(args, ctx, id, is_field)
}

/// `ffd(s, grid, bounds?, quality?, cell?)`.
pub(crate) fn eval_ffd(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let g = get_arg(args, 1, "grid").ok_or("E5313: missing `grid` in `ffd`")?;
    let (n, offsets) = parse_offset_grid(g)?;
    let (field, _) = target(args, ctx, "ffd")?;
    let (min, max) = bounds_or_extent(args, ctx, field)?;
    apply_ffd(args, ctx, &Lattice { min, max, n }, offsets)
}

/// Reticolo di campionamento di `warp` (box `bounds` o estensione della sorgente, `grid`).
pub(crate) fn warp_lattice(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Lattice, String> {
    let (field, _) = target(args, ctx, "warp")?;
    let (min, max) = bounds_or_extent(args, ctx, field)?;
    let n = parse_grid_dims(get_arg(args, usize::MAX, "grid"))?;
    Ok(Lattice { min, max, n })
}

/// Spostamento restituito dalla funzione utente di `warp`: un `Vec3` di lunghezze.
pub(crate) fn offset_from_value(v: &Value) -> Result<[f64; 3], String> {
    len3(
        v,
        "the function passed to `warp` must return a Vec3 of lengths; the result",
    )
}

fn bone_value(b: &Bone) -> Value {
    let mut rec = BTreeMap::new();
    rec.insert("a".to_string(), length_vec(b.a));
    rec.insert("b".to_string(), length_vec(b.b));
    if let Some(n) = &b.name {
        rec.insert("name".to_string(), Value::Str(n.clone()));
    }
    Value::Record(rec)
}

fn bone_from_record(rec: &BTreeMap<String, Value>) -> Result<Bone, String> {
    for k in rec.keys() {
        if !matches!(k.as_str(), "a" | "b" | "name") {
            return Err(format!(
                "E5311: unknown bone field `{k}` (expected `a`, `b`, `name`)"
            ));
        }
    }
    let a = len3(
        rec.get("a").ok_or("E5313: bone is missing field `a`")?,
        "bone field `a`",
    )?;
    let b = len3(
        rec.get("b").ok_or("E5313: bone is missing field `b`")?,
        "bone field `b`",
    )?;
    let name = match rec.get("name") {
        None => None,
        Some(Value::Str(s)) if !s.is_empty() => Some(s.clone()),
        Some(_) => return Err("E4010: bone field `name` expects a non-empty `Str`".into()),
    };
    Ok(Bone { a, b, name })
}

/// Normalizza `bones`: lista di record `{a, b, name?}`, lista di punti (catena di ossa fra punti
/// consecutivi) o il record prodotto da `armature`.
fn read_bones(v: &Value) -> Result<Vec<Bone>, String> {
    let items: &[Value] = match v {
        Value::Record(rec) => match rec.get("bones") {
            Some(Value::List(items)) => items,
            _ => return Err("E4010: an armature record needs a `bones` list".into()),
        },
        Value::List(items) => items,
        _ => return Err("E4010: `bones` expects a list of bones or points".into()),
    };
    if items.is_empty() {
        return Err("E5332: an armature needs at least one bone".into());
    }
    let all_records = items.iter().all(|i| matches!(i, Value::Record(_)));
    let all_points = items.iter().all(|i| !matches!(i, Value::Record(_)));
    let bones: Vec<Bone> = if all_records {
        items
            .iter()
            .map(|i| match i {
                Value::Record(r) => bone_from_record(r),
                _ => unreachable!("filtered above"),
            })
            .collect::<Result<_, _>>()?
    } else if all_points {
        if items.len() < 2 {
            return Err("E5332: a chain of points needs at least 2 points".into());
        }
        let pts: Vec<[f64; 3]> = items
            .iter()
            .map(|p| len3(p, "a joint point"))
            .collect::<Result<_, _>>()?;
        pts.windows(2)
            .map(|w| Bone {
                a: w[0],
                b: w[1],
                name: None,
            })
            .collect()
    } else {
        return Err("E4010: `bones` must be all records or all points, not a mix".into());
    };
    if bones.len() > MAX_BONES {
        return Err(format!("E5332: an armature has at most {MAX_BONES} bones"));
    }
    let mut seen = std::collections::BTreeSet::new();
    for b in &bones {
        if let Some(n) = &b.name
            && !seen.insert(n.clone())
        {
            return Err(format!("E5312: duplicate bone name `{n}`"));
        }
    }
    Ok(bones)
}

/// `armature(bones)`: valida lo scheletro e lo restituisce come record `{bones: [...]}`.
pub(crate) fn eval_armature(args: &[EvalArg]) -> Result<Value, String> {
    let v = get_arg(args, 0, "bones").ok_or("E5313: missing `bones` in `armature`")?;
    let bones = read_bones(v)?;
    let mut rec = BTreeMap::new();
    rec.insert(
        "bones".to_string(),
        Value::List(bones.iter().map(bone_value).collect()),
    );
    Ok(Value::Record(rec))
}

/// Rotazione `Rz * Ry * Rx` (stessa convenzione di `rotate`), 3x3 row-major.
fn rotation(angles: [f64; 3]) -> [[f64; 3]; 3] {
    let (sx, cx) = angles[0].sin_cos();
    let (sy, cy) = angles[1].sin_cos();
    let (sz, cz) = angles[2].sin_cos();
    [
        [cz * cy, cz * sy * sx - sz * cx, cz * sy * cx + sz * sx],
        [sz * cy, sz * sy * sx + cz * cx, sz * sy * cx - cz * sx],
        [-sy, cy * sx, cy * cx],
    ]
}

/// Trasformazione di un osso dal record `{rotate?, move?, pivot?}`: rotazione attorno a `pivot`
/// (default: l'inizio `a` dell'osso), poi traslazione `move`.
fn transform_of(t: &Value, default_pivot: [f64; 3]) -> Result<Mat4, String> {
    let Value::Record(rec) = t else {
        return Err("E4010: each pose entry expects a record `{rotate?, move?, pivot?}`".into());
    };
    for k in rec.keys() {
        if !matches!(k.as_str(), "rotate" | "move" | "pivot") {
            return Err(format!(
                "E5311: unknown pose field `{k}` (expected `rotate`, `move`, `pivot`)"
            ));
        }
    }
    let angles = match rec.get("rotate") {
        None => [0.0; 3],
        Some(v) => {
            let a = v
                .as_vec3()
                .ok_or("E4010: pose field `rotate` expects a Vec3 of angles")?;
            if let Some(d) = v.vec_dim()
                && d != Dim::ANGLE
                && !(d == Dim::NUM && a.iter().all(|x| *x == 0.0))
            {
                return Err("E4010: pose field `rotate` expects angles (e.g. 30deg)".into());
            }
            if a.iter().any(|x| !x.is_finite()) {
                return Err("E5332: pose field `rotate` must be finite".into());
            }
            a
        }
    };
    let mv = match rec.get("move") {
        None => [0.0; 3],
        Some(v) => len3(v, "pose field `move`")?,
    };
    let pivot = match rec.get("pivot") {
        None => default_pivot,
        Some(v) => len3(v, "pose field `pivot`")?,
    };
    let r = rotation(angles);
    let rp = [
        r[0][0] * pivot[0] + r[0][1] * pivot[1] + r[0][2] * pivot[2],
        r[1][0] * pivot[0] + r[1][1] * pivot[1] + r[1][2] * pivot[2],
        r[2][0] * pivot[0] + r[2][1] * pivot[1] + r[2][2] * pivot[2],
    ];
    let t3 = [
        mv[0] + pivot[0] - rp[0],
        mv[1] + pivot[1] - rp[1],
        mv[2] + pivot[2] - rp[2],
    ];
    Ok(Mat4([
        r[0][0], r[0][1], r[0][2], t3[0], //
        r[1][0], r[1][1], r[1][2], t3[1], //
        r[2][0], r[2][1], r[2][2], t3[2], //
        0.0, 0.0, 0.0, 1.0,
    ]))
}

/// Trasformazioni per osso: lista (una voce per osso, nell'ordine) oppure record `nome -> voce`
/// (le ossa non nominate restano a riposo).
fn read_pose(v: &Value, bones: &[Bone]) -> Result<Vec<Mat4>, String> {
    match v {
        Value::List(items) => {
            if items.len() != bones.len() {
                return Err(format!(
                    "E5332: the pose has {} entries but the armature has {} bones",
                    items.len(),
                    bones.len()
                ));
            }
            items
                .iter()
                .zip(bones)
                .map(|(t, b)| transform_of(t, b.a))
                .collect()
        }
        Value::Record(map) => {
            for k in map.keys() {
                if !bones.iter().any(|b| b.name.as_deref() == Some(k.as_str())) {
                    return Err(format!("E5332: the pose names an unknown bone `{k}`"));
                }
            }
            bones
                .iter()
                .map(|b| match b.name.as_ref().and_then(|n| map.get(n)) {
                    Some(t) => transform_of(t, b.a),
                    None => Ok(Mat4::IDENTITY),
                })
                .collect()
        }
        _ => {
            Err("E4010: `pose` expects a list of transforms or a record keyed by bone name".into())
        }
    }
}

/// Raggio di influenza di default: lunghezza media delle ossa (10 mm se tutte degeneri).
fn default_falloff(bones: &[Bone]) -> f64 {
    let total: f64 = bones
        .iter()
        .map(|b| {
            let d = [b.b[0] - b.a[0], b.b[1] - b.a[1], b.b[2] - b.a[2]];
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
        })
        .sum();
    let mean = total / bones.len() as f64;
    if mean > 1e-9 { mean } else { 10.0 }
}

/// `pose(s, arm, pose, falloff?, quality?, cell?)`.
pub(crate) fn eval_pose(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let (field, is_field) = target(args, ctx, "pose")?;
    let arm = get_arg(args, 1, "arm").ok_or("E5313: missing `arm` in `pose`")?;
    let bones = read_bones(arm)?;
    let pose_v = get_arg(args, 2, "pose").ok_or("E5313: missing `pose` in `pose`")?;
    let mats = read_pose(pose_v, &bones)?;
    let falloff = match get_arg(args, usize::MAX, "falloff") {
        None => default_falloff(&bones),
        Some(v) => {
            let f = v.as_f64().ok_or("E4010: `falloff` expects a length")?;
            if !(f.is_finite() && f > 0.0) {
                return Err("E5332: `falloff` must be finite and > 0".into());
            }
            f
        }
    };
    let data: Vec<BoneData> = bones
        .iter()
        .zip(mats)
        .map(|(b, m)| BoneData { a: b.a, b: b.b, m })
        .collect();
    let id = ctx
        .arena
        .field_skin(field, data, falloff)
        .map_err(|e| format!("E5332: {e}"))?;
    finish(args, ctx, id, is_field)
}
