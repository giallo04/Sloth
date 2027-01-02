// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Libreria standard runtime di Sloth v1.2 (§9, §10.6, §11).

use crate::value::*;
use serde::Serialize;
use sloth_ir::{IrArena, Mat4, NodeId};
use sloth_kernel::GeometryKernel;
use sloth_typeck::SolidRole;
use sloth_units::Dim;
use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};

#[derive(Debug, Clone, Serialize)]
pub struct ToleranceRecord {
    pub nominal: f64,
    pub target: f64,
    pub gap: f64,
    pub hole_comp: f64,
    pub modeled: f64,
}

/// Metadati testuali e soglie di processo (per report e DFAM, §7.1, §7.8, §11.1).
#[derive(Debug, Clone)]
pub struct ProcessInfo {
    pub printer: String,
    pub material: String,
    pub nozzle: f64,
    pub layer: f64,
    pub quality: String,
    pub plate_gap: f64,
    pub build_volume: Option<[f64; 3]>,
    pub overhang_deg: Option<f64>,
    pub max_bridge: Option<f64>,
    pub min_wall: Option<f64>,
    pub max_colors: Option<u32>,
    pub supports_forbid: bool,
    pub bodies_single: bool,
}

impl Default for ProcessInfo {
    fn default() -> Self {
        Self {
            printer: "bambu-a1".to_string(),
            material: "pla".to_string(),
            nozzle: 0.4,
            layer: 0.2,
            quality: "standard".to_string(),
            plate_gap: 5.0,
            build_volume: None,
            overhang_deg: None,
            max_bridge: None,
            min_wall: None,
            max_colors: None,
            supports_forbid: false,
            bodies_single: true,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ProcessParams {
    pub sag: f64,
    pub hole_comp: f64,
    pub capability: f64,
    pub density_g_cm3: f64,
    pub fit_press: f64,
    pub fit_snug: f64,
    pub fit_slide: f64,
    pub fit_loose: f64,
    pub fit_free: f64,
}

impl Default for ProcessParams {
    fn default() -> Self {
        // Profilo standard PLA (§11.1)
        Self {
            sag: 0.02,
            hole_comp: 0.05,
            capability: 0.10,
            density_g_cm3: 1.24,
            fit_press: -0.05,
            fit_snug: 0.05,
            fit_slide: 0.15,
            fit_loose: 0.25,
            fit_free: 0.40,
        }
    }
}

impl ProcessParams {
    /// Profili predefiniti per materiale/processo (§11.1).
    pub fn for_material(name: &str) -> Option<Self> {
        //            sag    h_comp capab. density  [press, snug, slide, loose, free]
        let p = match name {
            "pla" => (0.02, 0.05, 0.10, 1.24, [-0.05, 0.05, 0.15, 0.25, 0.40]),
            "petg" => (0.02, 0.07, 0.12, 1.27, [-0.05, 0.06, 0.18, 0.28, 0.42]),
            "abs" => (0.02, 0.08, 0.15, 1.04, [-0.06, 0.07, 0.20, 0.30, 0.45]),
            "asa" => (0.02, 0.08, 0.15, 1.07, [-0.06, 0.07, 0.20, 0.30, 0.45]),
            "tpu" => (0.02, 0.10, 0.20, 1.21, [-0.10, 0.05, 0.25, 0.40, 0.60]),
            "resin" => (0.01, 0.03, 0.05, 1.10, [-0.03, 0.03, 0.10, 0.18, 0.30]),
            "cnc" => (0.005, 0.00, 0.02, 2.70, [-0.02, 0.02, 0.05, 0.10, 0.20]),
            _ => return None,
        };
        Some(Self {
            sag: p.0,
            hole_comp: p.1,
            capability: p.2,
            density_g_cm3: p.3,
            fit_press: p.4[0],
            fit_snug: p.4[1],
            fit_slide: p.4[2],
            fit_loose: p.4[3],
            fit_free: p.4[4],
        })
    }

    pub fn fit_gap(&self, kind: &str) -> Result<f64, String> {
        match kind {
            "none" => Ok(0.0),
            "press" => Ok(self.fit_press),
            "snug" => Ok(self.fit_snug),
            "slide" => Ok(self.fit_slide),
            "loose" => Ok(self.fit_loose),
            "free" => Ok(self.fit_free),
            other => Err(format!("unknown `Fit` value `{other}`")),
        }
    }
}

pub struct EvalContext<'a> {
    pub arena: &'a mut IrArena,
    pub kernel: &'a mut dyn GeometryKernel,
    pub process: &'a ProcessParams,
    pub tolerances: &'a mut Vec<ToleranceRecord>,
    /// Cartella del file .sloth (percorsi relativi di mesh).
    pub base_dir: Option<&'a std::path::Path>,
    pub max_triangles: usize,
    /// Limite di celle per `field_to_solid` (`LimitsConfig::max_cells`).
    pub max_cells: usize,
    pub field_anchors:
        &'a mut std::collections::BTreeMap<NodeId, std::collections::BTreeMap<String, FrameVal>>,
}

/// Calcolo automatico del numero di segmenti (§10.6).
pub fn auto_segments(radius: f64, sag: f64) -> u32 {
    if radius <= sag || radius <= 0.0 {
        return 12;
    }
    let ratio = (1.0 - sag / radius).clamp(-1.0, 1.0);
    let raw = (PI / ratio.acos()).ceil() as u32;
    let clamped = raw.clamp(12, 256);
    // Arrotonda per eccesso al multiplo di 4
    clamped.div_ceil(4) * 4
}

pub struct EvalArg {
    pub name: Option<String>,
    pub value: Value,
}

pub(crate) fn get_arg<'a>(args: &'a [EvalArg], pos: usize, name: &str) -> Option<&'a Value> {
    args.iter()
        .find(|a| a.name.as_deref() == Some(name))
        .map(|a| &a.value)
        .or_else(|| {
            args.iter()
                .filter(|a| a.name.is_none())
                .nth(pos)
                .map(|a| &a.value)
        })
}

pub(crate) fn req_f64(args: &[EvalArg], pos: usize, name: &str) -> Result<f64, String> {
    get_arg(args, pos, name)
        .and_then(Value::as_f64)
        .ok_or_else(|| format!("missing or invalid numeric argument `{name}`"))
}

pub(crate) fn req_solid<'a>(
    args: &'a [EvalArg],
    pos: usize,
    name: &str,
) -> Result<&'a SolidVal, String> {
    get_arg(args, pos, name)
        .and_then(Value::as_solid)
        .ok_or_else(|| format!("missing or invalid `Solid` argument `{name}`"))
}

fn get_diam_or_radius(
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
        (None, None) => Err("missing required diameter `d` or radius `r`".to_string()),
    }
}

pub(crate) fn resolve_fit_gap(args: &[EvalArg], proc: &ProcessParams) -> Result<f64, String> {
    let Some(val) = get_arg(args, usize::MAX, "fit") else {
        return Ok(0.0);
    };
    if let Some(s) = val.as_str() {
        proc.fit_gap(s)
    } else if let Some(len) = val.as_f64() {
        Ok(len)
    } else {
        Err("invalid `fit` argument".to_string())
    }
}

/// Calcola l'allineamento di una primitiva centrata nell'origine (§6.6).
pub(crate) fn align_offset(size: [f64; 3], align: &str) -> Result<[f64; 3], String> {
    let mut off = [0.0, 0.0, 0.0];
    let mut seen_x = false;
    let mut seen_y = false;
    let mut seen_z = false;

    for tok in align.split('-') {
        match tok {
            "center" => {}
            "left" => {
                if seen_x {
                    return Err("duplicate X anchor token".into());
                }
                seen_x = true;
                off[0] = size[0] * 0.5;
            }
            "right" => {
                if seen_x {
                    return Err("duplicate X anchor token".into());
                }
                seen_x = true;
                off[0] = -size[0] * 0.5;
            }
            "front" => {
                if seen_y {
                    return Err("duplicate Y anchor token".into());
                }
                seen_y = true;
                off[1] = size[1] * 0.5;
            }
            "back" => {
                if seen_y {
                    return Err("duplicate Y anchor token".into());
                }
                seen_y = true;
                off[1] = -size[1] * 0.5;
            }
            "bottom" => {
                if seen_z {
                    return Err("duplicate Z anchor token".into());
                }
                seen_z = true;
                off[2] = size[2] * 0.5;
            }
            "top" => {
                if seen_z {
                    return Err("duplicate Z anchor token".into());
                }
                seen_z = true;
                off[2] = -size[2] * 0.5;
            }
            other => return Err(format!("unknown anchor token `{other}`")),
        }
    }
    Ok(off)
}

/// Calcola il frame e se si tratta di un'ancora di faccia su un bbox (§6.6).
pub fn bbox_anchor_frame(b: &BBoxVal, name: &str) -> Result<(FrameVal, bool), String> {
    let mut origin = b.center;
    let mut non_center_axes = 0usize;
    let mut face_kind = "";
    let mut seen_x = false;
    let mut seen_y = false;
    let mut seen_z = false;

    for tok in name.split('-') {
        match tok {
            "center" => {}
            "left" => {
                if seen_x {
                    return Err("duplicate X axis in anchor".into());
                }
                seen_x = true;
                origin[0] = b.min[0];
                non_center_axes += 1;
                face_kind = "left";
            }
            "right" => {
                if seen_x {
                    return Err("duplicate X axis in anchor".into());
                }
                seen_x = true;
                origin[0] = b.max[0];
                non_center_axes += 1;
                face_kind = "right";
            }
            "front" => {
                if seen_y {
                    return Err("duplicate Y axis in anchor".into());
                }
                seen_y = true;
                origin[1] = b.min[1];
                non_center_axes += 1;
                face_kind = "front";
            }
            "back" => {
                if seen_y {
                    return Err("duplicate Y axis in anchor".into());
                }
                seen_y = true;
                origin[1] = b.max[1];
                non_center_axes += 1;
                face_kind = "back";
            }
            "bottom" => {
                if seen_z {
                    return Err("duplicate Z axis in anchor".into());
                }
                seen_z = true;
                origin[2] = b.min[2];
                non_center_axes += 1;
                face_kind = "bottom";
            }
            "top" => {
                if seen_z {
                    return Err("duplicate Z axis in anchor".into());
                }
                seen_z = true;
                origin[2] = b.max[2];
                non_center_axes += 1;
                face_kind = "top";
            }
            other => return Err(format!("unknown anchor token `{other}`")),
        }
    }

    if non_center_axes == 1 {
        let (x, y, z) = match face_kind {
            "top" => ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
            "bottom" => ([1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, -1.0]),
            "front" => ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]),
            "back" => ([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
            "right" => ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
            "left" => ([0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [-1.0, 0.0, 0.0]),
            _ => unreachable!(),
        };
        Ok((FrameVal { origin, x, y, z }, true))
    } else {
        Ok((
            FrameVal {
                origin,
                ..FrameVal::WORLD
            },
            false,
        ))
    }
}

pub fn eval_bbox(ctx: &mut EvalContext<'_>, node: NodeId) -> Result<BBoxVal, String> {
    let mesh = ctx
        .kernel
        .evaluate(ctx.arena, node)
        .map_err(|e| e.to_string())?;
    let aabb = mesh.aabb();
    let sz = aabb.size();
    let ct = aabb.center();
    Ok(BBoxVal {
        min: [aabb.min.x, aabb.min.y, aabb.min.z],
        max: [aabb.max.x, aabb.max.y, aabb.max.z],
        size: [sz.x, sz.y, sz.z],
        center: [ct.x, ct.y, ct.z],
    })
}

fn kind_accepts(kind: sloth_builtins::Kind, v: &Value) -> bool {
    use sloth_builtins::Kind as K;
    match kind {
        K::Any => true,
        K::BBox => matches!(v, Value::BBox(_)),
        K::Volume => matches!(v, Value::Qty { dim, .. } if *dim == sloth_units::Dim::VOLUME),
        K::Area => matches!(v, Value::Qty { dim, .. } if *dim == sloth_units::Dim::AREA),
        K::Mass => matches!(v, Value::Qty { dim, .. } if *dim == sloth_units::Dim::MASS),
        K::Bool => matches!(v, Value::Bool(_)),
        K::Int => matches!(v, Value::Int(_)),
        K::Num => matches!(v, Value::Int(_) | Value::Num(_)),
        K::Str => matches!(v, Value::Str(_)),
        K::Length | K::Angle => v.as_f64().is_some(),
        K::Vec2 => v.as_vec2().is_some(),
        K::Vec3 => v.as_vec3().is_some(),
        K::Shape2 => matches!(v, Value::Shape2(_)),
        K::Solid => matches!(v, Value::Solid(_)),
        K::Frame => matches!(v, Value::Frame(_)),
        K::List => matches!(v, Value::List(_) | Value::Vec2(..) | Value::Vec3(..)),
        K::LengthList => match v {
            Value::Vec2(..) | Value::Vec3(..) => true,
            Value::List(items) => items.iter().all(|i| i.as_f64().is_some()),
            _ => false,
        },
        K::ShapeList => match v {
            Value::List(items) => {
                items
                    .iter()
                    .all(|i| matches!(i, Value::Shape2(_) | Value::Solid(_)))
                    || (!items.is_empty() && items.iter().all(|i| matches!(i, Value::Field(_))))
            }
            _ => false,
        },
        K::Record => matches!(v, Value::Record(_)),
        K::Field => matches!(v, Value::Field(_)),
        K::Color => matches!(v, Value::Color(_)),
    }
}

/// Dimensione di un argomento `Length`/`Angle`: zero nudo ammesso, numero nudo = E4012.
fn dim_error(kind: sloth_builtins::Kind, v: &Value) -> Option<String> {
    use sloth_builtins::Kind as K;
    let (want, label) = match kind {
        K::Length => (sloth_units::Dim::LENGTH, "a length"),
        K::Angle => (sloth_units::Dim::ANGLE, "an angle"),
        K::LengthList => {
            return match v {
                Value::List(items) => items.iter().find_map(|it| dim_error(K::Length, it)),
                Value::Vec2(..) | Value::Vec3(..) => match v.vec_dim() {
                    Some(d) if d == sloth_units::Dim::NUM => {
                        Some("E4012: expected lengths with a unit, got bare numbers".into())
                    }
                    Some(d) if d != sloth_units::Dim::LENGTH => Some(
                        "E4010: expected lengths, got quantities of a different dimension".into(),
                    ),
                    _ => None,
                },
                _ => None,
            };
        }
        _ => return None,
    };
    match v {
        Value::Int(0) => None,
        Value::Num(n) if *n == 0.0 => None,
        Value::Int(_) | Value::Num(_) => Some(format!(
            "E4012: expected {label} with a unit, got a bare number"
        )),
        other => match other.as_dim() {
            Some(d) if d != want => Some(format!(
                "E4010: expected {label}, got a quantity of a different dimension"
            )),
            _ => None,
        },
    }
}

fn value_type_name(v: &Value) -> &'static str {
    match v {
        Value::Int(_) => "Int",
        Value::Num(_) => "Num",
        Value::Qty { .. } => "quantity",
        Value::Dim(_) => "Dim",
        Value::Bool(_) => "Bool",
        Value::Str(_) => "Str",
        Value::Shape2(_) => "Shape2",
        Value::Solid(_) => "Solid",
        Value::Frame(_) => "Frame",
        Value::BBox(_) => "BBox",
        Value::Vec2(..) => "Vec2",
        Value::Vec3(..) => "Vec3",
        Value::List(_) => "List",
        Value::Record(_) => "Record",
        Value::Fn(_) | Value::Builtin(_) => "function",
        Value::Path(_) => "Path",
        Value::Field(_) => "Field",
        Value::Color(_) => "Color",
        Value::Unit => "Unit",
    }
}

/// Rifiuto anticipato (M-36, attivo di default; `SLOTH_BIND_ENFORCE=0` lo disattiva): la chiamata
/// deve legarsi a una firma del registro prima di eseguire il builtin.
/// Controlli sui valori legati a una firma: tipo, dimensione, enumerati.
fn check_arg_values(
    name: &str,
    sig: &sloth_builtins::Sig,
    slots: &[Option<usize>],
    args: &[EvalArg],
) -> Result<(), String> {
    let Some(params) = sig.params else {
        return Ok(());
    };
    for (pi, p) in params.iter().enumerate() {
        let Some(Some(ai)) = slots.get(pi) else {
            continue;
        };
        let v = &args[*ai].value;
        if !kind_accepts(p.kind, v) {
            return Err(format!(
                "E4010: `{}` of `{name}` expects {:?}, got {}",
                p.name,
                p.kind,
                value_type_name(v)
            ));
        }
        if let Some(m) = dim_error(p.kind, v) {
            return Err(format!("{m} (`{}` of `{name}`)", p.name));
        }
        if let Some(s) = v.as_str() {
            sloth_builtins::check_value(name, p.name, s).map_err(|m| format!("E4013: {m}"))?;
        }
    }
    Ok(())
}

pub(crate) fn enforce_bind(name: &str, args: &[EvalArg]) -> Result<(), String> {
    if std::env::var_os("SLOTH_BIND_ENFORCE").is_some_and(|v| v == "0") {
        return Ok(());
    }
    let names: Vec<Option<&str>> = args.iter().map(|a| a.name.as_deref()).collect();
    let mut value_err: Option<String> = None;
    let mut bind_err: Option<sloth_builtins::BindError> = None;
    let mut sigs: Vec<&'static sloth_builtins::Sig> = sloth_builtins::find_all(name).collect();
    // `offset` e' un overload per tipo: la firma si sceglie dal primo argomento (M-36f).
    let offset_first = if name == "offset" {
        args.iter()
            .find(|a| matches!(a.name.as_deref(), None | Some("shape")))
    } else {
        None
    };
    if let Some(a) = offset_first {
        if matches!(a.value, Value::Solid(_))
            && args
                .iter()
                .any(|x| matches!(x.name.as_deref(), Some("join" | "miter_limit")))
        {
            return Err(
                "E5314: `join` and `miter_limit` apply to 2D profiles only; drop them when offsetting a solid"
                    .into(),
            );
        }
        let pick = sigs.iter().copied().find(|s| {
            s.params
                .and_then(|p| p.first())
                .is_some_and(|p0| kind_accepts(p0.kind, &a.value))
        });
        if let Some(s) = pick {
            sigs = vec![s];
        }
    }
    for sig in sigs {
        match sloth_builtins::bind_positions(sig, &names) {
            Ok(slots) => match check_arg_values(name, sig, &slots, args) {
                Ok(()) => return Ok(()),
                Err(e) => {
                    value_err.get_or_insert(e);
                }
            },
            Err(e) => {
                bind_err.get_or_insert(e);
            }
        }
    }
    if let Some(e) = value_err {
        return Err(e);
    }
    if let Some(e) = bind_err {
        let code = match &e {
            sloth_builtins::BindError::UnknownName { .. } => "E5311",
            sloth_builtins::BindError::Duplicate { .. } => "E5312",
            sloth_builtins::BindError::Missing { .. }
            | sloth_builtins::BindError::OneOf { given: 0, .. } => "E5313",
            sloth_builtins::BindError::OneOf { .. } => "E5314",
            sloth_builtins::BindError::TooManyPositional { .. } => "E5315",
        };
        return Err(format!("{code}: {e} in `{name}`"));
    }
    Ok(())
}
/// Risolve `quality`/`cell` in una cella, applica `max_cells` e crea il nodo `FToSolid`.
pub(crate) fn resolve_field_solid(
    ctx: &mut EvalContext<'_>,
    f: sloth_ir::NodeId,
    quality: Option<&Value>,
    explicit: Option<&Value>,
) -> Result<Value, String> {
    resolve_field_solid_opts(ctx, f, quality, explicit, None, None)
}

pub(crate) fn resolve_field_solid_opts(
    ctx: &mut EvalContext<'_>,
    f: sloth_ir::NodeId,
    quality: Option<&Value>,
    explicit: Option<&Value>,
    detail_arg: Option<&Value>,
    adaptive_arg: Option<&Value>,
) -> Result<Value, String> {
    if quality.is_some() && explicit.is_some() {
        return Err("E5314: give `quality` or `cell`, not both".into());
    }
    let (lo, hi) =
        sloth_kernel::field::field_extent(ctx.arena, f).map_err(|e| format!("E5332: {e}"))?;
    let span = (0..3).map(|i| hi[i] - lo[i]).fold(0.0_f64, f64::max);
    let cell = match explicit {
        Some(v) => v.as_f64().ok_or("E4010: `cell` expects a length")?,
        None => {
            let div = match quality.and_then(Value::as_str).unwrap_or("normal") {
                "draft" => 32.0,
                "normal" => 64.0,
                "fine" => 128.0,
                other => {
                    return Err(format!(
                        "E4013: unknown `quality` `{other}` (expected draft, normal or fine)"
                    ));
                }
            };
            span / div
        }
    };
    if !(cell.is_finite() && cell > 0.0) {
        return Err("E5332: field cell must be finite and > 0".into());
    }
    let mut detail_zones: Vec<(sloth_ir::NodeId, f64)> = Vec::new();
    if let Some(dv) = detail_arg {
        let items =
            match dv {
                Value::List(items) => items,
                _ => return Err(
                    "E4010: `detail` expects a list of `{ region: Field, cell: Length }` records"
                        .into(),
                ),
            };
        for item in items {
            let rec = match item {
                Value::Record(m) => m,
                _ => return Err(
                    "E4010: each `detail` entry must be a record `{ region: Field, cell: Length }`"
                        .into(),
                ),
            };
            let reg_id = match rec.get("region") {
                Some(Value::Field(id)) => *id,
                Some(_) => return Err("E4010: `detail.region` expects a `Field`".into()),
                None => return Err("E5313: `detail` record is missing `region`".into()),
            };
            let dcell = match rec.get("cell") {
                Some(v) => v.as_f64().ok_or("E4010: `detail.cell` expects a length")?,
                None => return Err("E5313: `detail` record is missing `cell`".into()),
            };
            if !(dcell.is_finite() && dcell > 0.0) {
                return Err("E5332: `detail.cell` must be finite and > 0".into());
            }
            detail_zones.push((reg_id, dcell));
        }
    }
    let adaptive_curvature = match adaptive_arg {
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err("E4010: `adaptive_curvature` expects a `Bool`".into()),
        None => false,
    };
    let mut cells: usize = 1;
    for i in 0..3 {
        let n = ((hi[i] - lo[i]) / cell).ceil().min(1.0e9) as usize + 3;
        cells = cells.saturating_mul(n);
    }
    if cells > ctx.max_cells {
        return Err(format!(
            "E5330: field grid needs about {cells} cells, the limit is {} (`max_cells`)",
            ctx.max_cells
        ));
    }
    let node = ctx
        .arena
        .field_to_solid_adaptive(f, cell, detail_zones, adaptive_curvature)
        .map_err(|e| format!("E5332: {e}"))?;
    Ok(Value::Solid(SolidVal::body(node)))
}

