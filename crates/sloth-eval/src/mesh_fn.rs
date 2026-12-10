// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Builtin `mesh(path, scale, unit)`: importa un solido chiuso da STL/OBJ (M-26).
//!
//! Il percorso e' relativo alla cartella del file `.sloth` e non puo' uscirne. Il nodo IR creato
//! e' un normale `Polyhedron`: l'hash dipende dalla geometria (dopo unita' e scala), non dal
//! percorso, e validazione e raddrizzamento delle normali spettano a `build_polyhedron_mesh`.

use crate::mesh_io::{open_edge_count, parse_mesh, unit_factor};
use crate::stdlib::{EvalArg, EvalContext, get_arg};
use crate::value::{SolidVal, Value};
use std::path::{Component, Path};

const MAX_FILE_BYTES: u64 = 512 * 1024 * 1024;

fn io_err(msg: impl std::fmt::Display) -> String {
    format!("E5320: {msg}")
}

pub(crate) fn eval_mesh(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    // Si leggono sempre tutti i nomi: il controllo degli argomenti sconosciuti si basa su questo.
    let path_arg = get_arg(args, 0, "path");
    let scale_arg = get_arg(args, 1, "scale");
    let unit_arg = get_arg(args, 2, "unit");

    let rel = match path_arg {
        Some(Value::Str(s)) => s.as_str(),
        Some(_) => return Err("E4010: `mesh` expects `path: Str`".into()),
        None => return Err("missing `path` in `mesh`".into()),
    };
    let scale = match scale_arg {
        None => 1.0,
        Some(Value::Num(v)) => *v,
        Some(Value::Int(i)) => *i as f64,
        Some(_) => return Err("E4010: `mesh` expects `scale` as a plain number".into()),
    };
    let unit = match unit_arg {
        None => "mm",
        Some(Value::Str(s)) => s.as_str(),
        Some(_) => return Err("E4010: `mesh` expects `unit: Str`".into()),
    };
    let factor = unit_factor(unit).ok_or_else(|| {
        format!("E4013: unknown `unit` \"{unit}\" in `mesh` (expected mm, um, cm, m or inch)")
    })?;
    let k = scale * factor;
    if !k.is_finite() || k <= 0.0 {
        return Err("E5310: `mesh` `scale` must be finite and > 0".into());
    }

    let rel_path = Path::new(rel);
    if rel.is_empty()
        || rel_path
            .components()
            .any(|c| !matches!(c, Component::Normal(_) | Component::CurDir))
    {
        return Err(io_err(
            "the mesh path must be relative to the .sloth file and must not contain `..`",
        ));
    }
    let base = ctx.base_dir.unwrap_or_else(|| Path::new("."));
    let base_canon = base
        .canonicalize()
        .map_err(|e| io_err(format!("cannot resolve the project folder: {e}")))?;
    let full = base_canon
        .join(rel_path)
        .canonicalize()
        .map_err(|e| io_err(format!("cannot read mesh file `{rel}`: {e}")))?;
    if !full.starts_with(&base_canon) {
        return Err(io_err(format!(
            "mesh file `{rel}` resolves outside the project folder"
        )));
    }
    let len = std::fs::metadata(&full)
        .map_err(|e| io_err(format!("cannot read mesh file `{rel}`: {e}")))?
        .len();
    if len > MAX_FILE_BYTES {
        return Err(io_err(format!(
            "mesh file `{rel}` is too large ({len} bytes, limit {MAX_FILE_BYTES})"
        )));
    }
    let bytes =
        std::fs::read(&full).map_err(|e| io_err(format!("cannot read mesh file `{rel}`: {e}")))?;

    let raw = parse_mesh(&bytes, ctx.max_triangles).map_err(|e| e.to_prefixed())?;
    let open = open_edge_count(&raw);
    if open > 0 {
        return Err(format!(
            "E5322: mesh `{rel}` is not a closed, consistently oriented solid ({open} open or \
             inconsistent edges): repair it in the modelling tool before importing"
        ));
    }

    let vertices: Vec<[f64; 3]> = raw
        .vertices
        .iter()
        .map(|v| [v[0] * k, v[1] * k, v[2] * k])
        .collect();
    if vertices.iter().any(|v| !v.iter().all(|c| c.is_finite())) {
        return Err("E5310: `mesh` coordinates overflow after scaling".into());
    }
    let node = ctx.arena.intern(sloth_ir::IrOp::Polyhedron {
        vertices,
        triangles: raw.triangles,
    });
    Ok(Value::Solid(SolidVal::body(node)))
}