/// Campo di distanza del solido `s` (posizione 0).
fn source_field(ctx: &mut EvalContext<'_>, args: &[EvalArg]) -> Result<sloth_ir::NodeId, String> {
    let node = match get_arg(args, 0, "s") {
        Some(Value::Solid(s)) => s.node,
        Some(_) => return Err("E4010: `s` expects a `Solid`".into()),
        None => return Err("E5313: missing `s`".into()),
    };
    ctx.arena
        .field_from_solid(node)
        .map_err(|e| format!("E5332: {e}"))
}

fn grid_args(args: &[EvalArg]) -> (Option<&Value>, Option<&Value>) {
    (
        get_arg(args, usize::MAX, "quality"),
        get_arg(args, usize::MAX, "cell"),
    )
}

/// `grow`/`shrink`: `sign` = +1 espande, -1 restringe.
fn offset_solid(args: &[EvalArg], ctx: &mut EvalContext<'_>, sign: f64) -> Result<Value, String> {
    let by = req_f64(args, 1, "by")?;
    if !(by.is_finite() && by > 0.0) {
        return Err("E5332: `by` must be finite and > 0".into());
    }
    let src = source_field(ctx, args)?;
    let f = ctx
        .arena
        .field_offset(src, sign * by)
        .map_err(|e| format!("E5332: {e}"))?;
    let (quality, explicit) = grid_args(args);
    resolve_field_solid(ctx, f, quality, explicit)
}

/// Un passo di offset con ricalcolo della distanza (mesh intermedia).
fn offset_step(
    ctx: &mut EvalContext<'_>,
    solid: &Value,
    delta: f64,
    quality: Option<&Value>,
    explicit: Option<&Value>,
) -> Result<Value, String> {
    let Value::Solid(s) = solid else {
        return Err("E4010: `s` expects a `Solid`".into());
    };
    let src = ctx
        .arena
        .field_from_solid(s.node)
        .map_err(|e| format!("E5332: {e}"))?;
    let f = ctx
        .arena
        .field_offset(src, delta)
        .map_err(|e| format!("E5332: {e}"))?;
    resolve_field_solid(ctx, f, quality, explicit)
}

/// `fillet`: apertura (convex) o chiusura (concave) morfologica; ogni passo rimesha.
fn fillet_solid(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let r = req_f64(args, 1, "r")?;
    if !(r.is_finite() && r > 0.0) {
        return Err("E5332: `r` must be finite and > 0".into());
    }
    let kind = get_arg(args, usize::MAX, "kind")
        .and_then(Value::as_str)
        .unwrap_or("convex")
        .to_string();
    let steps: Vec<f64> = match kind.as_str() {
        "convex" => vec![-r, r],
        "concave" => vec![r, -r],
        "both" => vec![r, -r, -r, r],
        other => {
            return Err(format!(
                "E4013: unknown `kind` `{other}` (expected convex, concave or both)"
            ));
        }
    };
    let (quality, explicit) = grid_args(args);
    let sel = faces_selector(args)?;
    let edges_id = match get_arg(args, usize::MAX, "edges") {
        None => None,
        Some(Value::Field(eid)) => Some(*eid),
        Some(_) => return Err("E4010: `edges` expects the result of `edges(...)`".into()),
    };
    if edges_id.is_some() && sel.is_some() {
        return Err("E5314: pass either `edges` or `faces`, not both".into());
    }
    if edges_id.is_some() || sel.is_some() {
        return fillet_selective(args, ctx, r, &kind, edges_id, sel, quality, explicit);
    }
    let mut cur = match get_arg(args, 0, "s") {
        Some(v @ Value::Solid(_)) => v.clone(),
        Some(_) => return Err("E4010: `s` expects a `Solid`".into()),
        None => return Err("E5313: missing `s`".into()),
    };
    for d in steps {
        cur = offset_step(ctx, &cur, d, quality, explicit)?;
    }
    Ok(cur)
}

fn solid_node(v: &Value) -> Result<sloth_ir::NodeId, String> {
    match v {
        Value::Solid(s) => Ok(s.node),
        _ => Err("E4010: `s` expects a `Solid`".into()),
    }
}

fn fbool(
    ctx: &mut EvalContext<'_>,
    a: sloth_ir::NodeId,
    b: sloth_ir::NodeId,
    op: u8,
) -> Result<sloth_ir::NodeId, String> {
    ctx.arena
        .field_bool(a, b, op)
        .map_err(|e| format!("E5332: {e}"))
}

/// `angle`, `dir`, `kind` di `edges`: (coseno della soglia, dir, kind).
fn edge_select_args(args: &[EvalArg]) -> Result<(f64, u8, u8), String> {
    let angle = match get_arg(args, usize::MAX, "angle") {
        Some(v) => v.as_f64().ok_or("E4010: `angle` expects an angle")?,
        None => 30.0_f64 * std::f64::consts::PI / 180.0,
    };
    if !(angle.is_finite() && angle > 0.0 && angle < std::f64::consts::PI) {
        return Err("E5332: `angle` must be between 0 and 180deg".into());
    }
    let dir: u8 = match get_arg(args, usize::MAX, "dir")
        .and_then(Value::as_str)
        .unwrap_or("any")
    {
        "any" => 0,
        "x" => 1,
        "y" => 2,
        "z" => 3,
        other => {
            return Err(format!(
                "E4013: unknown `dir` `{other}` (expected any, x, y or z)"
            ));
        }
    };
    let kind: u8 = match get_arg(args, usize::MAX, "kind")
        .and_then(Value::as_str)
        .unwrap_or("any")
    {
        "any" => 0,
        "convex" => 1,
        "concave" => 2,
        other => {
            return Err(format!(
                "E4013: unknown `kind` `{other}` (expected any, convex or concave)"
            ));
        }
    };
    Ok((libm::cos(angle), dir, kind))
}

/// Filtro di posizione di `edges` (M-44b): `above`/`below` sono quote lungo `pos_axis`
/// (default z); uno spigolo e' scelto se sta interamente nell'intervallo.
fn edge_pos_args(args: &[EvalArg]) -> Result<Option<(u8, f64, f64)>, String> {
    let above = get_arg(args, usize::MAX, "above");
    let below = get_arg(args, usize::MAX, "below");
    let axis_arg = get_arg(args, usize::MAX, "pos_axis");
    if above.is_none() && below.is_none() {
        if axis_arg.is_some() {
            return Err("E5313: `pos_axis` needs `above` or `below`".into());
        }
        return Ok(None);
    }
    let axis: u8 = match axis_arg.map(Value::as_str) {
        None => 2,
        Some(Some("x")) => 0,
        Some(Some("y")) => 1,
        Some(Some("z")) => 2,
        _ => return Err("E4013: `pos_axis` must be \"x\", \"y\" or \"z\"".into()),
    };
    let bound = |v: Option<&Value>, name: &str, open: f64| -> Result<f64, String> {
        match v {
            None => Ok(open),
            Some(v) => v
                .as_f64()
                .filter(|x| x.is_finite())
                .ok_or_else(|| format!("E4010: `{name}` expects a length")),
        }
    };
    let lo = bound(above, "above", -1.0e30)?;
    let hi = bound(below, "below", 1.0e30)?;
    if lo > hi {
        return Err("E5332: `above` must not exceed `below`".into());
    }
    Ok(Some((axis, lo, hi)))
}

/// Box di selezione di `edges` (M-44c): `within_min`/`within_max` (`Vec3`); un lato mancante
/// resta aperto. Uno spigolo e' scelto se i suoi estremi stanno nel box.
fn edge_within_args(args: &[EvalArg]) -> Result<Option<[f64; 6]>, String> {
    let mn = get_arg(args, usize::MAX, "within_min");
    let mx = get_arg(args, usize::MAX, "within_max");
    if mn.is_none() && mx.is_none() {
        return Ok(None);
    }
    let rd = |v: Option<&Value>, name: &str, open: f64| -> Result<[f64; 3], String> {
        match v {
            None => Ok([open; 3]),
            Some(v) => v
                .as_vec3()
                .filter(|a| a.iter().all(|x| x.is_finite()))
                .ok_or_else(|| format!("E4010: `{name}` expects a `Vec3` of lengths")),
        }
    };
    let lo = rd(mn, "within_min", -1.0e30)?;
    let hi = rd(mx, "within_max", 1.0e30)?;
    if (0..3).any(|i| lo[i] > hi[i]) {
        return Err("E5332: `within_min` must not exceed `within_max`".into());
    }
    Ok(Some([lo[0], lo[1], lo[2], hi[0], hi[1], hi[2]]))
}

/// Box di selezione memorizzato in un nodo `FEdges`.
fn edge_within_of(ctx: &EvalContext<'_>, id: sloth_ir::NodeId) -> Option<[f64; 6]> {
    match &ctx.arena.get(id).op {
        sloth_ir::IrOp::FEdges { within, .. } => *within,
        _ => None,
    }
}

/// `faces(s, dir:, angle:, r:)`: regione dei triangoli con normale entro `angle` da `dir`.
fn faces_field(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let node = match get_arg(args, 0, "s") {
        Some(v) => solid_node(v)?,
        None => return Err("E5313: missing `s`".into()),
    };
    let angle = match get_arg(args, usize::MAX, "angle") {
        Some(v) => v.as_f64().ok_or("E4010: `angle` expects an angle")?,
        None => 30.0_f64 * std::f64::consts::PI / 180.0,
    };
    if !(angle.is_finite() && angle > 0.0 && angle < std::f64::consts::PI) {
        return Err("E5332: `angle` must be between 0 and 180deg".into());
    }
    let dir: u8 = match get_arg(args, usize::MAX, "dir")
        .and_then(Value::as_str)
        .unwrap_or("z")
    {
        "x" => 0,
        "y" => 1,
        "z" => 2,
        "-x" => 3,
        "-y" => 4,
        "-z" => 5,
        other => {
            return Err(format!(
                "E4013: unknown `dir` `{other}` (expected x, y, z, -x, -y or -z)"
            ));
        }
    };
    let r = match get_arg(args, usize::MAX, "r") {
        Some(v) => v.as_f64().ok_or("E4010: `r` expects a length")?,
        None => 1.0,
    };
    if !(r.is_finite() && r > 0.0) {
        return Err("E5332: `r` must be finite and > 0".into());
    }
    let id = ctx
        .arena
        .field_faces(node, libm::cos(angle), dir, r)
        .map_err(|e| format!("E5332: {e}"))?;
    Ok(Value::Field(id))
}

/// `faces:` di `fillet`/`chamfer`: un campo (di solito `faces(...)`).
fn faces_selector(args: &[EvalArg]) -> Result<Option<sloth_ir::NodeId>, String> {
    match get_arg(args, usize::MAX, "faces") {
        None => Ok(None),
        Some(Value::Field(id)) => Ok(Some(*id)),
        Some(_) => Err("E4010: `faces` expects a field, e.g. the result of `faces(...)`".into()),
    }
}

/// Filtro di posizione memorizzato in un nodo `FEdges`.
fn edge_pos_of(ctx: &EvalContext<'_>, id: sloth_ir::NodeId) -> Option<(u8, f64, f64)> {
    match &ctx.arena.get(id).op {
        sloth_ir::IrOp::FEdges { pos, .. } => *pos,
        _ => None,
    }
}
fn edge_params(
    ctx: &EvalContext<'_>,
    id: sloth_ir::NodeId,
) -> Result<(sloth_ir::NodeId, f64, u8, u8), String> {
    match &ctx.arena.get(id).op {
        sloth_ir::IrOp::FEdges {
            solid,
            cos_angle,
            dir,
            kind,
            ..
        } => Ok((*solid, *cos_angle, *dir, *kind)),
        _ => Err("E4010: `edges` expects the result of `edges(...)`".into()),
    }
}

/// `edges(s, angle:, dir:, kind:, r:)`: capsule di raggio `r` attorno agli spigoli vivi.
fn edges_field(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let node = match get_arg(args, 0, "s") {
        Some(v) => solid_node(v)?,
        None => return Err("E5313: missing `s`".into()),
    };
    let (cos, dir, kind) = edge_select_args(args)?;
    let pos = edge_pos_args(args)?;
    let within = edge_within_args(args)?;
    let r = match get_arg(args, usize::MAX, "r") {
        Some(v) => v.as_f64().ok_or("E4010: `r` expects a length")?,
        None => 1.0,
    };
    if !(r.is_finite() && r > 0.0) {
        return Err("E5332: `r` must be finite and > 0".into());
    }
    let id = ctx
        .arena
        .field_edges_within(node, cos, dir, kind, r, pos, within)
        .map_err(|e| format!("E5332: {e}"))?;
    Ok(Value::Field(id))
}

/// `fillet(..., edges:)`: il fillet globale vale solo dentro la regione degli spigoli scelti.
#[allow(clippy::too_many_arguments)]
fn fillet_selective(
    args: &[EvalArg],
    ctx: &mut EvalContext<'_>,
    r: f64,
    kind: &str,
    eid: Option<sloth_ir::NodeId>,
    on: Option<sloth_ir::NodeId>,
    quality: Option<&Value>,
    explicit: Option<&Value>,
) -> Result<Value, String> {
    let passes: &[bool] = match kind {
        "convex" => &[true],
        "concave" => &[false],
        "both" => &[true, false],
        other => {
            return Err(format!(
                "E4013: unknown `kind` `{other}` (expected convex, concave or both)"
            ));
        }
    };
    let src = match get_arg(args, 0, "s") {
        Some(v) => solid_node(v)?,
        None => return Err("E5313: missing `s`".into()),
    };
    // O2: un'unione o differenza di `edges(...)` è già la regione da raccordare.
    let composite = eid.filter(|e| matches!(ctx.arena.get(*e).op, sloth_ir::IrOp::FBool { .. }));
    let (esolid, cos, dir, ekind, pos, within) = match eid.filter(|_| composite.is_none()) {
        Some(e) => {
            let (s, c, d, k) = edge_params(ctx, e)?;
            (s, c, d, k, edge_pos_of(ctx, e), edge_within_of(ctx, e))
        }
        None => (
            src,
            libm::cos(30.0_f64 * std::f64::consts::PI / 180.0),
            0u8,
            0u8,
            None,
            None,
        ),
    };
    let region = match composite {
        Some(region) => region,
        None => ctx
            .arena
            .field_edges_on(esolid, cos, dir, ekind, 2.0 * r, pos, within, on)
            .map_err(|e| format!("E5332: {e}"))?,
    };
    let mut cur = match get_arg(args, 0, "s") {
        Some(v @ Value::Solid(_)) => v.clone(),
        Some(_) => return Err("E4010: `s` expects a `Solid`".into()),
        None => return Err("E5313: missing `s`".into()),
    };
    for &convex in passes {
        let steps = if convex { [-r, r] } else { [r, -r] };
        let mut global = cur.clone();
        for d in steps {
            global = offset_step(ctx, &global, d, quality, explicit)?;
        }
        let cur_node = solid_node(&cur)?;
        let glob_node = solid_node(&global)?;
        let fs = ctx
            .arena
            .field_from_solid(cur_node)
            .map_err(|e| format!("E5332: {e}"))?;
        let fm = ctx
            .arena
            .field_from_solid(glob_node)
            .map_err(|e| format!("E5332: {e}"))?;
        let f = if convex {
            let diff = fbool(ctx, fs, fm, 1)?;
            let removed = fbool(ctx, diff, region, 0)?;
            fbool(ctx, fs, removed, 1)?
        } else {
            let diff = fbool(ctx, fm, fs, 1)?;
            let added = fbool(ctx, diff, region, 0)?;
            fbool(ctx, fs, added, 2)?
        };
        cur = resolve_field_solid(ctx, f, quality, explicit)?;
    }
    Ok(cur)
}

/// `variable_fillet(s, r_start, r_end, from:, to:, axis:, edges:)`: fillet convesso con raggio
/// che varia linearmente da `r_start` a `r_end` fra le quote `from` e `to` lungo `axis`
/// (costante fuori dall'intervallo). Apertura morfologica a raggio variabile (M-54).
fn variable_fillet(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let src = match get_arg(args, 0, "s") {
        Some(v) => solid_node(v)?,
        None => return Err("E5313: missing `s`".into()),
    };
    let r0 = req_f64(args, 1, "r_start")?;
    let r1 = req_f64(args, 2, "r_end")?;
    if !(r0.is_finite() && r0 > 0.0 && r1.is_finite() && r1 > 0.0) {
        return Err("E5332: `r_start` and `r_end` must be finite and > 0".into());
    }
    let axis: u8 = match get_arg(args, usize::MAX, "axis")
        .and_then(Value::as_str)
        .unwrap_or("z")
    {
        "x" => 0,
        "y" => 1,
        "z" => 2,
        other => {
            return Err(format!(
                "E4013: unknown `axis` `{other}` (expected x, y or z)"
            ));
        }
    };
    let from_arg = get_arg(args, usize::MAX, "from").and_then(Value::as_f64);
    let to_arg = get_arg(args, usize::MAX, "to").and_then(Value::as_f64);
    let (z0, z1) = match (from_arg, to_arg) {
        (Some(a), Some(b)) => (a, b),
        _ => {
            let bb = eval_bbox(ctx, src)?;
            (
                from_arg.unwrap_or(bb.min[axis as usize]),
                to_arg.unwrap_or(bb.max[axis as usize]),
            )
        }
    };
    if !(z0.is_finite() && z1.is_finite()) || z0 == z1 {
        return Err("E5332: `from` and `to` must be finite and different".into());
    }
    let (quality, explicit) = grid_args(args);
    let (esolid, cos, dir, ekind, pos, within) = match get_arg(args, usize::MAX, "edges") {
        Some(Value::Field(eid)) => {
            let (s, c, d, k) = edge_params(ctx, *eid)?;
            (
                s,
                c,
                d,
                k,
                edge_pos_of(ctx, *eid),
                edge_within_of(ctx, *eid),
            )
        }
        Some(_) => return Err("E4010: `edges` expects the result of `edges(...)`".into()),
        None => (
            src,
            libm::cos(30.0_f64 * std::f64::consts::PI / 180.0),
            0u8,
            0u8,
            None,
            None,
        ),
    };
    let region = ctx
        .arena
        .field_edges_on(esolid, cos, dir, ekind, 2.0 * r0.max(r1), pos, within, None)
        .map_err(|e| format!("E5332: {e}"))?;
    let fs = ctx
        .arena
        .field_from_solid(src)
        .map_err(|e| format!("E5332: {e}"))?;
    // Erosione -> mesh -> nuovo SDF -> dilatazione: la distanza va ricalcolata dalla mesh
    // erosa, altrimenti offset(-r) e offset(+r) si annullano sul campo.
    let eroded = ctx
        .arena
        .field_var_offset(fs, -r0, -r1, axis, z0, z1)
        .map_err(|e| format!("E5332: {e}"))?;
    let eroded_solid = resolve_field_solid(ctx, eroded, quality, explicit)?;
    let eroded_node = solid_node(&eroded_solid)?;
    let eroded_field = ctx
        .arena
        .field_from_solid(eroded_node)
        .map_err(|e| format!("E5332: {e}"))?;
    let opened = ctx
        .arena
        .field_var_offset(eroded_field, r0, r1, axis, z0, z1)
        .map_err(|e| format!("E5332: {e}"))?;
    let diff = fbool(ctx, fs, opened, 1)?;
    let removed = fbool(ctx, diff, region, 0)?;
    let f = fbool(ctx, fs, removed, 1)?;
    resolve_field_solid(ctx, f, quality, explicit)
}

/// `chamfer(s, c, edges:)`: smusso piano di lato `c` sugli spigoli convessi vivi.
fn chamfer_solid(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let c = req_f64(args, 1, "c")?;
    if !(c.is_finite() && c > 0.0) {
        return Err("E5332: `c` must be finite and > 0".into());
    }
    let src = match get_arg(args, 0, "s") {
        Some(v) => solid_node(v)?,
        None => return Err("E5313: missing `s`".into()),
    };
    let sel = faces_selector(args)?;
    if sel.is_some() && get_arg(args, usize::MAX, "edges").is_some() {
        return Err("E5314: pass either `edges` or `faces`, not both".into());
    }
    let (esolid, cos, dir, pos, within) = match get_arg(args, usize::MAX, "edges") {
        Some(Value::Field(eid)) => {
            let (s, cs, d, _) = edge_params(ctx, *eid)?;
            (s, cs, d, edge_pos_of(ctx, *eid), edge_within_of(ctx, *eid))
        }
        Some(_) => return Err("E4010: `edges` expects the result of `edges(...)`".into()),
        None => (
            src,
            libm::cos(30.0_f64 * std::f64::consts::PI / 180.0),
            0u8,
            None,
            None,
        ),
    };
    let fs = ctx
        .arena
        .field_from_solid(src)
        .map_err(|e| format!("E5332: {e}"))?;
    let cut = ctx
        .arena
        .field_chamfer_on(esolid, cos, dir, c, pos, within, sel)
        .map_err(|e| format!("E5332: {e}"))?;
    let f = fbool(ctx, fs, cut, 1)?;
    let (quality, explicit) = grid_args(args);
    resolve_field_solid(ctx, f, quality, explicit)
}

/// `refine(s, max_edge)`: suddivide gli spigoli piu' lunghi di `max_edge` (identita' geometrica).
fn refine_solid(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let s = req_solid(args, 0, "s")?;
    let e = req_f64(args, 1, "max_edge")?;
    if !(e.is_finite() && e > 0.0) {
        return Err("E5332: `max_edge` must be finite and > 0".into());
    }
    let node = ctx
        .arena
        .refine(s.node, e)
        .map_err(|m| format!("E5332: {m}"))?;
    Ok(Value::Solid(SolidVal {
        node,
        role: s.role,
        anchors: s.anchors.clone(),
        print: s.print.clone(),
    }))
}

fn smooth_solid(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let s = req_solid(args, 0, "s")?;
    let iterations = match get_arg(args, usize::MAX, "iterations") {
        None => 10,
        Some(Value::Int(i)) => *i,
        Some(_) => return Err("E4010: `iterations` expects an integer".into()),
    };
    if !(1..=1000).contains(&iterations) {
        return Err("E5332: `iterations` must be between 1 and 1000".into());
    }
    let lambda = get_arg(args, usize::MAX, "lambda")
        .and_then(Value::as_f64)
        .unwrap_or(0.5);
    if !(lambda.is_finite() && lambda > 0.0 && lambda <= 1.0) {
        return Err("E5332: `lambda` must be in (0, 1]".into());
    }
    let taubin: u8 = match get_arg(args, usize::MAX, "method").and_then(Value::as_str) {
        None | Some("taubin") => 1,
        Some("laplace") => 0,
        Some(other) => {
            return Err(format!(
                "E4013: unknown `method` `{other}` (expected taubin or laplace)"
            ));
        }
    };
    let preserve_edges = get_arg(args, usize::MAX, "preserve_edges")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let angle = get_arg(args, usize::MAX, "angle")
        .and_then(Value::as_f64)
        .unwrap_or(30.0_f64.to_radians());
    if !(angle.is_finite() && angle > 0.0 && angle < std::f64::consts::PI) {
        return Err("E5332: `angle` must be in (0deg, 180deg)".into());
    }
    let node = ctx
        .arena
        .smooth_ex(
            s.node,
            iterations as u32,
            lambda,
            taubin,
            u8::from(preserve_edges),
            angle,
        )
        .map_err(|m| format!("E5332: {m}"))?;
    Ok(Value::Solid(SolidVal {
        node,
        role: s.role,
        anchors: s.anchors.clone(),
        print: s.print.clone(),
    }))
}

fn simplify_solid(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let s = req_solid(args, 0, "s")?;
    let tol = req_f64(args, 1, "tolerance")?;
    if !(tol.is_finite() && tol > 0.0) {
        return Err("E5332: `tolerance` must be finite and > 0".into());
    }
    let node = ctx
        .arena
        .simplify(s.node, tol)
        .map_err(|m| format!("E5332: {m}"))?;
    Ok(Value::Solid(SolidVal {
        node,
        role: s.role,
        anchors: s.anchors.clone(),
        print: s.print.clone(),
    }))
}

/// `remesh`: ricampiona il solido su una griglia regolare (campo di distanza e ritorno).
fn remesh_solid(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let src = source_field(ctx, args)?;
    let (quality, explicit) = grid_args(args);
    resolve_field_solid(ctx, src, quality, explicit)
}
fn lattice_solid(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let period = req_f64(args, 1, "period")?;
    let thickness = req_f64(args, 2, "thickness")?;
    if !(period.is_finite() && period > 0.0 && thickness.is_finite() && thickness > 0.0) {
        return Err("E5332: `period` and `thickness` must be finite and > 0".into());
    }
    let kind = match get_arg(args, usize::MAX, "kind") {
        None => 0,
        Some(v) => match v.as_str() {
            Some("gyroid") => 0,
            Some("schwarz-p") => 1,
            Some("diamond") => 2,
            _ => {
                return Err(
                    "E4013: `kind` must be \"gyroid\", \"schwarz-p\" or \"diamond\"".into(),
                );
            }
        },
    };
    let src = source_field(ctx, args)?;
    let f = match get_arg(args, usize::MAX, "thickness_end") {
        None => {
            for n in ["grade_axis", "grade_from", "grade_to"] {
                if get_arg(args, usize::MAX, n).is_some() {
                    return Err(format!("E5313: `{n}` needs `thickness_end`"));
                }
            }
            ctx.arena.field_lattice_kind(src, period, thickness, kind)
        }
        Some(v) => {
            let t1 = v
                .as_f64()
                .ok_or("E4010: `thickness_end` expects a length")?;
            let axis = axis_named(args, "grade_axis", 2)?;
            let z0 = get_arg(args, usize::MAX, "grade_from")
                .and_then(Value::as_f64)
                .ok_or("E5313: `thickness_end` needs `grade_from` and `grade_to`")?;
            let z1 = get_arg(args, usize::MAX, "grade_to")
                .and_then(Value::as_f64)
                .ok_or("E5313: `thickness_end` needs `grade_from` and `grade_to`")?;
            ctx.arena
                .field_lattice_grad(src, period, [thickness, t1], axis, [z0, z1], kind)
        }
    }
    .map_err(|e| format!("E5332: {e}"))?;
    let (quality, explicit) = grid_args(args);
    resolve_field_solid(ctx, f, quality, explicit)
}

/// Asse testuale ("x", "y", "z") di un parametro con nome; `default` se assente.
fn axis_named(args: &[EvalArg], name: &str, default: u8) -> Result<u8, String> {
    match get_arg(args, usize::MAX, name) {
        None => Ok(default),
        Some(v) => match v.as_str() {
            Some("x") => Ok(0),
            Some("y") => Ok(1),
            Some("z") => Ok(2),
            _ => Err(format!("E4013: `{name}` must be \"x\", \"y\" or \"z\"")),
        },
    }
}
fn warp_over(
    args: &[EvalArg],
    ctx: &mut EvalContext<'_>,
    src: sloth_ir::NodeId,
    axis: u8,
) -> Result<f64, String> {
    if get_arg(args, 2, "over").is_none() {
        let (lo, hi) =
            sloth_kernel::field::field_extent(ctx.arena, src).map_err(|e| format!("E5332: {e}"))?;
        let extent = hi[axis as usize] - lo[axis as usize];
        if extent.is_finite() && extent > 1e-6 {
            return Ok(extent);
        }
        return Err("E5332: cannot infer `over` from zero-extent shape".into());
    }
    let over = req_f64(args, 2, "over")?;
    if !(over.is_finite() && over > 0.0) {
        return Err("E5332: `over` must be finite and > 0".into());
    }
    Ok(over)
}

/// Centro del warp (M-32b): `center: [x, y, z]` oppure `center: "auto"` (centro del bbox).
fn warp_center(
    args: &[EvalArg],
    ctx: &mut EvalContext<'_>,
    src: sloth_ir::NodeId,
) -> Result<Option<[f64; 3]>, String> {
    let Some(v) = get_arg(args, usize::MAX, "center") else {
        return Ok(None);
    };
    if let Some(s) = v.as_str() {
        if s != "auto" {
            return Err(format!(
                "E4013: `center` must be \"auto\" or a Vec3, got `{s}`"
            ));
        }
        let (lo, hi) =
            sloth_kernel::field::field_extent(ctx.arena, src).map_err(|e| format!("E5332: {e}"))?;
        let c: [f64; 3] = std::array::from_fn(|i| 0.5 * (lo[i] + hi[i]));
        return Ok(Some(c));
    }
    match v.as_vec3() {
        Some(c) => Ok(Some(c)),
        None => Err("E4010: `center` expects a Vec3 or \"auto\"".into()),
    }
}

/// `twist`, `taper`, `bend`, `draft`, `shear`, `wave` su un `Solid` e le versioni `f_*` su un
/// `Field` (M-32, M-32b, M-44e).
fn warp_call(name: &str, args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let first_field = match get_arg(args, 0, "s") {
        Some(Value::Field(id)) => Some(*id),
        _ => None,
    };
    let on_field = first_field.is_some();
    let base = name;
    let src0 = if let Some(id) = first_field {
        id
    } else {
        source_field(ctx, args)?
    };
    let center = warp_center(args, ctx, src0)?;
    let cv = center.unwrap_or([0.0; 3]);
    let src = if center.is_some() {
        ctx.arena
            .field_translate(src0, [-cv[0], -cv[1], -cv[2]])
            .map_err(|e| format!("E5332: {e}"))?
    } else {
        src0
    };
    let axis = axis_named(args, "axis", 2)?;
    let other: u8 = if axis == 0 { 1 } else { 0 };
    let (kind, k, c, axis2): (u8, f64, f64, u8) = match base {
        "twist" => {
            let angle = req_f64(args, 1, "angle")?;
            let over = warp_over(args, ctx, src0, axis)?;
            if !angle.is_finite() {
                return Err("E5332: `angle` must be finite".into());
            }
            (0, angle / over, 0.0, 0)
        }
        "taper" => {
            let scale_end = req_f64(args, 1, "scale_end")?;
            let over = warp_over(args, ctx, src0, axis)?;
            if !(scale_end.is_finite() && scale_end > 0.0) {
                return Err("E5332: `scale_end` must be finite and > 0".into());
            }
            (1, (scale_end - 1.0) / over, 0.0, 0)
        }
        "bend" => {
            let angle = req_f64(args, 1, "angle")?;
            let over = warp_over(args, ctx, src0, axis)?;
            if !angle.is_finite() {
                return Err("E5332: `angle` must be finite".into());
            }
            let axis2 = axis_named(args, "toward", other)?;
            if axis2 == axis {
                return Err("E5332: `toward` must differ from `axis`".into());
            }
            (2, angle / over, 0.0, axis2)
        }
        "shear" => {
            let angle = req_f64(args, 1, "angle")?;
            if !(angle.is_finite() && angle.abs() < 1.39) {
                return Err("E5332: `angle` must be finite and within +-79deg".into());
            }
            let along = axis_named(args, "along", other)?;
            if along == axis {
                return Err("E5332: `along` must differ from `axis`".into());
            }
            (4, libm::tan(angle), 0.0, along)
        }
        "wave" => {
            let amp = req_f64(args, 1, "amp")?;
            let period = req_f64(args, 2, "period")?;
            if !(amp.is_finite() && period.is_finite() && period > 0.0) {
                return Err("E5332: `amp` must be finite and `period` > 0".into());
            }
            let along = axis_named(args, "along", other)?;
            if along == axis {
                return Err("E5332: `along` must differ from `axis`".into());
            }
            (5, amp, period, along)
        }
        "draft" => {
            let angle = req_f64(args, 1, "angle")?;
            if !(angle.is_finite() && angle.abs() < 1.39) {
                return Err("E5332: `angle` must be finite and within +-79deg".into());
            }
            let pivot = match get_arg(args, usize::MAX, "pivot").and_then(Value::as_f64) {
                Some(v) => v,
                None => {
                    let (lo, _) = sloth_kernel::field::field_extent(ctx.arena, src0)
                        .map_err(|e| format!("E5332: {e}"))?;
                    lo[axis as usize]
                }
            };
            (3, libm::tan(angle), pivot - cv[axis as usize], 0)
        }
        other => return Err(format!("E4010: unknown warp `{other}`")),
    };
    let mut id = ctx
        .arena
        .field_warp(src, kind, axis, axis2, k, c)
        .map_err(|e| format!("E5332: {e}"))?;
    if center.is_some() {
        id = ctx
            .arena
            .field_translate(id, cv)
            .map_err(|e| format!("E5332: {e}"))?;
    }
    if on_field {
        return Ok(Value::Field(id));
    }
    let (quality, explicit) = grid_args(args);
    resolve_field_solid(ctx, id, quality, explicit)
}
fn displace_solid(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let amp = req_f64(args, 1, "amp")?;
    let scale = req_f64(args, 2, "scale")?;
    let seed = match get_arg(args, 3, "seed") {
        Some(Value::Int(i)) => *i,
        Some(_) => return Err("E4010: `seed` expects an integer".into()),
        None => return Err("E5313: missing `seed`".into()),
    };
    if !(amp.is_finite() && amp >= 0.0 && scale.is_finite() && scale > 0.0) {
        return Err("E5332: `amp` must be >= 0 and `scale` > 0".into());
    }
    let src = source_field(ctx, args)?;
    let f = ctx
        .arena
        .field_displace(src, amp, scale, seed)
        .map_err(|e| format!("E5332: {e}"))?;
    let (quality, explicit) = grid_args(args);
    resolve_field_solid(ctx, f, quality, explicit)
}

/// `hollow(method: "offset")`: parete uniforme di spessore `wall` per qualsiasi sloth.
pub(crate) fn hollow_offset(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let open = get_arg(args, 2, "open")
        .and_then(Value::as_str)
        .unwrap_or("none")
        .to_string();
    if !matches!(open.as_str(), "none" | "top" | "bottom") {
        return Err(format!(
            "E4013: `open` must be none, top or bottom, got `{open}`"
        ));
    }
    let wall = req_f64(args, 1, "wall")?;
    if !(wall.is_finite() && wall > 0.0) {
        return Err("E5332: `wall` must be finite and > 0".into());
    }
    let src = source_field(ctx, args)?;
    let shell = ctx
        .arena
        .field_shell(src, wall)
        .map_err(|e| format!("E5332: {e}"))?;
    let f = if open == "none" {
        shell
    } else {
        // Apertura: via la parte della parete oltre il piano `zmax - wall` (top) o
        // `zmin + wall` (bottom); i lati si accorciano di `wall` rispetto a method "bbox".
        let s = req_solid(args, 0, "s")?;
        let bb = eval_bbox(ctx, s.node)?;
        let (nz, off) = if open == "top" {
            let zc = bb.max[2] - wall;
            if zc <= bb.min[2] {
                return Err("E5314: `wall` is too large to open the shell at the top".into());
            }
            (-1.0, -zc)
        } else {
            let zc = bb.min[2] + wall;
            if zc >= bb.max[2] {
                return Err("E5314: `wall` is too large to open the shell at the bottom".into());
            }
            (1.0, zc)
        };
        let plane = ctx
            .arena
            .field_prim(4, 0, [0.0, 0.0, nz, off, 0.0, 0.0, 0.0])
            .map_err(|e| format!("E5332: {e}"))?;
        fbool(ctx, shell, plane, 1)?
    };
    let (quality, explicit) = grid_args(args);
    resolve_field_solid(ctx, f, quality, explicit)
}

/// `thicken(s, t, side: "outer"|"inner"|"both")`: fascia di spessore `t` lungo la superficie.
/// `inner` = guscio interno (come la parete di `hollow(method: "offset")`);
/// `outer` = solo lo strato aggiunto fuori dalla superficie (`grow` meno il solido).
pub(crate) fn thicken_solid(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let t = req_f64(args, 1, "t")?;
    if !(t.is_finite() && t > 0.0) {
        return Err("E5332: `t` must be finite and > 0".into());
    }
    let side = get_arg(args, usize::MAX, "side")
        .and_then(Value::as_str)
        .unwrap_or("outer")
        .to_string();
    let src = source_field(ctx, args)?;
    let base = match side.as_str() {
        "inner" => src,
        "both" => ctx
            .arena
            .field_offset(src, t * 0.5)
            .map_err(|e| format!("E5332: {e}"))?,
        "outer" => ctx
            .arena
            .field_offset(src, t)
            .map_err(|e| format!("E5332: {e}"))?,
        other => {
            return Err(format!(
                "E4013: unknown `side` `{other}` (expected outer, inner or both)"
            ));
        }
    };
    let f = ctx
        .arena
        .field_shell(base, t)
        .map_err(|e| format!("E5332: {e}"))?;
    let (quality, explicit) = grid_args(args);
    resolve_field_solid(ctx, f, quality, explicit)
}

/// `offset(solido, delta)`: `delta > 0` come `grow`, `delta < 0` come `shrink`, `0` = identita'.
pub(crate) fn offset_solid_signed(
    args: &[EvalArg],
    ctx: &mut EvalContext<'_>,
) -> Result<Value, String> {
    if get_arg(args, 2, "join").is_some() || get_arg(args, usize::MAX, "miter_limit").is_some() {
        return Err(
            "E5314: `join` and `miter_limit` apply to 2D profiles only; drop them when offsetting a solid"
                .into(),
        );
    }
    let delta = req_f64(args, 1, "delta")?;
    if !delta.is_finite() {
        return Err("E5332: `delta` must be finite".into());
    }
    let s = match get_arg(args, 0, "shape") {
        Some(Value::Solid(s)) => s.clone(),
        _ => return Err("E4010: `shape` expects a `Solid`".into()),
    };
    if delta.abs() <= 1e-12 {
        return Ok(Value::Solid(s));
    }
    let src = ctx
        .arena
        .field_from_solid(s.node)
        .map_err(|e| format!("E5332: {e}"))?;
    let f = ctx
        .arena
        .field_offset(src, delta)
        .map_err(|e| format!("E5332: {e}"))?;
    let (quality, explicit) = grid_args(args);
    resolve_field_solid(ctx, f, quality, explicit)
}

fn color_channel(
    args: &[EvalArg],
    pos: usize,
    name: &str,
    default: Option<i64>,
) -> Result<u32, String> {
    match get_arg(args, pos, name) {
        Some(Value::Int(i)) if (0..=255).contains(i) => Ok(*i as u32),
        Some(Value::Int(i)) => Err(format!("E5340: `{name}` must be in 0..=255, got {i}")),
        Some(_) => Err(format!("E4010: `{name}` expects an `Int`")),
        None => default
            .map(|d| d as u32)
            .ok_or_else(|| format!("E5313: missing `{name}`")),
    }
}

/// `#RRGGBB` o `#RRGGBBAA` (un solo formato) -> `0xRRGGBBAA`.
fn parse_hex_color(s: &str) -> Result<u32, String> {
    let bad = || format!("E5341: invalid color `{s}`, expected \"#RRGGBB\" or \"#RRGGBBAA\"");
    let digits = s.strip_prefix('#').ok_or_else(bad)?;
    if !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(bad());
    }
    match digits.len() {
        6 => u32::from_str_radix(digits, 16)
            .map(|v| (v << 8) | 0xFF)
            .map_err(|_| bad()),
        8 => u32::from_str_radix(digits, 16).map_err(|_| bad()),
        _ => Err(bad()),
    }
}

fn req_color(args: &[EvalArg], pos: usize, name: &str) -> Result<u32, String> {
    match get_arg(args, pos, name) {
        Some(Value::Color(c)) => Ok(*c),
        Some(_) => Err(format!("E4010: `{name}` expects a `Color`")),
        None => Err(format!("E5313: missing `{name}`")),
    }
}

/// Interpolazione per canale in sRGB: solo operazioni IEEE esatte, arrotondamento
/// half-up a 8 bit (deterministico fra piattaforme).
fn mix_colors(a: u32, b: u32, t: f64) -> u32 {
    let mut out = 0u32;
    for shift in [24u32, 16, 8, 0] {
        let x = ((a >> shift) & 0xFF) as f64;
        let y = ((b >> shift) & 0xFF) as f64;
        let v = x + (y - x) * t;
        out |= (((v + 0.5).floor()) as u32) << shift;
    }
    out
}

/// Asse di cilindro e toro (M-48a): "x", "y" o "z" (default "z").
fn field_axis(args: &[EvalArg]) -> Result<u8, String> {
    match get_arg(args, usize::MAX, "axis") {
        None => Ok(2),
        Some(v) => match v.as_str() {
            Some("x") => Ok(0),
            Some("y") => Ok(1),
            Some("z") => Ok(2),
            _ => Err("E4013: `axis` must be \"x\", \"y\" or \"z\"".into()),
        },
    }
}

/// Matrice di specchio attorno al piano `normale . p = offset` (M-45a).
fn mirror_mat(normal: [f64; 3], offset: f64) -> Result<Mat4, &'static str> {
    let m = mat4_mirror(normal)?;
    if offset == 0.0 {
        return Ok(m);
    }
    let len = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
    let p = [
        normal[0] / len * offset + 0.0,
        normal[1] / len * offset + 0.0,
        normal[2] / len * offset + 0.0,
    ];
    Ok(Mat4::translation(p[0], p[1], p[2])
        .mul(&m)
        .mul(&Mat4::translation(-p[0] + 0.0, -p[1] + 0.0, -p[2] + 0.0)))
}
fn req_field(args: &[EvalArg], pos: usize, name: &str) -> Result<sloth_ir::NodeId, String> {
    match get_arg(args, pos, name) {
        Some(Value::Field(id)) => Ok(*id),
        Some(_) => Err(format!("E4010: `{name}` expects a `Field`")),
        None => Err(format!("E5313: missing `{name}`")),
    }
}

fn mat4_to_euler_xyz_and_translation(m: &Mat4) -> ([f64; 3], [f64; 3]) {
    let d = &m.0;
    let t = [d[3], d[7], d[11]];
    let sy = (-d[8]).clamp(-1.0, 1.0);
    let ry = sy.asin();
    let cy = ry.cos();
    let (rx, rz) = if cy.abs() > 1e-6 {
        (d[9].atan2(d[10]), d[4].atan2(d[0]))
    } else {
        ((-d[6]).atan2(d[5]), 0.0)
    };
    ([rx, ry, rz], t)
}

pub(crate) fn apply_mat4_to_field(
    ctx: &mut EvalContext<'_>,
    id: NodeId,
    mat: &Mat4,
) -> Result<NodeId, String> {
    let (angles, trans) = mat4_to_euler_xyz_and_translation(mat);
    let mut cur = id;
    if angles[0].abs() > 1e-12 || angles[1].abs() > 1e-12 || angles[2].abs() > 1e-12 {
        cur = ctx
            .arena
            .field_rotate(cur, angles)
            .map_err(|e| format!("E5332: {e}"))?;
    }
    if trans[0].abs() > 1e-12 || trans[1].abs() > 1e-12 || trans[2].abs() > 1e-12 {
        cur = ctx
            .arena
            .field_translate(cur, trans)
            .map_err(|e| format!("E5332: {e}"))?;
    }
    if cur == id {
        cur = ctx
            .arena
            .field_translate(cur, [0.0, 0.0, 0.0])
            .map_err(|e| format!("E5332: {e}"))?;
    }
    propagate_field_anchors(ctx, id, cur, Some(mat));
    Ok(cur)
}

fn propagate_field_anchors(
    ctx: &mut EvalContext<'_>,
    src: NodeId,
    dst: NodeId,
    mat: Option<&Mat4>,
) {
    if let Some(existing) = ctx.field_anchors.get(&src).cloned() {
        let transformed = match mat {
            Some(m) => existing
                .into_iter()
                .map(|(k, fr)| (k, fr.transform(m)))
                .collect(),
            None => existing,
        };
        ctx.field_anchors.insert(dst, transformed);
    }
}

fn field_bbox_val(ctx: &EvalContext<'_>, id: NodeId) -> Result<BBoxVal, String> {
    let (lo, hi) =
        sloth_kernel::field::field_extent(ctx.arena, id).map_err(|e| format!("E5332: {e}"))?;
    Ok(BBoxVal {
        min: lo,
        max: hi,
        size: std::array::from_fn(|i| hi[i] - lo[i]),
        center: std::array::from_fn(|i| 0.5 * (lo[i] + hi[i])),
    })
}

fn field_anchor_frame(
    ctx: &EvalContext<'_>,
    id: NodeId,
    aname: &str,
) -> Result<(FrameVal, bool), String> {
    if let Some(map) = ctx.field_anchors.get(&id)
        && let Some(custom) = map.get(aname)
    {
        return Ok((*custom, true));
    }
    let bb = field_bbox_val(ctx, id)?;
    bbox_anchor_frame(&bb, aname).map_err(|e| {
        let named: std::collections::BTreeMap<String, FrameVal> = ctx
            .field_anchors
            .get(&id)
            .map(|m| m.iter().map(|(k, v)| (k.clone(), *v)).collect())
            .unwrap_or_default();
        with_anchor_hint(e, &named)
    })
}

fn apply_mat4_to_value(
    ctx: &mut EvalContext<'_>,
    val: &Value,
    mat: &Mat4,
    who: &str,
) -> Result<Value, String> {
    match val {
        Value::Field(fid) => Ok(Value::Field(apply_mat4_to_field(ctx, *fid, mat)?)),
        Value::Solid(s) => {
            let node = ctx.arena.transform(s.node, *mat);
            Ok(Value::Solid(s.transformed(node, mat)))
        }
        _ => Err(format!("E4010: `{who}` expects a `Solid` or `Field`")),
    }
}

fn value_bbox_val(ctx: &mut EvalContext<'_>, val: &Value, who: &str) -> Result<BBoxVal, String> {
    match val {
        Value::Field(fid) => field_bbox_val(ctx, *fid),
        Value::Solid(s) => eval_bbox(ctx, s.node),
        _ => Err(format!("E4010: `{who}` expects a `Solid` or `Field`")),
    }
}

fn resolve_value_anchor(
    ctx: &mut EvalContext<'_>,
    val: &Value,
    aname: &str,
    who: &str,
) -> Result<(FrameVal, bool), String> {
    match val {
        Value::Field(fid) => field_anchor_frame(ctx, *fid, aname),
        Value::Solid(s) => {
            if let Some(custom) = s.anchors.get(aname) {
                return Ok((*custom, true));
            }
            let bb = eval_bbox(ctx, s.node)?;
            bbox_anchor_frame(&bb, aname).map_err(|e| with_anchor_hint(e, &s.anchors))
        }
        _ => Err(format!("E4010: `{who}` expects a `Solid` or `Field`")),
    }
}

fn rotation_mat4_from_to(from: [f64; 3], to: [f64; 3], pivot: [f64; 3]) -> Result<Mat4, String> {
    let a = normalize3(from).ok_or("E5310: `from` vector must be non-zero")?;
    let b = normalize3(to).ok_or("E5310: `to` vector must be non-zero")?;
    let dot = dot3(a, b).clamp(-1.0, 1.0);
    if dot > 1.0 - 1e-12 {
        return Ok(Mat4::IDENTITY);
    }
    if dot < -1.0 + 1e-12 {
        let trial = if a[0].abs() < 0.9 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        let axis = cross3(a, trial);
        return mat4_rotation_axis(axis, std::f64::consts::PI, pivot).map_err(str::to_string);
    }
    let axis = cross3(a, b);
    let angle = dot.acos();
    mat4_rotation_axis(axis, angle, pivot).map_err(str::to_string)
}

fn basis_mat4_look_at(
    forward_local: [f64; 3],
    up_local: [f64; 3],
    forward_world: [f64; 3],
    up_world: [f64; 3],
    pivot: [f64; 3],
) -> Result<Mat4, String> {
    let fl = normalize3(forward_local).ok_or("E5310: `forward` vector must be non-zero")?;
    let ul0 = normalize3(up_local).ok_or("E5310: `up` vector must be non-zero")?;
    let mut rl = cross3(fl, ul0);
    let rl = match normalize3(rl) {
        Some(v) => v,
        None => {
            let fallback = if fl[2].abs() < 0.9 {
                [0.0, 0.0, 1.0]
            } else {
                [1.0, 0.0, 0.0]
            };
            rl = cross3(fl, fallback);
            normalize3(rl).ok_or("E5310: invalid `forward` vector")?
        }
    };
    let ul = cross3(rl, fl);

    let fw = normalize3(forward_world).ok_or("E5310: `target` must differ from center")?;
    let uw0 = normalize3(up_world).unwrap_or([0.0, 0.0, 1.0]);
    let mut rw = cross3(fw, uw0);
    let rw = match normalize3(rw) {
        Some(v) => v,
        None => {
            let fallback = if fw[2].abs() < 0.9 {
                [0.0, 0.0, 1.0]
            } else {
                [1.0, 0.0, 0.0]
            };
            rw = cross3(fw, fallback);
            normalize3(rw).ok_or("E5310: invalid target direction")?
        }
    };
    let uw = cross3(rw, fw);

    // R = [rw | fw | uw] * [rl | fl | ul]^T
    let r = [
        [
            rw[0] * rl[0] + fw[0] * fl[0] + uw[0] * ul[0],
            rw[0] * rl[1] + fw[0] * fl[1] + uw[0] * ul[1],
            rw[0] * rl[2] + fw[0] * fl[2] + uw[0] * ul[2],
        ],
        [
            rw[1] * rl[0] + fw[1] * fl[0] + uw[1] * ul[0],
            rw[1] * rl[1] + fw[1] * fl[1] + uw[1] * ul[1],
            rw[1] * rl[2] + fw[1] * fl[2] + uw[1] * ul[2],
        ],
        [
            rw[2] * rl[0] + fw[2] * fl[0] + uw[2] * ul[0],
            rw[2] * rl[1] + fw[2] * fl[1] + uw[2] * ul[1],
            rw[2] * rl[2] + fw[2] * fl[2] + uw[2] * ul[2],
        ],
    ];
    let rot = Mat4([
        r[0][0], r[0][1], r[0][2], 0.0, r[1][0], r[1][1], r[1][2], 0.0, r[2][0], r[2][1], r[2][2],
        0.0, 0.0, 0.0, 0.0, 1.0,
    ]);
    let t_pos = Mat4::translation(pivot[0], pivot[1], pivot[2]);
    let t_neg = Mat4::translation(-pivot[0], -pivot[1], -pivot[2]);
    Ok(mat4_mul(&t_pos, &mat4_mul(&rot, &t_neg)))
}

pub fn call_builtin(
    name: &str,
    args: &[EvalArg],
    ctx: &mut EvalContext<'_>,
) -> Result<Value, String> {
    enforce_bind(name, args)?;
    call_builtin_inner(name, args, ctx)
}

fn call_builtin_inner(
    name: &str,
    args: &[EvalArg],
    ctx: &mut EvalContext<'_>,
) -> Result<Value, String> {
    match name {
        // --- std::shapes ---
        "box" => {
            let size_arg = get_arg(args, 0, "size").ok_or("missing `size` in `box`")?;
            let size = if let Some(v) = size_arg.as_vec3() {
                v
            } else if let Some(s) = size_arg.as_f64() {
                [s, s, s]
            } else {
                return Err("`box` expects `Vec3` or `Length`".into());
            };
            if size[0] <= 0.0 || size[1] <= 0.0 || size[2] <= 0.0 {
                return Err("`box` dimensions must be > 0".into());
            }
            let align = get_arg(args, 1, "align")
                .and_then(Value::as_str)
                .unwrap_or("bottom");
            let mut node = ctx.arena.box3(size[0], size[1], size[2], true);
            let off = align_offset(size, align)?;
            if off != [0.0, 0.0, 0.0] {
                node = ctx
                    .arena
                    .transform(node, Mat4::translation(off[0], off[1], off[2]));
            }
            Ok(Value::Solid(SolidVal::body(node)))
        }
        "cylinder" => {
            let h = req_f64(args, 0, "h")?;
            let r1 = get_diam_or_radius(args, Some(1), None)?;
            let r2 = if let Some(d2) = get_arg(args, usize::MAX, "d2").and_then(Value::as_f64) {
                d2 * 0.5
            } else if let Some(r2v) = get_arg(args, usize::MAX, "r2").and_then(Value::as_f64) {
                r2v
            } else {
                r1
            };
            if h <= 0.0 || r1 <= 0.0 || r2 < 0.0 {
                return Err("invalid `cylinder` dimensions".into());
            }
            let segs = get_arg(args, usize::MAX, "segments")
                .and_then(Value::as_i64)
                .map(|s| (s.max(3)) as u32)
                .unwrap_or_else(|| auto_segments(r1.max(r2), ctx.process.sag));
            let align = get_arg(args, usize::MAX, "align")
                .and_then(Value::as_str)
                .unwrap_or("bottom");
            let max_r = r1.max(r2);
            let mut node = ctx.arena.cylinder(r1, r2, h, segs, true);
            let off = align_offset([max_r * 2.0, max_r * 2.0, h], align)?;
            if off != [0.0, 0.0, 0.0] {
                node = ctx
                    .arena
                    .transform(node, Mat4::translation(off[0], off[1], off[2]));
            }
            Ok(Value::Solid(SolidVal::body(node)))
        }
        "sphere" => {
            let r = get_diam_or_radius(args, Some(0), None)?;
            if r <= 0.0 {
                return Err("`sphere` radius must be > 0".into());
            }
            let segs = get_arg(args, usize::MAX, "segments")
                .and_then(Value::as_i64)
                .map(|s| (s.max(6)) as u32)
                .unwrap_or_else(|| auto_segments(r, ctx.process.sag));
            let align = get_arg(args, usize::MAX, "align")
                .and_then(Value::as_str)
                .unwrap_or("bottom");
            let mut node = ctx.arena.sphere(r, segs);
            let off = align_offset([r * 2.0, r * 2.0, r * 2.0], align)?;
            if off != [0.0, 0.0, 0.0] {
                node = ctx
                    .arena
                    .transform(node, Mat4::translation(off[0], off[1], off[2]));
            }
            Ok(Value::Solid(SolidVal::body(node)))
        }
        "torus" => {
            let major_r = req_f64(args, 0, "major_r")?;
            let minor_r = req_f64(args, 1, "minor_r")?;
            if minor_r >= major_r || minor_r <= 0.0 {
                return Err("`torus` requires 0 < minor_r < major_r".into());
            }
            let segs_opt = get_arg(args, usize::MAX, "segments")
                .and_then(Value::as_i64)
                .map(|s| s.max(6) as u32);
            let major_segments = segs_opt.unwrap_or_else(|| auto_segments(major_r + minor_r, ctx.process.sag));
            let minor_segments = segs_opt
                .map(|s| (s / 2).max(6))
                .unwrap_or_else(|| auto_segments(minor_r, ctx.process.sag));
            let align = get_arg(args, 2, "align")
                .and_then(Value::as_str)
                .unwrap_or("bottom");
            let mut node = ctx.arena.intern(sloth_ir::IrOp::Torus {
                major_r,
                minor_r,
                major_segments,
                minor_segments,
            });
            let outer = (major_r + minor_r) * 2.0;
            let off = align_offset([outer, outer, minor_r * 2.0], align)?;
            if off != [0.0, 0.0, 0.0] {
                node = ctx
                    .arena
                    .transform(node, Mat4::translation(off[0], off[1], off[2]));
            }
            Ok(Value::Solid(SolidVal::body(node)))
        }
        "capsule" => {
            let h = req_f64(args, 0, "h")?;
            let r = get_diam_or_radius(args, Some(1), None)?;
            if h <= 0.0 || r <= 0.0 {
                return Err("E5310: `capsule` requires h > 0 and r > 0".into());
            }
            if h < 2.0 * r - 1e-9 {
                return Err("E5310: `capsule` requires total height `h >= 2 * r`".into());
            }
            let segs = get_arg(args, usize::MAX, "segments")
                .and_then(Value::as_i64)
                .map(|s| s.max(6) as u32)
                .unwrap_or_else(|| auto_segments(r, ctx.process.sag));
            let align = get_arg(args, usize::MAX, "align")
                .and_then(Value::as_str)
                .unwrap_or("bottom");
            let cyl_h = h - 2.0 * r;
            let mut node = if cyl_h <= 1e-9 {
                ctx.arena.sphere(r, segs)
            } else {
                // Direct closed 2-manifold surface of revolution: avoids CSG coplanar/crossing
                // triangles along the hemisphere-cylinder seams.
                let slices = segs.max(6) as usize;
                let hemi_stacks = ((slices / 4).max(2)) as usize;
                let half_cyl = cyl_h * 0.5;
                let mut vertices: Vec<[f64; 3]> = Vec::new();
                let mut triangles: Vec<[u32; 3]> = Vec::new();

                // Bottom pole
                let bot_pole = 0u32;
                vertices.push([0.0, 0.0, -half_cyl - r]);

                // Latitude rings from bottom hemisphere up through equator (-half_cyl),
                // cylinder top equator (+half_cyl), and top hemisphere.
                let mut rings: Vec<u32> = Vec::new();
                for k in 1..=hemi_stacks {
                    let phi = -std::f64::consts::FRAC_PI_2
                        + (k as f64 / hemi_stacks as f64) * std::f64::consts::FRAC_PI_2;
                    let (sp, cp) = phi.sin_cos();
                    let ring_r = r * cp;
                    let z = -half_cyl + r * sp;
                    let base = vertices.len() as u32;
                    for i in 0..slices {
                        let theta = std::f64::consts::TAU * (i as f64 / slices as f64);
                        let (st, ct) = theta.sin_cos();
                        vertices.push([ring_r * ct, ring_r * st, z]);
                    }
                    rings.push(base);
                }
                for k in 0..hemi_stacks {
                    let phi = (k as f64 / hemi_stacks as f64) * std::f64::consts::FRAC_PI_2;
                    let (sp, cp) = phi.sin_cos();
                    let ring_r = r * cp;
                    let z = half_cyl + r * sp;
                    let base = vertices.len() as u32;
                    for i in 0..slices {
                        let theta = std::f64::consts::TAU * (i as f64 / slices as f64);
                        let (st, ct) = theta.sin_cos();
                        vertices.push([ring_r * ct, ring_r * st, z]);
                    }
                    rings.push(base);
                }

                // Top pole
                let top_pole = vertices.len() as u32;
                vertices.push([0.0, 0.0, half_cyl + r]);

                let s = slices as u32;
                // Bottom cap fan (outward normal pointing -Z)
                let first = rings[0];
                for i in 0..s {
                    let next = (i + 1) % s;
                    triangles.push([bot_pole, first + next, first + i]);
                }
                // Side & hemisphere bands (outward normals)
                for w in rings.windows(2) {
                    let r0 = w[0];
                    let r1 = w[1];
                    for i in 0..s {
                        let next = (i + 1) % s;
                        triangles.push([r0 + i, r0 + next, r1 + next]);
                        triangles.push([r0 + i, r1 + next, r1 + i]);
                    }
                }
                // Top cap fan (outward normal pointing +Z)
                let last = *rings.last().unwrap();
                for i in 0..s {
                    let next = (i + 1) % s;
                    triangles.push([top_pole, last + i, last + next]);
                }

                ctx.arena.intern(sloth_ir::IrOp::Polyhedron {
                    vertices,
                    triangles,
                })
            };
            let off = align_offset([r * 2.0, r * 2.0, h], align)?;
            if off != [0.0, 0.0, 0.0] {
                node = ctx
                    .arena
                    .transform(node, Mat4::translation(off[0], off[1], off[2]));
            }
            Ok(Value::Solid(SolidVal::body(node)))
        }
        "mesh" => crate::mesh_fn::eval_mesh(args, ctx),
        "polyhedron" => {
            let Some(Value::List(pts_list)) = get_arg(args, 0, "points") else {
                return Err("E4010: `polyhedron` expects `points: List<Vec3<Length>>`".into());
            };
            let Some(Value::List(faces_list)) = get_arg(args, 1, "faces") else {
                return Err("E4010: `polyhedron` expects `faces: List<List<Int>>`".into());
            };
            if pts_list.len() < 4 || faces_list.len() < 4 {
                return Err("E5310: `polyhedron` requires at least 4 vertices and 4 faces".into());
            }
            let mut vertices = Vec::with_capacity(pts_list.len());
            for p in pts_list {
                let v = p
                    .as_vec3()
                    .ok_or("E4010: `polyhedron` points must be `Vec3<Length>`")?;
                if !v[0].is_finite() || !v[1].is_finite() || !v[2].is_finite() {
                    return Err("E5310: `polyhedron` vertex coordinates must be finite".into());
                }
                vertices.push(v);
            }
            let n_verts = vertices.len() as i64;
            let mut triangles = Vec::new();
            for face in faces_list {
                let idx_list: Vec<Value> = match face {
                    Value::List(l) => l.clone(),
                    // `[0, 2, 1]` di soli numeri puri e' un Vec3 adimensionale
                    Value::Vec3(v, _) => v
                        .iter()
                        .map(|x| {
                            if x.fract() == 0.0 {
                                Value::Int(*x as i64)
                            } else {
                                Value::Num(*x)
                            }
                        })
                        .collect(),
                    _ => {
                        return Err("E4010: `polyhedron` faces must be `List<Int>`".into());
                    }
                };
                if idx_list.len() < 3 {
                    return Err(
                        "E5310: each face in `polyhedron` must have at least 3 vertices".into(),
                    );
                }
                let mut idxs = Vec::with_capacity(idx_list.len());
                for item in idx_list {
                    let i = item
                        .as_i64()
                        .ok_or("E4010: `polyhedron` face indices must be `Int`")?;
                    if i < 0 || i >= n_verts {
                        return Err(format!(
                            "E5310: `polyhedron` vertex index {i} out of bounds (0..{n_verts})"
                        ));
                    }
                    idxs.push(i as u32);
                }
                for k in 1..(idxs.len() - 1) {
                    let tri = [idxs[0], idxs[k], idxs[k + 1]];
                    if tri[0] == tri[1] || tri[1] == tri[2] || tri[2] == tri[0] {
                        return Err("E5310: degenerate triangle in `polyhedron`".into());
                    }
                    triangles.push(tri);
                }
            }
            let node = ctx.arena.intern(sloth_ir::IrOp::Polyhedron {
                vertices,
                triangles,
            });
            Ok(Value::Solid(SolidVal::body(node)))
        }

        // --- std::ops ---
        "cutter" => {
            let s = req_solid(args, 0, "s")?;
            Ok(Value::Solid(SolidVal {
                node: s.node,
                role: SolidRole::Void,
                anchors: s.anchors.clone(),
                print: s.print.clone(),
            }))
        }
        "union" | "intersection" | "hull" => {
            let Some(Value::List(items)) = get_arg(args, 0, "l") else {
                return Err(format!("`{name}` expects a non-empty list"));
            };
            if items.is_empty() {
                return Err(format!("`{name}` cannot take an empty list"));
            }
            if let Value::Field(first) = &items[0] {
                if name == "hull" {
                    return Err("E4010: `hull` expects `List<Solid>`, not `List<Field>`".into());
                }
                let kind = if name == "union" { 2 } else { 0 };
                let mut acc = *first;
                for item in &items[1..] {
                    let Value::Field(id) = item else {
                        return Err(format!(
                            "E4010: `{name}` cannot mix `Field` with other types"
                        ));
                    };
                    acc = fbool(ctx, acc, *id, kind)?;
                }
                return Ok(Value::Field(acc));
            }
            if name == "hull" && items[0].as_vec3().is_some() && items[0].as_solid().is_none() {
                let mut pts = Vec::with_capacity(items.len());
                for item in items {
                    pts.push(
                        item.as_vec3()
                            .ok_or("E4010: `hull` cannot mix points with other types")?,
                    );
                }
                let h = crate::hull3::convex_hull(&pts).map_err(|e| format!("E5310: {e}"))?;
                let node = ctx.arena.intern(sloth_ir::IrOp::Polyhedron {
                    vertices: h.vertices,
                    triangles: h.triangles,
                });
                return Ok(Value::Solid(SolidVal::body(node)));
            }
            if items[0].as_shape2().is_some() {
                if name == "hull" {
                    let mut regs = Vec::with_capacity(items.len());
                    for item in items {
                        let id = item
                            .as_shape2()
                            .ok_or("E4010: `hull` cannot mix `Shape2` with other types")?;
                        regs.push(
                            sloth_kernel::region::realize_region(ctx.arena, id)
                                .map_err(|e| format!("E5310: {e}"))?,
                        );
                    }
                    let out = sloth_geom2::ops2d::hull_regions(&regs)
                        .map_err(|e| format!("{}: {e}", e.code()))?;
                    return Ok(Value::Shape2(ctx.arena.shape2(out)));
                }
                let mut nodes = Vec::with_capacity(items.len());
                for item in items {
                    let id = item
                        .as_shape2()
                        .ok_or("E4010: expected `Shape2` inside list")?;
                    nodes.push(id);
                }
                let out_node = match name {
                    "union" => ctx.arena.union2(nodes),
                    "intersection" => ctx.arena.intersection2(nodes),
                    _ => unreachable!(),
                };
                return Ok(Value::Shape2(out_node));
            }
            let mut nodes = Vec::with_capacity(items.len());
            let mut role = None;
            for item in items {
                let s = item.as_solid().ok_or("expected `Solid` inside list")?;
                match role {
                    None => role = Some(s.role),
                    Some(r) if r != s.role && name != "intersection" => {
                        return Err(format!(
                            "E4203: `{name}` cannot mix `body` and `void` solids"
                        ));
                    }
                    _ => {}
                }
                nodes.push(s.node);
            }
            let out_node = match name {
                "union" => ctx.arena.union(nodes),
                "intersection" => ctx.arena.intersection(nodes),
                "hull" => ctx.arena.intern(sloth_ir::IrOp::Hull(nodes)),
                _ => unreachable!(),
            };
            Ok(Value::Solid(SolidVal {
                node: out_node,
                role: role.unwrap_or(SolidRole::Body),
                anchors: BTreeMap::new(),
                print: None,
            }))
        }
        "rgb" => {
            let r = color_channel(args, 0, "r", None)?;
            let g = color_channel(args, 1, "g", None)?;
            let b = color_channel(args, 2, "b", None)?;
            let a = color_channel(args, 3, "a", Some(255))?;
            Ok(Value::Color((r << 24) | (g << 16) | (b << 8) | a))
        }
        "hex" => match get_arg(args, 0, "s") {
            Some(Value::Str(s)) => Ok(Value::Color(parse_hex_color(s)?)),
            Some(_) => Err("E4010: `s` expects a `Str`".into()),
            None => Err("E5313: missing `s`".into()),
        },
        "oklch" => {
            let l = get_arg(args, 0, "l")
                .and_then(Value::as_f64)
                .ok_or("E5313: missing `l`")?;
            let c = get_arg(args, 1, "c")
                .and_then(Value::as_f64)
                .ok_or("E5313: missing `c`")?;
            let h = get_arg(args, 2, "h")
                .and_then(Value::as_f64)
                .ok_or("E5313: missing `h`")?;
            let a = color_channel(args, 3, "a", Some(255))?;
            if !(0.0..=1.0).contains(&l) {
                return Err(format!("E5343: `l` must be in 0..=1, got {l}"));
            }
            if !c.is_finite() || c < 0.0 {
                return Err(format!("E5343: `c` must be finite and >= 0, got {c}"));
            }
            if !h.is_finite() {
                return Err("E5343: `h` must be finite".into());
            }
            Ok(Value::Color(crate::color_space::oklch_to_rgba(l, c, h, a)))
        }
        "mix" => {
            let a = req_color(args, 0, "a")?;
            let b = req_color(args, 1, "b")?;
            let t = get_arg(args, 2, "t")
                .and_then(Value::as_f64)
                .ok_or("E5313: missing `t`")?;
            if !(0.0..=1.0).contains(&t) {
                return Err(format!("E5342: `mix` `t` must be in 0..=1, got {t}"));
            }
            let space = match get_arg(args, usize::MAX, "space") {
                None => "srgb",
                Some(Value::Str(s)) => s.as_str(),
                Some(_) => return Err("E4010: `space` expects a `Str`".into()),
            };
            match space {
                "srgb" => Ok(Value::Color(mix_colors(a, b, t))),
                "oklab" => Ok(Value::Color(crate::color_space::mix_oklab(a, b, t))),
                other => Err(format!(
                    "E4013: unknown `space` `{other}` (expected srgb or oklab)"
                )),
            }
        }
        "palette" => match get_arg(args, 0, "colors") {
            Some(Value::List(items)) => {
                if items.is_empty() {
                    return Err("E5342: `palette` needs at least one color".into());
                }
                if let Some(i) = items.iter().position(|v| !matches!(v, Value::Color(_))) {
                    return Err(format!("E5342: `palette` element {i} is not a `Color`"));
                }
                Ok(Value::List(items.clone()))
            }
            Some(_) => Err("E4010: `colors` expects a `List`".into()),
            None => Err("E5313: missing `colors`".into()),
        },
        "paint" | "material" => {
            let c = match get_arg(args, 1, "color") {
                Some(Value::Color(c)) => *c,
                Some(_) => return Err("E4010: `color` expects a `Color`".into()),
                None => return Err("E5313: missing `color`".into()),
            };
            if let Some(Value::Field(id)) = get_arg(args, 0, "s") {
                let out = ctx
                    .arena
                    .field_paint(*id, c)
                    .map_err(|e| format!("E5340: {e}"))?;
                return Ok(Value::Field(out));
            }
            let s = req_solid(args, 0, "s")?;
            let node = ctx
                .arena
                .paint(s.node, c)
                .map_err(|e| format!("E5340: {e}"))?;
            Ok(Value::Solid(SolidVal {
                node,
                role: s.role,
                anchors: s.anchors.clone(),
                print: s.print.clone(),
            }))
        }
        "field_tube" => crate::path_fns::eval_field_tube(args, ctx),
        "path_pattern" => crate::path_fns::eval_path_pattern(args, ctx),
        "scatter" => crate::path_fns::eval_scatter(args, ctx),
        "path_length" => crate::path_fns::eval_path_length(args, ctx),
        "point_at" => crate::path_fns::eval_point_at(args, ctx),
        "tangent_at" => crate::path_fns::eval_tangent_at(args, ctx),
        "reverse" => match args.first().map(|a| &a.value) {
            Some(Value::Path(_)) => crate::path_fns::eval_reverse(args, ctx),
            _ => match crate::core_fns::call_core("reverse", args) {
                Some(r) => r,
                None => Err("E4010: `reverse` expects a list or path".into()),
            },
        },
        "resample" => crate::path_fns::eval_resample(args, ctx),
        "trim_path" => crate::path_fns::eval_trim_path(args, ctx),
        "split_path" => crate::path_fns::eval_split_path(args, ctx),
        "metaball" => crate::path_fns::eval_metaball(args, ctx),
        "skin_path" => crate::path_fns::eval_skin_path(args, ctx),
        "field_skeleton" => crate::path_fns::eval_field_skeleton(args, ctx),
        "curve_deform" => crate::path_fns::eval_curve_deform(args, ctx),
        "field_cone" => {
            let a = get_arg(args, 0, "a")
                .and_then(Value::as_vec3)
                .ok_or("E4010: `a` expects `Vec3<Length>`")?;
            let b = get_arg(args, 1, "b")
                .and_then(Value::as_vec3)
                .ok_or("E4010: `b` expects `Vec3<Length>`")?;
            let r1 = req_f64(args, 2, "r1")?;
            let r2 = req_f64(args, 3, "r2")?;
            let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let hxy = (d[0] * d[0] + d[1] * d[1]).sqrt();
            let len = (hxy * hxy + d[2] * d[2]).sqrt();
            if !(len > 0.0 && len.is_finite()) {
                return Err("E5332: field_cone needs two distinct points".into());
            }
            let mut node = ctx
                .arena
                .field_prim(5, 0, [len, r1, r2, 0.0, 0.0, 0.0, 0.0])
                .map_err(|e| format!("E5332: {e}"))?;
            let theta = libm::atan2(hxy, d[2]);
            let phi = libm::atan2(d[1], d[0]);
            if theta != 0.0 || phi != 0.0 {
                node = ctx
                    .arena
                    .field_rotate(node, [0.0, theta, phi])
                    .map_err(|e| format!("E5332: {e}"))?;
            }
            node = ctx
                .arena
                .field_translate(node, a)
                .map_err(|e| format!("E5332: {e}"))?;
            Ok(Value::Field(node))
        }
        "field_ellipsoid" => {
            let radii = get_arg(args, 0, "radii")
                .and_then(Value::as_vec3)
                .ok_or("E5313: missing `radii: Vec3`")?;
            if radii.iter().any(|r| !(r.is_finite() && *r > 0.0)) {
                return Err("E5332: ellipsoid radii must be finite and > 0".into());
            }
            let unit = ctx
                .arena
                .field_sphere(1.0)
                .map_err(|e| format!("E5332: {e}"))?;
            let out = ctx
                .arena
                .field_scale(unit, radii)
                .map_err(|e| format!("E5332: {e}"))?;
            Ok(Value::Field(out))
        }
        "paint_where" => {
            let c = match get_arg(args, 2, "color") {
                Some(Value::Color(c)) => *c,
                Some(_) => return Err("E4010: `color` expects a `Color`".into()),
                None => return Err("E5313: missing `color`".into()),
            };
            let target = get_arg(args, 0, "s").ok_or("E5313: missing `s`")?;
            let r = match get_arg(args, 1, "region") {
                Some(Value::Field(id)) => *id,
                Some(_) => return Err("E4010: `region` expects a `Field`".into()),
                None => return Err("E5313: missing `region`".into()),
            };
            match target {
                Value::Field(f) => {
                    let out = ctx
                        .arena
                        .field_paint_where(*f, r, c)
                        .map_err(|e| format!("E5340: {e}"))?;
                    Ok(Value::Field(out))
                }
                Value::Solid(s) => {
                    let out = ctx
                        .arena
                        .paint_where(s.node, r, c)
                        .map_err(|e| format!("E5340: {e}"))?;
                    Ok(Value::Solid(SolidVal {
                        node: out,
                        role: s.role,
                        anchors: s.anchors.clone(),
                        print: s.print.clone(),
                    }))
                }
                _ => Err("E4010: `s` expects a `Field` or `Solid`".into()),
            }
        }
        "gradient" => {
            let target = get_arg(args, 0, "target").ok_or("E5313: missing `target`")?;
            let from = match get_arg(args, usize::MAX, "from") {
                Some(Value::Color(c)) => *c,
                Some(_) => return Err("E4010: `from` expects a `Color`".into()),
                None => return Err("E5313: missing `from`".into()),
            };
            let to = match get_arg(args, usize::MAX, "to") {
                Some(Value::Color(c)) => *c,
                Some(_) => return Err("E4010: `to` expects a `Color`".into()),
                None => return Err("E5313: missing `to`".into()),
            };
            let p0_arg = get_arg(args, usize::MAX, "p0").and_then(Value::as_vec3);
            let p1_arg = get_arg(args, usize::MAX, "p1").and_then(Value::as_vec3);
            let (p0, p1, axis, use_axis) = match (p0_arg, p1_arg) {
                (Some(a), Some(b)) => (a, b, 2, false),
                (Some(_), None) | (None, Some(_)) => {
                    return Err(
                        "E5313: `gradient` requires both `p0` and `p1` when specifying endpoints"
                            .into(),
                    );
                }
                (None, None) => {
                    let ax = match get_arg(args, usize::MAX, "axis") {
                        Some(Value::Str(s)) => match s.as_str() {
                            "x" | "X" => 0u8,
                            "y" | "Y" => 1u8,
                            "z" | "Z" => 2u8,
                            _ => return Err("E5314: `axis` must be \"x\", \"y\", or \"z\"".into()),
                        },
                        Some(_) => return Err("E4010: `axis` expects a `Str`".into()),
                        None => 2u8,
                    };
                    ([0.0; 3], [0.0; 3], ax, true)
                }
            };
            let child = match target {
                Value::Field(f) => *f,
                Value::Solid(s) => s.node,
                _ => return Err("E4010: `target` expects a `Field` or `Solid`".into()),
            };
            let out = ctx
                .arena
                .paint_gradient(child, p0, p1, axis, use_axis, from, to)
                .map_err(|e| format!("E5340: {e}"))?;
            match target {
                Value::Field(_) => Ok(Value::Field(out)),
                Value::Solid(s) => Ok(Value::Solid(SolidVal {
                    node: out,
                    role: s.role,
                    anchors: s.anchors.clone(),
                    print: s.print.clone(),
                })),
                _ => unreachable!(),
            }
        }
        "paint_by_normal" => {
            let target = get_arg(args, 0, "target").ok_or("E5313: missing `target`")?;
            let dir = get_arg(args, usize::MAX, "dir")
                .and_then(Value::as_vec3)
                .ok_or("E5313: missing `dir: Vec3`")?;
            let color = match get_arg(args, usize::MAX, "color") {
                Some(Value::Color(c)) => *c,
                Some(_) => return Err("E4010: `color` expects a `Color`".into()),
                None => return Err("E5313: missing `color`".into()),
            };
            let angle = get_arg(args, usize::MAX, "angle")
                .and_then(Value::as_f64)
                .unwrap_or(std::f64::consts::FRAC_PI_4);
            let child = match target {
                Value::Field(f) => *f,
                Value::Solid(s) => s.node,
                _ => return Err("E4010: `target` expects a `Field` or `Solid`".into()),
            };
            let out = ctx
                .arena
                .paint_by_normal(child, dir, angle.cos(), color)
                .map_err(|e| format!("E5340: {e}"))?;
            match target {
                Value::Field(_) => Ok(Value::Field(out)),
                Value::Solid(s) => Ok(Value::Solid(SolidVal {
                    node: out,
                    role: s.role,
                    anchors: s.anchors.clone(),
                    print: s.print.clone(),
                })),
                _ => unreachable!(),
            }
        }
        "paint_cavity" | "paint_curvature" => {
            let target = get_arg(args, 0, "target").ok_or("E5313: missing `target`")?;
            let color = match get_arg(args, usize::MAX, "color") {
                Some(Value::Color(c)) => *c,
                Some(_) => return Err("E4010: `color` expects a `Color`".into()),
                None => return Err("E5313: missing `color`".into()),
            };
            let convex = if name == "paint_cavity" {
                false
            } else {
                match get_arg(args, usize::MAX, "convex") {
                    Some(Value::Bool(b)) => *b,
                    Some(_) => return Err("E4010: `convex` expects a `Bool`".into()),
                    None => true,
                }
            };
            let threshold = get_arg(args, usize::MAX, "threshold")
                .and_then(Value::as_f64)
                .unwrap_or(0.08);
            let child = match target {
                Value::Field(f) => *f,
                Value::Solid(s) => s.node,
                _ => return Err("E4010: `target` expects a `Field` or `Solid`".into()),
            };
            let out = ctx
                .arena
                .paint_curvature(child, threshold, convex, color)
                .map_err(|e| format!("E5340: {e}"))?;
            match target {
                Value::Field(_) => Ok(Value::Field(out)),
                Value::Solid(s) => Ok(Value::Solid(SolidVal {
                    node: out,
                    role: s.role,
                    anchors: s.anchors.clone(),
                    print: s.print.clone(),
                })),
                _ => unreachable!(),
            }
        }
        "paint_noise" | "paint_worley" => {
            let target = get_arg(args, 0, "target").ok_or("E5313: missing `target`")?;
            let scale = get_arg(args, usize::MAX, "scale")
                .and_then(Value::as_f64)
                .ok_or("E5313: missing `scale`")?;
            let seed = match get_arg(args, usize::MAX, "seed") {
                Some(Value::Int(i)) => *i,
                Some(_) => return Err("E4010: `seed` expects an `Int`".into()),
                None => return Err("E5313: missing `seed`".into()),
            };
            let from = match get_arg(args, usize::MAX, "from") {
                Some(Value::Color(c)) => *c,
                Some(_) => return Err("E4010: `from` expects a `Color`".into()),
                None => return Err("E5313: missing `from`".into()),
            };
            let to = match get_arg(args, usize::MAX, "to") {
                Some(Value::Color(c)) => *c,
                Some(_) => return Err("E4010: `to` expects a `Color`".into()),
                None => return Err("E5313: missing `to`".into()),
            };
            let kind = if name == "paint_noise" { 0 } else { 1 };
            let child = match target {
                Value::Field(f) => *f,
                Value::Solid(s) => s.node,
                _ => return Err("E4010: `target` expects a `Field` or `Solid`".into()),
            };
            let out = ctx
                .arena
                .paint_texture(child, kind, scale, seed, from, to)
                .map_err(|e| format!("E5340: {e}"))?;
            match target {
                Value::Field(_) => Ok(Value::Field(out)),
                Value::Solid(s) => Ok(Value::Solid(SolidVal {
                    node: out,
                    role: s.role,
                    anchors: s.anchors.clone(),
                    print: s.print.clone(),
                })),
                _ => unreachable!(),
            }
        }
        "paint_decal" => {
            let target = get_arg(args, 0, "target").ok_or("E5313: missing `target`")?;
            let shape = match get_arg(args, 1, "shape") {
                Some(Value::Shape2(id)) => *id,
                Some(_) => return Err("E4010: `shape` expects a `Shape2`".into()),
                None => return Err("E5313: missing `shape`".into()),
            };
            let fr = match get_arg(args, 2, "frame") {
                Some(Value::Frame(fr)) => *fr,
                Some(_) => return Err("E4010: `frame` expects a `Frame`".into()),
                None => return Err("E5313: missing `frame`".into()),
            };
            let c = match get_arg(args, usize::MAX, "color") {
                Some(Value::Color(c)) => *c,
                Some(_) => return Err("E4010: `color` expects a `Color`".into()),
                None => return Err("E5313: missing `color`".into()),
            };
            let depth = get_arg(args, usize::MAX, "depth")
                .and_then(Value::as_f64)
                .unwrap_or(2.0);
            let frame_arr = [
                fr.origin[0],
                fr.origin[1],
                fr.origin[2],
                fr.x[0],
                fr.x[1],
                fr.x[2],
                fr.y[0],
                fr.y[1],
                fr.y[2],
                fr.z[0],
                fr.z[1],
                fr.z[2],
            ];
            match target {
                Value::Field(f) => {
                    let out = ctx
                        .arena
                        .field_paint_decal(*f, shape, frame_arr, c, depth)
                        .map_err(|e| format!("E5340: {e}"))?;
                    Ok(Value::Field(out))
                }
                Value::Solid(s) => {
                    let out = ctx
                        .arena
                        .paint_decal(s.node, shape, frame_arr, c, depth)
                        .map_err(|e| format!("E5340: {e}"))?;
                    Ok(Value::Solid(SolidVal {
                        node: out,
                        role: s.role,
                        anchors: s.anchors.clone(),
                        print: s.print.clone(),
                    }))
                }
                _ => Err("E4010: `target` expects a `Field` or `Solid`".into()),
            }
        }
        "field_sphere" => {
            let r = get_diam_or_radius(args, Some(0), None)?;
            let id = ctx
                .arena
                .field_sphere(r)
                .map_err(|e| format!("E5332: {e}"))?;
            Ok(Value::Field(id))
        }
        "field_box" => {
            let size_arg = get_arg(args, 0, "size").ok_or("E5313: missing `size`")?;
            let size = if let Some(v) = size_arg.as_vec3() {
                v
            } else if let Some(s) = size_arg.as_f64() {
                [s, s, s]
            } else {
                return Err("E4010: `size` expects `Vec3` or `Length`".into());
            };
            let round = get_arg(args, usize::MAX, "round")
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            let id = ctx
                .arena
                .field_prim(0, 0, [size[0], size[1], size[2], round, 0.0, 0.0, 0.0])
                .map_err(|e| format!("E5332: {e}"))?;
            Ok(Value::Field(id))
        }
        "field_cylinder" => {
            let h = req_f64(args, 0, "h")?;
            let r = get_diam_or_radius(args, Some(1), None)?;
            let axis = field_axis(args)?;
            let id = ctx
                .arena
                .field_prim(1, axis, [r, h, 0.0, 0.0, 0.0, 0.0, 0.0])
                .map_err(|e| format!("E5332: {e}"))?;
            Ok(Value::Field(id))
        }
        "field_torus" => {
            let major = req_f64(args, 0, "major")?;
            let minor = req_f64(args, 1, "minor")?;
            let axis = field_axis(args)?;
            let id = ctx
                .arena
                .field_prim(2, axis, [major, minor, 0.0, 0.0, 0.0, 0.0, 0.0])
                .map_err(|e| format!("E5332: {e}"))?;
            Ok(Value::Field(id))
        }
        "field_capsule" => {
            let a = get_arg(args, 0, "a")
                .and_then(Value::as_vec3)
                .ok_or("E4010: `a` expects `Vec3<Length>`")?;
            let b = get_arg(args, 1, "b")
                .and_then(Value::as_vec3)
                .ok_or("E4010: `b` expects `Vec3<Length>`")?;
            let r = get_diam_or_radius(args, Some(2), None)?;
            let id = ctx
                .arena
                .field_prim(3, 0, [a[0], a[1], a[2], b[0], b[1], b[2], r])
                .map_err(|e| format!("E5332: {e}"))?;
            Ok(Value::Field(id))
        }
        "field_plane" => {
            let n = get_arg(args, 0, "normal")
                .and_then(Value::as_vec3)
                .ok_or("E4010: `normal` expects `Vec3`")?;
            let offset = get_arg(args, usize::MAX, "offset")
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            let id = ctx
                .arena
                .field_prim(4, 0, [n[0], n[1], n[2], offset, 0.0, 0.0, 0.0])
                .map_err(|e| format!("E5332: {e}"))?;
            Ok(Value::Field(id))
        }
        "field_noise" => {
            let scale = req_f64(args, 0, "scale")?;
            let seed = match get_arg(args, 1, "seed") {
                Some(Value::Int(i)) => *i,
                Some(_) => return Err("E4010: `seed` expects an integer".into()),
                None => return Err("E5313: missing `seed`".into()),
            };
            let amp = get_arg(args, usize::MAX, "amp")
                .and_then(Value::as_f64)
                .unwrap_or(1.0);
            let bias = get_arg(args, usize::MAX, "bias")
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            let id = ctx
                .arena
                .field_noise(0, scale, seed, amp, bias)
                .map_err(|e| format!("E5332: {e}"))?;
            Ok(Value::Field(id))
        }
        "field_worley" => {
            let scale = req_f64(args, 0, "scale")?;
            let seed = match get_arg(args, 1, "seed") {
                Some(Value::Int(i)) => *i,
                Some(_) => return Err("E4010: `seed` expects an integer".into()),
                None => return Err("E5313: missing `seed`".into()),
            };
            let r = req_f64(args, 2, "r")?;
            let id = ctx
                .arena
                .field_noise(1, scale, seed, r, 0.0)
                .map_err(|e| format!("E5332: {e}"))?;
            Ok(Value::Field(id))
        }
        "smooth_intersection" => {
            let a = req_field(args, 0, "a")?;
            let b = req_field(args, 1, "b")?;
            let k = req_f64(args, 2, "k")?;
            let id = ctx
                .arena
                .field_smooth_bool(a, b, k, 0)
                .map_err(|e| format!("E5332: {e}"))?;
            Ok(Value::Field(id))
        }
        "smooth_difference" => {
            let a = req_field(args, 0, "a")?;
            let b = req_field(args, 1, "b")?;
            let k = req_f64(args, 2, "k")?;
            let id = ctx
                .arena
                .field_smooth_bool(a, b, k, 1)
                .map_err(|e| format!("E5332: {e}"))?;
            Ok(Value::Field(id))
        }
        "smooth_union" => {
            let a = req_field(args, 0, "a")?;
            let b = req_field(args, 1, "b")?;
            let k = req_f64(args, 2, "k")?;
            let id = ctx
                .arena
                .field_smooth_union(a, b, k)
                .map_err(|e| format!("E5332: {e}"))?;
            Ok(Value::Field(id))
        }
        "field_from_solid" => {
            let node = match get_arg(args, 0, "s") {
                Some(Value::Solid(s)) => s.node,
                Some(_) => return Err("E4010: `s` expects a `Solid`".into()),
                None => return Err("E5313: missing `s`".into()),
            };
            let id = ctx
                .arena
                .field_from_solid(node)
                .map_err(|e| format!("E5332: {e}"))?;
            Ok(Value::Field(id))
        }
        "field_to_solid" => {
            let f = req_field(args, 0, "f")?;
            let quality = get_arg(args, usize::MAX, "quality");
            let explicit = get_arg(args, usize::MAX, "cell");
            let detail_arg = get_arg(args, usize::MAX, "detail");
            let adaptive_arg = get_arg(args, usize::MAX, "adaptive_curvature");
            resolve_field_solid_opts(ctx, f, quality, explicit, detail_arg, adaptive_arg)
        }
        "twist" | "taper" | "bend" | "draft" | "shear" | "wave" => warp_call(name, args, ctx),
        // M-32: FFD, armature e posa (la funzione utente di `warp` vive nell'interprete).
        "ffd" => crate::deform_fns::eval_ffd(args, ctx),
        "armature" => crate::deform_fns::eval_armature(args),
        "pose" => crate::deform_fns::eval_pose(args, ctx),
        "warp" => Err(
            "E5310: `warp` needs the evaluator and cannot be called through a function value"
                .into(),
        ),
        "grow" => {
            if let Some(Value::Field(f)) = get_arg(args, 0, "s") {
                let by = req_f64(args, 1, "by")?;
                if !(by.is_finite() && by > 0.0) {
                    return Err("E5332: `by` must be finite and > 0".into());
                }
                let out = ctx
                    .arena
                    .field_offset(*f, by)
                    .map_err(|e| format!("E5332: {e}"))?;
                return Ok(Value::Field(out));
            }
            offset_solid(args, ctx, 1.0)
        }
        "refine" => refine_solid(args, ctx),
        "smooth" => smooth_solid(args, ctx),
        "simplify" => simplify_solid(args, ctx),
        "remesh" => remesh_solid(args, ctx),
        "shrink" => {
            if let Some(Value::Field(f)) = get_arg(args, 0, "s") {
                let by = req_f64(args, 1, "by")?;
                if !(by.is_finite() && by > 0.0) {
                    return Err("E5332: `by` must be finite and > 0".into());
                }
                let out = ctx
                    .arena
                    .field_offset(*f, -by)
                    .map_err(|e| format!("E5332: {e}"))?;
                return Ok(Value::Field(out));
            }
            offset_solid(args, ctx, -1.0)
        }
        "thicken" => thicken_solid(args, ctx),
        "fillet" => fillet_solid(args, ctx),
        "variable_fillet" => variable_fillet(args, ctx),
        "patch" => crate::path_fns::eval_patch(args, ctx),
        "thread" => crate::path_fns::eval_thread(args, ctx),
        "panel_cut" | "groove_along" => crate::surface_fns::eval_panel_cut(args, ctx),
        "emboss" => crate::surface_fns::eval_emboss(args, ctx, false),
        "engrave" => crate::surface_fns::eval_emboss(args, ctx, true),
        "heightmap" => crate::surface_fns::eval_heightmap(args, ctx),
        "stamp" => crate::surface_fns::eval_stamp(args, ctx),
        "edges" => edges_field(args, ctx),
        "faces" => faces_field(args, ctx),
        "chamfer" => chamfer_solid(args, ctx),
        "lattice" => lattice_solid(args, ctx),
        "displace" => displace_solid(args, ctx),
        "blend" => {
            let solid = |pos: usize, name: &str| match get_arg(args, pos, name) {
                Some(Value::Solid(s)) => Ok(s.node),
                Some(_) => Err(format!("E4010: `{name}` expects a `Solid`")),
                None => Err(format!("E5313: missing `{name}`")),
            };
            let a = solid(0, "a")?;
            let b = solid(1, "b")?;
            let r = req_f64(args, 2, "r")?;
            let fa = ctx
                .arena
                .field_from_solid(a)
                .map_err(|e| format!("E5332: {e}"))?;
            let fb = ctx
                .arena
                .field_from_solid(b)
                .map_err(|e| format!("E5332: {e}"))?;
            let u = ctx
                .arena
                .field_smooth_union(fa, fb, r)
                .map_err(|e| format!("E5332: {e}"))?;
            let quality = get_arg(args, usize::MAX, "quality");
            let explicit = get_arg(args, usize::MAX, "cell");
            resolve_field_solid(ctx, u, quality, explicit)
        }
        "move" => {
            if let Some(Value::Field(id)) = get_arg(args, 0, "s") {
                let by = get_arg(args, 1, "by")
                    .and_then(Value::as_vec3)
                    .ok_or("missing `by: Vec3` in `move`")?;
                let out = ctx
                    .arena
                    .field_translate(*id, by)
                    .map_err(|e| format!("E5332: {e}"))?;
                let mat = Mat4::translation(by[0], by[1], by[2]);
                propagate_field_anchors(ctx, *id, out, Some(&mat));
                return Ok(Value::Field(out));
            }
            if let Some(id) = get_arg(args, 0, "s").and_then(Value::as_shape2) {
                let by_val = get_arg(args, 1, "by").ok_or("missing `by` in `move`")?;
                let [dx, dy] = if let Some(v2) = by_val.as_vec2() {
                    v2
                } else if let Some(v3) = by_val.as_vec3() {
                    [v3[0], v3[1]]
                } else {
                    return Err("E4010: `move` on `Shape2` expects `Vec2<Length>`".into());
                };
                let out = ctx.arena.intern(sloth_ir::IrOp::Transform2 {
                    child: id,
                    m: [1.0, 0.0, dx, 0.0, 1.0, dy],
                });
                return Ok(Value::Shape2(out));
            }
            let s = req_solid(args, 0, "s")?;
            let by = get_arg(args, 1, "by")
                .and_then(Value::as_vec3)
                .ok_or("missing `by: Vec3` in `move`")?;
            let mat = Mat4::translation(by[0], by[1], by[2]);
            let node = ctx.arena.transform(s.node, mat);
            Ok(Value::Solid(s.transformed(node, &mat)))
        }
        "rotate" => {
            let pivot = get_arg(args, usize::MAX, "pivot")
                .or_else(|| get_arg(args, usize::MAX, "center"))
                .and_then(Value::as_vec3)
                .unwrap_or([0.0, 0.0, 0.0]);
            let has_pivot = pivot[0] != 0.0 || pivot[1] != 0.0 || pivot[2] != 0.0;
            if let Some(Value::Field(id)) = get_arg(args, 0, "s") {
                let by = get_arg(args, 1, "by")
                    .and_then(Value::as_vec3)
                    .ok_or("missing `by: Vec3<Angle>` in `rotate`")?;
                let mut cur = *id;
                if has_pivot {
                    cur = ctx
                        .arena
                        .field_translate(cur, [-pivot[0], -pivot[1], -pivot[2]])
                        .map_err(|e| format!("E5332: {e}"))?;
                }
                cur = ctx
                    .arena
                    .field_rotate(cur, by)
                    .map_err(|e| format!("E5332: {e}"))?;
                if has_pivot {
                    cur = ctx
                        .arena
                        .field_translate(cur, pivot)
                        .map_err(|e| format!("E5332: {e}"))?;
                }
                let mat = if has_pivot {
                    Mat4::translation(pivot[0], pivot[1], pivot[2])
                        .mul(&mat4_rotation_xyz(by[0], by[1], by[2]))
                        .mul(&Mat4::translation(-pivot[0], -pivot[1], -pivot[2]))
                } else {
                    mat4_rotation_xyz(by[0], by[1], by[2])
                };
                propagate_field_anchors(ctx, *id, cur, Some(&mat));
                return Ok(Value::Field(cur));
            }
            if let Some(id) = get_arg(args, 0, "s").and_then(Value::as_shape2) {
                let by_val = get_arg(args, 1, "by").ok_or("missing `by` in `rotate`")?;
                let angle = if let Some(a) = by_val.as_f64() {
                    a
                } else if let Some(v3) = by_val.as_vec3() {
                    v3[2]
                } else {
                    return Err("E4010: `rotate` on `Shape2` expects `Angle`".into());
                };
                let (sin_a, cos_a) = angle.sin_cos();
                let out = ctx.arena.intern(sloth_ir::IrOp::Transform2 {
                    child: id,
                    m: [cos_a, -sin_a, 0.0, sin_a, cos_a, 0.0],
                });
                return Ok(Value::Shape2(out));
            }
            let s = req_solid(args, 0, "s")?;
            let by = get_arg(args, 1, "by")
                .and_then(Value::as_vec3)
                .ok_or("missing `by: Vec3<Angle>` in `rotate`")?;
            let mat = if has_pivot {
                Mat4::translation(pivot[0], pivot[1], pivot[2])
                    .mul(&mat4_rotation_xyz(by[0], by[1], by[2]))
                    .mul(&Mat4::translation(-pivot[0], -pivot[1], -pivot[2]))
            } else {
                mat4_rotation_xyz(by[0], by[1], by[2])
            };
            let node = ctx.arena.transform(s.node, mat);
            Ok(Value::Solid(s.transformed(node, &mat)))
        }
        "rotate_about" => {
            let s = req_solid(args, 0, "s")?;
            let angle = req_f64(args, 1, "angle")?;
            let axis = get_arg(args, 2, "axis")
                .and_then(Value::as_vec3)
                .ok_or("missing `axis`")?;
            let pivot = get_arg(args, 3, "pivot")
                .and_then(Value::as_vec3)
                .unwrap_or([0.0, 0.0, 0.0]);
            let mat = mat4_rotation_axis(axis, angle, pivot).map_err(str::to_string)?;
            let node = ctx.arena.transform(s.node, mat);
            Ok(Value::Solid(s.transformed(node, &mat)))
        }
        "scale" => {
            let pivot = get_arg(args, usize::MAX, "pivot")
                .or_else(|| get_arg(args, usize::MAX, "center"))
                .and_then(Value::as_vec3)
                .unwrap_or([0.0, 0.0, 0.0]);
            let has_pivot = pivot[0] != 0.0 || pivot[1] != 0.0 || pivot[2] != 0.0;
            if let Some(Value::Field(id)) = get_arg(args, 0, "s") {
                let by_arg = get_arg(args, 1, "by").ok_or("missing `by` in `scale`")?;
                let factors = if let Some(v) = by_arg.as_vec3() {
                    v
                } else if let Some(k) = by_arg.as_f64() {
                    [k, k, k]
                } else {
                    return Err("E4010: `scale` on `Field` expects `Num` or `Vec3<Num>`".into());
                };
                let mut cur = *id;
                if has_pivot {
                    cur = ctx
                        .arena
                        .field_translate(cur, [-pivot[0], -pivot[1], -pivot[2]])
                        .map_err(|e| format!("E5332: {e}"))?;
                }
                cur = ctx
                    .arena
                    .field_scale(cur, factors)
                    .map_err(|e| format!("E5332: {e}"))?;
                if has_pivot {
                    cur = ctx
                        .arena
                        .field_translate(cur, pivot)
                        .map_err(|e| format!("E5332: {e}"))?;
                }
                let mat = if has_pivot {
                    Mat4::translation(pivot[0], pivot[1], pivot[2])
                        .mul(&Mat4::scale(factors[0], factors[1], factors[2]))
                        .mul(&Mat4::translation(-pivot[0], -pivot[1], -pivot[2]))
                } else {
                    Mat4::scale(factors[0], factors[1], factors[2])
                };
                propagate_field_anchors(ctx, *id, cur, Some(&mat));
                return Ok(Value::Field(cur));
            }
            if let Some(id) = get_arg(args, 0, "s").and_then(Value::as_shape2) {
                let by_arg = get_arg(args, 1, "by").ok_or("missing `by` in `scale`")?;
                let [sx, sy] = if let Some(v2) = by_arg.as_vec2() {
                    v2
                } else if let Some(v3) = by_arg.as_vec3() {
                    [v3[0], v3[1]]
                } else if let Some(k) = by_arg.as_f64() {
                    [k, k]
                } else {
                    return Err("E4010: `scale` on `Shape2` expects `Num` or `Vec2<Num>`".into());
                };
                if sx <= 0.0 || sy <= 0.0 {
                    return Err(
                        "E5310: `scale` factors must be > 0 (use `mirror` to reflect)".into(),
                    );
                }
                let out = ctx.arena.intern(sloth_ir::IrOp::Transform2 {
                    child: id,
                    m: [sx, 0.0, 0.0, 0.0, sy, 0.0],
                });
                return Ok(Value::Shape2(out));
            }
            let s = req_solid(args, 0, "s")?;
            let by_arg = get_arg(args, 1, "by").ok_or("missing `by` in `scale`")?;
            let factors = if let Some(v) = by_arg.as_vec3() {
                v
            } else if let Some(k) = by_arg.as_f64() {
                [k, k, k]
            } else {
                return Err("`scale` expects `Num` or `Vec3<Num>`".into());
            };
            if factors[0] <= 0.0 || factors[1] <= 0.0 || factors[2] <= 0.0 {
                return Err("`scale` factors must be > 0 (use `mirror` to reflect)".into());
            }
            let mat = if has_pivot {
                Mat4::translation(pivot[0], pivot[1], pivot[2])
                    .mul(&Mat4::scale(factors[0], factors[1], factors[2]))
                    .mul(&Mat4::translation(-pivot[0], -pivot[1], -pivot[2]))
            } else {
                Mat4::scale(factors[0], factors[1], factors[2])
            };
            let node = ctx.arena.transform(s.node, mat);
            Ok(Value::Solid(s.transformed(node, &mat)))
        }
        "mirror" => {
            if let Some(id) = get_arg(args, 0, "s").and_then(Value::as_shape2) {
                if get_arg(args, usize::MAX, "offset").is_some() {
                    return Err(
                        "E5310: `offset` is not supported by `mirror` on `Shape2`; move the shape instead"
                            .into(),
                    );
                }
                let normal_arg =
                    get_arg(args, 1, "normal").ok_or("missing `normal` in `mirror`")?;
                let [nx, ny] = if let Some(v2) = normal_arg.as_vec2() {
                    v2
                } else if let Some(v3) = normal_arg.as_vec3() {
                    [v3[0], v3[1]]
                } else if let Some(axis) = normal_arg.as_str() {
                    match axis {
                        "x" => [1.0, 0.0],
                        "y" => [0.0, 1.0],
                        other => return Err(format!("E5310: invalid 2D mirror axis `{other}`")),
                    }
                } else {
                    return Err("E4010: `mirror` on `Shape2` expects `Vec2` or axis".into());
                };
                let len2 = nx * nx + ny * ny;
                if len2 <= 1e-18 {
                    return Err("E5310: `mirror` normal cannot be zero".into());
                }
                let ux = nx / len2.sqrt();
                let uy = ny / len2.sqrt();
                let out = ctx.arena.intern(sloth_ir::IrOp::Transform2 {
                    child: id,
                    m: [
                        1.0 - 2.0 * ux * ux,
                        -2.0 * ux * uy,
                        0.0,
                        -2.0 * ux * uy,
                        1.0 - 2.0 * uy * uy,
                        0.0,
                    ],
                });
                return Ok(Value::Shape2(out));
            }
            let s = req_solid(args, 0, "s")?;
            let normal = get_arg(args, 1, "normal")
                .and_then(Value::as_vec3)
                .ok_or("missing `normal` in `mirror`")?;
            let offset = get_arg(args, usize::MAX, "offset")
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            let mat = mirror_mat(normal, offset).map_err(str::to_string)?;
            let node = ctx.arena.transform(s.node, mat);
            Ok(Value::Solid(s.transformed(node, &mat)))
        }
        "symmetric" => {
            if let Some(Value::Field(f)) = get_arg(args, 0, "s") {
                let f = *f;
                let axis: u8 = match get_arg(args, 1, "axis").and_then(Value::as_str) {
                    Some("x") | None => 0,
                    Some("y") => 1,
                    Some("z") => 2,
                    Some(o) => {
                        return Err(format!("E4013: `axis` must be x, y or z, got `{o}`"));
                    }
                };
                let offset = get_arg(args, usize::MAX, "offset")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0);
                let keep_side = match get_arg(args, usize::MAX, "keep_side") {
                    Some(Value::Bool(b)) => *b,
                    Some(_) => return Err("E4010: `keep_side` expects a `Bool`".into()),
                    None => true,
                };
                let id = ctx
                    .arena
                    .field_symmetric(f, axis, offset, keep_side)
                    .map_err(|e| format!("E5332: {e}"))?;
                return Ok(Value::Field(id));
            }
            let s = req_solid(args, 0, "s")?;
            let axis = get_arg(args, 1, "axis")
                .and_then(Value::as_str)
                .unwrap_or("x");
            let normal = match axis {
                "x" => [1.0, 0.0, 0.0],
                "y" => [0.0, 1.0, 0.0],
                "z" => [0.0, 0.0, 1.0],
                other => return Err(format!("invalid symmetry axis `{other}`")),
            };
            let offset = get_arg(args, usize::MAX, "offset")
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            let mat = mirror_mat(normal, offset).map_err(str::to_string)?;
            let refl = ctx.arena.transform(s.node, mat);
            let combined = ctx.arena.union(vec![s.node, refl]);
            Ok(Value::Solid(SolidVal {
                node: combined,
                role: s.role,
                anchors: s.anchors.clone(),
                print: None,
            }))
        }
        "split" => {
            let s = req_solid(args, 0, "s")?;
            let offset = req_f64(args, 1, "offset")?;
            if !offset.is_finite() {
                return Err("E5332: `offset` must be finite".into());
            }
            let axis = match get_arg(args, usize::MAX, "axis")
                .and_then(Value::as_str)
                .unwrap_or("z")
            {
                "x" => 0usize,
                "y" => 1,
                "z" => 2,
                other => {
                    return Err(format!(
                        "E4013: `axis` must be \"x\", \"y\" or \"z\", got `{other}`"
                    ));
                }
            };
            let above = match get_arg(args, usize::MAX, "side")
                .and_then(Value::as_str)
                .unwrap_or("above")
            {
                "above" => true,
                "below" => false,
                other => {
                    return Err(format!(
                        "E4013: `side` must be \"above\" or \"below\", got `{other}`"
                    ));
                }
            };
            let bb = eval_bbox(ctx, s.node)?;
            let (lo, hi) = (bb.min[axis], bb.max[axis]);
            if (above && offset <= lo) || (!above && offset >= hi) {
                return Ok(Value::Solid(s.clone()));
            }
            if (above && offset >= hi) || (!above && offset <= lo) {
                return Err(
                    "E5332: `split` plane lies beyond the solid: nothing remains on that side"
                        .into(),
                );
            }
            let margin = 1.0_f64.max(0.1 * bb.size[0].max(bb.size[1]).max(bb.size[2]));
            let mut lo3 = [bb.min[0] - margin, bb.min[1] - margin, bb.min[2] - margin];
            let mut hi3 = [bb.max[0] + margin, bb.max[1] + margin, bb.max[2] + margin];
            if above {
                lo3[axis] = offset;
            } else {
                hi3[axis] = offset;
            }
            let size = [hi3[0] - lo3[0], hi3[1] - lo3[1], hi3[2] - lo3[2]];
            let center = [
                (lo3[0] + hi3[0]) * 0.5,
                (lo3[1] + hi3[1]) * 0.5,
                (lo3[2] + hi3[2]) * 0.5,
            ];
            let cuboid = ctx.arena.box3(size[0], size[1], size[2], true);
            let cuboid = ctx
                .arena
                .transform(cuboid, Mat4::translation(center[0], center[1], center[2]));
            let node = ctx.arena.intersection(vec![s.node, cuboid]);
            let make_anchors = get_arg(args, usize::MAX, "anchors")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let mut anchors = s.anchors.clone();
            if make_anchors {
                let cx = (bb.min[0] + bb.max[0]) * 0.5;
                let cy = (bb.min[1] + bb.max[1]) * 0.5;
                let cz = (bb.min[2] + bb.max[2]) * 0.5;
                let (origin, x_ax, z_out) = match axis {
                    0 => ([offset, cy, cz], [0.0, 1.0, 0.0], if above { [-1.0, 0.0, 0.0] } else { [1.0, 0.0, 0.0] }),
                    1 => ([cx, offset, cz], [0.0, 0.0, 1.0], if above { [0.0, -1.0, 0.0] } else { [0.0, 1.0, 0.0] }),
                    _ => ([cx, cy, offset], [1.0, 0.0, 0.0], if above { [0.0, 0.0, -1.0] } else { [0.0, 0.0, 1.0] }),
                };
                if let Ok(fr) = FrameVal::from_origin_xz(origin, x_ax, z_out) {
                    anchors.insert("cut".to_string(), fr);
                }
            }
            Ok(Value::Solid(SolidVal {
                node,
                role: s.role,
                anchors,
                print: s.print.clone(),
            }))
        }
        "to_frame" => {
            let s = req_solid(args, 0, "s")?;
            let Some(Value::Frame(fr)) = get_arg(args, 1, "at") else {
                return Err("missing `at: Frame` in `to_frame`".into());
            };
            let mat = fr.to_world_mat4();
            let node = ctx.arena.transform(s.node, mat);
            Ok(Value::Solid(s.transformed(node, &mat)))
        }
        "bbox" => match get_arg(args, 0, "s").or_else(|| get_arg(args, 0, "f")) {
            Some(Value::Solid(s)) => Ok(Value::BBox(eval_bbox(ctx, s.node)?)),
            Some(Value::Field(f)) => {
                let (lo, hi) = sloth_kernel::field::field_extent(ctx.arena, *f)
                    .map_err(|e| format!("E5332: {e}"))?;
                Ok(Value::BBox(crate::value::BBoxVal {
                    min: lo,
                    max: hi,
                    size: [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]],
                    center: [
                        (lo[0] + hi[0]) * 0.5,
                        (lo[1] + hi[1]) * 0.5,
                        (lo[2] + hi[2]) * 0.5,
                    ],
                }))
            }
            Some(_) => Err("E4010: `bbox` expects a `Solid` or `Field`".into()),
            None => Err("E5313: missing `s` in `bbox`".into()),
        },
        "anchor" => {
            let aname = get_arg(args, 1, "name")
                .and_then(Value::as_str)
                .ok_or("missing anchor `name`")?;
            if let Some(Value::Field(fid)) = get_arg(args, 0, "s") {
                let (fr, _) = field_anchor_frame(ctx, *fid, aname)?;
                return Ok(Value::Frame(fr));
            }
            let s = req_solid(args, 0, "s")?;
            if let Some(custom) = s.anchors.get(aname) {
                return Ok(Value::Frame(*custom));
            }
            let bb = eval_bbox(ctx, s.node)?;
            let (fr, _) = bbox_anchor_frame(&bb, aname).map_err(|e| with_anchor_hint(e, &s.anchors))?;
            Ok(Value::Frame(fr))
        }
        "with_anchor" => {
            let aname = get_arg(args, 1, "name")
                .and_then(Value::as_str)
                .ok_or("missing anchor `name`")?;
            let Some(Value::Frame(fr)) = get_arg(args, 2, "at") else {
                return Err("missing `at: Frame` in `with_anchor`".into());
            };
            if let Some(Value::Field(fid)) = get_arg(args, 0, "s") {
                let mut map = ctx.field_anchors.get(fid).cloned().unwrap_or_default();
                if map.contains_key(aname) {
                    return Err(format!("anchor `{aname}` is already defined"));
                }
                map.insert(aname.to_string(), *fr);
                let out = ctx
                    .arena
                    .field_translate(*fid, [0.0, 0.0, 0.0])
                    .map_err(|e| format!("E5332: {e}"))?;
                ctx.field_anchors.insert(out, map);
                return Ok(Value::Field(out));
            }
            let s = req_solid(args, 0, "s")?;
            if s.anchors.contains_key(aname) {
                return Err(format!("anchor `{aname}` is already defined"));
            }
            let mut out = s.clone();
            out.anchors.insert(aname.to_string(), *fr);
            Ok(Value::Solid(out))
        }
        "instances" => {
            let frames_arg =
                get_arg(args, 1, "frames").ok_or("E5313: missing `frames` in `instances`")?;
            let Value::List(frame_vals) = frames_arg else {
                return Err("E4010: `frames` in `instances` expects `List<Frame>`".into());
            };
            if frame_vals.is_empty() {
                return Err("E5310: `instances` requires at least 1 frame".into());
            }
            let mut frames = Vec::with_capacity(frame_vals.len());
            for fv in frame_vals {
                match fv {
                    Value::Frame(fr) => frames.push(*fr),
                    _ => return Err("E4010: `frames` elements must be `Frame`".into()),
                }
            }
            if let Some(Value::Field(fid)) = get_arg(args, 0, "target") {
                let k = get_arg(args, usize::MAX, "k")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.01);
                let mut nodes = Vec::with_capacity(frames.len());
                for fr in &frames {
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
                    nodes.push(apply_mat4_to_field(ctx, *fid, &mat)?);
                }
                let mut acc = nodes[0];
                for n in &nodes[1..] {
                    acc = ctx
                        .arena
                        .field_smooth_union(acc, *n, k)
                        .map_err(|e| format!("E5332: {e}"))?;
                }
                return Ok(Value::Field(acc));
            }
            let s = req_solid(args, 0, "target")?;
            let mut nodes = Vec::with_capacity(frames.len());
            for fr in &frames {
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
                nodes.push(ctx.arena.transform(s.node, mat));
            }
            let out = if nodes.len() == 1 {
                nodes[0]
            } else {
                ctx.arena.intern(sloth_ir::IrOp::Union(nodes))
            };
            Ok(Value::Solid(SolidVal::body(out)))
        }
        "frame" => {
            let origin = get_arg(args, 0, "origin")
                .and_then(Value::as_vec3)
                .unwrap_or([0.0, 0.0, 0.0]);
            let x = get_arg(args, 1, "x")
                .and_then(Value::as_vec3)
                .unwrap_or([1.0, 0.0, 0.0]);
            let z = get_arg(args, 2, "z")
                .and_then(Value::as_vec3)
                .unwrap_or([0.0, 0.0, 1.0]);
            Ok(Value::Frame(
                FrameVal::from_origin_xz(origin, x, z).map_err(str::to_string)?,
            ))
        }
        "shift" => {
            let Some(Value::Frame(fr)) = get_arg(args, 0, "f") else {
                return Err("missing `f: Frame` in `shift`".into());
            };
            let by = get_arg(args, 1, "by")
                .and_then(Value::as_vec3)
                .ok_or("missing `by: Vec3` in `shift`")?;
            Ok(Value::Frame(fr.shift(by)))
        }
        "attach" => {
            let Some(Value::Frame(to)) = get_arg(args, 1, "to") else {
                return Err("missing `to: Frame` in `attach`".into());
            };
            let offset = get_arg(args, 3, "offset")
                .and_then(Value::as_vec3)
                .unwrap_or([0.0, 0.0, 0.0]);
            let spin = get_arg(args, 4, "spin")
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            if let Some(Value::Field(fid)) = get_arg(args, 0, "child") {
                let (fc, is_face) = match get_arg(args, 2, "from") {
                    Some(Value::Frame(fr)) => (*fr, true),
                    Some(Value::Str(aname)) => field_anchor_frame(ctx, *fid, aname)?,
                    None => field_anchor_frame(ctx, *fid, "bottom")?,
                    _ => return Err("invalid `from` in `attach`".into()),
                };
                let mat = compute_attach_mat4(&fc, to, is_face, offset, spin);
                let out = apply_mat4_to_field(ctx, *fid, &mat)?;
                return Ok(Value::Field(out));
            }
            let child = req_solid(args, 0, "child")?;
            let (fc, is_face) = match get_arg(args, 2, "from") {
                Some(Value::Frame(fr)) => (*fr, true),
                Some(Value::Str(aname)) => {
                    if let Some(custom) = child.anchors.get(aname) {
                        (*custom, true)
                    } else {
                        let bb = eval_bbox(ctx, child.node)?;
                        bbox_anchor_frame(&bb, aname).map_err(|e| with_anchor_hint(e, &child.anchors))?
                    }
                }
                None => {
                    let bb = eval_bbox(ctx, child.node)?;
                    bbox_anchor_frame(&bb, "bottom")?
                }
                _ => return Err("invalid `from` in `attach`".into()),
            };
            let offset = get_arg(args, 3, "offset")
                .and_then(Value::as_vec3)
                .unwrap_or([0.0, 0.0, 0.0]);
            let spin = get_arg(args, 4, "spin")
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            let mat = compute_attach_mat4(&fc, to, is_face, offset, spin);
            let node = ctx.arena.transform(child.node, mat);
            Ok(Value::Solid(child.transformed(node, &mat)))
        }
        "anchors" => {
            let v = get_arg(args, 0, "s").ok_or("E5313: missing `s` in `anchors`")?;
            let names: Vec<Value> = match v {
                Value::Field(fid) => ctx
                    .field_anchors
                    .get(fid)
                    .map(|m| m.keys().map(|k| Value::Str(k.clone())).collect())
                    .unwrap_or_default(),
                Value::Solid(s) => s.anchors.keys().map(|k| Value::Str(k.clone())).collect(),
                _ => return Err("E4010: `anchors` expects a `Solid` or `Field`".into()),
            };
            Ok(Value::List(names))
        }
        "has_anchor" => {
            let v = get_arg(args, 0, "s").ok_or("E5313: missing `s` in `has_anchor`")?;
            let aname = get_arg(args, 1, "name")
                .and_then(Value::as_str)
                .ok_or("E5313: missing `name` in `has_anchor`")?;
            let has_custom = match v {
                Value::Field(fid) => ctx
                    .field_anchors
                    .get(fid)
                    .is_some_and(|m| m.contains_key(aname)),
                Value::Solid(s) => s.anchors.contains_key(aname),
                _ => return Err("E4010: `has_anchor` expects a `Solid` or `Field`".into()),
            };
            if has_custom {
                return Ok(Value::Bool(true));
            }
            let unit_bb = BBoxVal {
                min: [0.0, 0.0, 0.0],
                max: [1.0, 1.0, 1.0],
                size: [1.0, 1.0, 1.0],
                center: [0.5, 0.5, 0.5],
            };
            Ok(Value::Bool(bbox_anchor_frame(&unit_bb, aname).is_ok()))
        }
        "ground" => {
            let v = get_arg(args, 0, "s").ok_or("E5313: missing `s` in `ground`")?;
            let z = get_arg(args, 1, "z").and_then(Value::as_f64).unwrap_or(0.0);
            if !z.is_finite() {
                return Err("E5310: `z` in `ground` must be finite".into());
            }
            let bb = value_bbox_val(ctx, v, "ground")?;
            let mat = Mat4::translation(0.0, 0.0, z - bb.min[2]);
            apply_mat4_to_value(ctx, v, &mat, "ground")
        }
        "place_on" => {
            let child = get_arg(args, 0, "child").ok_or("E5313: missing `child` in `place_on`")?;
            let target =
                get_arg(args, 1, "target").ok_or("E5313: missing `target` in `place_on`")?;
            let (fc, is_face) = match get_arg(args, 2, "from") {
                Some(Value::Frame(fr)) => (*fr, true),
                Some(Value::Str(aname)) => resolve_value_anchor(ctx, child, aname, "place_on")?,
                None => resolve_value_anchor(ctx, child, "bottom", "place_on")?,
                _ => return Err("E4010: invalid `from` in `place_on`".into()),
            };
            let (ft, _) = match get_arg(args, 3, "to") {
                Some(Value::Frame(fr)) => (*fr, true),
                Some(Value::Str(aname)) => resolve_value_anchor(ctx, target, aname, "place_on")?,
                None => resolve_value_anchor(ctx, target, "top", "place_on")?,
                _ => return Err("E4010: invalid `to` in `place_on`".into()),
            };
            let offset = get_arg(args, 4, "offset")
                .and_then(Value::as_vec3)
                .unwrap_or([0.0, 0.0, 0.0]);
            let spin = get_arg(args, 5, "spin")
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            let mat = compute_attach_mat4(&fc, &ft, is_face, offset, spin);
            apply_mat4_to_value(ctx, child, &mat, "place_on")
        }
        "rotate_to" => {
            let v = get_arg(args, 0, "s").ok_or("E5313: missing `s` in `rotate_to`")?;
            let from = get_arg(args, 1, "from")
                .and_then(Value::as_vec3)
                .ok_or("E4010: `from` in `rotate_to` expects a 3D vector")?;
            let to = get_arg(args, 2, "to")
                .and_then(Value::as_vec3)
                .ok_or("E4010: `to` in `rotate_to` expects a 3D vector")?;
            let about = get_arg(args, 3, "about")
                .and_then(Value::as_vec3)
                .unwrap_or([0.0, 0.0, 0.0]);
            let mat = rotation_mat4_from_to(from, to, about)?;
            apply_mat4_to_value(ctx, v, &mat, "rotate_to")
        }
        "look_at" => {
            let v = get_arg(args, 0, "s").ok_or("E5313: missing `s` in `look_at`")?;
            let target = get_arg(args, 1, "target")
                .and_then(Value::as_vec3)
                .ok_or("E4010: `target` in `look_at` expects a 3D vector")?;
            let forward = get_arg(args, 2, "forward")
                .and_then(Value::as_vec3)
                .unwrap_or([0.0, 1.0, 0.0]);
            let up = get_arg(args, 3, "up")
                .and_then(Value::as_vec3)
                .unwrap_or([0.0, 0.0, 1.0]);
            let bb = value_bbox_val(ctx, v, "look_at")?;
            let dir = [
                target[0] - bb.center[0],
                target[1] - bb.center[1],
                target[2] - bb.center[2],
            ];
            let mat = basis_mat4_look_at(forward, up, dir, up, bb.center)?;
            apply_mat4_to_value(ctx, v, &mat, "look_at")
        }

        // --- std::features & tolleranze (§9.4, §11.2) ---
        "hole" => {
            let d_arg = get_arg(args, 0, "d").ok_or("missing `d` in `hole`")?;
            let (nominal, target_d) = match d_arg {
                Value::Dim(dv) => (dv.nominal, dv.target()),
                other => {
                    let v = other.as_f64().ok_or("invalid `d`")?;
                    (v, v)
                }
            };
            let depth = req_f64(args, 1, "depth")?;
            let gap = resolve_fit_gap(args, ctx.process)?;
            let comp = get_arg(args, usize::MAX, "comp")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let hole_comp = if comp { ctx.process.hole_comp } else { 0.0 };
            let modeled_d = target_d + 2.0 * (gap + hole_comp);
            ctx.tolerances.push(ToleranceRecord {
                nominal,
                target: target_d,
                gap,
                hole_comp,
                modeled: modeled_d,
            });
            let r_nom = modeled_d * 0.5;
            let segs = auto_segments(r_nom, ctx.process.sag);
            // Poligono esterno per void (§10.6): R_v = r / cos(PI/n)
            let r_outer = r_nom / (PI / (segs as f64)).cos();
            let node = ctx
                .arena
                .cylinder(r_outer, r_outer, depth + 0.05, segs, false);
            // Penetra verso -Z a partire da z = +0.05 per evitare facce complanari all'imbocco
            let shifted = ctx
                .arena
                .transform(node, Mat4::translation(0.0, 0.0, -depth));
            Ok(Value::Solid(SolidVal::void(shifted)))
        }
        "drill" => {
            let target = req_solid(args, 0, "target")?;
            let at_arg = get_arg(args, 1, "at").ok_or("missing `at` in `drill`")?;
            let frames: Vec<FrameVal> = match at_arg {
                Value::Frame(fr) => vec![*fr],
                Value::List(items) => items
                    .iter()
                    .map(|it| match it {
                        Value::Frame(fr) => Ok(*fr),
                        _ => Err("`drill` `at` list must contain `Frame`s".to_string()),
                    })
                    .collect::<Result<Vec<_>, _>>()?,
                _ => return Err("`drill` `at` must be `Frame` or `List<Frame>`".into()),
            };
            let d_arg = get_arg(args, 2, "d").ok_or("missing `d` in `drill`")?;
            let (nominal, target_d) = match d_arg {
                Value::Dim(dv) => (dv.nominal, dv.target()),
                other => {
                    let v = other.as_f64().ok_or("invalid `d`")?;
                    (v, v)
                }
            };
            let depth = match get_arg(args, 3, "depth") {
                Some(Value::Str(s)) if s == "through" => {
                    let bb = eval_bbox(ctx, target.node)?;
                    let diag =
                        (bb.size[0].powi(2) + bb.size[1].powi(2) + bb.size[2].powi(2)).sqrt();
                    diag + 1.0
                }
                Some(v) => v.as_f64().ok_or("invalid `depth` in `drill`")?,
                None => {
                    let bb = eval_bbox(ctx, target.node)?;
                    (bb.size[0].powi(2) + bb.size[1].powi(2) + bb.size[2].powi(2)).sqrt() + 1.0
                }
            };
            let gap = resolve_fit_gap(args, ctx.process)?;
            let comp = get_arg(args, usize::MAX, "comp")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let hole_comp = if comp { ctx.process.hole_comp } else { 0.0 };
            let modeled_d = target_d + 2.0 * (gap + hole_comp);
            ctx.tolerances.push(ToleranceRecord {
                nominal,
                target: target_d,
                gap,
                hole_comp,
                modeled: modeled_d,
            });

            let r_nom = modeled_d * 0.5;
            let segs = auto_segments(r_nom, ctx.process.sag);
            let r_outer = r_nom / (PI / (segs as f64)).cos();
            // Sormonto di 1.0 mm su entrambi i lati per evitare facce quasi-complanari nel CSG
            let base_cyl = ctx
                .arena
                .cylinder(r_outer, r_outer, depth + 2.0, segs, false);
            let local_hole = ctx
                .arena
                .transform(base_cyl, Mat4::translation(0.0, 0.0, -(depth + 1.0)));

            let mut cutters = Vec::with_capacity(frames.len());
            for fr in frames {
                cutters.push(ctx.arena.transform(local_hole, fr.to_world_mat4()));
            }
            let out_node = ctx.arena.difference(target.node, cutters);
            Ok(Value::Solid(SolidVal {
                node: out_node,
                role: SolidRole::Body,
                anchors: target.anchors.clone(),
                print: None,
            }))
        }
        "cut_at" => {
            let target = req_solid(args, 0, "target")?;
            let cutter = req_solid(args, 1, "cutter")?;
            if cutter.role != SolidRole::Void {
                return Err("`cut_at` requires a `void` cutter".into());
            }
            let at_arg = get_arg(args, 2, "at").ok_or("missing `at` in `cut_at`")?;
            let frames: Vec<FrameVal> = match at_arg {
                Value::Frame(fr) => vec![*fr],
                Value::List(items) => items
                    .iter()
                    .map(|it| match it {
                        Value::Frame(fr) => Ok(*fr),
                        _ => Err("`cut_at` `at` list must contain `Frame`s".to_string()),
                    })
                    .collect::<Result<Vec<_>, _>>()?,
                _ => return Err("`cut_at` `at` must be `Frame` or `List<Frame>`".into()),
            };
            let cutters: Vec<NodeId> = frames
                .iter()
                .map(|fr| ctx.arena.transform(cutter.node, fr.to_world_mat4()))
                .collect();
            let out_node = ctx.arena.difference(target.node, cutters);
            Ok(Value::Solid(SolidVal {
                node: out_node,
                role: SolidRole::Body,
                anchors: target.anchors.clone(),
                print: None,
            }))
        }
        "standoff" => {
            let h = req_f64(args, 0, "h")?;
            let d = req_f64(args, 1, "d")?;
            let hole_d = get_arg(args, 2, "hole_d")
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            let hole_depth = get_arg(args, 3, "hole_depth")
                .and_then(Value::as_f64)
                .unwrap_or(h);
            let outer = ctx.arena.cylinder(
                d * 0.5,
                d * 0.5,
                h,
                auto_segments(d * 0.5, ctx.process.sag),
                false,
            );
            if hole_d > 0.0 {
                let gap = resolve_fit_gap(args, ctx.process)?;
                let eff_d = hole_d + 2.0 * (gap + ctx.process.hole_comp);
                let inner = ctx.arena.cylinder(
                    eff_d * 0.5,
                    eff_d * 0.5,
                    hole_depth + 0.05,
                    auto_segments(eff_d * 0.5, ctx.process.sag),
                    false,
                );
                let shifted = ctx
                    .arena
                    .transform(inner, Mat4::translation(0.0, 0.0, h - hole_depth));
                Ok(Value::Solid(SolidVal::body(
                    ctx.arena.difference(outer, vec![shifted]),
                )))
            } else {
                Ok(Value::Solid(SolidVal::body(outer)))
            }
        }
        "slot" | "pocket" | "counterbore" | "countersink" | "rib" | "hollow" | "fastener"
        | "screw_hole" | "nut_trap" | "heat_insert_hole" | "hole_at" | "box_with_lid" => {
            crate::features::call(name, args, ctx)
        }

        // --- std::pattern ---
        "linear_pattern" => {
            if let Some(Value::Field(f)) = get_arg(args, 0, "s") {
                let f = *f;
                let count = match get_arg(args, 1, "count") {
                    Some(Value::Int(i)) => *i,
                    Some(_) => return Err("E4010: `count` expects an integer".into()),
                    None => return Err("E5313: missing `count`".into()),
                };
                if !(1..=10_000).contains(&count) {
                    return Err("E5332: `count` must be between 1 and 10000".into());
                }
                let step = get_arg(args, 2, "step")
                    .and_then(Value::as_vec3)
                    .ok_or("E5313: missing `step: Vec3<Length>`")?;
                let nonzero: Vec<usize> = (0..3).filter(|&i| step[i] != 0.0).collect();
                if nonzero.len() != 1 {
                    return Err(
                        "E5332: `linear_pattern` on a `Field` needs a step along exactly one axis (chain calls for a grid)"
                            .into(),
                    );
                }
                let axis = nonzero[0];
                let id = ctx
                    .arena
                    .field_repeat(f, axis as u8, step[axis], count as u32)
                    .map_err(|e| format!("E5332: {e}"))?;
                return Ok(Value::Field(id));
            }
            let s = req_solid(args, 0, "s")?;
            let count = get_arg(args, 1, "count")
                .and_then(Value::as_i64)
                .ok_or("missing `count`")?;
            if count < 1 {
                return Err("`linear_pattern` requires `count >= 1`".into());
            }
            let step = get_arg(args, 2, "step")
                .and_then(Value::as_vec3)
                .ok_or("missing `step`")?;
            let mut copies = Vec::with_capacity(count as usize);
            for i in 0..count {
                let f = i as f64;
                copies.push(ctx.arena.transform(
                    s.node,
                    Mat4::translation(f * step[0], f * step[1], f * step[2]),
                ));
            }
            Ok(Value::Solid(SolidVal {
                node: ctx.arena.union(copies),
                role: s.role,
                anchors: BTreeMap::new(),
                print: None,
            }))
        }
        "grid_pattern" => {
            let s = req_solid(args, 0, "s")?;
            let nx = get_arg(args, 1, "nx")
                .and_then(Value::as_i64)
                .ok_or("missing `nx`")?;
            let ny = get_arg(args, 2, "ny")
                .and_then(Value::as_i64)
                .ok_or("missing `ny`")?;
            let dx = req_f64(args, 3, "dx")?;
            let dy = req_f64(args, 4, "dy")?;
            let align = get_arg(args, 5, "align")
                .and_then(Value::as_str)
                .unwrap_or("corner");
            if align != "center" && align != "corner" {
                return Err(format!(
                    "E4013: `grid_pattern` `align` must be \"corner\" or \"center\", got `{align}`"
                ));
            }
            let (ox, oy) = if align == "center" {
                (-((nx - 1) as f64) * dx * 0.5, -((ny - 1) as f64) * dy * 0.5)
            } else {
                (0.0, 0.0)
            };
            let mut copies = Vec::with_capacity((nx * ny).max(0) as usize);
            for ix in 0..nx {
                for iy in 0..ny {
                    copies.push(ctx.arena.transform(
                        s.node,
                        Mat4::translation(ox + (ix as f64) * dx, oy + (iy as f64) * dy, 0.0),
                    ));
                }
            }
            Ok(Value::Solid(SolidVal {
                node: ctx.arena.union(copies),
                role: s.role,
                anchors: BTreeMap::new(),
                print: None,
            }))
        }
        "polar_pattern" => {
            let count = get_arg(args, 1, "count")
                .and_then(Value::as_i64)
                .ok_or("missing `count`")?;
            if count < 1 {
                return Err("`polar_pattern` requires `count >= 1`".into());
            }
            let angle = get_arg(args, 2, "angle")
                .and_then(Value::as_f64)
                .unwrap_or(TAU);
            let axis: &str = match get_arg(args, 3, "axis") {
                None => "z",
                Some(v) => {
                    if let Some(s) = v.as_str() {
                        s
                    } else if let Some(a) = v.as_vec3() {
                        let eps = 1e-9;
                        let (ax, ay, az) = (a[0].abs(), a[1].abs(), a[2].abs());
                        if ax > eps && ay < eps && az < eps {
                            "x"
                        } else if ay > eps && ax < eps && az < eps {
                            "y"
                        } else if az > eps && ax < eps && ay < eps {
                            "z"
                        } else {
                            return Err(
                                "E4010: `polar_pattern` `axis` must be along x, y or z".into()
                            );
                        }
                    } else {
                        return Err(
                            "E4010: `polar_pattern` `axis` must be a Vec3 or \"x\"|\"y\"|\"z\""
                                .into(),
                        );
                    }
                }
            };
            let step = if (angle - TAU).abs() < 1e-9 || count == 1 {
                angle / (count as f64)
            } else {
                angle / ((count - 1) as f64)
            };
            if let Some(Value::Field(f)) = get_arg(args, 0, "s") {
                let f = *f;
                let mut acc: Option<NodeId> = None;
                for i in 0..count {
                    let a = (i as f64) * step;
                    let angles = match axis {
                        "x" => [a, 0.0, 0.0],
                        "y" => [0.0, a, 0.0],
                        _ => [0.0, 0.0, a],
                    };
                    let rot = ctx
                        .arena
                        .field_rotate(f, angles)
                        .map_err(|e| format!("E5332: {e}"))?;
                    acc = Some(match acc {
                        None => rot,
                        Some(prev) => ctx
                            .arena
                            .field_bool(prev, rot, 2)
                            .map_err(|e| format!("E5332: {e}"))?,
                    });
                }
                return Ok(Value::Field(acc.unwrap()));
            }
            let s = req_solid(args, 0, "s")?;
            let mut copies = Vec::with_capacity(count as usize);
            for i in 0..count {
                let a = (i as f64) * step;
                let mat = match axis {
                    "x" => mat4_rotation_xyz(a, 0.0, 0.0),
                    "y" => mat4_rotation_xyz(0.0, a, 0.0),
                    _ => mat4_rotation_xyz(0.0, 0.0, a),
                };
                copies.push(ctx.arena.transform(s.node, mat));
            }
            Ok(Value::Solid(SolidVal {
                node: ctx.arena.union(copies),
                role: s.role,
                anchors: BTreeMap::new(),
                print: None,
            }))
        }
        "clip" | "cut_plane" => {
            let f = match get_arg(args, 0, "target") {
                Some(Value::Field(id)) => *id,
                Some(_) => return Err("E4010: `target` expects a `Field`".into()),
                None => return Err("E5313: missing `target`".into()),
            };
            let normal = get_arg(args, usize::MAX, "normal")
                .and_then(Value::as_vec3)
                .ok_or("E5313: missing `normal: Vec3`")?;
            let offset = get_arg(args, usize::MAX, "offset")
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            let keep_above = match get_arg(args, usize::MAX, "keep") {
                Some(Value::Str(s)) => match s.as_str() {
                    "below" => false,
                    "above" => true,
                    _ => return Err("E5314: `keep` must be \"below\" or \"above\"".into()),
                },
                Some(_) => return Err("E4010: `keep` expects a `Str`".into()),
                None => false,
            };
            let out = ctx
                .arena
                .field_clip(f, normal, offset, keep_above)
                .map_err(|e| format!("E5332: {e}"))?;
            Ok(Value::Field(out))
        }
        "inflate" => {
            let f = match get_arg(args, 0, "target") {
                Some(Value::Field(id)) => *id,
                Some(_) => return Err("E4010: `target` expects a `Field`".into()),
                None => return Err("E5313: missing `target`".into()),
            };
            let mask = match get_arg(args, 1, "mask") {
                Some(Value::Field(id)) => *id,
                Some(_) => return Err("E4010: `mask` expects a `Field`".into()),
                None => return Err("E5313: missing `mask`".into()),
            };
            let amount = req_f64(args, 2, "amount")?;
            let falloff = get_arg(args, usize::MAX, "falloff")
                .and_then(Value::as_f64)
                .unwrap_or(2.0);
            let out = ctx
                .arena
                .field_inflate(f, mask, amount, falloff)
                .map_err(|e| format!("E5332: {e}"))?;
            Ok(Value::Field(out))
        }
        "crease" | "pinch" => {
            let f = match get_arg(args, 0, "target") {
                Some(Value::Field(id)) => *id,
                Some(_) => return Err("E4010: `target` expects a `Field`".into()),
                None => return Err("E5313: missing `target`".into()),
            };
            let mask = match get_arg(args, 1, "mask") {
                Some(Value::Field(id)) => *id,
                Some(_) => return Err("E4010: `mask` expects a `Field`".into()),
                None => return Err("E5313: missing `mask`".into()),
            };
            let depth = req_f64(args, 2, "depth")?;
            let width = get_arg(args, usize::MAX, "width")
                .and_then(Value::as_f64)
                .unwrap_or(2.0);
            let out = ctx
                .arena
                .field_crease(f, mask, depth, width)
                .map_err(|e| format!("E5332: {e}"))?;
            Ok(Value::Field(out))
        }

        // --- std::measure & std::tolerance ---
        "volume" => {
            let s = req_solid(args, 0, "s")?;
            let m = ctx
                .kernel
                .evaluate(ctx.arena, s.node)
                .map_err(|e| e.to_string())?;
            Ok(Value::Qty {
                value: m.volume_mm3(),
                dim: Dim::VOLUME,
            })
        }
        "area" => {
            if let Some(id) = get_arg(args, 0, "s").and_then(Value::as_shape2) {
                let reg = sloth_kernel::region::realize_region(ctx.arena, id)
                    .map_err(|e| e.to_string())?;
                return Ok(Value::Qty {
                    value: reg.area_mm2(),
                    dim: Dim::AREA,
                });
            }
            let s = req_solid(args, 0, "s")?;
            let m = ctx
                .kernel
                .evaluate(ctx.arena, s.node)
                .map_err(|e| e.to_string())?;
            Ok(Value::Qty {
                value: m.area_mm2(),
                dim: Dim::AREA,
            })
        }
        "mass" => {
            let s = req_solid(args, 0, "s")?;
            let m = ctx
                .kernel
                .evaluate(ctx.arena, s.node)
                .map_err(|e| e.to_string())?;
            Ok(Value::Qty {
                value: (m.volume_mm3() / 1000.0) * ctx.process.density_g_cm3,
                dim: Dim::MASS,
            })
        }
        "tol" => {
            let nominal = req_f64(args, 0, "nominal")?;
            let pm = get_arg(args, usize::MAX, "pm").and_then(Value::as_f64);
            let (plus, minus) = if let Some(p) = pm {
                if p < 0.0 {
                    return Err(format!("`pm` cannot be negative ({CODE_TOL_NEGATIVE})"));
                }
                (p, p)
            } else {
                let pl = get_arg(args, 1, "plus")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0);
                let mi = get_arg(args, 2, "minus")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0);
                if pl < 0.0 || mi < 0.0 {
                    return Err(format!("`plus` and `minus` cannot be negative ({CODE_TOL_NEGATIVE})"));
                }
                (pl, mi)
            };
            Ok(Value::Dim(DimVal {
                nominal,
                plus,
                minus,
            }))
        }
        "fit_gap" => {
            let kind = get_arg(args, 0, "kind")
                .and_then(Value::as_str)
                .ok_or("missing `kind`")?;
            Ok(Value::Qty {
                value: ctx.process.fit_gap(kind)?,
                dim: Dim::LENGTH,
            })
        }
        "hole_comp" => Ok(Value::Qty {
            value: ctx.process.hole_comp,
            dim: Dim::LENGTH,
        }),
        "process_capability" => Ok(Value::Qty {
            value: ctx.process.capability,
            dim: Dim::LENGTH,
        }),
        "in_tol" => {
            let v = req_f64(args, 0, "value")?;
            let Some(Value::Dim(d)) = get_arg(args, 1, "d") else {
                return Err("missing `Dim` in `in_tol`".into());
            };
            let eps = 1e-9 * d.nominal.abs().max(1.0);
            Ok(Value::Bool(v >= d.lo() - eps && v <= d.hi() + eps))
        }
        "target" => {
            let v = req_f64(args, 0, "d")?;
            Ok(Value::Qty {
                value: v,
                dim: Dim::LENGTH,
            })
        }

        // --- std::core math & vettori ---
        "vec2" => {
            let (x, y) = (req_f64(args, 0, "x")?, req_f64(args, 1, "y")?);
            let dim = crate::value::literal_dim(&[
                get_arg(args, 0, "x").cloned().unwrap_or(Value::Num(0.0)),
                get_arg(args, 1, "y").cloned().unwrap_or(Value::Num(0.0)),
            ]);
            Ok(Value::Vec2([x, y], dim))
        }
        "vec3" => {
            let (x, y, z) = (
                req_f64(args, 0, "x")?,
                req_f64(args, 1, "y")?,
                req_f64(args, 2, "z")?,
            );
            let dim = crate::value::literal_dim(&[
                get_arg(args, 0, "x").cloned().unwrap_or(Value::Num(0.0)),
                get_arg(args, 1, "y").cloned().unwrap_or(Value::Num(0.0)),
                get_arg(args, 2, "z").cloned().unwrap_or(Value::Num(0.0)),
            ]);
            Ok(Value::Vec3([x, y, z], dim))
        }
        "sin" => Ok(Value::Num(req_f64(args, 0, "a")?.sin())),
        "cos" => Ok(Value::Num(req_f64(args, 0, "a")?.cos())),
        "tan" => Ok(Value::Num(req_f64(args, 0, "a")?.tan())),
        "asin" => Ok(Value::Qty {
            value: req_f64(args, 0, "x")?.asin(),
            dim: Dim::ANGLE,
        }),
        "acos" => Ok(Value::Qty {
            value: req_f64(args, 0, "x")?.acos(),
            dim: Dim::ANGLE,
        }),
        "atan" => Ok(Value::Qty {
            value: req_f64(args, 0, "x")?.atan(),
            dim: Dim::ANGLE,
        }),
        "atan2" => Ok(Value::Qty {
            value: req_f64(args, 0, "y")?.atan2(req_f64(args, 1, "x")?),
            dim: Dim::ANGLE,
        }),
        "sqrt" => {
            let arg = get_arg(args, 0, "x").ok_or("missing `x`")?;
            let v = arg.as_f64().ok_or("non-numeric `x`")?;
            if v < 0.0 {
                return Err("E5103: `sqrt` of negative number".into());
            }
            let dim = arg
                .as_dim()
                .unwrap_or(Dim::NUM)
                .sqrt()
                .map_err(|_| "odd dimension in `sqrt`")?;
            Ok(Value::from_dim(v.sqrt(), dim))
        }
        "pow" => {
            let arg = get_arg(args, 0, "x").ok_or("missing `x`")?;
            let n = get_arg(args, 1, "n")
                .and_then(Value::as_i64)
                .ok_or("missing `n`")?;
            let v = arg.as_f64().ok_or("non-numeric `x`")?;
            let exp = i32::try_from(n).map_err(|_| "exponent out of range")?;
            let dim = arg
                .as_dim()
                .unwrap_or(Dim::NUM)
                .powi(exp)
                .map_err(|_| "dimension out of range")?;
            Ok(Value::from_dim(v.powi(exp), dim))
        }
        "abs" => {
            let arg = get_arg(args, 0, "x").ok_or("missing `x`")?;
            match arg {
                Value::Int(i) => Ok(Value::Int(i.abs())),
                Value::Num(n) => Ok(Value::Num(n.abs())),
                Value::Qty { value, dim } => Ok(Value::Qty {
                    value: value.abs(),
                    dim: *dim,
                }),
                _ => Err("non-numeric `x` in `abs`".into()),
            }
        }
        "floor" => Ok(Value::Int(req_f64(args, 0, "x")?.floor() as i64)),
        "ceil" => Ok(Value::Int(req_f64(args, 0, "x")?.ceil() as i64)),
        "round" => Ok(Value::Int(req_f64(args, 0, "x")?.round() as i64)),
        "min" | "max" => {
            if args.len() == 1 {
                return crate::core_fns::list_extreme(args, name == "min");
            }
            let a = get_arg(args, 0, "a").ok_or("missing `a`")?;
            let b = get_arg(args, 1, "b").ok_or("missing `b`")?;
            let dim = crate::core_fns::common_dim(a, b, name)?;
            let x = a.as_f64().ok_or("bad `a`")?;
            let y = b.as_f64().ok_or("bad `b`")?;
            Ok(Value::from_dim(
                if name == "min" { x.min(y) } else { x.max(y) },
                dim,
            ))
        }
        "clamp" => {
            let x = get_arg(args, 0, "x").ok_or("missing `x`")?;
            let lo_v = get_arg(args, 1, "lo").ok_or("missing `lo`")?;
            let hi_v = get_arg(args, 2, "hi").ok_or("missing `hi`")?;
            let d_lo = crate::core_fns::common_dim(x, lo_v, "clamp")?;
            let d_hi = crate::core_fns::common_dim(x, hi_v, "clamp")?;
            crate::core_fns::common_dim(lo_v, hi_v, "clamp")?;
            let dim = if d_lo.is_num() { d_hi } else { d_lo };
            let lo = req_f64(args, 1, "lo")?;
            let hi = req_f64(args, 2, "hi")?;
            if lo > hi {
                return Err("E5103: `clamp` requires `lo <= hi`".into());
            }
            Ok(Value::from_dim(
                x.as_f64().ok_or("bad `x`")?.clamp(lo, hi),
                dim,
            ))
        }
        "map" | "filter" | "fold" => Err(
            "E5310: `map`/`filter`/`fold` need the evaluator and cannot be called through a function value"
                .into(),
        ),
        "len" => match get_arg(args, 0, "x").ok_or("missing `x`")? {
            Value::List(l) => Ok(Value::Int(l.len() as i64)),
            Value::Str(s) => Ok(Value::Int(s.chars().count() as i64)),
            Value::Vec2(..) => Ok(Value::Int(2)),
            Value::Vec3(..) => Ok(Value::Int(3)),
            _ => Err("`len` expects `List` or `Str`".into()),
        },
        "str" => Ok(Value::Str(
            get_arg(args, 0, "x").ok_or("missing `x`")?.to_string(),
        )),
        other => {
            if let Some(result) = crate::solid_fns::call_solid_ext(other, args, ctx) {
                return result;
            }
            if let Some(result) = crate::shape2_fns::call_shape2(other, args, ctx) {
                return result;
            }
            match crate::core_fns::call_core(other, args) {
                Some(result) => result,
                None => Err(format!(
                    "E9910: builtin `{other}` not yet implemented in runtime"
                )),
            }
        }
    }
}

#[cfg(test)]
mod field_builtin_tests {
    use super::*;
    use sloth_kernel::GeometryKernel;

    fn len(v: f64) -> Value {
        Value::Qty {
            value: v,
            dim: sloth_units::Dim::LENGTH,
        }
    }
    fn arg(name: Option<&str>, value: Value) -> EvalArg {
        EvalArg {
            name: name.map(String::from),
            value,
        }
    }
    fn run(
        arena: &mut IrArena,
        max_cells: usize,
        name: &str,
        args: Vec<EvalArg>,
    ) -> Result<Value, String> {
        let mut kernel = sloth_kernel::FallbackMeshKernel::new();
        let proc = ProcessParams::default();
        let mut tol = Vec::new();
        let mut ctx = EvalContext {
            arena,
            kernel: &mut kernel,
            process: &proc,
            tolerances: &mut tol,
            base_dir: None,
            max_triangles: 1_000_000,
            max_cells,
            field_anchors: &mut std::collections::BTreeMap::new(),
        };
        call_builtin(name, &args, &mut ctx)
    }
    fn sphere_field(arena: &mut IrArena) -> Value {
        run(
            arena,
            8_000_000,
            "field_sphere",
            vec![arg(Some("r"), len(5.0))],
        )
        .unwrap()
    }
    fn solid_node(v: &Value) -> sloth_ir::NodeId {
        match v {
            Value::Solid(s) => s.node,
            other => panic!("not a solid: {other}"),
        }
    }

    #[test]
    fn field_pipeline_builds_a_valid_solid() {
        let mut arena = IrArena::new();
        let f = sphere_field(&mut arena);
        let g = run(
            &mut arena,
            8_000_000,
            "move",
            vec![
                arg(None, sphere_field_clone(&f)),
                arg(
                    Some("by"),
                    Value::Vec3([6.0, 0.0, 0.0], sloth_units::Dim::LENGTH),
                ),
            ],
        )
        .unwrap();
        let u = run(
            &mut arena,
            8_000_000,
            "smooth_union",
            vec![arg(None, f), arg(None, g), arg(Some("k"), len(3.0))],
        )
        .unwrap();
        let s = run(
            &mut arena,
            8_000_000,
            "field_to_solid",
            vec![
                arg(None, u),
                arg(Some("quality"), Value::Str("draft".into())),
            ],
        )
        .unwrap();
        let mesh = sloth_kernel::FallbackMeshKernel::new()
            .evaluate(&arena, solid_node(&s))
            .unwrap();
        assert!(mesh.check_manifold().is_valid_solid());
        assert!(mesh.signed_volume_mm3() > 0.0);
    }

    fn sphere_field_clone(v: &Value) -> Value {
        match v {
            Value::Field(id) => Value::Field(*id),
            other => panic!("not a field: {other}"),
        }
    }

    #[test]
    fn quality_changes_the_resolved_cell() {
        let mut arena = IrArena::new();
        let f = sphere_field(&mut arena);
        let mk = |arena: &mut IrArena, q: &str| {
            solid_node(
                &run(
                    arena,
                    8_000_000,
                    "field_to_solid",
                    vec![
                        arg(None, sphere_field_clone(&f)),
                        arg(Some("quality"), Value::Str(q.into())),
                    ],
                )
                .unwrap(),
            )
        };
        let draft = mk(&mut arena, "draft");
        let fine = mk(&mut arena, "fine");
        assert!(arena.get(draft).hash != arena.get(fine).hash);
        assert!(draft == mk(&mut arena, "draft"));
    }

    #[test]
    fn max_cells_limit_is_enforced_by_the_builtin() {
        let mut arena = IrArena::new();
        let f = sphere_field(&mut arena);
        let e = run(
            &mut arena,
            1_000,
            "field_to_solid",
            vec![
                arg(None, f),
                arg(Some("quality"), Value::Str("fine".into())),
            ],
        )
        .unwrap_err();
        assert!(e.starts_with("E5330:"), "{e}");
    }

    #[test]
    fn quality_and_cell_together_are_rejected() {
        let mut arena = IrArena::new();
        let f = sphere_field(&mut arena);
        let e = run(
            &mut arena,
            8_000_000,
            "field_to_solid",
            vec![
                arg(None, f),
                arg(Some("quality"), Value::Str("draft".into())),
                arg(Some("cell"), len(0.5)),
            ],
        )
        .unwrap_err();
        assert!(e.starts_with("E5314:"), "{e}");
    }

    #[test]
    fn bad_quality_and_bad_radius_have_codes() {
        let mut arena = IrArena::new();
        let f = sphere_field(&mut arena);
        let e = run(
            &mut arena,
            8_000_000,
            "field_to_solid",
            vec![
                arg(None, f),
                arg(Some("quality"), Value::Str("ultra".into())),
            ],
        )
        .unwrap_err();
        assert!(e.starts_with("E4013:"), "{e}");
        let e = run(
            &mut arena,
            8_000_000,
            "field_sphere",
            vec![arg(Some("r"), len(0.0))],
        )
        .unwrap_err();
        assert!(e.contains("E5332") || e.contains("E5310"), "{e}");
    }
}

/// Codice del catalogo per tolleranze negative.
const CODE_TOL_NEGATIVE: &str = "E4052";

/// Aggiunge a un errore `unknown anchor token` l'elenco dei token validi e delle
/// ancore con nome del solido (ordinate: `anchors` e' una `BTreeMap`).
pub(crate) fn with_anchor_hint(
    err: String,
    anchors: &std::collections::BTreeMap<String, FrameVal>,
) -> String {
    if !err.starts_with("unknown anchor token") {
        return err;
    }
    let mut out = format!(
        "{err}; valid tokens: back, bottom, center, front, left, right, top (combine with `-`, e.g. `top-left`)"
    );
    if anchors.is_empty() {
        out.push_str(
            "; this value has no named anchors (`with_anchor` anchors on solids are dropped by `+` / `union`)",
        );
    } else {
        let names: Vec<&str> = anchors.keys().map(String::as_str).collect();
        out.push_str(&format!("; named anchors: {}", names.join(", ")));
    }
    out
}

#[cfg(test)]
mod anchor_hint_tests {
    use super::*;

    #[test]
    fn hint_lists_tokens_and_no_named_anchors() {
        let m = std::collections::BTreeMap::new();
        let e = with_anchor_hint("unknown anchor token `tip`".into(), &m);
        assert!(
            e.contains("valid tokens: back, bottom, center, front, left, right, top"),
            "{e}"
        );
        assert!(e.contains("no named anchors"), "{e}");
    }

    #[test]
    fn hint_lists_named_anchors_sorted() {
        let mut m = std::collections::BTreeMap::new();
        m.insert("zeta".to_string(), FrameVal::WORLD);
        m.insert("alpha".to_string(), FrameVal::WORLD);
        let e = with_anchor_hint("unknown anchor token `x`".into(), &m);
        assert!(e.ends_with("named anchors: alpha, zeta"), "{e}");
    }

    #[test]
    fn other_errors_are_untouched() {
        let m = std::collections::BTreeMap::new();
        let e = with_anchor_hint("duplicate X axis in anchor".into(), &m);
        assert_eq!(e, "duplicate X axis in anchor");
    }
}
